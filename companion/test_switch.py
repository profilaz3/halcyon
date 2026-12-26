"""How the turn-on command reads what the new panel launcher decided (ADR 0059)."""
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import json
from pathlib import Path
import subprocess
import tempfile
import time
import unittest
from unittest.mock import patch

import panel_launcher

COMMAND = Path(__file__).resolve().parent.parent/'packaging/islands/halcyon-islands'


def command():
    loader = SourceFileLoader('halcyon_islands_command', str(COMMAND))
    module = module_from_spec(spec_from_loader(loader.name, loader))
    loader.exec_module(module)
    return module


class Settled(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.state = Path(temporary.name)
        self.command = command()

    def settle(self, host, status, seconds=5):
        """`host` is the program that draws the panel, or None before it starts."""
        output = subprocess.CompletedProcess([], 0, json.dumps(status) + '\n', '')
        with patch.object(panel_launcher, 'state_directory', return_value=self.state), \
             patch.object(panel_launcher, 'session_identity', return_value='boot:1'), \
             patch.object(panel_launcher, 'other_host', return_value=host and 42), \
             patch.object(self.command, 'executable', return_value=host), \
             patch.object(self.command.subprocess, 'run', return_value=output):
            started = time.monotonic()
            answer = self.command.islands_settled(self.state, panel_launcher, started + seconds)
            return answer, time.monotonic() - started

    def test_a_declined_start_answers_at_once_with_the_measured_reason(self):
        answer, took = self.settle('cosmic-panel', dict(status='Log out to activate', reason='cosmic_release_changed'))
        self.assertEqual(answer, 'cosmic_release_changed')
        self.assertLess(took, 1)
        self.assertEqual(self.settle('cosmic-panel', {})[0], 'startup_not_ready')

    def test_a_recorded_failure_wins_over_the_panel_that_replaced_it(self):
        (self.state/'failed').touch()
        self.assertEqual(self.settle('cosmic-panel', dict(status='Using standard panel', reason='previous_failure'))[0],
                         'startup_failed')

    def test_a_host_still_starting_is_waited_for(self):
        self.assertIsNone(self.settle('cosmic-panel-islands', dict(status='Ready', reason='ready'))[0])
        for host in (None, 'cosmic-panel-islands'):
            answer, took = self.settle(host, dict(status='Using standard panel', reason='startup_not_ready'), .5)
            self.assertEqual(answer, 'startup_not_ready')
            self.assertGreaterEqual(took, .5)


if __name__ == '__main__':
    unittest.main()
