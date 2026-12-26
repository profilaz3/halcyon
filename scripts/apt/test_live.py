#!/usr/bin/env python3
"""Distribution/workflow boundary tests; all signing secrets are disposable fixtures."""
import hashlib
from http.client import IncompleteRead
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tarfile
import threading
import unittest
from unittest.mock import patch
from urllib.error import HTTPError, URLError

import archive
import live
import smoke
import test_archive as fixtures


class Complete(io.BytesIO):
    length = 0


class LiveDistribution(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        fixtures.Acceptance.setUpClass()

    @classmethod
    def tearDownClass(cls):
        fixtures.Acceptance.tearDownClass()

    def setUp(self):
        self.f = fixtures.Acceptance()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)
        self.root = self.f.root
        self.inputs = self.root/'distribution.json'
        def asset(path, kind):
            return dict(kind=kind, sha256=archive.sha(path), bytes=path.stat().st_size)
        self.data = dict(format='halcyon-apt-distribution', version=1,
            archive_url=fixtures.enrollment.URI, pages_max_bytes=live.MAX_SITE, oldest_kept='0.2.0',
            public_key_sha256=archive.sha(self.f.public),
            releases=[dict(tag='fixture', release='0.2.0', policy='UNIT-FIXTURE-NOT-NATIVE',
                assets={self.f.main.name: asset(self.f.main, 'main-deb'),
                        self.f.islands.name: asset(self.f.islands, 'islands-deb')})],
            bootstrap=dict(tag='fixture-bootstrap', version='1.0',
                assets={p.name: asset(p, 'enrollment-deb') for p in self.f.bootstrap}))

    def prepared(self, previous=False):
        self.inputs.write_bytes(archive.canonical(self.data))
        digest = archive.sha(self.inputs)
        work = self.root/'prepared'
        work.mkdir()
        retained = {f'releases/distribution-{digest}/distribution.json': self.inputs,
                    f'releases/distribution-{digest}/release-assets.json': archive.canonical([
                        dict(url=live.asset_url(release['tag'], name), **record)
                        for release in [*self.data['releases'], self.data['bootstrap']]
                        for name, record in release['assets'].items()])}
        old = self.f.signed if previous else None
        archive.stage([self.f.main, self.f.islands, *self.f.bootstrap], retained, work/'unsigned',
                      self.f.epoch+60, old, self.f.digest if previous else None,
                      dict(policy='published-practical-release', distribution_sha256=digest))
        if previous:
            (work/'previous-proof').mkdir()
            for name in ('archive.json', 'archive.json.asc'):
                shutil.copyfile(old/name, work/'previous-proof'/name)
        return work, digest

    def sign(self, work, digest):
        secret = archive.run(['gpg', '--batch', '--homedir', str(self.f.base/'key-a'),
                              '--armor', '--export-secret-subkeys']).decode()
        signed = self.root/'signed-live'
        live.sign_prepared(work, self.inputs, digest, self.f.public, self.f.subkey, secret, signed)
        return signed

    def test_signing_only_export_works_and_full_primary_is_rejected(self):
        work, digest = self.prepared()
        secret = archive.run(['gpg', '--batch', '--homedir', str(self.f.base/'key-a'),
                              '--armor', '--export-secret-keys']).decode()
        with self.assertRaisesRegex(ValueError, 'certification_secret_forbidden'):
            live.sign_prepared(work, self.inputs, digest, self.f.public, self.f.subkey,
                               secret, self.root/'rejected')
        signed = self.sign(work, digest)
        archive.verify_signed(signed, archive.sha(signed/'archive.json'), self.f.public)

    def test_parent_approval_pin_is_required(self):
        work, _ = self.prepared()
        for approved in (None, '', '0'*64):
            with self.assertRaisesRegex(ValueError, 'parent_distribution_approval_pin_required'):
                live.verify(work/'unsigned', self.inputs, approved, self.f.public)

    def test_bundled_transition_reaches_signed_indexes_and_public_candidates(self):
        cache = self.root/'release-cache'
        cache.mkdir()
        main = fixtures.package(cache, archive.PACKAGES[0], '0.5.0')
        bridge = fixtures.package(cache, archive.PACKAGES[1], '0.5.0',
                                  depends='cosmic-ext-halcyon (>= 0.5.0)')
        release = self.data['releases'][0]
        release['release'] = '0.5.0'
        release['assets'] = {
            p.name: dict(kind=kind, sha256=archive.sha(p), bytes=p.stat().st_size)
            for p, kind in ((main, 'main-deb'), (bridge, 'transition-deb'))}
        # Synthetic packages exercise distribution only, never native approval.
        manifest = cache/'release-manifest.json'
        manifest.write_bytes(archive.canonical({'fixture': 'not-native-approval'}))
        release['assets'][manifest.name] = dict(kind='release-manifest',
            sha256=archive.sha(manifest), bytes=manifest.stat().st_size)
        boot = self.root/'bootstrap-cache'
        boot.mkdir()
        for p in self.f.bootstrap:
            shutil.copyfile(p, boot/p.name)
        manifest = boot/'bootstrap-manifest.json'
        manifest.write_bytes(archive.canonical(dict(package_version='1.0',
            public_key_sha256=archive.sha(self.f.public),
            artifacts=self.data['bootstrap']['assets'])))
        self.data['bootstrap']['assets'][manifest.name] = dict(kind='bootstrap-manifest',
            sha256=archive.sha(manifest), bytes=manifest.stat().st_size)
        self.inputs.write_bytes(archive.canonical(self.data))
        work = self.root/'bundled-prepared'
        with patch.object(live.release_gate, 'verify_published', return_value={
                'release': release['release'], 'compatibility_policy': release['policy']}):
            result = live.prepare(self.inputs, self.f.public, work, self.f.epoch+60,
                                  bootstrap=True, release_cache=cache, bootstrap_cache=boot)
        signed = self.sign(work, result['distribution_sha256'])
        site = self.root/'bundled-site'
        live.pages(signed, self.inputs, self.f.public, site)
        server = fixtures.Server(site)
        self.addCleanup(server.close)
        result = smoke.check(server.uri, self.inputs, self.f.public)
        self.assertEqual(result['candidate_packages'], {
            archive.PACKAGES[0]: archive.sha(main), archive.PACKAGES[1]: archive.sha(bridge)})
        self.assertTrue(result['bootstrap_only_installed'])
        self.assertTrue(result['missing_key_rejected'])

    def test_previous_download_authenticates_descriptor_and_all_retained_bytes(self):
        fetched = self.root/'previous-download'
        live.fetch_previous(self.f.server.uri, fetched, self.f.public, live.MAX_SITE)
        self.assertEqual(archive.sha(fetched/'archive.json'), self.f.digest)
        path = self.f.served/'archive.json'
        path.write_bytes(path.read_bytes()+b'\n')
        with self.assertRaises(Exception):
            live.fetch_previous(self.f.server.uri, self.root/'tampered', self.f.public, live.MAX_SITE)

    def retiring(self, oldest_kept, staged_as):
        """A generation with 0.5.0 on top of the published 0.2.0."""
        main = fixtures.package(self.root, archive.PACKAGES[0], '0.5.0')
        bridge = fixtures.package(self.root, archive.PACKAGES[1], '0.5.0',
                                  depends='cosmic-ext-halcyon (>= 0.5.0)')
        self.data['oldest_kept'] = oldest_kept
        release = self.data['releases'][0]
        release['release'] = '0.5.0'
        release['assets'] = {p.name: dict(kind=kind, sha256=archive.sha(p), bytes=p.stat().st_size)
                             for p, kind in ((main, 'main-deb'), (bridge, 'transition-deb'))}
        self.inputs.write_bytes(archive.canonical(self.data))
        digest = archive.sha(self.inputs)
        prefix = f'releases/distribution-{digest}/'
        links = [dict(url=live.asset_url(r['tag'], name), **record)
                 for r in [*self.data['releases'], self.data['bootstrap']] for name, record in r['assets'].items()]
        unsigned = self.root/f'retiring-{oldest_kept}-{staged_as}'
        archive.stage([main, bridge, *self.f.bootstrap],
                      {prefix+'distribution.json': self.inputs, prefix+'release-assets.json': archive.canonical(links)},
                      unsigned, self.f.epoch+60, self.f.signed, self.f.digest,
                      dict(policy='published-practical-release', distribution_sha256=digest), staged_as)
        return unsigned, digest

    def test_the_reviewed_distribution_file_is_accepted(self):
        data = live.load_inputs(live.INPUTS, live.PUBLIC)
        self.assertEqual(data['rpm_repository']['tag'], data['releases'][0]['tag'])

    def test_versions_before_the_oldest_kept_leave_the_feed(self):
        unsigned, digest = self.retiring('0.5.0', '0.5.0')
        live.verify(unsigned, self.inputs, digest, self.f.public, self.f.signed)
        staged = json.loads((unsigned/'archive.json').read_bytes())
        old = json.loads((self.f.signed/'archive.json').read_bytes())
        self.assertEqual({(r['package'], r['version']) for r in staged['packages']},
                         {(name, '0.5.0') for name in archive.PACKAGES[:2]}
                         | {(r['package'], r['version']) for r in old['packages']
                            if r['package'] in archive.PACKAGES[2:]})
        gone = {name for name in old['files'] if live.retained_path(name)} - set(staged['files'])
        self.assertEqual(gone, {r['path'] for r in old['packages'] if r['package'] in archive.PACKAGES[:2]})
        self.assertNotIn(b'Version: 0.2.0\n', (unsigned/archive.SUITE/'main/binary-amd64/Packages').read_bytes())

    def test_only_the_reviewed_oldest_kept_decides_what_leaves(self):
        unsigned, digest = self.retiring('0.2.0', '0.5.0')
        with self.assertRaisesRegex(ValueError, 'retained_bytes_removed_or_replaced'):
            live.verify(unsigned, self.inputs, digest, self.f.public, self.f.signed)

    def test_a_retired_version_cannot_stay_in_the_feed(self):
        unsigned, digest = self.retiring('0.5.0', None)
        with self.assertRaisesRegex(ValueError, 'retired_version_offered'):
            live.verify(unsigned, self.inputs, digest, self.f.public, self.f.signed)

    def test_the_newest_release_is_always_kept(self):
        for wrong in ('0.2.1', '0.2', 'all'):
            self.data['oldest_kept'] = wrong
            self.inputs.write_bytes(archive.canonical(self.data))
            with self.subTest(oldest_kept=wrong), self.assertRaisesRegex(ValueError, 'oldest_kept_version_invalid'):
                live.load_inputs(self.inputs, self.f.public)

    def test_previous_archive_resumes_only_the_unavailable_get(self):
        uri = self.f.server.uri
        old = json.loads((self.f.served/'archive.json').read_bytes())
        package = old['packages'][0]['path']
        requests = {}
        open_url = live.urlopen

        def fetch(request, timeout):
            name = request.full_url.removeprefix(uri+'/')
            headers = requests.setdefault(name, [])
            headers.append(request.get_header('Cache-control'))
            if name == package and len(headers) == 1:
                raise HTTPError(request.full_url, 503, 'Unavailable', {'Retry-After': '5'}, None)
            return open_url(request, timeout=timeout)

        with patch.object(live, 'urlopen', fetch), patch.object(live.time, 'sleep') as wait:
            result = live.fetch_previous(uri, self.root/'previous-503', self.f.public, live.MAX_SITE)
        wait.assert_called_once_with(5)
        self.assertEqual(result, old)
        self.assertEqual(set(requests), {'archive.json', 'archive.json.asc', *old['files']})
        for name, headers in requests.items():
            immutable = name.startswith('pool/') or '/by-hash/SHA256/' in name
            expected = None if immutable else 'no-cache'
            self.assertEqual(headers, [expected] * (2 if name == package else 1), name)

    def test_previous_archive_stops_on_missing_or_persistently_unavailable_file(self):
        uri = self.f.server.uri
        name = 'archive.json'
        for status, headers, delays in [(404, {}, []), (403, {}, []), (503, {}, [1, 3]),
                                         (503, {'Retry-After': '120'}, []),
                                         (503, {'Retry-After': 'invalid'}, [])]:
            with self.subTest(status=status, headers=headers):
                error = HTTPError(uri+'/'+name, status, 'Failed', headers, None)
                with patch.object(live, 'urlopen', side_effect=error) as fetch, \
                        patch.object(live.time, 'sleep') as wait, self.assertRaises(HTTPError) as raised:
                    live._fetch_previous_file(uri, self.root, name, 4096)
                self.assertEqual(raised.exception.code, status)
                self.assertEqual(fetch.call_count, len(delays)+1)
                self.assertEqual([call.args[0] for call in wait.call_args_list], delays)
                self.assertFalse((self.root/name).exists())
                self.assertFalse((self.root/(name+'.partial')).exists())

    def test_previous_archive_still_rejects_changed_bytes_after_503(self):
        uri = self.f.server.uri
        name = 'releases/distribution-example/release-assets.json'
        error = HTTPError(uri+'/'+name, 503, 'Unavailable', {}, None)
        with patch.object(live, 'urlopen', side_effect=[error, Complete(b'changed')]) as fetch, \
                patch.object(live.time, 'sleep') as wait, \
                self.assertRaisesRegex(ValueError, 'release_or_archive_asset_changed'):
            live._fetch_previous_file(uri, self.root, name, 1000, '0'*64)
        wait.assert_called_once_with(1)
        self.assertEqual(fetch.call_count, 2)
        self.assertIsNone(fetch.call_args.args[0].get_header('Cache-control'))
        self.assertFalse((self.root/name).exists())
        self.assertFalse((self.root/(name+'.partial')).exists())

    def failing_server(self, body, failures, silent=False):
        """Hangs up halfway through the body, or says nothing, for the first `failures` requests."""
        asked = []
        closing = threading.Event()

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                asked.append(self.path)
                failing = len(asked) <= failures
                if failing and silent:
                    closing.wait(10)
                    return
                self.send_response(200)
                self.send_header('Content-Length', str(len(body)))
                self.end_headers()
                self.wfile.write(body[:len(body)//2] if failing else body)

            def log_message(self, *_):
                pass

        server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        self.addCleanup(server.server_close)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)
        self.addCleanup(closing.set)
        return f'http://127.0.0.1:{server.server_port}/', asked

    def test_a_release_file_that_was_cut_off_is_fetched_again(self):
        body = b'package' * 1000
        record = dict(kind='main-deb', sha256=hashlib.sha256(body).hexdigest(), bytes=len(body))
        release = dict(tag='fixture', assets={'package.deb': record})
        base, asked = self.failing_server(body, failures=1)
        with patch.object(live, 'RELEASE_BASE', base), patch.object(live.time, 'sleep') as wait:
            live.fetch_assets(release, self.root/'assets')
        self.assertEqual((self.root/'assets/package.deb').read_bytes(), body)
        self.assertEqual(asked, ['/fixture/package.deb'] * 2)
        wait.assert_called_once_with(1)

    def test_a_file_that_is_always_cut_off_is_not_reported_as_changed(self):
        base, asked = self.failing_server(b'package' * 1000, failures=9)
        with patch.object(live.time, 'sleep') as wait, self.assertRaises(IncompleteRead):
            live._fetch(base+'package.deb', self.root/'package.deb', 10000)
        self.assertEqual(len(asked), 3)
        self.assertEqual([call.args[0] for call in wait.call_args_list], [1, 3])
        self.assertFalse((self.root/'package.deb').exists())
        self.assertFalse((self.root/'package.deb.partial').exists())

    def test_a_file_is_fetched_again_when_the_server_says_nothing(self):
        base, asked = self.failing_server(b'package', failures=1, silent=True)
        with patch.object(live, 'SILENCE_SECONDS', .2), patch.object(live.time, 'sleep') as wait:
            live._fetch(base+'package.deb', self.root/'package.deb', 10000)
        self.assertEqual((self.root/'package.deb').read_bytes(), b'package')
        self.assertEqual(len(asked), 2)
        wait.assert_called_once_with(1)

    def test_a_server_that_stays_silent_stops_publication(self):
        base, asked = self.failing_server(b'package', failures=9, silent=True)
        with patch.object(live, 'SILENCE_SECONDS', .2), patch.object(live.time, 'sleep') as wait, \
                self.assertRaises(TimeoutError):
            live._fetch(base+'package.deb', self.root/'package.deb', 10000)
        self.assertEqual(len(asked), 3)
        self.assertEqual([call.args[0] for call in wait.call_args_list], [1, 3])
        self.assertFalse((self.root/'package.deb').exists())

    def test_only_a_failed_connection_is_worth_another_try(self):
        for reason, tries in ((TimeoutError(), 3), (ConnectionRefusedError(), 3), (ValueError('certificate'), 1)):
            with self.subTest(reason=reason), patch.object(live.time, 'sleep'), \
                    patch.object(live, 'urlopen', side_effect=URLError(reason)) as fetch, \
                    self.assertRaises(URLError):
                live._fetch('https://example.invalid/package.deb', self.root/'package.deb', 10000)
            self.assertEqual(fetch.call_count, tries)

    def test_previous_archive_respects_http_date_without_unbounded_waits(self):
        with patch.object(live.time, 'time', return_value=0):
            self.assertEqual(live._retry_delay('Thu, 01 Jan 1970 00:00:10 GMT', 1), 10)
            self.assertIsNone(live._retry_delay('Thu, 01 Jan 1970 00:01:00 GMT', 1))
            self.assertEqual(live._retry_delay('0', 3), 3)

    def test_download_hash_mismatch_refused(self):
        with self.assertRaisesRegex(ValueError, 'release_or_archive_asset_changed'):
            live.download(self.f.server.uri+'/archive.json', self.root/'bad', 1000000, '0'*64)
        self.assertFalse((self.root/'bad').exists())

    def test_retention_removal_refused_at_signing_boundary(self):
        work, digest = self.prepared(previous=True)
        unsigned = work/'unsigned'
        live.verify(unsigned, self.inputs, digest, self.f.public, work/'previous-proof')
        data = json.loads((unsigned/'archive.json').read_bytes())
        name = next(n for n in data['files'] if '/by-hash/' in n)
        (unsigned/name).write_bytes(b'replaced old index')
        data['files'][name] = archive.sha(unsigned/name)
        (unsigned/'archive.json').write_bytes(archive.canonical(data))
        with self.assertRaisesRegex(ValueError, 'retained_bytes_removed_or_replaced'):
            live.verify(unsigned, self.inputs, digest, self.f.public, work/'previous-proof')

    def test_extra_package_cannot_hide_in_prepared_artifact(self):
        work, digest = self.prepared()
        unsigned = work/'unsigned'
        extra = fixtures.package(self.root, archive.PACKAGES[0], '999.0')
        record = archive.control(extra)
        record['path'] = f'pool/main/{record["package"]}/{record["sha256"]}.deb'
        archive.copy_file(extra, unsigned/record['path'])
        data = json.loads((unsigned/'archive.json').read_bytes())
        data['packages'].append(record)
        data['files'][record['path']] = record['sha256']
        (unsigned/'archive.json').write_bytes(archive.canonical(data))
        with self.assertRaisesRegex(ValueError, 'unreviewed_extra_package'):
            live.verify(unsigned, self.inputs, digest, self.f.public)

    def test_modified_indexes_cannot_be_signed_under_correct_package_inventory(self):
        work, digest = self.prepared()
        unsigned = work/'unsigned'
        path = unsigned/archive.SUITE/'Release'
        path.write_bytes(path.read_bytes().replace(b'Acquire-By-Hash: yes', b'Acquire-By-Hash: no'))
        data = json.loads((unsigned/'archive.json').read_bytes())
        data['files'][str(archive.SUITE/'Release')] = archive.sha(path)
        (unsigned/'archive.json').write_bytes(archive.canonical(data))
        with self.assertRaisesRegex(ValueError, 'generated_index_or_release_mismatch'):
            live.verify(unsigned, self.inputs, digest, self.f.public)

    def test_pages_size_limit_and_signed_input_binding(self):
        self.data['pages_max_bytes'] = 1
        work, digest = self.prepared()
        signed = self.sign(work, digest)
        with self.assertRaisesRegex(ValueError, 'pages_size_budget_exceeded'):
            live.pages(signed, self.inputs, self.f.public, self.root/'oversize')
        self.inputs.write_bytes(self.inputs.read_bytes()+b'\n')
        with self.assertRaisesRegex(ValueError, 'pages_inputs_differ'):
            live.pages(signed, self.inputs, self.f.public, self.root/'changed')

    def test_signed_site_acceptance_bootstrap_optional_islands_and_missing_key(self):
        work, digest = self.prepared()
        signed = self.sign(work, digest)
        site = self.root/'site'
        size = live.pages(signed, self.inputs, self.f.public, site)
        self.assertLess(size, live.MAX_SITE)
        server = fixtures.Server(site)
        self.addCleanup(server.close)
        result = smoke.check(server.uri, self.inputs, self.f.public)
        self.assertEqual(result['result'], 'passed')
        self.assertTrue(result['bootstrap_only_installed'])
        self.assertTrue(result['missing_key_rejected'])

    def test_bootstrap_bytes_and_checksums_match_published_rust_identity(self):
        source = (fixtures.ROOT/'src/installation.rs').read_text()
        source_text = json.loads(re.search(r'const SOURCE_TEXT: &str = ("(?:[^"\\]|\\.)*");', source)[1])
        prefs_text = json.loads(re.search(r'const PREFS_TEXT: &str = ("(?:[^"\\]|\\.)*");', source)[1])
        self.assertEqual(fixtures.enrollment.configuration(), (source_text, prefs_text))
        for deb in self.f.bootstrap:
            payload = archive.run(['dpkg-deb', '--fsys-tarfile', str(deb)])
            control = archive.run(['dpkg-deb', '--ctrl-tarfile', str(deb)])
            with tarfile.open(fileobj=io.BytesIO(control)) as tar:
                sums = tar.extractfile('./md5sums').read().decode()
            with tarfile.open(fileobj=io.BytesIO(payload)) as tar:
                import hashlib
                for member in tar.getmembers():
                    if member.isfile():
                        raw = tar.extractfile(member).read()
                        self.assertIn(hashlib.md5(raw).hexdigest()+'  '+member.name.removeprefix('./'), sums)
                        if member.name == '.'+fixtures.enrollment.SOURCE:
                            self.assertEqual(raw.decode(), source_text)
                        if member.name == '.'+fixtures.enrollment.PREFERENCES:
                            self.assertEqual(raw.decode(), prefs_text)

    def test_workflow_secret_scope_and_daily_trigger(self):
        import yaml
        text = (fixtures.ROOT/'.github/workflows/apt-publish.yml').read_text()
        workflow = yaml.safe_load(text)
        triggers = workflow.get('on', workflow.get(True))
        self.assertEqual(set(triggers), {'workflow_dispatch', 'schedule'})
        self.assertEqual(workflow['jobs']['sign']['environment'], 'halcyon-apt')
        for job in workflow['jobs'].values():
            self.assertIn("github.ref == 'refs/heads/main'", job['if'])
            self.assertIn("default_branch == 'main'", job['if'])
        for step in workflow['jobs']['prepare']['steps']:
            self.assertNotIn('secrets.', str(step))
        self.assertEqual(text.count('secrets.HALCYON_APT_SIGNING_KEY'), 1)
        self.assertIn('vars.HALCYON_APT_DISTRIBUTION_SHA256', text)
        self.assertFalse(workflow['concurrency']['cancel-in-progress'])


if __name__ == '__main__':
    if os.geteuid() != 0:
        os.execvp('unshare', ['unshare', '--user', '--map-root-user', sys.executable, '-B', __file__, *sys.argv[1:]])
    unittest.main()
