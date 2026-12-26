"""Switching the panel in a running session (ADR 0043).

A stand-in cosmic-session starts `cosmic-panel` by name and starts it again
only when it fails, as the real one does. The panels are real processes."""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

REPO = Path(__file__).resolve().parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'companion'))
import panel_launcher  # noqa: E402
import refresh  # noqa: E402
import runtime_identity  # noqa: E402

loader = importlib.machinery.SourceFileLoader('halcyon_islands', str(REPO / 'packaging/islands/halcyon-islands'))
cli = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
loader.exec_module(cli)

SESSION = '''
import subprocess, sys, time
while True:
    child = subprocess.Popen(['cosmic-panel'], stdin=subprocess.PIPE)
    if child.wait() == 0:
        print('finished', flush=True)
        time.sleep(60)
    print('restart', child.returncode, flush=True)
'''
# The parts of panel_launcher.main() that matter here, with its own host.
LAUNCHER = '''#!/usr/bin/python3
import fcntl, os, sys, time
sys.dont_write_bytecode = True
open(os.environ['XDG_RUNTIME_DIR'] + '/starting', 'w').close()
time.sleep({slow})
sys.path.insert(0, {companion!r})
import panel_launcher as launcher
fd = os.open(os.environ['XDG_RUNTIME_DIR'] + '/desktop-cards-panel.lock', os.O_CREAT | os.O_RDWR, 0o600)
fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
if {accepts}: launcher.accept_restarts(fd)
if (launcher.state_directory() / 'failed').exists(): sys.exit(launcher.stock_host({stock!r}))
sys.exit(launcher.supervise({host!r}, {stock!r}))
'''


def until(condition, seconds=10):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = condition()
        if value:
            return value
        time.sleep(.02)
    raise AssertionError('timed out')


class LiveSwitchTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='halcyon-switch-')
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.home, self.runtime, self.bin = (self.root / n for n in ('home', 'run', 'bin'))
        self.local = self.home / '.local/bin'
        for path in (self.local, self.runtime, self.bin):
            path.mkdir(parents=True)
        # /proc names a process by its program file, so each needs its own.
        python = Path(sys.executable).resolve()
        for path in (self.bin / 'cosmic-panel', self.root / 'cosmic-session', self.root / 'cosmic-panel-islands'):
            shutil.copyfile(python, path)
            path.chmod(0o755)
        self.env = {**os.environ, 'HOME': str(self.home), 'XDG_STATE_HOME': str(self.home / '.local/state'), 'XDG_RUNTIME_DIR': str(self.runtime),
                    'WAYLAND_DISPLAY': 'wayland-test', 'XDG_SESSION_ID': '5', 'PYTHONHOME': sys.base_prefix,
                    'PATH': f'{self.local}:{self.bin}:/usr/bin:/bin'}
        self.env.pop('WAYLAND_SOCKET', None)
        for patch in (mock.patch.dict(os.environ, self.env),
                      mock.patch.object(runtime_identity, 'recover_session_environment', dict),
                      mock.patch.object(refresh, 'activate_locked', lambda home: None),
                      mock.patch.object(refresh, 'deferred_locked', lambda home: True),
                      mock.patch.object(cli, 'islands_settled', lambda *_: None),
                      mock.patch.object(cli, 'SWITCH_SECONDS', 10)):
            patch.start()
            self.addCleanup(patch.stop)
        # The launcher asks whether the compositor is still there.
        import socket
        self.display = socket.socket(socket.AF_UNIX)
        self.addCleanup(self.display.close)
        self.display.bind(str(self.runtime / 'wayland-test'))
        self.display.listen()

    def select(self, accepts=True, slow=0):
        selector = self.local / 'cosmic-panel'
        selector.write_text(LAUNCHER.format(companion=str(REPO / 'companion'), accepts=accepts, slow=slow,
                                            host=str(self.root / 'cosmic-panel-islands'), stock=str(self.bin / 'cosmic-panel')))
        selector.chmod(0o755)

    def start(self):
        log = (self.root / 'session.log').open('w')
        self.addCleanup(log.close)
        self.session = subprocess.Popen([self.root / 'cosmic-session', '-c', SESSION], env=self.env,
                                        stdout=log, stderr=log, start_new_session=True)
        self.addCleanup(self.stop)
        return until(lambda: cli.session_panel(panel_launcher))

    def stop(self):
        os.killpg(self.session.pid, signal.SIGKILL)
        self.session.wait()
        host = self.islands()
        if host:
            os.kill(host, signal.SIGKILL)

    def islands(self):
        host = panel_launcher.other_host()
        try:
            return host if host and cli.executable(host) == 'cosmic-panel-islands' else None
        except OSError:
            return None

    def log(self):
        return (self.root / 'session.log').read_text()

    def test_islands_turn_on_and_off_in_the_running_session(self):
        first = self.start()
        self.assertFalse(first['managed'])
        self.select()
        self.assertIsNone(cli.switch_now(self.home, panel_launcher, enable=True))
        managed = cli.session_panel(panel_launcher)
        self.assertTrue(managed['managed'])
        host = until(self.islands)
        until(lambda: (self.runtime / 'desktop-cards-panel.lock').read_text())
        (self.local / 'cosmic-panel').unlink()
        self.assertIsNone(cli.switch_now(self.home, panel_launcher, enable=False))
        self.assertFalse(cli.session_panel(panel_launcher)['managed'])
        self.assertFalse(Path(f'/proc/{host}').exists(), 'the old host is gone before the next panel starts')
        self.assertEqual(self.log().split('\n')[:2], [f'restart -{signal.SIGTERM.value}', f'restart {panel_launcher.RESTART}'])

    def test_the_end_of_the_session_still_ends_the_panel_for_good(self):
        self.select()
        panel = self.start()
        until(self.islands)
        os.kill(panel['pid'], signal.SIGTERM)
        until(lambda: 'finished' in self.log())
        self.assertIsNone(self.islands())

    def test_a_launcher_from_before_live_switching_is_left_alone(self):
        self.select(accepts=False)
        panel = self.start()
        host = until(self.islands)
        (self.local / 'cosmic-panel').unlink()
        self.assertEqual(cli.switch_now(self.home, panel_launcher, enable=False), 'panel_predates_switching')
        self.assertEqual((cli.session_panel(panel_launcher), self.islands()), (panel, host))
        # A record left behind by another launcher proves nothing about this one.
        (self.runtime / 'desktop-cards-panel.lock').write_text(json.dumps(
            dict(version=1, pid=panel['pid'] + 1, restart_signal=int(signal.SIGUSR1))))
        self.assertEqual(cli.switch_now(self.home, panel_launcher, enable=False), 'panel_predates_switching')
        self.assertEqual(self.islands(), host)

    def test_a_launcher_that_is_still_starting_is_waited_for(self):
        self.select(slow=1)
        panel = self.start()
        until((self.runtime / 'starting').exists)
        self.assertFalse((self.runtime / 'desktop-cards-panel.lock').exists())
        (self.local / 'cosmic-panel').unlink()
        with mock.patch.object(cli, 'runs', lambda launcher, name: name == 'cosmic-panel-islands'):
            self.assertIsNone(cli.switch_now(self.home, panel_launcher, enable=False))
        self.assertNotEqual(cli.session_panel(panel_launcher), panel)

    def test_a_session_that_would_start_another_panel_waits_for_sign_in(self):
        self.env['PATH'] = f'{self.bin}:/usr/bin:/bin'
        panel = self.start()
        self.select()
        self.assertEqual(cli.switch_now(self.home, panel_launcher, enable=True), 'session_path')
        self.assertEqual(cli.session_panel(panel_launcher), panel)

    def test_only_the_panel_of_this_session_and_display_counts(self):
        stray = subprocess.Popen([self.bin / 'cosmic-panel', '-c', 'import time; time.sleep(60)'], env=self.env)
        self.addCleanup(stray.wait)
        self.addCleanup(stray.kill)
        until(lambda: panel_launcher.other_host() == stray.pid)
        self.assertEqual(cli.switch_now(self.home, panel_launcher, enable=True), 'panel_not_found')
        self.assertIsNone(stray.poll())
        self.start()
        with mock.patch.dict(os.environ, WAYLAND_DISPLAY='wayland-other'):
            self.assertIsNone(cli.session_panel(panel_launcher))

    def enable(self, staged):
        library = self.root / 'library'
        library.mkdir(exist_ok=True)
        for name in ('panel_launcher.py', 'install.py'):
            (library / name).touch()
        (library / 'companion-manifest.json').write_text('{"version": 2}')
        printed = io.StringIO()
        with (mock.patch.object(cli, 'LIBRARY', library), mock.patch.object(sys, 'argv', ['halcyon-islands', 'enable']),
              mock.patch.object(refresh, 'require_selector_path', lambda home: None),
              mock.patch.object(refresh, 'deferred_locked', lambda home: False),
              mock.patch.object(refresh, 'stage_locked', lambda *_, **__: dict(staged)),
              contextlib.redirect_stdout(printed)):
            code = cli.main()
        return code, json.loads(printed.getvalue())

    def test_turning_on_again_after_a_failure_starts_islands(self):
        state = panel_launcher.state_directory(self.home)
        state.mkdir(parents=True)
        for name in ('failed', 'fallback-session'):
            (state / name).write_text('stopped')
        self.select()
        self.assertTrue(self.start()['managed'])
        until(panel_launcher.other_host)
        self.assertIsNone(self.islands(), 'the failure keeps the standard panel')
        blocked = {'state': 'blocked', 'reason': 'package_absent', 'next_login': False}
        self.assertEqual(self.enable(blocked), (1, blocked))
        self.assertTrue((state / 'failed').exists(), 'nothing was started, so nothing is forgotten')
        code, result = self.enable({'state': 'unchanged', 'reason': 'ready', 'next_login': False})
        self.assertEqual((code, result['state'], result['reason']), (0, 'running', 'switched'))
        until(self.islands)
        self.assertEqual(list(state.iterdir()), [])

    def test_turning_off_leaves_a_standard_panel_running(self):
        panel = self.start()
        self.assertIsNone(cli.switch_now(self.home, panel_launcher, enable=False))
        self.assertEqual(cli.session_panel(panel_launcher), panel)

    def test_switches_are_limited_for_each_session(self):
        for _ in range(cli.SWITCH_LIMIT):
            self.assertTrue(cli.count_switch('10:1', self.runtime))
        self.assertFalse(cli.count_switch('10:1', self.runtime))
        self.assertTrue(cli.count_switch('11:1', self.runtime))
        panel = self.start()
        self.select()
        (self.runtime / 'halcyon-islands-switches.json').write_text(
            json.dumps(dict(session=panel['session'], count=cli.SWITCH_LIMIT)))
        self.assertEqual(cli.switch_now(self.home, panel_launcher, enable=True), 'switch_limit')
        self.assertEqual(cli.session_panel(panel_launcher), panel)


if __name__ == '__main__':
    unittest.main()
