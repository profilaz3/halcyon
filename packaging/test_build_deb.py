"""Exercise the real Debian archiver with disposable stub inputs, never Cargo."""

import argparse
import contextlib
import gzip
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("build_deb", Path(__file__).with_name("build-deb.py"))
builder = importlib.util.module_from_spec(spec)
spec.loader.exec_module(builder)


@unittest.skipUnless(shutil.which("dpkg-deb"), "dpkg-deb is required")
class PackageTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        repo = self.root / "repo"
        repo.mkdir()
        (repo / "Cargo.toml").write_text('[package]\nversion = "0.1.0"\n')
        (repo / "packaging/islands").mkdir(parents=True)
        (repo / "packaging/islands/download.json").write_text(json.dumps(dict(
            format="halcyon-islands-download", version=1, main_version="0.1.0", package_version="0.0.9")))
        # Actual enrollment inputs are public and independently pinned.
        shutil.copytree(builder.REPO / "packaging/updates", repo / "packaging/updates")
        files = [
            "scripts/desktop-cards", "scripts/calendar-sync.py", "scripts/project-status.py",
            "companion/panel_launcher.py", "companion/install_status.py",
            "companion/runtime_compatibility.py",
            "companion/bundle_contract.py", "companion/journal.py", "companion/runtime_identity.py", "companion/refresh.py", "companion/install.py", "companion/panel_configuration.py", "companion/runtime_target.py", "companion/verification.py",
            "docs/google-calendar-setup.html", "LICENSE", "THIRD_PARTY.md", "ASSETS.md",
            "packaging/debian/copyright", "packaging/debian/changelog",
            "packaging/systemd/halcyon.service", "packaging/man/halcyon.1",
            "packaging/man/halcyon-ctl.1", "packaging/man/halcyon-magnifying-app-list.1",
            f"packaging/{builder.APP_ID}.Activity.desktop", f"packaging/{builder.APP_ID}.desktop", f"packaging/{builder.APP_ID}.metainfo.xml",
            "packaging/licenses/THIRD_PARTY_LICENSES.txt", "assets/wallpapers-jpg/scene.jpg",
            "assets/wallpapers/halcyon-ridge.png",
        ]
        files.extend(f"packaging/icons/{size}/{builder.APP_ID}.png" for size in builder.ICON_SIZES)
        for name in files:
            path = repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("stub " + name + "\n")
            path.chmod(0o600)
        # Use the real offline inventory. A missing source file must still be
        # required even when the packager scans an incomplete checkout.
        shutil.copyfile(builder.REPO / "scripts/desktop-cards", repo / "scripts/desktop-cards")
        for picture in (builder.REPO / "assets/wallpapers").glob("*.jpg"):
            (repo / "assets/wallpapers" / picture.name).write_bytes(b"wallpaper")
        self.binary = self.root / "halcyon"
        self.binary.write_text("#!/bin/sh\nexit 0\n")
        self.client = self.root / "client.json"
        self.client.write_text('{"installed":{"client_id":"test"}}\n')
        self.args = argparse.Namespace(binary=self.binary, version="0.1.0",
                                       out=self.root / "out", wallpapers=None,
                                       google_client=self.client, release_updates=True,
                                       development=False)
        replacement = patch.object(builder, "REPO", repo)
        replacement.start()
        self.addCleanup(replacement.stop)

    def build(self):
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            builder.build(self.args)
        return next(self.args.out.glob("*.deb"))

    def test_compact_release_preserves_dpkg_payload_and_control(self):
        root = self.root / "stage"
        control = root / "DEBIAN"
        control.mkdir(parents=True)
        (control / "control").write_text(
            "Package: halcyon-test\nVersion: 0.9.5\nArchitecture: amd64\n"
            "Maintainer: Test <test@example.org>\nDescription: test package\n"
        )
        (control / "postinst").write_text("#!/bin/sh\nexit 0\n")
        (control / "postinst").chmod(0o755)
        payload = root / "usr/bin/halcyon"
        payload.parent.mkdir(parents=True)
        payload.write_bytes(self.args.binary.read_bytes())
        payload.chmod(0o755)
        env = {"SOURCE_DATE_EPOCH": "1792627200", "PATH": "/usr/bin:/bin"}
        standard, compact = self.root / "standard.deb", self.root / "compact.deb"
        subprocess.run(["dpkg-deb", "--build", "--root-owner-group", root, standard],
                       env=env, check=True)
        builder.compact_release(root, compact, env)
        self.assertEqual(subprocess.check_output(["ar", "t", compact], text=True).splitlines(),
                         ["debian-binary", "control.tar.gz", "data.tar.xz"])
        for option in ("--ctrl-tarfile", "--fsys-tarfile"):
            self.assertEqual(subprocess.check_output(["dpkg-deb", option, standard]),
                             subprocess.check_output(["dpkg-deb", option, compact]))
        first = compact.read_bytes()
        builder.compact_release(root, compact, {**env, "XZ_OPT": "--check=sha256"})
        self.assertEqual(compact.read_bytes(), first)

    def test_layout_modes_license_bundle_and_checksums(self):
        package = self.build()
        data = subprocess.check_output(["dpkg-deb", "--fsys-tarfile", str(package)])
        with tarfile.open(fileobj=io.BytesIO(data)) as archive:
            members = {m.name.removeprefix("./"): m for m in archive.getmembers()}
            executables = {"usr/bin/halcyon", "usr/bin/halcyon-ctl",
                           "usr/lib/cosmic-ext-halcyon/calendar-sync.py",
                           "usr/lib/cosmic-ext-halcyon/project-status.py",
                           "usr/lib/cosmic-ext-halcyon/islands-status.py"}
            for name, member in members.items():
                self.assertEqual((member.uid, member.gid), (0, 0), name)
                self.assertEqual(member.mode, 0o755 if member.isdir() or name in executables else 0o644, name)
            self.assertIn(f"usr/share/applications/{builder.APP_ID}.Activity.desktop", members)
            self.assertNotIn("usr/share/man/man1/halcyon-magnifying-app-list.1.gz", members)
            client = members["usr/share/cosmic-ext-halcyon/google-calendar-client.json"]
            self.assertEqual(archive.extractfile(client).read(), self.client.read_bytes())
            self.assertIn("usr/lib/cosmic-ext-halcyon/islands-status.py", members)
            self.assertIn("usr/lib/cosmic-ext-halcyon/panel_launcher.py", members)
            self.assertIn("usr/lib/cosmic-ext-halcyon/runtime_compatibility.py", members)
            self.assertIn("usr/lib/cosmic-ext-halcyon/journal.py", members)
            self.assertNotIn("usr/lib/cosmic-ext-halcyon/refresh.py", members)
            self.assertNotIn("usr/lib/cosmic-ext-halcyon/install.py", members)
            self.assertIn("usr/share/backgrounds/halcyon/racing-orange.jpg", members)
            self.assertIn("usr/lib/systemd/user/halcyon.service", members)
            self.assertIn("usr/share/doc/cosmic-ext-halcyon/THIRD_PARTY_LICENSES.txt", members)
            changelog = archive.extractfile(members["usr/share/doc/cosmic-ext-halcyon/changelog.gz"]).read()
            self.assertEqual(changelog[4:8], b"\x00" * 4)
            self.assertEqual(gzip.decompress(changelog),
                             (builder.REPO / "packaging/debian/changelog").read_bytes())
        checksum = package.with_suffix(".deb.sha256").read_text()
        self.assertEqual(checksum, hashlib.sha256(package.read_bytes()).hexdigest() + "  " + package.name + "\n")
        depends = subprocess.check_output(["dpkg-deb", "-f", str(package), "Depends"], text=True)
        self.assertEqual(depends.strip(), "libc6, libxkbcommon0, python3, git, systemd, pulseaudio-utils, libgtk-3-bin")
        breaks = subprocess.check_output(["dpkg-deb", "-f", str(package), "Breaks"], text=True)
        self.assertEqual(breaks.strip(), "cosmic-ext-halcyon-islands (<< 0.0.9), cosmic-ext-halcyon-islands (>> 0.0.9)")

    def test_client_is_optional_and_bundle_build_is_reproducible(self):
        self.args.google_client = None
        with patch.dict("os.environ", {"SOURCE_DATE_EPOCH": "1792627200"}):
            first = self.build().read_bytes()
            second = self.build()
            self.assertEqual(first, second.read_bytes())
        listing = subprocess.check_output(["dpkg-deb", "-c", str(second)], text=True)
        self.assertNotIn("google-calendar-client.json", listing)

    def test_default_update_payload_and_hooks_are_self_contained(self):
        package = self.build()
        root = self.root / "unpacked"
        subprocess.run(["dpkg-deb", "-R", str(package), str(root)], check=True)
        source = root / "usr/share/cosmic-ext-halcyon/updates/source.sources"
        self.assertIn("Signed-By: /usr/share/keyrings/halcyon-archive-keyring.gpg", source.read_text())
        self.assertFalse((root / "etc/apt").exists(), "Do not overwrite bootstrap conffiles on unpack")
        for name in ("postinst", "postrm"):
            script = root / "DEBIAN" / name
            self.assertTrue(script.stat().st_mode & 0o111)
            subprocess.run(["sh", "-n", str(script)], check=True)
            self.assertNotIn("apt-get", script.read_text())
            self.assertNotIn("systemctl", script.read_text())

    def test_invalid_version_and_empty_wallpapers_fail_before_archiving(self):
        self.args.version = "../escape"
        with self.assertRaisesRegex(ValueError, "version must"):
            builder.build(self.args)
        self.args.version = "0.1.0"
        self.args.wallpapers = self.root / "empty-wallpapers"
        self.args.wallpapers.mkdir()
        with self.assertRaisesRegex(ValueError, "no <name>.jpg"):
            builder.build(self.args)

    def test_partial_wallpaper_override_cannot_ship_a_broken_look(self):
        self.args.wallpapers = builder.REPO / "assets/wallpapers-jpg"
        with self.assertRaisesRegex(ValueError, "treeline.jpg"):
            self.build()
        self.assertFalse(self.args.out.exists() and list(self.args.out.glob("*.deb")))

    def test_catalog_fails_closed_on_missing_or_empty_source_art(self):
        picture = builder.REPO / "assets/wallpapers/halcyon-wing.jpg"
        picture.unlink()
        with self.assertRaisesRegex(ValueError, "halcyon-wing.jpg"):
            self.build()
        picture.touch()
        with self.assertRaisesRegex(ValueError, "halcyon-wing.jpg"):
            self.build()
        self.assertFalse(list(self.args.out.glob("*.deb")))

    def test_release_version_matches_cargo_before_any_archive_is_created(self):
        for version in ("0.1.1", "0.1.0-1", "0.1.0~ci7"):
            self.args.version = version
            with self.assertRaisesRegex(ValueError, "version_must_match_Cargo"):
                self.build()
            self.assertFalse(self.args.out.exists())

    def test_bundled_release_refuses_missing_native_inputs(self):
        (builder.REPO/'Cargo.toml').write_text('[package]\nversion="0.1.0"\n[package.metadata.halcyon]\nbundled-islands=true\n')
        with self.assertRaisesRegex(ValueError, 'Bundled releases require'):
            builder.build(self.args)
        self.assertFalse(self.args.out.exists())

    def test_release_with_dock_requires_and_packages_the_applet_and_launcher(self):
        (builder.REPO / 'Cargo.toml').write_text(
            '[package]\nversion = "0.1.0"\n[package.metadata.halcyon]\nbundled-magnifying-dock = true\n'
        )
        with self.assertRaisesRegex(ValueError, "Missing dock applet"):
            self.build()
        self.assertFalse(self.args.out.exists())
        launcher = f"{builder.APP_ID}.MagnifyingDock.desktop"
        (builder.REPO / "packaging" / launcher).write_text("[Desktop Entry]\nExec=halcyon-magnifying-app-list\n")
        self.args.magnifying_dock = self.root / "applet"
        shutil.copyfile(shutil.which("true"), self.args.magnifying_dock)
        shutil.copyfile(shutil.which("true"), self.binary)
        with self.assertRaisesRegex(ValueError, "Missing dock licenses"):
            self.build()
        (builder.REPO / "packaging/licenses/MAGNIFYING_DOCK_LICENSES.txt").write_text("dock notices\n")
        with patch.object(builder, "dependencies", wraps=builder.dependencies) as scan:
            package = self.build()
        self.assertEqual(scan.call_args.args[-1], self.args.magnifying_dock)
        unpacked = self.root / "unpacked"
        subprocess.run(["dpkg-deb", "-x", str(package), str(unpacked)], check=True)
        self.assertEqual((unpacked / "usr/bin/halcyon-magnifying-app-list").read_bytes(),
                         self.args.magnifying_dock.read_bytes())
        self.assertTrue((unpacked / "usr/share/applications" / launcher).is_file())
        manual = unpacked / "usr/share/man/man1/halcyon-magnifying-app-list.1.gz"
        self.assertEqual(gzip.decompress(manual.read_bytes()),
                         (builder.REPO / "packaging/man/halcyon-magnifying-app-list.1").read_bytes())
        self.assertEqual(manual.read_bytes()[4:8], bytes(4))
        self.assertTrue((unpacked / "usr/share/doc" / builder.PACKAGE / "MAGNIFYING_DOCK_LICENSES.txt").is_file())

    def test_package_mode_is_explicit_and_development_cannot_enroll(self):
        self.args.release_updates = False
        with self.assertRaisesRegex(ValueError, "choose --release-updates"):
            builder.build(self.args)
        self.assertFalse(self.args.out.exists())
        self.args.development = True
        self.args.version = "0.1.0~ci7"
        package = self.build()
        self.assertEqual(package.name, "cosmic-ext-halcyon-dev_0.1.0~ci7_amd64.deb")
        root = self.root / "development"
        subprocess.run(["dpkg-deb", "-R", str(package), str(root)], check=True)
        control = (root / "DEBIAN/control").read_text()
        self.assertIn("Package: cosmic-ext-halcyon-dev\n", control)
        self.assertIn("Conflicts: cosmic-ext-halcyon\n", control)
        self.assertIn("Replaces: cosmic-ext-halcyon\n", control)
        self.assertNotIn("Provides:", control)
        self.assertTrue((root / "usr/share/doc/cosmic-ext-halcyon-dev/copyright").is_file())
        self.assertFalse((root / "DEBIAN/postinst").exists())
        self.assertFalse((root / "DEBIAN/postrm").exists())
        self.assertFalse((root / "usr/share/cosmic-ext-halcyon/updates").exists())


class UnitTests(unittest.TestCase):
    """The widgets' user unit, as both the deb and the RPM ship it."""

    def test_the_widgets_start_again_after_an_upgrade_restart(self):
        # After a package upgrade the widgets exit with RESTART_STATUS (75)
        # for systemd to start the new program (src/upgrade.rs).
        self.assertIn("pub const RESTART_STATUS: i32 = 75;",
                      (builder.REPO / "src/upgrade.rs").read_text())
        # The RPM stages the same application payload as the deb.
        self.assertIn("app.stage_application(",
                      (builder.REPO / "packaging/build-rpm.py").read_text())
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "halcyon"
            binary.write_text("#!/bin/sh\nexit 0\n")
            with contextlib.redirect_stderr(io.StringIO()):
                art = builder.REPO / "assets/wallpapers"
                builder.stage_application(root / "payload", binary, list(art.glob("*.jpg")),
                                          None, builder.PACKAGE)
            unit = (root / "payload/usr/lib/systemd/user/halcyon.service").read_text()
        service = {}
        section = None
        for line in unit.splitlines():
            if line.startswith("["):
                section = line.strip("[]")
            elif section == "Service" and "=" in line and not line.startswith("#"):
                key, value = line.split("=", 1)
                service[key] = value
        self.assertEqual(service["ExecStart"], "/usr/bin/halcyon")
        self.assertEqual(service["Restart"], "on-failure")
        self.assertEqual(service["SuccessExitStatus"], "75")
        self.assertEqual(service["RestartForceExitStatus"], "75")
        # Systemd gives up for good after five starts in ten seconds. Its delays
        # grow evenly in ratio from RestartSec to RestartMaxDelaySec.
        first, steps, longest = (int(service[k]) for k in ("RestartSec", "RestartSteps", "RestartMaxDelaySec"))
        delays = [first * (longest / first) ** (n / steps) for n in range(steps)]
        self.assertGreater(sum(delays), 10)


if __name__ == "__main__":
    unittest.main()
