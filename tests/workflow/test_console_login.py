"""A previous login's prompt must not acknowledge a new password exchange."""
import importlib.util
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

source = Path(__file__).resolve().parents[1] / "vm/install-iso.py"
sys.path.insert(0, str(source.parent))
spec = importlib.util.spec_from_file_location("console_login", source)
iso = importlib.util.module_from_spec(spec)
spec.loader.exec_module(iso)


class ConsoleLogin(unittest.TestCase):
    def test_relogin_waits_for_fresh_authentication_and_readline(self):
        prompt = b"[kirios@kirios-vm:~]$ "
        password = "synthetic-login-canary"
        pending = []
        delivered = []
        commands = []
        exchanges = [
            ("kirios", b"Password: "),
            (password, prompt),
            ("stty -echo; printf '\\nKIRIOS_READY\\n'", b"\r\nKIRIOS_READY\r\n" + prompt),
            ("sudo -v; printf '\\nKIRIOS_SUDO_READY\\n'", b"password for kirios: "),
            (password, b"\r\nKIRIOS_SUDO_READY\r\n" + prompt),
        ]

        class Transport:
            def sendall(inner, data):
                expected, reply = exchanges.pop(0)
                self.assertEqual(data, expected.encode() + b"\n")
                if expected.startswith("stty "):
                    # An old prompt in the accumulated transcript is not proof
                    # that login accepted the password and started this shell.
                    self.assertIn(prompt, delivered)
                pending.append(reply)

            def recv(inner, size):
                reply = pending.pop(0)
                delivered.append(reply)
                return reply

        transport = Transport()

        def select(timeout):
            self.assertTrue(pending, "Unexpected wait without a server reply")
            return [(SimpleNamespace(fileobj=transport), None)]

        with tempfile.TemporaryDirectory() as temporary:
            console = iso.Console.__new__(iso.Console)
            console.received = bytearray(prompt + b"\r\nkirios-vm login: ")
            console.secret = password.encode()
            console.credential_echo_detected = False
            console.output = Path(temporary) / "serial.log"
            console.socket = transport
            console.selector = SimpleNamespace(select=select)
            console.process = SimpleNamespace(poll=lambda: None)
            console.command = lambda text, root=True: commands.append((text, root))
            with patch.object(iso.time, "sleep"):
                console.login_installed(password)
            self.assertFalse(exchanges)
            self.assertFalse(pending)
            self.assertEqual(commands, [("test $(id -u) = 1000; ! sudo -n true", False)])
            self.assertFalse(console.credential_echo_detected)
            self.assertNotIn(password, console.output.read_text())


if __name__ == "__main__":
    unittest.main()
