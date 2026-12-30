//! Runs the real `arithm.exe` the way other programs do. The window is not opened here.

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn arithm() -> Command {
    Command::new(env!("CARGO_BIN_EXE_arithm"))
}

fn eval(expression: &str) -> Output {
    arithm()
        .args(["eval", "--json", "--", expression])
        .output()
        .expect("arithm runs")
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("one JSON object")
}

#[test]
fn arguments_arrive_unchanged() {
    for expression in [
        "1 + 1",
        "-5 + 3",
        "2^3; 4^2",
        "π × 2",
        "x^2 + y^2 <= 4",
        "say \"1\" \\",
        "%PATH%",
    ] {
        assert_eq!(json(&eval(expression))["input"], expression);
    }
}

#[test]
fn exit_codes_and_streams_are_separate() {
    let ok = arithm().args(["eval", "--", "1/0"]).output().unwrap();
    assert_eq!((ok.status.code(), &*ok.stdout), (Some(0), "∞\n".as_bytes()));
    let invalid = arithm().args(["eval", "--", "1+"]).output().unwrap();
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty() && !invalid.stderr.is_empty());
    let usage = arithm().arg("calc").output().unwrap();
    assert_eq!(usage.status.code(), Some(2));
}

#[test]
fn standard_input_is_read_as_utf8() {
    let mut child = arithm()
        .args(["eval", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all("2 × 3 − 1\r\n".as_bytes()).unwrap();
    drop(stdin);
    assert_eq!(child.wait_with_output().unwrap().stdout, b"5\n");
}

/// The main thread has a small stack, so the limits must end these before it overflows.
#[test]
fn deep_and_long_input_does_not_crash() {
    for expression in [
        "(".repeat(3000),
        format!("1{}", "!".repeat(2040)),
        format!("1{}", "+x".repeat(1020)),
        format!("{}1", "-".repeat(3000)),
        format!("{}1", "2^".repeat(1000)),
        format!("{}1{}", "sin(".repeat(120), ")".repeat(120)),
        "1".repeat(20_000),
    ] {
        let output = eval(&expression);
        assert!(matches!(output.status.code(), Some(0 | 1)), "{expression}");
        assert_eq!(json(&output)["schema"], 1);
    }
}
