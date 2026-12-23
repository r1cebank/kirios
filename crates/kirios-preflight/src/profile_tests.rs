use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicU64, Ordering};

static FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let name = format!(
            "kirios-profile-test-{}-{}",
            std::process::id(),
            FIXTURE_ID.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("src")).unwrap();
        Self(path)
    }
    fn src(&self) -> PathBuf {
        self.0.join("src")
    }
    fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.src().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    }
    fn manifest(&self, value: serde_json::Value) {
        self.write(MANIFEST, value.to_string().as_bytes());
    }
    fn problems(&self) -> Vec<Problem> {
        match validate(&self.src(), None, None) {
            Ok(_) => Vec::new(),
            Err(problems) => problems,
        }
    }
    fn codes(&self) -> Vec<&'static str> {
        self.problems().into_iter().map(|p| p.code).collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn good() -> Fixture {
    let fixture = Fixture::new();
    fixture.write("files/nvim/init.lua", b"vim.o.number = true\n");
    fixture.write("files/gitconfig", b"[core]\n\teditor = nvim\n");
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1,
        "name": "personal",
        "packages": ["ripgrep", "jq"],
        "files": [
            {"source": "files/nvim/init.lua", "target": ".config/nvim/init.lua"},
            {"source": "files/gitconfig", "target": ".config/git/config"}
        ]
    }));
    fixture
}

fn with_file(source: &str, target: &str) -> Fixture {
    let fixture = Fixture::new();
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "p", "packages": [],
        "files": [{"source": source, "target": target}]
    }));
    fixture
}

#[test]
fn catalogue_is_consistent() {
    let catalogue = catalogue();
    assert_eq!(catalogue.schema_version, 1);
    for (name, attribute) in &catalogue.packages {
        assert!(valid_name(name) && !attribute.is_empty());
    }
    for root in catalogue.file_roots.iter().chain(&catalogue.reserved) {
        assert!(valid_path(root.trim_end_matches('/')), "{root}");
    }
    // No allowed root may sit inside a reserved one.
    for root in &catalogue.file_roots {
        assert!(target_allowed(&format!("{root}x"), &catalogue).is_ok() || !root.ends_with('/'));
    }
}

#[test]
fn valid_profile_is_normalized_and_deterministic() {
    let fixture = good();
    let first = validate(&fixture.src(), None, None).ok().unwrap().profile;
    assert_eq!(first.packages, ["jq", "ripgrep"]);
    assert_eq!(first.files[0].target, ".config/git/config");
    assert_eq!(first.files[1].bytes, 20);
    assert_eq!(first.revision, None);
    let again = validate(&fixture.src(), Some("0123abc"), None)
        .ok()
        .unwrap()
        .profile;
    assert_eq!(first.content_sha256, again.content_sha256);
    assert_eq!(again.revision.as_deref(), Some("0123abc"));
    // Reordering the manifest does not change the identity.
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "personal", "packages": ["jq", "ripgrep"],
        "files": [
            {"source": "files/gitconfig", "target": ".config/git/config"},
            {"source": "files/nvim/init.lua", "target": ".config/nvim/init.lua"}
        ]
    }));
    let reordered = validate(&fixture.src(), None, None).ok().unwrap().profile;
    assert_eq!(first.content_sha256, reordered.content_sha256);
    // Changing one byte does.
    fixture.write("files/gitconfig", b"[core]\n\teditor = hx\n");
    let changed = validate(&fixture.src(), None, None).ok().unwrap().profile;
    assert_ne!(first.content_sha256, changed.content_sha256);
}

#[test]
fn stage_writes_content_addressed_copies_once() {
    let fixture = good();
    let validated = validate(&fixture.src(), Some("deadbeef"), None)
        .ok()
        .unwrap();
    let destination = fixture.0.join("stage");
    stage(&validated, &destination).unwrap();
    let manifest: Staged =
        serde_json::from_slice(&fs::read(destination.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest, validated.profile);
    for file in &manifest.files {
        let bytes = fs::read(destination.join("files").join(&file.sha256)).unwrap();
        assert_eq!(sha(&bytes), file.sha256);
        let mode = fs::metadata(destination.join("files").join(&file.sha256))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o644);
    }
    let entries = fs::read_dir(&fixture.0).unwrap().count();
    assert_eq!(entries, 2, "no staging directory is left behind");
    // An existing destination is refused and left unchanged.
    let error = stage(&validated, &destination).unwrap_err();
    assert_eq!(error.code, "E_PROFILE_DESTINATION");
    assert!(stage(&validated, &fixture.0.join("missing/stage")).is_err());
}

#[test]
fn identical_content_is_stored_once() {
    let fixture = Fixture::new();
    fixture.write("a", b"same\n");
    fixture.write("b", b"same\n");
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "p", "packages": [],
        "files": [
            {"source": "a", "target": ".config/tmux/a.conf"},
            {"source": "b", "target": ".config/tmux/b.conf"}
        ]
    }));
    let validated = validate(&fixture.src(), None, None).ok().unwrap();
    let destination = fixture.0.join("stage");
    stage(&validated, &destination).unwrap();
    assert_eq!(fs::read_dir(destination.join("files")).unwrap().count(), 1);
}

#[test]
fn manifest_problems_are_typed() {
    let fixture = Fixture::new();
    assert_eq!(fixture.codes(), ["E_PROFILE_MANIFEST_MISSING"]);
    fixture.write(MANIFEST, b"{not json");
    assert_eq!(fixture.codes(), ["E_PROFILE_MANIFEST_INVALID"]);
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "p", "packages": [], "files": [], "nix": "import ./x.nix"
    }));
    assert_eq!(fixture.codes(), ["E_PROFILE_MANIFEST_INVALID"]);
    fixture.manifest(
        serde_json::json!({"schemaVersion": 2, "name": "p", "packages": [], "files": []}),
    );
    assert_eq!(fixture.codes(), ["E_PROFILE_SCHEMA_UNSUPPORTED"]);
    fixture.manifest(
        serde_json::json!({"schemaVersion": 1, "name": "Bad Name", "packages": [], "files": []}),
    );
    assert_eq!(fixture.codes(), ["E_PROFILE_NAME_INVALID"]);
    fixture.write(MANIFEST, &vec![b' '; 70 * 1024]);
    assert_eq!(fixture.codes(), ["E_PROFILE_TOO_LARGE"]);
}

#[test]
fn manifest_symlink_is_refused() {
    let fixture = good();
    let real = fixture.0.join("real.json");
    fs::rename(fixture.src().join(MANIFEST), &real).unwrap();
    symlink(&real, fixture.src().join(MANIFEST)).unwrap();
    assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_UNSAFE"]);
    assert_eq!(
        validate(&fixture.0.join("absent"), None, None)
            .err()
            .unwrap()[0]
            .code,
        "E_PROFILE_SOURCE_UNSAFE"
    );
}

#[test]
fn packages_must_be_catalogued_and_unique() {
    let fixture = Fixture::new();
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "p",
        "packages": ["jq", "curl-with-hooks", "jq", "../jq"], "files": []
    }));
    assert_eq!(
        fixture.problems(),
        [
            problem("E_PROFILE_PACKAGE_UNKNOWN", "packages", Some(1)),
            problem("E_PROFILE_PACKAGE_DUPLICATE", "packages", Some(2)),
            problem("E_PROFILE_PACKAGE_UNKNOWN", "packages", Some(3)),
        ]
    );
    let many: Vec<String> = (0..65).map(|i| format!("p{i}")).collect();
    fixture.manifest(
        serde_json::json!({"schemaVersion": 1, "name": "p", "packages": many, "files": []}),
    );
    assert!(fixture.codes().contains(&"E_PROFILE_TOO_MANY"));
}

#[test]
fn hostile_paths_are_refused() {
    for source in [
        "/etc/passwd",
        "../outside",
        "a/../../b",
        "./a",
        "a//b",
        ".git/hooks/post-checkout",
        "a\nb",
        "",
        "é",
    ] {
        let fixture = with_file(source, ".config/nvim/init.lua");
        assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_PATH"], "{source:?}");
    }
    for target in [
        "/home/x/.config/nvim/a",
        "../.bashrc",
        ".config/nvim/../../.bashrc",
        ".config/nvim/.git/x",
        ".config/nvim/",
    ] {
        let fixture = with_file("a", target);
        fixture.write("a", b"x");
        assert_eq!(fixture.codes(), ["E_PROFILE_TARGET_PATH"], "{target:?}");
    }
}

#[test]
fn targets_must_be_allowed_and_not_reserved() {
    for (target, code) in [
        (".bashrc", "E_PROFILE_TARGET_NOT_ALLOWED"),
        (".config/nvim", "E_PROFILE_TARGET_NOT_ALLOWED"),
        (".local/bin/tool", "E_PROFILE_TARGET_NOT_ALLOWED"),
        (".config/starship.toml.d/x", "E_PROFILE_TARGET_NOT_ALLOWED"),
        (
            ".config/kirios/preferences.json",
            "E_PROFILE_TARGET_RESERVED",
        ),
        (
            ".local/share/kirios/tasks.jsonl",
            "E_PROFILE_TARGET_RESERVED",
        ),
        (".config/hypr/hyprland.conf", "E_PROFILE_TARGET_RESERVED"),
        (".config/foot/foot.ini", "E_PROFILE_TARGET_RESERVED"),
        (
            ".config/systemd/user/evil.service",
            "E_PROFILE_TARGET_RESERVED",
        ),
        (".ssh/authorized_keys", "E_PROFILE_TARGET_RESERVED"),
        (".ssh", "E_PROFILE_TARGET_RESERVED"),
    ] {
        let fixture = with_file("a", target);
        fixture.write("a", b"x");
        assert_eq!(fixture.codes(), [code], "{target}");
    }
    let fixture = with_file("a", ".config/starship.toml");
    fixture.write("a", b"x");
    assert!(fixture.codes().is_empty());
}

#[test]
fn duplicate_and_nested_targets_are_refused() {
    let fixture = Fixture::new();
    fixture.write("a", b"a");
    fixture.write("b", b"b");
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "p", "packages": [],
        "files": [
            {"source": "a", "target": ".config/nvim/lua"},
            {"source": "b", "target": ".config/nvim/lua"},
            {"source": "b", "target": ".config/nvim/lua/x.lua"}
        ]
    }));
    assert_eq!(
        fixture.problems(),
        [
            problem("E_PROFILE_TARGET_DUPLICATE", "files", Some(1)),
            problem("E_PROFILE_TARGET_NESTED", "files", Some(2)),
        ]
    );
}

#[test]
fn unsafe_source_files_are_refused() {
    let fixture = with_file("dir/a", ".config/nvim/a");
    assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_MISSING"]);

    // Symlinked final component and symlinked directory.
    fixture.write("real", b"x");
    fs::create_dir_all(fixture.src().join("dir")).unwrap();
    symlink(fixture.src().join("real"), fixture.src().join("dir/a")).unwrap();
    assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_UNSAFE"]);
    fs::remove_file(fixture.src().join("dir/a")).unwrap();
    fs::remove_dir(fixture.src().join("dir")).unwrap();
    fs::create_dir(fixture.0.join("elsewhere")).unwrap();
    fs::write(fixture.0.join("elsewhere/a"), b"x").unwrap();
    symlink(fixture.0.join("elsewhere"), fixture.src().join("dir")).unwrap();
    assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_UNSAFE"]);
    fs::remove_file(fixture.src().join("dir")).unwrap();

    // A directory where a file is expected.
    fs::create_dir_all(fixture.src().join("dir/a")).unwrap();
    assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_UNSAFE"]);
    fs::remove_dir(fixture.src().join("dir/a")).unwrap();

    // A FIFO must not block or be read.
    let fifo = CString::new(fixture.src().join("dir/a").to_str().unwrap()).unwrap();
    // SAFETY: a valid NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
    assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_UNSAFE"]);
    fs::remove_file(fixture.src().join("dir/a")).unwrap();

    // Hard links.
    fixture.write("dir/a", b"x");
    fs::hard_link(fixture.src().join("dir/a"), fixture.0.join("second")).unwrap();
    assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_UNSAFE"]);
    fs::remove_file(fixture.0.join("second")).unwrap();
    assert!(fixture.codes().is_empty());

    // Executable and setgid files. Build sandboxes may refuse or clear the
    // setgid bit; that case is checked only where the bit can be set.
    let file = fixture.src().join("dir/a");
    for mode in [0o755, 0o644 | 0o2000, 0o744] {
        if fs::set_permissions(&file, fs::Permissions::from_mode(mode)).is_err()
            || fs::metadata(&file).unwrap().permissions().mode() & 0o7777 != mode
        {
            assert_eq!(mode, 0o644 | 0o2000, "only setgid may be unavailable");
            continue;
        }
        assert_eq!(fixture.codes(), ["E_PROFILE_SOURCE_EXECUTABLE"], "{mode:o}");
    }
}

#[test]
fn size_limits_and_secret_guard() {
    let fixture = with_file("a", ".config/nvim/a");
    fixture.write("a", &vec![b'x'; 256 * 1024 + 1]);
    assert_eq!(fixture.codes(), ["E_PROFILE_TOO_LARGE"]);
    // Assembled at run time so this source file carries no key header itself.
    let dashes = "-".repeat(5);
    for kind in [
        "OPENSSH PRIVATE KEY",
        "RSA PRIVATE KEY",
        "PRIVATE KEY",
        "PGP PRIVATE KEY BLOCK",
    ] {
        let header = format!("{dashes}BEGIN {kind}{dashes}");
        fixture.write("a", format!("x\n{header}\nabc\n").as_bytes());
        assert_eq!(fixture.codes(), ["E_PROFILE_SECRET"], "{header}");
    }
    // Nine 250 KiB files exceed the 2 MiB total.
    let files: Vec<serde_json::Value> = (0..9)
        .map(|i| {
            fixture.write(&format!("big{i}"), &vec![b'a' + i as u8; 250 * 1024]);
            serde_json::json!({"source": format!("big{i}"), "target": format!(".config/nvim/big{i}")})
        })
        .collect();
    fixture.manifest(
        serde_json::json!({"schemaVersion": 1, "name": "p", "packages": [], "files": files}),
    );
    assert_eq!(
        fixture.problems(),
        [problem("E_PROFILE_TOO_LARGE", "files", None)]
    );
}

#[test]
fn nothing_outside_the_manifest_is_read() {
    let fixture = good();
    fixture.write("default.nix", b"throw \"never evaluated\"");
    fixture.write("hooks/post-merge", b"#!/bin/sh\nrm -rf ~\n");
    fs::set_permissions(
        fixture.src().join("hooks/post-merge"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    symlink("/etc/shadow", fixture.src().join("dangling")).unwrap();
    let validated = validate(&fixture.src(), None, None).ok().unwrap();
    assert_eq!(validated.contents.len(), 2);
}

#[test]
fn binding_status_is_strict() {
    let fixture = Fixture::new();
    let user = current_user().unwrap();
    assert!(!status(&fixture.0).unwrap().bound);
    let binding = Binding {
        schema_version: 1,
        user: user.clone(),
        name: "personal".into(),
        content_sha256: "a".repeat(64),
        revision: Some("0123abc".into()),
        private_revision: None,
        host: None,
        packages: vec!["jq".into()],
        excluded_packages: Vec::new(),
        targets: vec![".config/git/config".into()],
    };
    let path = fixture.0.join(format!("{user}.json"));
    fs::write(&path, serde_json::to_vec(&binding).unwrap()).unwrap();
    assert_eq!(status(&fixture.0).unwrap().binding, Some(binding.clone()));
    let mut other = binding.clone();
    other.user = "someone_else".into();
    fs::write(&path, serde_json::to_vec(&other).unwrap()).unwrap();
    assert_eq!(status(&fixture.0).unwrap_err().code, "E_PROFILE_BINDING");
    fs::write(&path, b"{\"schemaVersion\":1}").unwrap();
    assert_eq!(status(&fixture.0).unwrap_err().code, "E_PROFILE_BINDING");
}

#[test]
fn command_arguments_are_strict() {
    let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for bad in [
        &["check"][..],
        &["stage", "a"],
        &["stage", "a", "b", "--revision", "NOT-HEX"],
        &["apply", "a"],
        &["check", "a", "b"],
        &["check", "a", "--revision", "deadbeef"],
        &["check", "a", "--host"],
        &["check", "a", "--host", "Not A Host"],
        &["check", "a", "--host", "x", "--host", "y"],
        &["check", "--force"],
        &["status", "--host", "x"],
    ] {
        assert_eq!(
            command(&args(bad)).err().unwrap().code,
            "E_ARGUMENTS",
            "{bad:?}"
        );
    }
}

fn hosts_fixture() -> Fixture {
    let fixture = good();
    fixture.write("vm.lua", b"vim.o.number = false\n");
    fixture.write("star.toml", b"add_newline = false\n");
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "personal", "packages": ["ripgrep", "jq"],
        "files": [
            {"source": "files/nvim/init.lua", "target": ".config/nvim/init.lua"},
            {"source": "files/gitconfig", "target": ".config/git/config"}
        ],
        "hosts": [
            {"name": "desk", "packages": ["btop", "jq"], "files": [
                {"source": "vm.lua", "target": ".config/nvim/init.lua"},
                {"source": "star.toml", "target": ".config/starship.toml"}
            ]},
            {"name": "laptop", "packages": ["tree"]}
        ]
    }));
    fixture
}

#[test]
fn a_host_adds_to_and_replaces_the_common_part() {
    let fixture = hosts_fixture();
    let on = |host| validate(&fixture.src(), None, Some(host)).ok().unwrap();
    let desk = on("desk");
    assert_eq!(desk.profile.packages, ["btop", "jq", "ripgrep"]);
    let hashes: Vec<_> = desk
        .profile
        .files
        .iter()
        .map(|f| (f.target.as_str(), f.sha256.clone()))
        .collect();
    assert_eq!(
        hashes,
        [
            (".config/git/config", sha(b"[core]\n\teditor = nvim\n")),
            (".config/nvim/init.lua", sha(b"vim.o.number = false\n")),
            (".config/starship.toml", sha(b"add_newline = false\n")),
        ]
    );
    assert_eq!(desk.profile.host.as_deref(), Some("desk"));
    // Only what this host uses is staged.
    assert_eq!(desk.contents.len(), 3);
    assert!(!desk.contents.contains_key(&sha(b"vim.o.number = true\n")));

    let laptop = on("laptop");
    assert_eq!(laptop.profile.packages, ["jq", "ripgrep", "tree"]);
    assert_eq!(laptop.contents.len(), 2);
    // A host that is not named gets the common part, and the stage still says
    // which machine it is for.
    let other = on("other");
    assert_eq!(other.profile.packages, ["jq", "ripgrep"]);
    assert_eq!(other.profile.host.as_deref(), Some("other"));
    // The same content has the same identity with or without a host list.
    let plain = validate(&good().src(), None, Some("other")).ok().unwrap();
    assert_eq!(plain.profile.host, None);
    assert_eq!(plain.profile.content_sha256, other.profile.content_sha256);
    let unknown = validate(&fixture.src(), None, None).err().unwrap();
    assert_eq!(unknown[0].code, "E_PROFILE_HOST_UNKNOWN");
}

#[test]
fn every_host_is_validated_on_every_machine() {
    let fixture = good();
    let entry = |target: &str| serde_json::json!({"source": "files/gitconfig", "target": target});
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "personal", "packages": [],
        "files": [entry(".config/nvim/lua")],
        "hosts": [
            {"name": "desk"},
            {"name": "Bad_Name"},
            {"name": "desk"},
            {"name": "laptop", "packages": ["bash"], "files": [
                entry(".config/nvim/lua/x"), entry(".ssh/config"),
                {"source": "absent", "target": ".config/bat/config"}
            ]}
        ]
    }));
    let found: Vec<_> = fixture
        .problems()
        .into_iter()
        .map(|p| (p.code, p.host, p.field, p.entry))
        .collect();
    assert_eq!(
        found,
        [
            ("E_PROFILE_HOST_INVALID", None, "hosts", Some(1)),
            ("E_PROFILE_HOST_DUPLICATE", None, "hosts", Some(2)),
            ("E_PROFILE_PACKAGE_UNKNOWN", Some(3), "packages", Some(0)),
            ("E_PROFILE_TARGET_NESTED", Some(3), "files", Some(0)),
            ("E_PROFILE_TARGET_RESERVED", Some(3), "files", Some(1)),
            ("E_PROFILE_SOURCE_MISSING", Some(3), "files", Some(2)),
        ]
    );
    let many: Vec<_> = (0..17)
        .map(|n| serde_json::json!({"name": format!("h{n}")}))
        .collect();
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "p", "packages": [], "files": [], "hosts": many
    }));
    assert_eq!(fixture.codes(), ["E_PROFILE_TOO_MANY"]);
    fixture.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "p", "packages": [], "files": [],
        "hosts": [{"name": "desk", "command": "id"}]
    }));
    assert_eq!(fixture.codes(), ["E_PROFILE_MANIFEST_INVALID"]);
}

#[test]
fn host_names_are_conservative() {
    for host in ["a", "kirios-vm", "0x"] {
        assert!(valid_host(host), "{host}");
    }
    let long = "a".repeat(64);
    for host in ["", "-a", "a-", "A", "a.b", "a_b", "a b", "é", &long] {
        assert!(!valid_host(host), "{host}");
    }
}

#[test]
fn a_private_layer_wins_and_combined_limits_hold() {
    let shared = hosts_fixture();
    let private = Fixture::new();
    private.write("git", b"[user]\n\tname = Me\n");
    let manifest = |target: &str| {
        serde_json::json!({
            "schemaVersion": 1, "name": "private", "packages": ["tree"],
            "files": [{"source": "git", "target": target}]
        })
    };
    let layer = |fixture: &Fixture, name, revision| {
        let root = open_root(&fixture.src()).unwrap();
        read_layer(&root, name, Some(revision)).ok().unwrap()
    };
    let combine = || {
        let layers = [
            layer(&shared, LayerName::Shared, "aaaaaaa"),
            layer(&private, LayerName::Private, "bbbbbbb"),
        ];
        compose(&layers, Some("desk"))
    };
    private.manifest(manifest(".config/git/config"));
    let both = combine().ok().unwrap();
    assert_eq!(both.profile.name, "personal");
    assert_eq!(both.profile.packages, ["btop", "jq", "ripgrep", "tree"]);
    assert_eq!(both.origins[".config/git/config"], LayerName::Private);
    assert_eq!(both.origins[".config/starship.toml"], LayerName::Shared);
    assert_eq!(both.profile.files[0].sha256, sha(b"[user]\n\tname = Me\n"));
    assert_eq!(both.profile.revision.as_deref(), Some("aaaaaaa"));
    assert_eq!(both.profile.private_revision.as_deref(), Some("bbbbbbb"));
    let destination = shared.0.join("stage");
    stage(&both, &destination).unwrap();
    assert_eq!(fs::metadata(&destination).unwrap().mode() & 0o777, 0o700);

    private.manifest(manifest(".config/nvim/init.lua/x"));
    let problems = combine().err().unwrap();
    assert_eq!(
        (problems[0].code, problems[0].layer),
        ("E_PROFILE_TARGET_NESTED", Some(LayerName::Private))
    );
    let files: Vec<_> = (0..62)
        .map(|n| serde_json::json!({"source": "git", "target": format!(".config/bat/{n}")}))
        .collect();
    private.manifest(serde_json::json!({
        "schemaVersion": 1, "name": "private", "packages": [], "files": files
    }));
    assert_eq!(combine().err().unwrap()[0].code, "E_PROFILE_TOO_MANY");
}

#[test]
fn secrets_must_be_encrypted_and_stay_out_of_the_stage() {
    let fixture = good();
    let armored = b"-----BEGIN AGE ENCRYPTED FILE-----\nx\n";
    fixture.write("a.age", b"age-encryption.org/v1\nx");
    fixture.write("b.age", armored);
    fixture.write("plain", b"token\n");
    // Built here so that no source file holds a key marker.
    let key = format!("AGE-SECRET-{}-1X\n", "KEY");
    fixture.write("key", key.as_bytes());
    let manifest = |secrets: serde_json::Value| {
        serde_json::json!({
            "schemaVersion": 1, "name": "p", "packages": [], "files": [], "secrets": secrets,
            "hosts": [{"name": "desk", "secrets": [{"name": "token", "source": "b.age"}]}]
        })
    };
    fixture.manifest(manifest(serde_json::json!([
        {"name": "token", "source": "a.age"}, {"name": "other", "source": "a.age"}
    ])));
    let on = |host| validate(&fixture.src(), None, Some(host)).ok().unwrap();
    let desk = on("desk");
    assert_eq!(desk.secret_names(), ["other", "token"]);
    assert_eq!(desk.secrets[1].encrypted, armored);
    assert_eq!(
        on("laptop").secrets[1].encrypted,
        b"age-encryption.org/v1\nx"
    );
    assert!(desk.contents.is_empty() && desk.profile.files.is_empty());
    let destination = fixture.0.join("stage");
    stage(&desk, &destination).unwrap();
    let staged = fs::read_to_string(destination.join("manifest.json")).unwrap();
    assert!(!staged.contains("token"));
    assert_eq!(fs::read_dir(destination.join("files")).unwrap().count(), 0);

    fixture.manifest(manifest(serde_json::json!([
        {"name": "one", "source": "plain"},
        {"name": "../one", "source": "a.age"},
        {"name": "two", "source": "a.age"},
        {"name": "two", "source": "a.age"},
        {"name": "three", "source": "../a.age"},
        {"name": "four", "source": "absent.age"}
    ])));
    let found: Vec<_> = fixture
        .problems()
        .into_iter()
        .map(|p| (p.code, p.field, p.entry.unwrap()))
        .collect();
    assert_eq!(
        found,
        [
            ("E_PROFILE_SECRET_PLAINTEXT", "secrets", 0),
            ("E_PROFILE_SECRET_NAME", "secrets", 1),
            ("E_PROFILE_SECRET_DUPLICATE", "secrets", 3),
            ("E_PROFILE_SOURCE_PATH", "secrets", 4),
            ("E_PROFILE_SOURCE_MISSING", "secrets", 5),
        ]
    );
    let leaked = with_file("key", ".config/bat/config");
    leaked.write("key", key.as_bytes());
    assert_eq!(leaked.codes(), ["E_PROFILE_SECRET"]);
}
