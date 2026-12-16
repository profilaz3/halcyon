import gzip
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import distribution as subject


class DistributionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def archive(self, members):
        archive = self.root/'candidate.tar.gz'
        with tarfile.open(archive, 'w:gz') as stream:
            for name, kind in members:
                item = tarfile.TarInfo(name)
                if kind == 'link':
                    item.type = tarfile.SYMTYPE; item.linkname = '/etc/passwd'
                    stream.addfile(item)
                else:
                    item.size = 1; stream.addfile(item, io.BytesIO(b'x'))
        return archive

    def test_archive_rejects_traversal_links_and_duplicate_entries(self):
        for members in ([('../escape', 'file')], [('link', 'link')],
                        [('same', 'file'), ('same', 'file')], [('/absolute', 'file')]):
            with self.subTest(members=members), tempfile.TemporaryDirectory() as destination:
                with self.assertRaises(ValueError):
                    subject.unpack(self.archive(members), Path(destination))
        self.assertFalse((self.root.parent/'escape').exists())

    def test_archive_checks_decompressed_size(self):
        with patch.object(subject, 'MAX_BYTES', 0):
            with self.assertRaisesRegex(ValueError, 'size_limit'):
                subject.unpack(self.archive([('file', 'file')]), self.root/'out')

    def fixture(self):
        root = self.root/'repo'; root.mkdir()
        package = subject.PREFIX+'cosmic-ext-halcyon-0.5.5-1.fc43.x86_64.rpm'
        names = [package, subject.PREFIX+'RPM-GPG-KEY-halcyon',
                 subject.PREFIX+'repodata/repomd.xml', subject.PREFIX+'repodata/repomd.xml.asc']
        files = {}
        for name in names:
            path = root/name; path.parent.mkdir(parents=True, exist_ok=True); path.write_text(name)
            files[name] = dict(sha256=subject.digest(path), bytes=path.stat().st_size)
        source = dict(file='source.tar.gz', kind='corresponding-source', sha256='a'*64, bytes=123)
        evidence = dict(file='evidence.zip', kind='native-evidence', sha256='b'*64, bytes=456)
        record = dict(format='halcyon-rpm-release', version=1, release='0.5.5', target='fedora43-x86_64',
                      package=package, observations=dict.fromkeys(subject.CHECKS, 'passed'),
                      review_reference='fixture', source=source, evidence=evidence, files=files)
        manifest=root/'release.json'; manifest.write_text(json.dumps(record))
        (root/'release.json.asc').write_text('fixture')
        assets={b['file']:{k:b[k] for k in ('kind','sha256','bytes')} for b in (source,evidence)}
        assets[Path(package).name]={'kind':'main-rpm',**files[package]}
        release=dict(release='0.5.5',assets=assets)
        pin=dict(manifest_sha256=subject.digest(manifest),signer='C'*40)
        return root, release, pin, package

    def test_review_must_match_the_approved_manifest(self):
        root,release,pin,_=self.fixture()
        (root/'release.json').write_text('{}')
        with self.assertRaisesRegex(ValueError, 'review_changed'):
            subject.verify(root,release,pin,self.root/'key')

    def test_tampered_package_is_rejected_before_signature_tools(self):
        root,release,pin,package=self.fixture()
        (root/package).write_text('changed')
        with patch.object(subject,'signature'), patch.object(subject,'run') as run:
            with self.assertRaisesRegex(ValueError,'file_changed'):
                subject.verify(root,release,pin,self.root/'key')
            run.assert_not_called()

    def test_extra_file_and_wrong_source_cannot_enter_the_site(self):
        root,release,pin,_=self.fixture()
        with patch.object(subject,'signature'):
            (root/'unreviewed.rpm').write_text('extra')
            with self.assertRaisesRegex(ValueError,'inventory_mismatch'):
                subject.verify(root,release,pin,self.root/'key')
            (root/'unreviewed.rpm').unlink()
            release['assets']['source.tar.gz']['sha256']='d'*64
            with self.assertRaisesRegex(ValueError,'source_or_evidence_binding'):
                subject.verify(root,release,pin,self.root/'key')

    def test_download_and_dnf_package_must_be_identical(self):
        root,release,pin,package=self.fixture()
        release['assets'][Path(package).name]['sha256']='e'*64
        with patch.object(subject,'signature'):
            with self.assertRaisesRegex(ValueError,'download_and_update_bytes_differ'):
                subject.verify(root,release,pin,self.root/'key')

    def test_historical_deb_only_feed_does_not_create_an_rpm_directory(self):
        self.assertEqual(subject.stage({},None,self.root,None,None),0)
        self.assertFalse((self.root/'rpm').exists())

    def dual_fixture(self):
        root, release, pin, package = self.fixture()
        record = json.loads((root/'release.json').read_text())
        first = {k:record.pop(k) for k in ('target', 'package', 'observations')}
        second = dict(target='fedora44-x86_64', package=package.replace('/43/', '/44/').replace('.fc43.', '.fc44.'), observations=first['observations'].copy())
        record.update(version=2, targets={'43':first, '44':second})
        for old, metadata in list(record['files'].items()):
            name = old.replace('/43/', '/44/').replace('.fc43.', '.fc44.')
            path = root/name; path.parent.mkdir(parents=True, exist_ok=True); path.write_text(name)
            record['files'][name] = dict(sha256=subject.digest(path), bytes=path.stat().st_size)
        release['assets'][Path(second['package']).name] = dict(kind='main-rpm', **record['files'][second['package']])
        self.repin(root, record, pin)
        return root, release, pin, record

    def repin(self, root, record, pin):
        (root/'release.json').write_text(json.dumps(record))
        pin['manifest_sha256'] = subject.digest(root/'release.json')

    def test_both_targets_are_verified_in_one_review(self):
        root, release, pin, record = self.dual_fixture()
        with patch.object(subject, 'signature') as signature, patch.object(subject, 'run', return_value='signatures OK') as run:
            self.assertEqual(subject.verify(root, release, pin, self.root/'key'), record)
            self.assertEqual(signature.call_count, 3)
            checked = [c.args[0][-1] for c in run.call_args_list if '--checksig' in c.args[0]]
            self.assertEqual(set(checked), {str(root/t['package']) for t in record['targets'].values()})

    def download_fixture(self, external=True):
        root, release, pin, review = self.dual_fixture()
        release['tag'] = pin['tag'] = 'v'+release['release']
        pin['file'] = 'repository.tar.gz'
        if external:
            review['version'] = 3
            for fedora in subject.TARGETS:
                self.primary(root, review, fedora)
            self.repin(root, review, pin)
        archive = self.root/pin['file']
        with tarfile.open(archive, 'w:gz') as stream:
            for path in root.rglob('*'):
                if path.is_file():
                    stream.add(path, path.relative_to(root))
        release['assets'][archive.name] = dict(kind='rpm-repository',
                                               sha256=subject.digest(archive), bytes=archive.stat().st_size)
        data = dict(rpm_repository=pin, releases=[release])
        assets = {archive.name: archive}
        for target in review['targets'].values():
            path = root/target['package']
            assets[path.name] = path
        return root, review, data, assets

    @staticmethod
    def primary(root, review, fedora, transform=lambda text: text):
        package = review['targets'][fedora]['package']
        directory = (root/package).parent
        info = review['files'][package]
        version = review['release']
        xml = f"""<metadata xmlns="http://linux.duke.edu/metadata/common" packages="1">
          <package type="rpm"><name>cosmic-ext-halcyon</name><arch>x86_64</arch>
          <version epoch="0" ver="{version}" rel="1.fc{fedora}"/>
          <checksum type="sha256">{info['sha256']}</checksum><size package="{info['bytes']}"/>
          <location xml:base="https://github.com/profilaz3/halcyon/releases/download/v{version}/"
                    href="{Path(package).name}"/></package></metadata>"""
        gz = gzip.compress(transform(xml).encode(), mtime=0)
        primary = directory/'repodata/primary.xml.gz'
        primary.write_bytes(gz)
        checksum = subject.digest(primary)
        path = primary.rename(primary.with_name(checksum+'-primary.xml.gz'))
        index = directory/'repodata/repomd.xml'
        index.write_text(f"""<repomd xmlns="http://linux.duke.edu/metadata/repo">
          <data type="primary"><checksum type="sha256">{checksum}</checksum>
          <location href="repodata/{path.name}"/></data></repomd>""")
        for member in (index, path):
            review['files'][member.relative_to(root).as_posix()] = dict(
                sha256=subject.digest(member), bytes=member.stat().st_size)
        return path

    def stage(self, data, assets):
        def download(url, destination, limit, digest, size):
            name = url.rsplit('/', 1)[-1]
            self.assertEqual(url, 'v0.5.5/'+name)
            self.assertEqual(limit, size)
            self.assertEqual(len(digest), 64)
            destination.write_bytes(assets[name].read_bytes())

        with patch.object(subject, 'signature'), patch.object(subject, 'run', return_value='signatures OK'):
            return subject.stage(data, self.root/'key', self.root/'site', download,
                                 lambda tag, name: tag+'/'+name)

    def test_version_three_serves_metadata_and_checks_both_release_downloads(self):
        root, review, data, assets = self.download_fixture()
        total = self.stage(data, assets)
        site = self.root/'site/rpm'
        self.assertEqual(total, sum(p.stat().st_size for p in site.rglob('*') if p.is_file()))
        self.assertFalse(list(site.rglob('*.rpm')))
        for name in [*review['files'], 'release.json', 'release.json.asc']:
            if not name.endswith('.rpm'):
                self.assertEqual((site/name).read_bytes(), (root/name).read_bytes())

    def test_historical_version_two_keeps_both_packages_on_pages(self):
        _, review, data, assets = self.download_fixture(external=False)
        self.stage(data, assets)
        for target in review['targets'].values():
            rpm = self.root/'site/rpm'/target['package']
            self.assertEqual(rpm.read_bytes(), assets[rpm.name].read_bytes())

    def test_unavailable_or_changed_release_asset_cannot_stage_a_partial_site(self):
        _, review, data, assets = self.download_fixture()
        path = assets[Path(review['targets']['44']['package']).name]
        path.write_bytes(b'different')
        with self.assertRaisesRegex(ValueError, 'asset_changed'):
            self.stage(data, assets)
        path.unlink()
        with self.assertRaises(FileNotFoundError):
            self.stage(data, assets)
        self.assertFalse((self.root/'site/rpm').exists())

    def test_release_metadata_cannot_redirect_or_replace_a_package(self):
        root, review, data, _ = self.download_fixture()
        pin = data['rpm_repository']
        package = review['targets']['44']['package']
        for original, changed in [('github.com', 'example.invalid'), ('v0.5.5/', 'v0.5.6/'),
                                  ('fc44.x86_64.rpm', 'fc43.x86_64.rpm'), ('ver="0.5.5"', 'ver="0.5.6"'),
                                  (review['files'][package]['sha256'], 'a'*64), ('size package="', 'size package="1'),
                                  ('<location ', '<location/><location ')]:
            with self.subTest(change=changed), patch.object(subject, 'signature'):
                self.primary(root, review, '44', lambda xml: xml.replace(original, changed))
                self.repin(root, review, pin)
                with self.assertRaisesRegex(ValueError, 'location_mismatch|ambiguous'):
                    subject.verify(root, data['releases'][0], pin, self.root/'key')

    def test_primary_size_and_digest_are_checked(self):
        root, review, _, _ = self.download_fixture()
        version = review['release']
        package = Path(review['targets']['43']['package'])
        def verify():
            subject.verify_release_location(root/package.parent, version, '43', package.name,
                                            review['files'][package.as_posix()])
        path = self.primary(root, review, '43', lambda xml: xml+' '*subject.MAX_METADATA)
        with self.assertRaisesRegex(ValueError, 'size_limit'):
            verify()
        path.write_bytes(b'altered')
        with self.assertRaisesRegex(ValueError, 'checksum_mismatch'):
            verify()

    def test_wrong_release_tag_is_rejected(self):
        root, _, data, _ = self.download_fixture()
        pin = data['rpm_repository']
        pin['tag'] = 'v0.5.6'
        with patch.object(subject, 'signature'), self.assertRaisesRegex(ValueError, 'tag_mismatch'):
            subject.verify(root, data['releases'][0], pin, self.root/'key')

    def test_new_review_cannot_drop_fedora43_or_add_unreviewed_platforms(self):
        root, release, pin, record = self.dual_fixture()
        original = record['targets']
        for targets in ({'44':original['44']}, {'43':original['43']}, {**original, '45':original['44']}):
            record['targets'] = targets; self.repin(root, record, pin)
            with patch.object(subject, 'signature'), patch.object(subject, 'run') as run:
                with self.assertRaisesRegex(ValueError, 'review_incomplete'):
                    subject.verify(root, release, pin, self.root/'key')
                run.assert_not_called()

    def test_each_platform_requires_its_own_matching_package_and_complete_review(self):
        root, release, pin, record = self.dual_fixture()
        target = record['targets']['44']; original = target.copy()
        for replacement in (dict(package=record['targets']['43']['package']), dict(target='fedora43-x86_64'), dict(observations={**target['observations'], 'panel':'pending'})):
            record['targets']['44'] = {**original, **replacement}; self.repin(root, record, pin)
            with patch.object(subject, 'signature'):
                with self.assertRaisesRegex(ValueError, 'review_incomplete'):
                    subject.verify(root, release, pin, self.root/'key')

    def test_second_platform_tampering_is_rejected(self):
        root, release, pin, record = self.dual_fixture()
        (root/record['targets']['44']['package']).write_text('tampered')
        with patch.object(subject, 'signature'), patch.object(subject, 'run') as run:
            with self.assertRaisesRegex(ValueError, 'file_changed'):
                subject.verify(root, release, pin, self.root/'key')
            run.assert_not_called()

    def test_historical_fedora43_review_keeps_its_original_contract(self):
        root, release, pin, package = self.fixture()
        with patch.object(subject, 'signature') as signature, patch.object(subject, 'run', return_value='signatures OK') as run:
            record = subject.verify(root, release, pin, self.root/'key')
            self.assertEqual(record['version'], 1)
            self.assertEqual(signature.call_count, 2)
            checked = [c.args[0][-1] for c in run.call_args_list if '--checksig' in c.args[0]]
            self.assertEqual(checked, [str(root/package)])
