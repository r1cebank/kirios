use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn invalid_json_arguments_have_one_envelope_and_no_leaked_input() {
    for binary in [
        env!("CARGO_BIN_EXE_kirictl"),
        env!("CARGO_BIN_EXE_kirios-setup"),
    ] {
        let result = Command::new(binary)
            .args(["--json", "--password", "synthetic-credential-canary"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stderr.is_empty());
        let output = String::from_utf8(result.stdout).unwrap();
        assert_eq!(output.lines().count(), 1);
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["ok"], false);
        assert_eq!(value["error"]["code"], "E_ARGUMENTS");
        assert!(!output.contains("synthetic-credential-canary"));
    }
}

#[test]
fn future_commands_are_rejected_and_help_is_successful() {
    let result = Command::new(env!("CARGO_BIN_EXE_kirictl"))
        .args(["apply", "--json"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    let result = Command::new(env!("CARGO_BIN_EXE_kirictl"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(result.stderr.is_empty());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("hardware probe")
    );
}

#[test]
fn setup_quits_and_refuses_network_credentials_without_a_terminal() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kirios-setup"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"2\nq\n").unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("Kiri Setup")
    );
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("requires an interactive terminal")
    );
}

#[test]
fn setup_only_advertises_packaged_write_capabilities() {
    let result = Command::new(env!("CARGO_BIN_EXE_kirios-setup"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(result.stderr.is_empty());
    let help = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
        help.contains("--format-vm-plan"),
        option_env!("KIRIOS_DISKO_FORMAT").is_some()
    );
    assert_eq!(
        help.contains("--install-vm-plan"),
        option_env!("KIRIOS_VM_INSTALL").is_some()
    );
    assert!(help.contains("--review-plan"));
}

#[test]
fn plan_errors_are_typed_bounded_and_do_not_echo_input() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/install-plan");
    for name in [
        "invalid-password.json",
        "invalid-source-url.json",
        "invalid-duplicate.json",
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_kirios-setup"))
            .arg("--validate-plan")
            .arg(root.join(name))
            .arg("--json")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(8));
        assert!(result.stderr.is_empty());
        let output = String::from_utf8(result.stdout).unwrap();
        assert_eq!(output.lines().count(), 1);
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["error"]["code"], "E_PLAN_INVALID");
        assert!(!output.contains("synthetic-secret-canary"));
        assert!(!output.contains("example.invalid"));
        assert!(!output.contains(root.to_str().unwrap()));
    }
}

#[test]
fn plan_review_requires_a_terminal_and_has_no_yes_or_token_input() {
    let binary = env!("CARGO_BIN_EXE_kirios-setup");
    let result = Command::new(binary)
        .args(["--review-plan", "ignored-path"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(7));
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("interactive terminal")
    );
    for args in [
        vec!["--validate-plan", "--json"],
        vec!["--review-plan", "ignored-path", "--yes", "--json"],
        vec![
            "--validate-plan",
            "ignored-path",
            "--token",
            "canary",
            "--json",
        ],
    ] {
        let result = Command::new(binary).args(args).output().unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stderr.is_empty());
        let value: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["error"]["code"], "E_ARGUMENTS");
    }
}

#[test]
fn vm_format_has_no_nonterminal_or_argument_bypass() {
    let result = Command::new(env!("CARGO_BIN_EXE_kirios-setup"))
        .args(["--format-vm-plan", "ignored-path"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(7));
    assert!(result.stdout.is_empty());
    for args in [
        vec!["--format-vm-plan", "--json"],
        vec!["--format-vm-plan", "ignored", "--yes", "--json"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_kirios-setup"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stderr.is_empty());
    }
    let result = Command::new(env!("CARGO_BIN_EXE_kirios-vm-format"))
        .args(["--command", "synthetic-secret-canary"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(
        !String::from_utf8(result.stderr)
            .unwrap()
            .contains("synthetic-secret-canary")
    );
}

#[test]
fn vm_install_has_no_nonterminal_yes_or_arbitrary_command_bypass() {
    let setup = env!("CARGO_BIN_EXE_kirios-setup");
    assert_eq!(
        Command::new(setup)
            .args(["--install-vm-plan", "ignored"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(7)
    );
    let result = Command::new(setup)
        .args(["--install-vm-plan", "ignored", "--yes", "--json"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stderr.is_empty());
    let result = Command::new(env!("CARGO_BIN_EXE_kirios-vm-install"))
        .args(["--command", "private-canary"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("private-canary"));
}

#[test]
fn preferences_cli_preview_persistence_fallback_and_errors_are_typed() {
    let path = std::env::temp_dir().join(format!("kirios-cli-prefs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir(&path).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kirictl"))
            .env("XDG_CONFIG_HOME", &path)
            .args(args)
            .output()
            .unwrap()
    };
    let decode = |result: std::process::Output, status: i32| {
        assert_eq!(result.status.code(), Some(status));
        assert!(result.stderr.is_empty());
        let text = String::from_utf8(result.stdout).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(!text.contains("synthetic-secret-canary"));
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    };
    let value = decode(run(&["preferences", "get", "--json"]), 0);
    assert_eq!(value["data"]["source"], "defaults-missing");
    assert!(!path.join("kirios").exists());
    let value = decode(
        run(&[
            "preferences",
            "set",
            "accent",
            "teal",
            "--dry-run",
            "--json",
        ]),
        0,
    );
    assert_eq!(value["data"]["dryRun"], true);
    assert!(!path.join("kirios").exists());
    let value = decode(run(&["preferences", "set", "accent", "teal", "--json"]), 0);
    assert_eq!(value["data"]["dryRun"], false);
    assert_eq!(value["data"]["preferences"]["accent"], "teal");
    let bytes = std::fs::read(path.join("kirios/preferences.json")).unwrap();
    decode(run(&["preferences", "init", "--json"]), 0);
    assert_eq!(
        std::fs::read(path.join("kirios/preferences.json")).unwrap(),
        bytes
    );
    let value = decode(
        run(&[
            "preferences",
            "set",
            "command",
            "synthetic-secret-canary",
            "--json",
        ]),
        2,
    );
    assert_eq!(value["error"]["code"], "E_ARGUMENTS");
    std::fs::write(
        path.join("kirios/preferences.json"),
        b"synthetic-secret-canary",
    )
    .unwrap();
    let value = decode(run(&["preferences", "get", "--json"]), 0);
    assert_eq!(value["data"]["source"], "defaults-invalid");
    assert!(!value["warnings"].as_array().unwrap().is_empty());
    let value = decode(run(&["preferences", "set", "accent", "teal", "--json"]), 5);
    assert_eq!(value["error"]["code"], "E_PREFERENCES_INVALID");
    assert_eq!(
        std::fs::read(path.join("kirios/preferences.json")).unwrap(),
        b"synthetic-secret-canary"
    );
    for args in [
        vec!["preferences", "get", "--dry-run", "--json"],
        vec!["preferences", "get", "--json", "--json"],
        vec!["preferences", "set", "accent", "teal", "extra", "--json"],
    ] {
        decode(run(&args), 2);
    }
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn local_diagnostics_reject_fixes_and_return_one_redacted_envelope() {
    let binary = env!("CARGO_BIN_EXE_kirictl");
    for command in ["status", "doctor"] {
        for suffix in [
            vec!["--json", "--fix"],
            vec!["--json", "--json"],
            vec!["--json", "synthetic-secret-canary"],
        ] {
            let result = Command::new(binary)
                .arg(command)
                .args(suffix)
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(2));
            assert!(result.stderr.is_empty());
            assert_eq!(String::from_utf8_lossy(&result.stdout).lines().count(), 1);
            assert!(!String::from_utf8_lossy(&result.stdout).contains("synthetic-secret-canary"));
        }
        let result = Command::new(binary)
            .args([command, "--json"])
            .output()
            .unwrap();
        assert!(result.stderr.is_empty());
        let value: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        if cfg!(target_os = "linux") {
            assert!(result.status.success());
            assert_eq!(value["ok"], true);
            assert!(!value["data"].is_null());
            if command == "doctor" {
                assert_eq!(value["data"]["checks"].as_array().unwrap().len(), 7);
            }
        } else {
            assert_eq!(result.status.code(), Some(3));
            assert_eq!(value["error"]["code"], "E_UNSUPPORTED");
        }
    }
}

#[test]
fn welcome_cli_dry_run_and_receipt_are_separate_from_preferences() {
    let directory = std::env::temp_dir().join(format!("kirios-welcome-cli-{}", std::process::id()));
    std::fs::create_dir(&directory).unwrap();
    let run = |args: &[&str], status| {
        let result = Command::new(env!("CARGO_BIN_EXE_kirictl"))
            .env("XDG_STATE_HOME", directory.join("state"))
            .env("XDG_CONFIG_HOME", directory.join("config"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(status));
        assert!(result.stderr.is_empty());
        assert_eq!(String::from_utf8_lossy(&result.stdout).lines().count(), 1);
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()
    };
    assert_eq!(
        run(&["welcome", "get", "--json"], 0)["data"]["pending"],
        true
    );
    assert_eq!(
        run(
            &["welcome", "dismiss", "completed", "--dry-run", "--json"],
            0
        )["data"]["changed"],
        true
    );
    assert!(!directory.join("state").exists());
    assert_eq!(
        run(&["welcome", "dismiss", "skipped", "--json"], 0)["data"]["dismissal"],
        "skipped"
    );
    let bytes = std::fs::read(directory.join("state/kirios/welcome.json")).unwrap();
    assert_eq!(
        run(&["welcome", "dismiss", "completed", "--json"], 0)["data"]["changed"],
        false
    );
    assert_eq!(
        std::fs::read(directory.join("state/kirios/welcome.json")).unwrap(),
        bytes
    );
    assert!(!directory.join("config").exists());
    std::fs::write(
        directory.join("state/kirios/welcome.json"),
        b"synthetic-secret-canary",
    )
    .unwrap();
    assert_eq!(
        run(&["welcome", "get", "--json"], 0)["data"]["source"],
        "invalid"
    );
    let error = run(&["welcome", "dismiss", "completed", "--json"], 5);
    assert!(!error.to_string().contains("synthetic-secret-canary"));
    run(
        &["welcome", "dismiss", "synthetic-secret-canary", "--json"],
        2,
    );
    assert_eq!(
        std::fs::read(directory.join("state/kirios/welcome.json")).unwrap(),
        b"synthetic-secret-canary"
    );
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn tasks_cli_round_trip_preview_and_errors_are_typed() {
    let path = std::env::temp_dir().join(format!("kirios-cli-tasks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir(&path).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kirictl"))
            .env("XDG_DATA_HOME", &path)
            .args(args)
            .output()
            .unwrap()
    };
    let decode = |result: std::process::Output, status: i32| {
        assert_eq!(result.status.code(), Some(status));
        assert!(result.stderr.is_empty());
        let text = String::from_utf8(result.stdout).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(!text.contains("synthetic-secret-canary"));
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    };
    let value = decode(run(&["tasks", "list", "--json"]), 0);
    assert_eq!(value["data"]["source"], "missing");
    assert_eq!(value["data"]["tasks"].as_array().unwrap().len(), 0);
    let value = decode(
        run(&["tasks", "add", "Send stems", "--dry-run", "--json"]),
        0,
    );
    assert_eq!(value["data"]["dryRun"], true);
    assert!(!path.join("kirios").exists());

    let value = decode(
        run(&[
            "tasks",
            "add",
            "Send stems",
            "--due",
            "2026-11-17T12:00",
            "--json",
        ]),
        0,
    );
    assert_eq!(value["data"]["source"], "user");
    let id = value["data"]["tasks"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(value["data"]["tasks"][0]["due"], "2026-11-17T12:00");
    let value = decode(run(&["tasks", "done", &id, "--json"]), 0);
    assert_eq!(value["data"]["tasks"][0]["done"], true);
    assert_eq!(value["data"]["changed"], true);
    let value = decode(run(&["tasks", "done", &id, "--json"]), 0);
    assert_eq!(value["data"]["changed"], false);
    let value = decode(run(&["tasks", "list", "--json"]), 0);
    assert_eq!(value["data"]["tasks"][0]["title"], "Send stems");

    // Shell-like and invalid input is data or a typed refusal, never echoed.
    let value = decode(
        run(&["tasks", "add", "; touch /tmp/kirios-tasks-canary", "--json"]),
        0,
    );
    assert_eq!(value["data"]["tasks"].as_array().unwrap().len(), 2);
    assert!(!std::path::Path::new("/tmp/kirios-tasks-canary").exists());
    for bad in [
        vec![
            "tasks",
            "add",
            "x",
            "--due",
            "synthetic-secret-canary",
            "--json",
        ],
        vec!["tasks", "remove", "synthetic-secret-canary", "--json"],
        vec!["tasks", "purge", "synthetic-secret-canary", "--json"],
    ] {
        let value = decode(run(&bad), 2);
        assert_eq!(value["error"]["code"], "E_ARGUMENTS");
    }
    let value = decode(run(&["tasks", "remove", "t-000000000000", "--json"]), 5);
    assert_eq!(value["error"]["code"], "E_TASKS_NOT_FOUND");

    let file = path.join("kirios/tasks.jsonl");
    let saved = std::fs::read(&file).unwrap();
    std::fs::write(&file, b"{\"schemaVersion\":9}\n").unwrap();
    let value = decode(run(&["tasks", "list", "--json"]), 0);
    assert_eq!(value["data"]["source"], "invalid");
    assert_eq!(value["warnings"].as_array().unwrap().len(), 1);
    let value = decode(run(&["tasks", "add", "x", "--json"]), 5);
    assert_eq!(value["error"]["code"], "E_TASKS_INVALID");
    assert_eq!(std::fs::read(&file).unwrap(), b"{\"schemaVersion\":9}\n");
    std::fs::write(&file, saved).unwrap();
    let value = decode(run(&["tasks", "remove", &id, "--json"]), 0);
    assert_eq!(value["data"]["tasks"].as_array().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&path);
}

#[test]
fn profile_cli_stages_fixtures_reproducibly_and_refuses_hostile_input() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/profile");
    let path = std::env::temp_dir().join(format!("kirios-cli-profile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir(&path).unwrap();
    let run = |args: &[&std::ffi::OsStr]| {
        Command::new(env!("CARGO_BIN_EXE_kirictl"))
            .env("KIRIOS_PROFILE_BINDINGS", path.join("bindings"))
            .args(args)
            .output()
            .unwrap()
    };
    let decode = |result: std::process::Output, status: i32| {
        assert_eq!(result.status.code(), Some(status));
        assert!(result.stderr.is_empty());
        let text = String::from_utf8(result.stdout).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(!text.contains("canary-path"));
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    };
    let os = |s: &str| std::ffi::OsString::from(s);

    // Committed stages are exactly what kirictl produces from the sources.
    for (name, source, host) in [
        ("personal", "personal", "any"),
        ("updated", "updated", "any"),
        ("collides", "collides", "any"),
        ("shared", "shared", "kirios-vm"),
        ("shared-arm", "shared", "kirios-arm-vm"),
    ] {
        let source = root.join(source);
        let check = decode(
            run(&[
                os("profile").as_ref(),
                os("check").as_ref(),
                source.as_os_str(),
                os("--json").as_ref(),
            ]),
            0,
        );
        assert_eq!(check["data"]["valid"], true);
        assert_eq!(check["data"]["staged"], false);
        let destination = path.join(name);
        let staged = decode(
            run(&[
                os("profile").as_ref(),
                os("stage").as_ref(),
                source.as_os_str(),
                destination.as_os_str(),
                os("--revision").as_ref(),
                os("a1b2c3d4e5f6").as_ref(),
                os("--host").as_ref(),
                os(host).as_ref(),
                os("--json").as_ref(),
            ]),
            0,
        );
        assert_eq!(staged["data"]["staged"], true);
        let committed = root.join("stages").join(name);
        assert_eq!(
            std::fs::read(destination.join("manifest.json")).unwrap(),
            std::fs::read(committed.join("manifest.json")).unwrap()
        );
        let mut produced: Vec<_> = std::fs::read_dir(destination.join("files"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        let mut expected: Vec<_> = std::fs::read_dir(committed.join("files"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        produced.sort();
        expected.sort();
        assert_eq!(produced, expected);
        for file in produced {
            assert_eq!(
                std::fs::read(destination.join("files").join(&file)).unwrap(),
                std::fs::read(committed.join("files").join(&file)).unwrap()
            );
        }
        // Staging over an existing destination is refused.
        let again = decode(
            run(&[
                os("profile").as_ref(),
                os("stage").as_ref(),
                source.as_os_str(),
                destination.as_os_str(),
                os("--json").as_ref(),
            ]),
            8,
        );
        assert_eq!(again["error"]["code"], "E_PROFILE_DESTINATION");
    }

    // A hostile source is refused with typed problems and nothing staged.
    let hostile = path.join("canary-path-hostile");
    std::fs::create_dir_all(hostile.join("files")).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", hostile.join("files/link")).unwrap();
    std::fs::write(
        hostile.join("kirios-profile.json"),
        r#"{"schemaVersion":1,"name":"p","packages":["jq","not-listed"],"files":[
            {"source":"files/link","target":".config/nvim/a"},
            {"source":"files/link","target":".config/kirios/preferences.json"},
            {"source":"../outside","target":".config/nvim/b"}]}"#,
    )
    .unwrap();
    let refused = decode(
        run(&[
            os("profile").as_ref(),
            os("stage").as_ref(),
            hostile.as_os_str(),
            path.join("never").as_os_str(),
            os("--json").as_ref(),
        ]),
        5,
    );
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["error"]["code"], "E_PROFILE_INVALID");
    assert_eq!(refused["data"]["valid"], false);
    let codes: Vec<_> = refused["data"]["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["code"].as_str().unwrap().to_owned(), p["entry"].as_u64()))
        .collect();
    assert_eq!(
        codes,
        [
            ("E_PROFILE_PACKAGE_UNKNOWN".to_owned(), Some(1)),
            ("E_PROFILE_SOURCE_UNSAFE".to_owned(), Some(0)),
            ("E_PROFILE_TARGET_RESERVED".to_owned(), Some(1)),
            ("E_PROFILE_SOURCE_PATH".to_owned(), Some(2)),
        ]
    );
    assert!(!path.join("never").exists());

    let unbound = decode(
        run(&[
            os("profile").as_ref(),
            os("status").as_ref(),
            os("--json").as_ref(),
        ]),
        0,
    );
    assert_eq!(unbound["data"]["bound"], false);
    let bad = decode(
        run(&[
            os("profile").as_ref(),
            os("apply").as_ref(),
            os("--json").as_ref(),
        ]),
        2,
    );
    assert_eq!(bad["error"]["code"], "E_ARGUMENTS");
    let _ = std::fs::remove_dir_all(&path);
}

#[test]
fn sync_cli_fetches_previews_backs_up_and_stages() {
    let path = std::env::temp_dir().join(format!("kirios-cli-sync-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let home = path.join("home");
    let remote = path.join("remote");
    std::fs::create_dir_all(home.join(".config/helix")).unwrap();
    std::fs::create_dir_all(remote.join("files")).unwrap();
    let git = |args: &[&str]| {
        let status = Command::new(option_env!("KIRIOS_GIT").unwrap_or("/usr/bin/git"))
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args(["-c", "commit.gpgSign=false"])
            .args(args)
            .current_dir(&remote)
            .env("HOME", &home)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success());
    };
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kirictl"))
            .env("HOME", &home)
            .env("XDG_STATE_HOME", path.join("state"))
            .env("KIRIOS_PROFILE_BINDINGS", path.join("bindings"))
            // Must not reach Git.
            .env("GIT_DIR", "/nonexistent")
            .env("GIT_CONFIG_GLOBAL", "/nonexistent")
            .arg("sync")
            .args(args)
            .arg("--json")
            .output()
            .unwrap()
    };
    let decode = |result: std::process::Output, status: i32| {
        let text = String::from_utf8(result.stdout).unwrap();
        assert_eq!(result.status.code(), Some(status), "{text}");
        assert!(result.stderr.is_empty());
        assert_eq!(text.lines().count(), 1);
        assert!(!text.contains("canary"));
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    };
    std::fs::write(remote.join("files/helix"), "theme = \"profile\"\n").unwrap();
    std::fs::write(
        remote.join("kirios-profile.json"),
        r#"{"schemaVersion":1,"name":"p","packages":["jq"],"files":[
            {"source":"files/helix","target":".config/helix/config.toml"}]}"#,
    )
    .unwrap();
    git(&["init", "--quiet", "--initial-branch=main", "."]);
    git(&["add", "--all"]);
    git(&["commit", "--quiet", "-m", "first"]);

    let value = decode(run(&["status"]), 0);
    assert_eq!(value["data"]["configured"], false);
    let value = decode(run(&["plan"]), 5);
    assert_eq!(value["error"]["code"], "E_SYNC_UNCONFIGURED");
    // A credential in the address is refused without being repeated.
    let credential = format!("https://{}@example.org/x", "me:canary");
    let value = decode(run(&["init", &credential]), 2);
    assert_eq!(value["error"]["code"], "E_SYNC_URL");
    for bad in [
        &["init"][..],
        &["push"],
        &["pull", "--force"],
        &["stage"],
        &["init", "/x", "--branch", "--canary"],
        &["init", "/x", "--private", "--private"],
        &["init", "--private"],
        &["pull", "--private"],
    ] {
        assert_eq!(decode(run(bad), 2)["error"]["code"], "E_ARGUMENTS");
    }

    let url = remote.to_str().unwrap();
    let value = decode(run(&["init", url, "--private"]), 5);
    assert_eq!(value["error"]["code"], "E_SYNC_UNCONFIGURED");
    let value = decode(run(&["init", url]), 0);
    assert_eq!(value["data"]["layers"][0]["branch"], "main");
    let value = decode(run(&["plan"]), 0);
    assert_eq!(value["data"]["packages"]["add"][0], "jq");
    assert_eq!(value["data"]["files"][0]["local"], "absent");

    let mine = home.join(".config/helix/config.toml");
    std::fs::write(&mine, "canary = 1\n").unwrap();
    let value = decode(run(&["pull"]), 5);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "E_SYNC_CONFLICT");
    assert_eq!(value["data"]["changed"], false);
    assert_eq!(value["data"]["plan"]["files"][0]["local"], "modified");
    let value = decode(run(&["backup", "--dry-run"]), 0);
    assert_eq!(value["data"]["changed"], false);
    let value = decode(run(&["backup"]), 0);
    let directory = std::path::PathBuf::from(value["data"]["directory"].as_str().unwrap());
    assert_eq!(
        std::fs::read(directory.join("files/.config/helix/config.toml")).unwrap(),
        std::fs::read(&mine).unwrap()
    );
    let value = decode(run(&["plan"]), 5);
    assert_eq!(value["data"]["files"][0]["backedUp"], true);

    let stage = path.join("stage");
    let value = decode(run(&["stage", stage.to_str().unwrap()]), 0);
    assert_eq!(value["data"]["staged"], true);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(stage.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest, value["data"]["profile"]);
    let status = decode(run(&["status"]), 0);
    assert_eq!(
        manifest["revision"],
        status["data"]["layers"][0]["revision"]
    );
    let value = decode(run(&["init", url, "--private"]), 0);
    assert_eq!(value["data"]["layers"][1]["layer"], "private");
    let value = decode(run(&["plan"]), 5);
    assert_eq!(value["data"]["files"][0]["layer"], "private");
    let _ = std::fs::remove_dir_all(&path);
}

#[test]
fn secrets_cli_round_trips_without_printing_plaintext() {
    // Unlocking needs memory-backed storage, which only Linux offers here.
    let memory = std::path::Path::new("/dev/shm");
    let base = if memory.is_dir() {
        memory.to_owned()
    } else {
        std::env::temp_dir()
    };
    let path = base.join(format!("kirios-cli-secrets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let (remote, run_directory) = (path.join("remote"), path.join("run"));
    std::fs::create_dir_all(&remote).unwrap();
    std::fs::create_dir(&run_directory).unwrap();
    let private = std::os::unix::fs::PermissionsExt::from_mode(0o700);
    std::fs::set_permissions(&run_directory, private).unwrap();
    let run = |args: &[&str], input: &str, status: i32| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kirictl"))
            .env("HOME", &path)
            .env_remove("XDG_DATA_HOME")
            .env("XDG_STATE_HOME", path.join("state"))
            .env("XDG_RUNTIME_DIR", &run_directory)
            .env("KIRIOS_PROFILE_BINDINGS", path.join("bindings"))
            .args(args)
            .arg("--json")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        // The command may refuse before it reads anything.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let result = child.wait_with_output().unwrap();
        let text = String::from_utf8(result.stdout).unwrap();
        assert_eq!(result.status.code(), Some(status), "{args:?}: {text}");
        assert!(result.stderr.is_empty() && !text.contains("canary"));
        assert!(!text.contains("SECRET-KEY"));
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    };
    let code = |value: &serde_json::Value| value["error"]["code"].as_str().unwrap().to_owned();
    let encrypted = remote.join("token.age");
    let destination = encrypted.to_str().unwrap();
    let encrypt = ["secrets", "encrypt", destination];
    assert_eq!(code(&run(&encrypt, "canary", 5)), "E_SECRETS_KEY_MISSING");
    let value = run(&["secrets", "keygen"], "", 0);
    assert!(
        value["data"]["recipient"]
            .as_str()
            .unwrap()
            .starts_with("age1")
    );
    assert_eq!(
        code(&run(&["secrets", "keygen"], "", 8)),
        "E_SECRETS_KEY_EXISTS"
    );
    assert_eq!(code(&run(&encrypt, "", 5)), "E_SECRETS_INPUT");
    assert_eq!(run(&encrypt, "canary", 0)["data"]["recipients"], 1);
    assert_eq!(code(&run(&encrypt, "canary", 8)), "E_SECRETS_DESTINATION");
    assert_eq!(
        code(&run(&["secrets", "status"], "", 5)),
        "E_SYNC_UNCONFIGURED"
    );

    std::fs::write(
        remote.join("kirios-profile.json"),
        r#"{"schemaVersion":1,"name":"p","packages":[],"files":[],
            "secrets":[{"name":"token","source":"token.age"}]}"#,
    )
    .unwrap();
    for args in [
        &["init", "--quiet", "--initial-branch=main", "."][..],
        &["add", "--all"],
        &["commit", "--quiet", "-m", "first"],
    ] {
        let status = Command::new(option_env!("KIRIOS_GIT").unwrap_or("/usr/bin/git"))
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args(["-c", "commit.gpgSign=false"])
            .args(args)
            .current_dir(&remote)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success());
    }
    run(&["sync", "init", remote.to_str().unwrap()], "", 0);
    let plan = run(&["sync", "plan"], "", 0);
    assert_eq!(plan["data"]["secrets"][0]["name"], "token");
    let status = run(&["secrets", "status"], "", 0);
    assert_eq!(status["data"]["key"], "ready");
    assert_eq!(status["data"]["secrets"][0]["state"], "locked");
    if memory.is_dir() {
        assert_eq!(run(&["secrets", "unlock"], "", 0)["data"]["changed"], true);
        let secret = run_directory.join("kirios/secrets/token");
        assert_eq!(std::fs::read(&secret).unwrap(), b"canary");
        assert_eq!(run(&["secrets", "lock"], "", 0)["data"]["changed"], true);
        assert!(!secret.exists());
    } else {
        let refused = run(&["secrets", "unlock"], "", 8);
        assert_eq!(code(&refused), "E_SECRETS_RUNTIME");
    }
    let _ = std::fs::remove_dir_all(&path);
}
