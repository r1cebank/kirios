"""Regressions for failed VM checks losing their diagnostic evidence."""

import base64
import importlib.util
import json
from pathlib import Path
from types import SimpleNamespace
import unittest
import sys
from unittest.mock import patch


SOURCE = Path(__file__).resolve().parents[1] / "vm/boot-iso.py"
sys.path.insert(0, str(SOURCE.parent))
SPEC = importlib.util.spec_from_file_location("kirios_iso_test", SOURCE)
iso = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(iso)


class GuestEvidence(unittest.TestCase):
    def transcript(self, code, guest):
        return (b"boot output\r\nKIRIOS_GUEST_JSON=" +
                base64.b64encode(json.dumps(guest).encode()) +
                f"\r\nKIRIOS_CHECK_EXIT={code}\r\n".encode())

    def test_failed_check_preserves_its_result(self):
        guest = {"preflight": {"ok": False, "data": {"checksPassed": False}}}
        self.assertEqual(iso.guest_result(self.transcript(1, guest)), (1, guest))
        self.assertEqual(iso.guest_result(self.transcript(0, {})), (0, {}))

    def test_incomplete_or_ambiguous_export_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "complete exit"):
            iso.guest_result(b"KIRIOS_CHECK_EXIT=1")
        with self.assertRaisesRegex(ValueError, "exactly one"):
            iso.guest_result(b"KIRIOS_CHECK_EXIT=1\r\n")
        with self.assertRaisesRegex(ValueError, "exactly one"):
            iso.guest_result(self.transcript(0, {}) * 2)


class ArchitectureBoundary(unittest.TestCase):
    def test_arm_scenarios_select_the_native_fixture(self):
        for scenario in ("rescue", "preflight", "plan", "format"):
            self.assertEqual(iso.platform_spec("aarch64-linux", scenario),
                             ("aarch64", "virt,accel=kvm,gic-version=host", "BOOTAA64.EFI",
                              "M1-07-arm-vm-journal"))

    def test_cross_architecture_and_non_linux_runners_are_rejected(self):
        for name, machine in (("Linux", "x86_64"), ("Darwin", "arm64")):
            with patch.object(iso.os, "uname", return_value=SimpleNamespace(sysname=name, machine=machine)):
                with self.assertRaisesRegex(ValueError, "native matching Linux"):
                    iso.require_native("aarch64-linux")
        with patch.object(iso.os, "uname", return_value=SimpleNamespace(sysname="Linux", machine="aarch64")):
            iso.require_native("aarch64-linux")

    def test_arm_boot_uses_only_readonly_optical_media_and_private_variables(self):
        args = SimpleNamespace(system="aarch64-linux", scenario="rescue", qemu=Path("/nix/store/qemu"),
                               firmware=Path("/nix/store/code.fd"), iso=Path("/nix/store/kirios.iso"))
        command = iso.boot_command(args, Path("/tmp/private/vars.fd"))
        drives = [command[i + 1] for i, value in enumerate(command) if value == "-drive"]
        self.assertEqual(len(drives), 3)
        self.assertEqual(sum("readonly=on" in drive for drive in drives), 2)
        self.assertTrue(any("media=cdrom,readonly=on" in drive for drive in drives))
        self.assertTrue(any("file=/tmp/private/vars.fd" in drive for drive in drives))
        self.assertFalse(any("/dev/" in drive for drive in drives))
        self.assertNotIn("-kernel", command)
        self.assertNotIn("-initrd", command)
        self.assertNotIn("-virtfs", command)
        self.assertNotIn("-fsdev", command)
        self.assertTrue(any("accel=kvm" in value for value in command))

    def test_x86_optical_boot_avoids_the_observed_ahci_crash_path(self):
        args = SimpleNamespace(system="x86_64-linux", scenario="format", qemu=Path("/nix/store/qemu"),
                               firmware=Path("/nix/store/code.fd"), iso=Path("/nix/store/kirios.iso"))
        command = iso.boot_command(args, Path("/tmp/private/vars.fd"))
        self.assertNotIn("-cdrom", command)
        self.assertIn("scsi-cd,bus=cdscsi.0,drive=iso,bootindex=1", command)
        self.assertTrue(any("media=cdrom,readonly=on" in value for value in command))
        self.assertTrue(any("dump-guest-core=off" in value for value in command))


if __name__ == "__main__":
    unittest.main()
