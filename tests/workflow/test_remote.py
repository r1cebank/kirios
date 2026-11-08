"""Source-transfer and recovery guards for the Mac/Linux developer harness."""

import importlib.util
import concurrent.futures
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch


sys.dont_write_bytecode = True
SOURCE = Path(__file__).resolve().parents[2] / "scripts/dev/remote.py"
SPEC = importlib.util.spec_from_file_location("kirios_remote", SOURCE)
remote = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(remote)


class TransferGuards(unittest.TestCase):
    def test_arm_doctor_requires_qmp_confirmed_native_kvm(self):
        replies = [SimpleNamespace(returncode=0, stdout="daemon available", stderr=""),
                   SimpleNamespace(returncode=0, stdout='{"return":{"enabled":true,"present":true}}\n', stderr="")]
        host = SimpleNamespace(sysname="Linux", machine="aarch64")
        with patch.object(remote.os, "uname", return_value=host), \
                patch.object(remote.shutil, "disk_usage", return_value=SimpleNamespace(free=1024)), \
                patch.object(remote.subprocess, "run", side_effect=replies) as run, \
                patch.object(remote, "emit") as emit:
            self.assertEqual(remote.doctor(), 0)
            self.assertEqual(run.call_args_list[1].args[0][0], "qemu-system-aarch64")
            self.assertIn("virt,gic-version=host", run.call_args_list[1].args[0])
            self.assertEqual(emit.call_args.args[0]["firmware"], [])
            replies[1].stdout = '{"return":{"enabled":false,"present":true}}\n'
            run.side_effect = replies
            self.assertEqual(remote.doctor(), 1)

    def test_atomic_status_writes_can_overlap(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "status.json"
            with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
                list(pool.map(lambda value: remote.atomic_json(path, {"value": value}), range(20)))
            self.assertIn(json.loads(path.read_text())["value"], range(20))
            self.assertEqual([p.name for p in path.parent.iterdir()], ["status.json"])

    def test_unsafe_archive_members_are_rejected(self):
        for kind in ("traversal", "symlink", "duplicate"):
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as directory:
                buffer = io.BytesIO()
                with tarfile.open(fileobj=buffer, mode="w") as archive:
                    if kind == "traversal":
                        remote.add_bytes(archive, "../escape", b"bad")
                    elif kind == "symlink":
                        member = tarfile.TarInfo("link")
                        member.type = tarfile.SYMTYPE
                        member.linkname = "/tmp"
                        archive.addfile(member)
                    else:
                        remote.add_bytes(archive, "same", b"one")
                        remote.add_bytes(archive, "same", b"two")
                with tarfile.open(fileobj=io.BytesIO(buffer.getvalue())) as archive:
                    with self.assertRaises(ValueError):
                        remote.extract(archive, Path(directory))

    def test_manifest_detects_content_and_file_set_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "source").write_bytes(b"original")
            (root / "source").chmod(0o644)
            manifest = {"schemaVersion": 1, "files": {
                "source": {"sha256": remote.digest(b"original"), "mode": 0o644}
            }}
            (root / remote.MANIFEST).write_bytes(remote.encoded(manifest))
            snapshot = remote.digest(remote.encoded(manifest))
            remote.verify_snapshot(root, snapshot)
            (root / "source").write_bytes(b"changed")
            with self.assertRaises(ValueError):
                remote.verify_snapshot(root, snapshot)
            (root / "source").write_bytes(b"original")
            (root / "extra").write_text("unexpected")
            with self.assertRaises(ValueError):
                remote.verify_snapshot(root, snapshot)

    def make_repo(self, root):
        def git(*args):
            subprocess.run(["git", "-C", str(root), "-c", "commit.gpgsign=false",
                            "-c", "core.hooksPath=/dev/null", "-c", "user.name=KiriOS tests",
                            "-c", "user.email=tests@example.invalid", *args],
                           check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        git("init", "--quiet")
        (root / ".gitignore").write_text("artifacts/\nignored\n")
        (root / "tracked").write_text("initial")
        (root / "deleted").write_text("remove in working tree")
        git("add", ".")
        git("commit", "--quiet", "-m", "workflow fixture")

    def test_working_tree_snapshot_and_private_state_exclusion(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            self.make_repo(root)
            (root / "tracked").write_text("unstaged edit")
            (root / "deleted").unlink()
            (root / "new").write_text("untracked source")
            (root / "ignored").write_text("excluded")
            (root / remote.CONFIG).write_text('{"host":"private"}')
            (root / "artifacts").mkdir()
            (root / "artifacts/log").write_text("excluded")
            snapshot, data = remote.source_archive(root)
            second, _ = remote.source_archive(root)
            self.assertEqual(snapshot, second)
            with tempfile.TemporaryDirectory() as unpacked:
                folder = Path(unpacked)
                with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
                    remote.extract(archive, folder)
                manifest = remote.verify_snapshot(folder, snapshot)
                self.assertEqual(set(manifest["files"]), {".gitignore", "tracked", "new"})
                self.assertEqual((folder / "tracked").read_text(), "unstaged edit")

    def test_credentials_environment_files_and_source_symlinks_fail_closed(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            self.make_repo(root)
            suspicious = root / "candidate"
            suspicious.write_bytes(b"ghp_" + b"x" * 30)
            with self.assertRaisesRegex(ValueError, "credential"):
                remote.source_archive(root)
            suspicious.unlink()
            (root / ".env").write_text("unreviewed environment")
            with self.assertRaisesRegex(ValueError, "environment"):
                remote.source_archive(root)
            (root / ".env").unlink()
            (root / "link").symlink_to("tracked")
            with self.assertRaisesRegex(ValueError, "symlink"):
                remote.source_archive(root)

    @unittest.skipUnless(Path("/proc/sys/kernel/random/boot_id").exists(), "Linux recovery check")
    def test_missing_worker_is_interrupted(self):
        with tempfile.TemporaryDirectory() as directory:
            run = Path(directory)
            status = {"state": "running", "job": "a" * 32, "workerPid": 99999999,
                      "bootId": Path("/proc/sys/kernel/random/boot_id").read_text().strip()}
            (run / "status.json").write_text(json.dumps(status))
            self.assertEqual(remote.job_status(run)["state"], "interrupted")


if __name__ == "__main__":
    unittest.main()
