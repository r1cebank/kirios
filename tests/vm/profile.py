import json

# `stages` is defined by profile.nix: the committed fixture stages.


def manifest(name):
    with open(f"{stages}/{name}/manifest.json") as handle:
        return json.load(handle)


def user(command):
    return machine.succeed(f"su - kirios -c {json.dumps(command)}")


def sha(path):
    return machine.succeed(f"sha256sum {path}").split()[0]


def expect_profile(name, absent=()):
    expected = manifest(name)
    record = json.loads(machine.succeed("cat /etc/kirios/profiles/kirios.json"))
    assert record["contentSha256"] == expected["contentSha256"], record
    assert record["revision"] == expected["revision"], record
    assert record["packages"] == expected["packages"], record
    assert record["excludedPackages"] == [], record
    assert record["targets"] == [f["target"] for f in expected["files"]], record
    assert machine.succeed("stat -c %a /etc/kirios/profiles/kirios.json").strip() == "444"
    status = json.loads(user("kirictl profile status --json"))
    assert status["ok"] and status["data"]["bound"], status
    assert status["data"]["binding"] == record, status
    for package in expected["packages"]:
        binary = {"ripgrep": "rg"}.get(package, package)
        user(f"command -v {binary}")
    for binary in absent:
        machine.fail(f"su - kirios -c 'command -v {binary}'")
    for file in expected["files"]:
        path = f"/home/kirios/{file['target']}"
        machine.succeed(f"test -L {path}")
        assert machine.succeed(f"readlink -f {path}").startswith("/nix/store/")
        assert sha(path) == file["sha256"], file
        machine.fail(f"su - kirios -c 'echo x >> {path}'")


machine.start()
machine.wait_for_unit("multi-user.target")
machine.wait_for_unit("home-manager-kirios.service")
base = machine.succeed("readlink -f /run/current-system").strip()

with subtest("bound profile is installed for its user only"):
    expect_profile("personal", absent=["tree"])
    user("rg --version && jq --version")
    root = json.loads(machine.succeed("kirictl profile status --json"))
    assert root["ok"] and not root["data"]["bound"], root
    # The profile source's default.nix is never copied or evaluated.
    machine.fail("grep -r 'never evaluated' /etc/kirios /home/kirios/.config")

with subtest("runtime state is created by the user"):
    user("kirictl preferences set accent amber --json")
    user("kirictl tasks add 'Keep this task' --json")
    owned = {
        path: sha(path)
        for path in [
            "/home/kirios/.config/kirios/preferences.json",
            "/home/kirios/.local/share/kirios/tasks.jsonl",
        ]
    }

with subtest("a new stage replaces the profile without touching runtime state"):
    machine.succeed(f"{base}/specialisation/updated/bin/switch-to-configuration test")
    machine.wait_for_unit("home-manager-kirios.service")
    expect_profile("updated")
    user("tree --version")
    for path, digest in owned.items():
        assert sha(path) == digest, path

with subtest("a colliding stage fails closed and keeps the user's file"):
    user("mkdir -p ~/.config/helix && printf 'theme = \"mine\"\\n' > ~/.config/helix/config.toml")
    before = sha("/home/kirios/.config/helix/config.toml")
    status, output = machine.execute(f"{base}/specialisation/collides/bin/switch-to-configuration test 2>&1")
    assert status != 0, output
    machine.succeed("systemctl is-failed home-manager-kirios.service")
    machine.succeed("test ! -L /home/kirios/.config/helix/config.toml")
    assert sha("/home/kirios/.config/helix/config.toml") == before
    journal = machine.succeed("journalctl -b -u home-manager-kirios.service --no-pager -o cat")
    assert "config.toml" in journal, journal
    for path, digest in owned.items():
        assert sha(path) == digest, path

with subtest("returning to the base generation restores the bound profile"):
    machine.succeed(f"{base}/bin/switch-to-configuration test")
    machine.wait_for_unit("home-manager-kirios.service")
    expect_profile("personal", absent=["tree"])
    machine.succeed("test ! -e /home/kirios/.config/tmux/tmux.conf")
    assert sha("/home/kirios/.config/helix/config.toml") == before
    for path, digest in owned.items():
        assert sha(path) == digest, path

machine.copy_from_machine("/etc/kirios/profiles/kirios.json")
machine.shutdown()
