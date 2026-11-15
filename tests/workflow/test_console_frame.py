"""Regression for real serial CR/CR/LF and stderr interleaving observations."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location(
    "console_frame", Path(__file__).resolve().parents[1] / "vm/console_frame.py"
)
frame = importlib.util.module_from_spec(spec)
spec.loader.exec_module(frame)


class ConsoleFrame(unittest.TestCase):
    def test_stderr_and_terminal_newlines_do_not_corrupt_stdout(self):
        observed = b"find: profile unavailable\r\r\n\r\r\nKIRIOS_BINARY=YWJjAP8=\r\r\nKIRIOS_COMMAND_EXIT=0\r\n"
        self.assertEqual(frame.decode_frame(observed), b"abc\0\xff")

    def test_empty_stdout_is_distinct_from_missing_or_diagnostic_frame(self):
        self.assertEqual(frame.decode_frame(b"\nKIRIOS_BINARY=\r\r\n"), b"")
        for observed in [b"", b"KIRIOS_BINARY=find: No such file\r\n", b"KIRIOS_BINARY=YWJj"]:
            with self.subTest(observed=observed), self.assertRaises(RuntimeError):
                frame.decode_frame(observed)

    def test_ambiguous_and_invalid_encoding_are_rejected(self):
        for observed in [b"KIRIOS_BINARY=YWJj\nKIRIOS_BINARY=YWJj\n", b"KIRIOS_BINARY=abcde\n"]:
            with self.subTest(observed=observed), self.assertRaises(RuntimeError):
                frame.decode_frame(observed)
