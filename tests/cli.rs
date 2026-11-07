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
        .args(["status", "--json"])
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
