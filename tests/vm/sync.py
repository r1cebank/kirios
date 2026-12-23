import json
import secrets
import shlex

import jsonschema  # type: ignore

# `fixtures` and `schema_path` are defined by sync.nix.
with open(schema_path) as handle:
    schema = json.load(handle)

HELIX = "/home/kirios/.config/helix/config.toml"
TMUX = "/home/kirios/.config/tmux/tmux.conf"
STATE = "/home/kirios/.local/state/kirios"


def manifest(name):
    with open(f"{fixtures}/stages/{name}/manifest.json") as handle:
        return json.load(handle)


def as_user(command):
    return f"su - kirios -c {shlex.quote(command)}"


def user(command):
    return machine.succeed(as_user(command))


def sync(arguments, shape, expect=0, code=None):
    status, output = machine.execute(as_user(f"kirictl sync {arguments} --json"))
    assert status == expect, (arguments, status, output)
    value = json.loads(output)
    assert value["ok"] == (expect == 0), value
    if code:
        assert value["error"]["code"] == code, value
    if shape and value.get("data") is not None:
        jsonschema.Draft202012Validator({**schema, "$ref": f"#/$defs/{shape}"}).validate(value["data"])
    return value.get("data")


def files(plan):
    return {f["target"]: f for f in plan["files"]}


def sha(path):
    return machine.succeed(f"sha256sum {path}").split()[0]


def home_listing():
    """Everything in the home except KiriOS state and SSH's own files."""
    return machine.succeed(
        "find /home/kirios \\( -path /home/kirios/.local/state/kirios -o -path /home/kirios/.ssh \\) -prune"
        " -o -type d -printf '%p %m\\n' -o -printf '%p %m %s %T@ %l\\n' | sort"
    )


def publish(name, repository="profile"):
    """Commit one fixture source as a repository's next revision."""
    server.succeed(
        f"rm -rf /tmp/work && git clone -q /srv/git/{repository}.git /tmp/work",
        "find /tmp/work -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +",
        f"cp -r --no-preserve=mode {fixtures}/{name}/. /tmp/work/",
        "git -C /tmp/work add --all",
        f"git -C /tmp/work commit -q -m {name}",
        "git -C /tmp/work push -q origin HEAD:main",
        f"git -C /srv/git/{repository}.git update-server-info",
        f"chown -R git:git /srv/git/{repository}.git",
    )
    return server.succeed("git -C /tmp/work rev-parse HEAD").strip()


start_all()
machine.wait_for_unit("multi-user.target")
machine.wait_for_unit("home-manager-kirios.service")
server.wait_for_unit("sshd.service")
base = machine.succeed("readlink -f /run/current-system").strip()

password = secrets.token_hex(16)
server.succeed(
    "git config --global user.name Test && git config --global user.email test@example.org",
    "git config --global --add safe.directory '*'",
    "git init -q --bare --initial-branch=main /srv/git/profile.git",
    "git init -q --bare --initial-branch=main /srv/git/private.git",
    f"echo \"me:$(openssl passwd -apr1 {password})\" > /run/sync-test-htpasswd",
    "chmod 644 /run/sync-test-htpasswd && systemctl restart nginx.service",
)
first = publish("personal")
user("mkdir -p -m 700 ~/.ssh && ssh-keygen -q -t ed25519 -N '' -f ~/.ssh/id_ed25519")
key = user("cat ~/.ssh/id_ed25519.pub").strip()
server.succeed(
    f"install -d -m 700 -o git -g git /srv/git/.ssh && echo '{key}' > /srv/git/.ssh/authorized_keys",
    "chown git:git /srv/git/.ssh/authorized_keys && chmod 600 /srv/git/.ssh/authorized_keys",
)
machine.wait_until_succeeds("ping -c 1 server")
before = home_listing()

with subtest("nothing is connected at first, and root is refused"):
    status = sync("status", "status")
    assert not status["configured"] and status["applied"]["name"] == manifest("personal")["name"], status
    sync("plan", None, 5, "E_SYNC_UNCONFIGURED")
    code, output = machine.execute("kirictl sync status --json")
    assert code == 8 and "E_SYNC_UNSAFE" in output, output

with subtest("an unknown SSH host is refused, not trusted"):
    sync("init git@server:profile.git", None, 6, "E_SYNC_FETCH")
    assert not sync("status", "status")["configured"]
    machine.fail("test -e /home/kirios/.ssh/known_hosts")

with subtest("a private repository is fetched over SSH"):
    user("ssh-keyscan -t ed25519 server > ~/.ssh/known_hosts 2>/dev/null")
    status = sync("init git@server:profile.git", "status")
    assert status["configured"] and [(c["branch"], c["revision"]) for c in status["layers"]] == [("main", first)], status
    plan = sync("plan", "plan")
    assert plan["upToDate"] and plan["conflicts"] == 0, plan
    assert plan["profile"]["contentSha256"] == manifest("personal")["contentSha256"], plan
    assert all(f["change"] == "unchanged" and f["local"] == "managed" for f in plan["files"]), plan
    assert machine.succeed(f"stat -c '%U %a' {STATE}/sync").split() == ["kirios", "700"]

with subtest("a pull previews the change without touching the home"):
    second = publish("updated")
    pull = sync("pull", "pull")
    fetched = pull["layers"][0]
    assert pull["changed"] and not fetched["rewritten"] and fetched["previousRevision"] == first, pull
    plan = pull["plan"]
    old, new = manifest("personal"), manifest("updated")
    assert plan["layers"][0]["revision"] == second and not plan["upToDate"], plan
    assert plan["packages"]["add"] == sorted(set(new["packages"]) - set(old["packages"])), plan
    assert plan["packages"]["remove"] == sorted(set(old["packages"]) - set(new["packages"])), plan
    assert files(plan)[".config/tmux/tmux.conf"]["change"] == "add", plan
    assert home_listing() == before
    assert machine.succeed("readlink -f /run/current-system").strip() == base

with subtest("an identical file of the user's does not block activation"):
    tmux = next(f["sha256"] for f in new["files"] if f["target"] == ".config/tmux/tmux.conf")
    machine.succeed(
        f"install -D -m 644 -o kirios -g users {fixtures}/updated/files/tmux.conf {TMUX}",
        "chown kirios:users /home/kirios/.config/tmux",
    )
    assert sha(TMUX) == tmux
    assert files(sync("plan", "plan"))[".config/tmux/tmux.conf"]["local"] == "identical"
    machine.succeed(f"{base}/specialisation/updated/bin/switch-to-configuration test")
    machine.wait_for_unit("home-manager-kirios.service")
    assert sha(TMUX) == tmux
    plan = sync("plan", "plan")
    assert plan["upToDate"] and plan["conflicts"] == 0, plan

with subtest("a conflict is reported, and backed up without moving the original"):
    user("mkdir -p ~/.config/helix && echo 'theme = \"mine\"' > ~/.config/helix/config.toml")
    mine = sha(HELIX)
    publish("collides")
    before = home_listing()
    pull = sync("pull", "pull", 5, "E_SYNC_CONFLICT")
    entry = files(pull["plan"])[".config/helix/config.toml"]
    assert entry["local"] == "modified" and entry["conflict"] and not entry["backedUp"], entry
    assert not sync("backup --dry-run", "backup")["changed"]
    machine.fail(f"test -e {STATE}/backups")
    backup = sync("backup", "backup")
    assert backup["changed"] and backup["blocked"] == [], backup
    assert sha(f"{backup['directory']}/files/.config/helix/config.toml") == mine
    record = json.loads(machine.succeed(f"cat {backup['directory']}/manifest.json"))
    jsonschema.Draft202012Validator({**schema, "$ref": "#/$defs/record"}).validate(record)
    assert machine.succeed(f"find {STATE}/backups -perm /077 ! -type l") == ""
    assert not sync("backup", "backup")["changed"]
    plan = sync("plan", "plan", 5, "E_SYNC_CONFLICT")
    assert files(plan)[".config/helix/config.toml"]["backedUp"], plan
    assert home_listing() == before

with subtest("the fetched revision is staged and matches the reviewed content"):
    report = sync("stage /tmp/stage", None)
    assert report["staged"] and report["profile"]["revision"] == pull["plan"]["layers"][0]["revision"], report
    staged = json.loads(machine.succeed("cat /tmp/stage/manifest.json"))
    expected = manifest("collides")
    assert {**staged, "revision": None} == {**expected, "revision": None}, staged

with subtest("once the original is moved aside the profile activates"):
    user("mv ~/.config/helix/config.toml ~/mine.toml")
    machine.succeed(f"{base}/specialisation/collides/bin/switch-to-configuration test")
    machine.wait_for_unit("home-manager-kirios.service")
    plan = sync("plan", "plan")
    assert plan["upToDate"] and plan["conflicts"] == 0, plan
    assert files(plan)[".config/helix/config.toml"]["local"] == "managed", plan
    assert sha("/home/kirios/mine.toml") == mine

with subtest("a private repository and this machine's additions are laid over the shared profile"):
    assert machine.succeed("hostname").strip() == "kirios-vm"
    revisions = [publish("shared"), publish("private", "private")]
    before = home_listing()
    status = sync("init git@server:private.git --private", "status")
    assert [c["layer"] for c in status["layers"]] == ["shared", "private"], status
    pull = sync("pull", "pull")
    plan = pull["plan"]
    layered = manifest("layered")
    assert [c["revision"] for c in plan["layers"]] == revisions and plan["host"] == "kirios-vm", plan
    assert all(c["namesHost"] for c in plan["layers"]) and plan["conflicts"] == 0, plan
    assert plan["profile"]["contentSha256"] == layered["contentSha256"], plan
    assert {t: f["layer"] for t, f in files(plan).items() if f["change"] != "remove"} == {
        ".config/git/config": "private",
        ".config/nvim/init.lua": "shared",
        ".config/starship.toml": "shared",
        ".config/tmux/tmux.conf": "private",
    }, plan
    assert home_listing() == before
    sync("stage /tmp/layered", None)
    staged = json.loads(machine.succeed("cat /tmp/layered/manifest.json"))
    assert [staged["revision"], staged["privateRevision"]] == revisions, staged
    ignored = {"revision": None, "privateRevision": None}
    assert {**staged, **ignored} == {**layered, **ignored}, staged
    # Other local users cannot read a private stage before it is bound.
    machine.fail("su -s /bin/sh nobody -c 'cat /tmp/layered/manifest.json'")
    machine.succeed(f"{base}/specialisation/layered/bin/switch-to-configuration test")
    machine.wait_for_unit("home-manager-kirios.service")
    for file in layered["files"]:
        assert sha(f"/home/kirios/{file['target']}") == file["sha256"], file
    user("command -v btop && command -v tree")
    assert "person@example.org" in user("cat ~/.config/git/config")
    plan = sync("plan", "plan")
    assert plan["upToDate"] and plan["conflicts"] == 0, plan
    assert sync("status", "status")["applied"]["host"] == "kirios-vm"

with subtest("offline, the last fetched revision stays available"):
    server.succeed("systemctl stop sshd.service sshd.socket || true", "pkill sshd || true")
    sync("pull", None, 6, "E_SYNC_FETCH")
    assert sync("plan", "plan")["upToDate"]
    assert [c["revision"] for c in sync("status", "status")["layers"]] == [c["revision"] for c in plan["layers"]]

with subtest("HTTPS uses the user's credential helper and stores no secret"):
    user("rm -rf ~/.local/state/kirios/sync")
    url = "https://server/profile.git"
    signed_in = f"https://{'me:' + password}@server"
    sync(f"init {url}", None, 6, "E_SYNC_FETCH")
    sync(f"init {signed_in}/profile.git", None, 2, "E_SYNC_URL")
    user(f"umask 077 && echo {signed_in} > ~/.git-credentials")
    # The bound profile owns ~/.config/git/config; ~/.gitconfig stays the user's.
    user("printf '[credential]\\n\\thelper = store\\n' > ~/.gitconfig")
    status = sync(f"init {url}", "status")
    assert status["layers"][0]["url"] == url and status["layers"][0]["revision"] == plan["layers"][0]["revision"], status
    machine.fail(f"grep -r {password} {STATE}")
    assert sync("plan", "plan")["upToDate"]
    # Reconnecting one repository leaves the other connected.
    assert [c["layer"] for c in status["layers"]] == ["shared", "private"], status
    # Backups live outside the connection and survive reconnecting.
    assert sha(f"{backup['directory']}/files/.config/helix/config.toml") == mine

machine.shutdown()
server.shutdown()
