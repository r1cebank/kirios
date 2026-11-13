"""First-use Welcome, offline diagnostics, receipts and real UEFI reboot."""

import json
import shlex
from pathlib import Path


def user(command):
    return "su -l kirios -c " + shlex.quote(
        "export XDG_RUNTIME_DIR=/run/user/1000; " + command
    )


def app(command):
    return user("systemd-run --user --wait --pipe --collect --quiet " + command)


machine.start(allow_reboot=True)
machine.wait_for_unit("home-manager-kirios.service")
machine.wait_for_unit("greetd.service")
machine.succeed("test -d /sys/firmware/efi; test -s /boot/EFI/BOOT/BOOTX64.EFI")
machine.succeed("grep -q 'protocol: linux' /boot/limine/limine.conf")
machine.fail("systemctl is-active sshd.service")
machine.fail(user("systemctl --user is-active graphical-session.target"))
machine.wait_until_tty_matches("1", r"Kiri Desktop \(UWSM\)", timeout=60)


# The account starts locked. Provision only inside the running guest; never
# put a password/hash into Nix, argv, exported evidence or the keyboard log.
machine.succeed("passwd -S kirios | grep -q ' L '")
machine.succeed(
    "python3 - <<'PY'\n"
    "import os,secrets,string,subprocess\n"
    "secret=''.join(secrets.choice(string.ascii_lowercase) for _ in range(24))\n"
    "subprocess.run(['chpasswd'],input='kirios:'+secret+'\\n',text=True,check=True)\n"
    "fd=os.open('/run/kirios-test-password',os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)\n"
    "with os.fdopen(fd,'w') as stream: stream.write(secret)\n"
    "PY"
)
code, password = machine.execute("cat /run/kirios-test-password; rm /run/kirios-test-password")
assert code == 0 and len(password) == 24


def private_password():
    for character in password:
        machine.send_key(character, log=False)
    machine.send_key("ret", log=False)


def greeter(previous_pid=0):
    machine.wait_for_unit("greetd.service")
    machine.wait_until_succeeds("pgrep -u greeter -x tuigreet", timeout=60)
    machine.wait_until_tty_matches("1", "KiriOS", timeout=60)
    machine.wait_until_fails(user("systemctl --user is-active graphical-session.target"), timeout=60)
    if previous_pid:
        machine.wait_until_fails("test -d /proc/" + str(previous_pid), timeout=60)


def login():
    machine.send_chars("kirios\n")
    machine.wait_until_tty_matches("1", "Password", timeout=30)
    private_password()
    try:
        machine.wait_until_succeeds(user("systemctl --user is-active graphical-session.target"), timeout=120)
    except Exception:
        _, diagnostic = machine.execute("journalctl -b -u greetd --no-pager -n 60")
        print(diagnostic)
        _, diagnostic = machine.execute(user("journalctl --user -b --no-pager -n 100"))
        print(diagnostic)
        raise
    machine.wait_until_succeeds(app("hyprctl -j monitors | jq -e 'length == 1'"), timeout=60)
    errors = json.loads(machine.succeed(app("hyprctl -j configerrors")))
    assert isinstance(errors, list) and not any(error.strip() for error in errors)
    instances = json.loads(machine.succeed(app("hyprctl -j instances")))
    assert len(instances) == 1
    compositor_pid = int(instances[0]["pid"])
    machine.succeed("test \"$(stat -c %U /proc/" + str(compositor_pid) + ")\" = kirios")
    print("Compositor process: " + machine.succeed("ps -p " + str(compositor_pid) + " -o comm=,args="))
    machine.wait_for_unit("hypridle.service", user="kirios")
    machine.succeed(user("! systemctl --user is-active hyprland-session.target"))
    return compositor_pid



def shell_ready():
    try:
        machine.wait_for_unit("kirios-shell.service", user="kirios")
        machine.wait_until_succeeds(app("hyprctl -j layers | jq -e '[.[][][][]? | objects | select(.namespace? == \"kirios-panel\")] | length == 1'"), timeout=45)
        # A registered layer precedes its first rendered frame in llvmpipe.
        # Let the actual scene render before interaction or framebuffer capture.
        machine.sleep(2)
    except Exception:
        print(machine.execute(user("journalctl --user -b -u kirios-shell.service --no-pager -n 120"))[1])
        machine.screenshot("failure-shell")
        raise


def shell_pid():
    return int(machine.succeed(user("systemctl --user show kirios-shell.service -p MainPID --value")).strip())


def click(x, y):
    machine.succeed(app("hyprctl dispatch movecursor " + str(x) + " " + str(y)))
    machine.send_monitor_command("mouse_button 1")
    machine.send_monitor_command("mouse_button 0")


def state():
    return json.loads(machine.succeed(app("quickshell --config kirios ipc call welcome state")))


def saved_hash():
    return machine.succeed(user("sha256sum ~/.config/kirios/preferences.json")).split()[0]


def wait_open(value):
    condition = '.open' if value else '(.open | not)'
    machine.wait_until_succeeds(app('quickshell --config kirios ipc call welcome state') + ' | jq -e ' + shlex.quote(condition), timeout=30)


def receipt_hash():
    return machine.succeed(user('sha256sum ~/.local/state/kirios/welcome.json')).split()[0]


# First login is genuinely offline. No Git or external service is contacted.
machine.succeed('nmcli networking off; test -z "$(ip -4 route show default)"')
session_pid = login()
shell_ready()
wait_open(True)
try:
    machine.wait_until_succeeds(app('quickshell --config kirios ipc call welcome state') + " | jq -e '.diagnostic.observed.network == \"offline\" and .diagnostic.observed.shell == \"active\"'", timeout=45)
except Exception:
    print('Welcome observations:', json.dumps(state()))
    print('CLI observations:', machine.succeed(user('kirictl status --json')))
    machine.screenshot('failure-welcome-diagnostics')
    raise
assert state()['source'] == 'missing'
assert state()['diagnostic']['healthy'] is False
machine.succeed(user('test ! -e ~/.local/state/kirios/welcome.json'))
preference_hash = saved_hash()
machine.screenshot('01-welcome-offline')
click(520, 232)
machine.sleep(1)
assert not state()['failed']
status = json.loads(machine.succeed(user('kirictl status --json')))
assert status['ok'] and status['data']['system'] == 'x86_64-linux'
assert status['data']['network'] == 'offline'
assert status['data']['graphicalSession'] == 'active'
assert status['data']['shell'] == 'active'
doctor = json.loads(machine.succeed(user('kirictl doctor --json')))
assert doctor['ok'] and not doctor['data']['healthy']
assert len(doctor['data']['checks']) == 7
assert next(c for c in doctor['data']['checks'] if c['id'] == 'network')['status'] == 'warn'
# Read-only means no first-run receipt is created by either diagnostic.
machine.succeed(user('test ! -e ~/.local/state/kirios/welcome.json'))
assert saved_hash() == preference_hash

# Actual Welcome-to-Appearance navigation and persistent skip.
click(410, 224)
wait_open(False)
machine.wait_until_succeeds(app('quickshell --config kirios ipc call appearance state') + ' | jq -e .open', timeout=30)
machine.send_key('esc')
click(270, 30)
wait_open(True)
click(410, 668)
wait_open(False)
receipt = json.loads(machine.succeed(user('kirictl welcome get --json')))
assert receipt['data']['dismissal'] == 'skipped' and not receipt['data']['pending']
machine.succeed(user('test ! -L ~/.local/state/kirios/welcome.json; test "$(stat -c "%a:%U" ~/.local/state/kirios/welcome.json)" = 600:kirios'))
original_receipt_hash = receipt_hash()
assert saved_hash() == preference_hash
machine.screenshot('02-skipped-desktop')

# Restart, normal integrated activation, logout/login and actual UEFI reboot.
machine.succeed(user('systemctl --user restart kirios-shell.service'))
shell_ready()
wait_open(False)
assert receipt_hash() == original_receipt_hash
machine.succeed('/run/current-system/specialisation/welcome-rebuild/bin/switch-to-configuration test', timeout=180)
machine.wait_for_unit('home-manager-kirios.service')
machine.succeed(user("grep -qx 'M2-05 alternate generation' ~/.local/share/kirios-welcome-activation-marker"))
shell_ready()
wait_open(False)
assert receipt_hash() == original_receipt_hash and saved_hash() == preference_hash
machine.send_key('meta_l-shift-e')
greeter(session_pid)
console = json.loads(machine.succeed(user('kirictl doctor --json')))
assert console['ok'] and console['data']['observed']['graphicalSession'] != 'active'
old_boot = machine.succeed('cat /proc/sys/kernel/random/boot_id').strip()
machine.reboot()
machine.wait_for_unit('home-manager-kirios.service')
assert machine.succeed('cat /proc/sys/kernel/random/boot_id').strip() != old_boot
greeter()
session_pid = login()
shell_ready()
wait_open(False)
assert receipt_hash() == original_receipt_hash and saved_hash() == preference_hash
machine.screenshot('03-after-reboot')

# A fresh first-use state exercises actual Finish independently from Skip.
# Move only this disposable test user's receipt, preserving its original bytes.
machine.succeed(user('mv ~/.local/state/kirios/welcome.json ~/.local/state/kirios/welcome.skipped.json; systemctl --user restart kirios-shell.service'))
shell_ready()
wait_open(True)
click(900, 668)
wait_open(False)
assert json.loads(machine.succeed(user('kirictl welcome get --json')))['data']['dismissal'] == 'completed'
completed_hash = receipt_hash()
machine.screenshot('04-completed-desktop')

# Invalid/future documents are preserved. Escape always provides a way out.
# Keep the product's three-start/30-second crash-loop protection intact. These
# deliberate fixture restarts must not exhaust the same rolling interval.
machine.sleep(31)
machine.succeed(user('cp ~/.local/state/kirios/welcome.json ~/.local/state/kirios/welcome.completed.json'))
for invalid in ['synthetic-secret-canary', '{"schemaVersion":999}']:
    machine.succeed(user('printf %s ' + shlex.quote(invalid) + ' > ~/.local/state/kirios/welcome.replacement; chmod 600 ~/.local/state/kirios/welcome.replacement; mv ~/.local/state/kirios/welcome.replacement ~/.local/state/kirios/welcome.json; systemctl --user restart kirios-shell.service'))
    shell_ready()
    wait_open(True)
    assert state()['source'] == 'invalid'
    invalid_hash = receipt_hash()
    click(410, 668)
    machine.sleep(1)
    assert state()['open']
    assert receipt_hash() == invalid_hash
    machine.send_key('esc')
    wait_open(False)
machine.screenshot('05-invalid-state-escape')
machine.succeed(user('mv ~/.local/state/kirios/welcome.completed.json ~/.local/state/kirios/welcome.json; systemctl --user restart kirios-shell.service'))
shell_ready()
wait_open(False)
assert receipt_hash() == completed_hash and saved_hash() == preference_hash
# Manual reopening still works after persistent dismissal; close needs no write.
click(270, 30)
wait_open(True)
machine.screenshot('06-reopened-welcome')
machine.send_key('esc')
wait_open(False)
assert receipt_hash() == completed_hash
journal = machine.succeed(user('journalctl --user -b -u kirios-shell.service --no-pager -o cat'))
assert all(error not in journal for error in ['Failed to load configuration', 'ReferenceError', 'TypeError'])
machine.send_key('meta_l-shift-e')
greeter(session_pid)
Path(machine.out_dir, 'evidence.json').write_text(json.dumps({
    'schemaVersion': 1, 'passed': True, 'architecture': 'x86_64-linux',
    'instrumentedTestVm': True, 'freshIsoInstallationTested': False,
    'status': status, 'doctorOffline': doctor, 'doctorConsole': console,
    'skippedReceiptSha256': original_receipt_hash, 'completedReceiptSha256': completed_hash,
    'unchangedPreferencesSha256': preference_hash,
    'tests': ['actual offline first-use automatic Welcome and local diagnostics', 'actual mouse Appearance navigation, Skip and Finish', 'diagnostics never initialize or mutate user state', 'exact receipt/preference bytes across shell restart and distinct offline integrated activation', 'real Limine UEFI reboot with changed boot ID and password login preserves dismissal', 'console diagnostic reports inactive session', 'invalid/future receipt preserved; failed save retains window; Escape always closes', 'manual reopening after dismissal; no QML load/reference/type errors; product logout'],
    'limitations': ['prebuilt shared-store x86 virtio/llvmpipe fixture; fresh-ISO desktop integration pending', 'ARM evaluated only; no physical hardware or Internet reachability qualification', 'Welcome does not implement sync, package installation, display configuration or privileged fixes'],
}, indent=2) + '\n')
password = ''
machine.shutdown()
