#!/usr/bin/env python3
"""Mac-owned source snapshots and reconnectable Linux development jobs."""

import argparse
import collections
import datetime
import fcntl
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import uuid


SCHEMA = 1
MANIFEST = ".kirios-source.json"
CONFIG = ".kirios-remote.json"
REMOTE_BASE = Path.home() / "Documents/kirios/artifacts/remote"
PRIVATE_PATTERNS = (
    rb"-----BEGIN (?:[A-Z0-9]+ )?PRIVATE KEY-----",
    rb"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b",
    rb"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b",
    rb"https?://[^\s/@:]+:[^\s/@]+@",
)


def emit(value):
    print(json.dumps(value, sort_keys=True), flush=True)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def atomic_json(path, value):
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix=path.name + ".", delete=False) as stream:
        temporary = Path(stream.name)
        stream.write(encoded(value) + b"\n")
    try:
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)


def relative(value):
    path = PurePosixPath(value)
    if not value or path.is_absolute() or ".." in path.parts or str(path) != value:
        raise ValueError("Expected a normalized relative path")
    return path


def identifier(value):
    if not re.fullmatch(r"[a-f0-9]{16,64}", value):
        raise ValueError("Invalid snapshot or job ID")
    return value


def utcnow():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def add_bytes(archive, name, data, mode=0o644):
    info = tarfile.TarInfo(name)
    info.size = len(data)
    info.mode = mode
    archive.addfile(info, io.BytesIO(data))


def extract(archive, destination):
    """Only regular files; no links, devices, traversal or duplicate paths."""
    seen = set()
    for member in archive:
        name = str(relative(member.name))
        if not member.isfile() or name in seen:
            raise ValueError("Archive must contain unique regular files")
        seen.add(name)
        target = destination / name
        target.resolve().relative_to(destination.resolve())
        target.parent.mkdir(parents=True, exist_ok=True)
        if target.is_symlink():
            raise ValueError("Refusing to overwrite a symlink")
        with archive.extractfile(member) as source, target.open("wb") as output:
            shutil.copyfileobj(source, output)
        target.chmod(0o755 if member.mode & 0o111 else 0o644)
    return seen


def verify_snapshot(folder, expected):
    manifest = json.loads((folder / MANIFEST).read_text())
    if manifest.get("schemaVersion") != SCHEMA or digest(encoded(manifest)) != expected:
        raise ValueError("Snapshot manifest hash/schema mismatch")
    actual = {str(p.relative_to(folder)) for p in folder.rglob("*") if p.is_file()}
    if actual != set(manifest["files"]) | {MANIFEST}:
        raise ValueError("Snapshot file set mismatch")
    for name, record in manifest["files"].items():
        path = folder / str(relative(name))
        if path.is_symlink() or digest(path.read_bytes()) != record["sha256"]:
            raise ValueError("Snapshot content mismatch: " + name)
        if bool(path.stat().st_mode & 0o111) != bool(record["mode"] & 0o111):
            raise ValueError("Snapshot mode mismatch: " + name)
    return manifest


def doctor():
    results = {"platform": os.uname().sysname, "architecture": os.uname().machine}
    results["workspace"] = str(REMOTE_BASE.parent.parent)
    if results["platform"] != "Linux" or results["architecture"] not in ("x86_64", "aarch64"):
        results["error"] = "A native x86_64 or aarch64 Linux runner is required"
        emit(results)
        return 1
    arch = results["architecture"]
    qemu = "qemu-system-" + arch
    machine = "q35" if arch == "x86_64" else "virt,gic-version=host"
    results["tools"] = {name: shutil.which(name) for name in (
        "git", "nix", qemu, "qemu-img", "python3"
    )}
    results["freeBytes"] = shutil.disk_usage(REMOTE_BASE).free
    results["kvmAccess"] = os.access("/dev/kvm", os.R_OK | os.W_OK)
    results["firmware"] = [str(path) for path in (
        Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
        Path("/usr/share/edk2/x64/OVMF_VARS.4m.fd"),
    ) if arch == "x86_64" and path.is_file()]
    commands = {
        "nixDaemon": ["nix", "--extra-experimental-features", "nix-command flakes",
                      "store", "info", "--store", "daemon"],
        "kvm": [qemu, "-accel", "kvm", "-cpu", "host",
                "-machine", machine, "-m", "128", "-nodefaults", "-display",
                "none", "-S", "-qmp", "stdio"],
    }
    for name, argv in commands.items():
        try:
            protocol = ('{"execute":"qmp_capabilities"}\n'
                        '{"execute":"query-kvm"}\n{"execute":"quit"}\n')
            p = subprocess.run(argv, input=protocol if name == "kvm" else "",
                               capture_output=True, text=True, timeout=20)
            ok = p.returncode == 0
            if name == "kvm" and ok:
                ok = any(json.loads(line).get("return", {}).get("enabled") is True
                         for line in p.stdout.splitlines() if line.strip())
            results[name] = {"ok": ok, "exitCode": p.returncode,
                             "stdout": p.stdout, "stderr": p.stderr}
        except (OSError, subprocess.TimeoutExpired) as error:
            results[name] = {"ok": False, "error": str(error)}
    emit(results)
    return 0 if all(results[name]["ok"] for name in commands) else 1


def receive(snapshot):
    identifier(snapshot)
    parent = REMOTE_BASE / "snapshots"
    parent.mkdir(exist_ok=True)
    destination = parent / snapshot
    with tempfile.TemporaryDirectory(prefix="incoming-", dir=parent) as staging:
        folder = Path(staging)
        with tarfile.open(fileobj=sys.stdin.buffer, mode="r|gz") as archive:
            extract(archive, folder)
        manifest = verify_snapshot(folder, snapshot)
        if destination.exists():
            verify_snapshot(destination, snapshot)
        else:
            folder.rename(destination)
    atomic_json(REMOTE_BASE / "latest.json", {"snapshot": snapshot})
    emit({"snapshot": snapshot, "files": len(manifest["files"]), "path": str(destination)})


def worker(job_id):
    run = REMOTE_BASE / "runs" / identifier(job_id)
    status_path = run / "status.json"
    status = json.loads(status_path.read_text())
    status["workerPid"] = os.getpid()
    try:
        with (REMOTE_BASE / "execution.lock").open("a") as lock:
            # Serialize VM/build work to avoid exhausting the shared Linux guest.
            status.update(state="queued", queuedAt=utcnow())
            atomic_json(status_path, status)
            fcntl.flock(lock, fcntl.LOCK_EX)
            snapshot = REMOTE_BASE / "snapshots" / identifier(status["snapshot"])
            verify_snapshot(snapshot, status["snapshot"])
            work = run / "work"
            shutil.copytree(snapshot, work)
            env = os.environ.copy()
            env.update(KIRIOS_RUN_DIR=str(run), KIRIOS_SOURCE_DIR=str(work),
                       KIRIOS_ARTIFACTS_DIR=str(REMOTE_BASE),
                       TMPDIR=str(run / "tmp"))
            (run / "tmp").mkdir()
            status.update(state="running", startedAt=utcnow())
            atomic_json(status_path, status)
            with (run / "stdout.log").open("ab", buffering=0) as log:
                process = subprocess.Popen(status["argv"], cwd=work, env=env,
                                           stdin=subprocess.DEVNULL,
                                           stdout=log, stderr=subprocess.STDOUT)
                status["commandPid"] = process.pid
                atomic_json(status_path, status)
                code = process.wait()
            verify_snapshot(snapshot, status["snapshot"])
            status.update(state="passed" if code == 0 else "failed", exitCode=code)
    except Exception as error:
        status.update(state="failed", exitCode=125, error=str(error))
    status["finishedAt"] = utcnow()
    atomic_json(status_path, status)


def start():
    request = json.load(sys.stdin)
    snapshot_id = identifier(request["snapshot"])
    verify_snapshot(REMOTE_BASE / "snapshots" / snapshot_id, snapshot_id)
    argv = request["argv"]
    if not argv or not all(isinstance(arg, str) and "\0" not in arg for arg in argv):
        raise ValueError("A command argument vector is required")
    job_id = uuid.uuid4().hex
    run = REMOTE_BASE / "runs" / job_id
    run.mkdir(parents=True)
    status = {"schemaVersion": SCHEMA, "job": job_id, "snapshot": snapshot_id,
              "argv": argv, "state": "starting", "createdAt": utcnow(),
              "bootId": Path("/proc/sys/kernel/random/boot_id").read_text().strip()}
    atomic_json(run / "status.json", status)
    with (run / "worker.log").open("ab", buffering=0) as log:
        process = subprocess.Popen([sys.executable, __file__, "--remote", "worker", job_id],
                                   stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                                   start_new_session=True, close_fds=True)
    emit({"job": job_id, "snapshot": snapshot_id, "workerPid": process.pid})


def job_status(run):
    path = run / "status.json"
    status = json.loads(path.read_text())
    if status["state"] in {"starting", "queued", "running"}:
        interrupted = status["bootId"] != Path("/proc/sys/kernel/random/boot_id").read_text().strip()
        pid = status.get("workerPid")
        if pid is not None and not interrupted:
            try:
                argv = Path("/proc", str(pid), "cmdline").read_bytes().split(b"\0")
                interrupted = status["job"].encode() not in argv or b"worker" not in argv
            except FileNotFoundError:
                interrupted = True
        if interrupted:
            status.update(state="interrupted", error="Worker disappeared or Linux restarted",
                          finishedAt=utcnow(), exitCode=None)
            atomic_json(path, status)
    return status


def remote_main(args):
    workspace = Path.home() / "Documents/kirios"
    if not (workspace / ".git").is_dir() or workspace.is_symlink():
        raise ValueError("Expected an existing Git clone at ~/Documents/kirios")
    REMOTE_BASE.mkdir(parents=True, exist_ok=True, mode=0o700)
    action = args[0]
    if action == "doctor":
        return doctor()
    if action == "receive":
        receive(args[1])
    elif action == "start":
        start()
    elif action == "worker":
        worker(args[1])
    elif action in {"status", "logs", "fetch", "cancel"}:
        run = REMOTE_BASE / "runs" / identifier(args[1])
        if action == "status":
            emit(job_status(run))
        elif action == "cancel":
            status = job_status(run)
            if status["state"] in {"queued", "running"}:
                pid = status["workerPid"]
                if os.getpgid(pid) != pid:
                    raise ValueError("Worker process group mismatch")
                os.killpg(pid, signal.SIGTERM)
                status.update(state="cancelled", exitCode=143, finishedAt=utcnow())
                atomic_json(run / "status.json", status)
            elif status["state"] == "starting":
                raise ValueError("Worker is starting; retry cancellation shortly")
            emit(status)
        elif action == "logs":
            log = run / "stdout.log"
            if log.exists():
                with log.open(errors="replace") as stream:
                    print("".join(collections.deque(stream, maxlen=100)), end="")
        else:
            with tarfile.open(fileobj=sys.stdout.buffer, mode="w|gz") as archive:
                for name in ("status.json", "stdout.log", "worker.log"):
                    if (run / name).is_file():
                        add_bytes(archive, name, (run / name).read_bytes())
                for name in args[2:]:
                    relative(name)
                    path = run / "work" / name
                    path.resolve().relative_to((run / "work").resolve())
                    if not path.is_file() or path.is_symlink():
                        raise ValueError("Fetch expects a regular work file: " + name)
                    add_bytes(archive, "files/" + name, path.read_bytes())
    else:
        raise ValueError("Unknown remote action")
    return 0


def git(root, *args):
    return subprocess.check_output(["git", "-C", str(root), *args])


def source_archive(root):
    names = git(root, "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    files = {}
    records = {}
    for raw in sorted(set(names.split(b"\0")) - {b""}):
        name = raw.decode()
        relative(name)
        # These are operational state, never build inputs, even if tracked accidentally.
        if name == CONFIG or name.startswith(CONFIG + ".") or name == ".git" or name.startswith((".git/", "artifacts/")):
            continue
        if name == MANIFEST:
            raise ValueError("Reserved snapshot manifest path: " + name)
        path = root / name
        if path.is_symlink():
            raise ValueError("Source symlinks require explicit review: " + name)
        if not path.exists():
            continue
        if not path.is_file():
            raise ValueError("Only ordinary source files are supported: " + name)
        data = path.read_bytes()
        if path.name == ".env" or (path.name.startswith(".env.") and path.name != ".env.example"):
            raise ValueError("Keep environment secrets outside source snapshots: " + name)
        if any(re.search(pattern, data) for pattern in PRIVATE_PATTERNS):
            raise ValueError("Possible credential in source; review before syncing: " + name)
        mode = 0o755 if path.stat().st_mode & 0o111 else 0o644
        files[name] = data
        records[name] = {"sha256": digest(data), "mode": mode}
    manifest = {"schemaVersion": SCHEMA, "gitRevision": git(root, "rev-parse", "HEAD").decode().strip(),
                "files": records}
    snapshot = digest(encoded(manifest))
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:gz") as archive:
        for name, data in files.items():
            add_bytes(archive, name, data, records[name]["mode"])
        add_bytes(archive, MANIFEST, encoded(manifest))
    return snapshot, buffer.getvalue()


def local_main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("configure").add_argument("host", help="SSH alias or user@host")
    commands.add_parser("doctor")
    commands.add_parser("sync")
    begin = commands.add_parser("start")
    begin.add_argument("command", nargs=argparse.REMAINDER)
    for name in ("status", "logs", "fetch", "cancel"):
        child = commands.add_parser(name)
        child.add_argument("job")
        if name == "fetch":
            child.add_argument("files", nargs="*", help="Generated paths relative to the job's work directory")
    args = parser.parse_args()
    root = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())
    config_path = root / CONFIG
    if args.action == "configure":
        if not re.fullmatch(r"[A-Za-z0-9_.@:-]+", args.host) or args.host.startswith("-"):
            raise ValueError("Use an SSH alias or user@host; configure ports/keys in ~/.ssh/config")
        atomic_json(config_path, {"schemaVersion": SCHEMA, "host": args.host})
        config_path.chmod(0o600)
        emit({"configured": True, "config": str(config_path), "remoteRoot": "~/Documents/kirios"})
        return 0
    config = json.loads(config_path.read_text())
    host = config["host"]
    if not re.fullmatch(r"[A-Za-z0-9_.@:-]+", host) or host.startswith("-"):
        raise ValueError("Invalid SSH host configuration")
    ssh = ["ssh", "-T", "-a", "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes",
           "-o", "ConnectTimeout=10", host]
    bootstrap = '''from pathlib import Path
import os,sys
root=Path.home()/"Documents/kirios"
if not (root/".git").is_dir() or root.is_symlink():
    raise SystemExit("Expected ~/Documents/kirios Git clone")
p=root/"artifacts/remote/driver.py"
p.parent.mkdir(parents=True,exist_ok=True,mode=0o700)
temp=p.with_name("driver-"+str(os.getpid())+".tmp")
temp.write_bytes(sys.stdin.buffer.read())
temp.replace(p)
'''
    subprocess.run(ssh + [shlex.join(["python3", "-c", bootstrap])],
                   input=Path(__file__).read_bytes(), check=True)
    remote = ('exec python3 "$HOME/Documents/kirios/artifacts/remote/driver.py" --remote ')

    def call(verb, *arguments, data=None, capture=False):
        command = remote + shlex.join([verb, *arguments])
        return subprocess.run(ssh + [command], input=data, check=True,
                              stdout=subprocess.PIPE if capture else None)

    local_state = root / "artifacts/remote"
    local_state.mkdir(parents=True, exist_ok=True)
    if args.action == "sync":
        snapshot, data = source_archive(root)
        call("receive", snapshot, data=data)
        atomic_json(local_state / "latest.json", {"snapshot": snapshot})
    elif args.action == "start":
        argv = args.command[1:] if args.command[:1] == ["--"] else args.command
        if not argv:
            raise ValueError("Expected start -- COMMAND ARGUMENTS...")
        state = json.loads((local_state / "latest.json").read_text())
        current, _ = source_archive(root)
        if current != state["snapshot"]:
            raise ValueError("Mac source changed since sync; run sync again before starting a job")
        request = encoded({"snapshot": current, "argv": argv})
        result = json.loads(call("start", data=request, capture=True).stdout)
        atomic_json(local_state / "last-job.json", result)
        emit(result)
    elif args.action in {"status", "logs", "cancel"}:
        call(args.action, identifier(args.job))
    elif args.action == "fetch":
        job = identifier(args.job)
        data = call("fetch", job, *args.files, capture=True).stdout
        destination = local_state / "runs" / job
        destination.mkdir(parents=True, exist_ok=True)
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
            extract(archive, destination)
        emit({"job": job, "downloadedTo": str(destination)})
    else:
        call("doctor")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(remote_main(sys.argv[2:]) if sys.argv[1:2] == ["--remote"] else local_main())
    except (ValueError, OSError, KeyError, subprocess.CalledProcessError) as error:
        print("remote workflow: " + str(error), file=sys.stderr)
        sys.exit(1)
