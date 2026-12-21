"""Exercise a temporary panel IPC failure across the real admission worker."""
import io
import os
import struct
import threading
import time
import unittest
from unittest.mock import MagicMock, Mock, patch

import panel_launcher
from verification import Admission


CAPABILITIES = b'{"Capabilities":{"protocol":1,"together":true,"separate":true}}\n'


class PanelReadiness(unittest.TestCase):
    def startup(self, second_reply, subsequent=True):
        def factory():
            results = iter([True])

            def guard(child):
                return next(results, subsequent)

            guard.invalidated = lambda: False
            guard.accepted = guard.close = lambda: None
            return guard

        admission = Admission(factory, time.monotonic() + 3)
        self.addCleanup(admission.close)
        poll_worker = admission.poll
        completed = []

        def poll():
            # Keep the first request outstanding until the second IPC exchange.
            if client.makefile.call_count == 1:
                return None, False
            result, done = poll_worker()
            if done:
                completed.append(result)
            return result, done

        admission.poll = poll
        child = Mock(pid=os.getpid())
        child.poll.return_value = None
        client = MagicMock()
        client.__enter__.return_value = client
        client.getsockopt.return_value = struct.pack('3i', child.pid, os.getuid(), os.getgid())
        replies = iter([CAPABILITIES, second_reply])

        def reply(mode):
            item = next(replies, CAPABILITIES)
            if isinstance(item, Exception):
                raise item
            return io.BytesIO(item)

        client.makefile.side_effect = reply
        wedged = threading.Event()
        with patch.dict(os.environ, XDG_RUNTIME_DIR='/unused'), \
                patch.object(panel_launcher.socket, 'socket', return_value=client), \
                patch.object(panel_launcher.sys, 'stderr', new_callable=io.StringIO) as errors, \
                patch.object(panel_launcher, 'READY_SECONDS', 1.5):
            ready = panel_launcher.wait_ready(child, threading.Event(), wedged, admission)
        self.assertEqual(ready, admission.accepted_startup)
        self.assertEqual(wedged.is_set(), not ready)
        if ready:
            child.signal_group.assert_not_called()
            self.assertEqual(errors.getvalue(), '')
        else:
            child.signal_group.assert_called_once()
            self.assertIn('readiness failed', errors.getvalue())
        expected = [True] if second_reply == CAPABILITIES else [True, subsequent]
        self.assertEqual(completed[:2], expected)
        return ready

    def test_uninterrupted_exchange_uses_one_measurement(self):
        self.assertTrue(self.startup(CAPABILITIES, subsequent=False))

    def test_slow_second_capabilities_reply_allows_a_fresh_measurement(self):
        self.assertTrue(self.startup(TimeoutError()))

    def test_a_timed_out_exchange_cannot_reuse_an_old_positive_result(self):
        self.assertFalse(self.startup(TimeoutError(), subsequent=False))

    def test_incompatible_capabilities_also_discard_the_outstanding_result(self):
        self.assertFalse(self.startup(b'{"Capabilities":{"protocol":2}}\n', subsequent=False))
