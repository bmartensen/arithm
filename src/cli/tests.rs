use std::cell::RefCell;
use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::*;
use crate::math::{BUILTIN_CONSTANTS, BUILTIN_FUNCTIONS, DiagnosticKind};

/// Records what would be shown instead of opening a window.
#[derive(Default)]
struct FakeHost {
    stdin: Vec<u8>,
    window_fails: bool,
    opened: RefCell<u32>,
    shown: RefCell<Vec<String>>,
}

impl FakeHost {
    fn window(&self) -> io::Result<()> {
        if self.window_fails {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(())
    }

    fn run(&self, args: &[&str]) -> Output {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        execute(&args, self)
    }
}

impl Host for FakeHost {
    fn open(&self) -> io::Result<()> {
        *self.opened.borrow_mut() += 1;
        self.window()
    }

    fn show(&self, expression: &str) -> io::Result<()> {
        self.window()?;
        self.shown.borrow_mut().push(expression.to_owned());
        Ok(())
    }

    fn read_stdin(&self) -> Result<Vec<u8>, CliError> {
        Ok(self.stdin.clone())
    }
}

fn run(args: &[&str]) -> Output {
    FakeHost::default().run(args)
}

fn parse_json(output: &Output) -> Value {
    assert_eq!(output.stdout.lines().count(), 1, "{output:?}");
    assert!(output.stdout.is_ascii() && output.stderr.is_empty());
    serde_json::from_str(&output.stdout).expect("valid JSON")
}

fn eval_json(expression: &str) -> (Value, u8) {
    let output = run(&["eval", "--json", "--", expression]);
    (parse_json(&output), output.code)
}

#[test]
fn json_describes_every_kind_of_result() {
    let line = run(&["eval", "--json", "--", "2+3*4"]).stdout;
    assert_eq!(
        line,
        "{\"schema\":1,\"ok\":true,\"kind\":\"scalar\",\"input\":\"2+3*4\",\"value\":14.0,\"formatted\":\"14\",\"shown\":false}\n"
    );
    let scalar = |input: &str, value: Value, formatted: &str| {
        let expected = json!({"schema": 1, "ok": true, "kind": "scalar", "input": input,
            "value": value, "formatted": formatted, "shown": false});
        assert_eq!(eval_json(input), (expected, 0));
    };
    scalar("1/0", Value::Null, "∞");
    scalar("sqrt(-1)", Value::Null, "NaN");
    scalar("π × 2", json!(std::f64::consts::TAU), "6.28318530718");

    let plots = "x; x^2; (cos(t), sin(t)); r = theta; x*y; x^2 + y^2 = 1";
    let expected = json!({"schema": 1, "ok": true, "kind": "plot", "input": plots, "shown": false,
        "plots": ["explicit", "explicit", "parametric", "polar", "field", "implicit"]});
    assert_eq!(eval_json(plots), (expected, 0));

    let expected = json!({"schema": 1, "ok": false, "kind": "error", "input": "foo+1",
        "code": "unknown_variable", "message": "Unknown variable 'foo'",
        "span": {"start": 0, "end": 3}, "shown": false});
    assert_eq!(eval_json("foo+1"), (expected, 1));
}

#[test]
fn plain_output_separates_results_and_errors() {
    assert_eq!(run(&["eval", "--", "-2^2"]).stdout, "-4\n");
    assert_eq!(run(&["eval", "--", "sin(x)"]).stdout, "plot: explicit\n");
    let error = run(&["eval", "--lang", "de", "--", "foo"]);
    assert_eq!(error.stdout, "");
    assert_eq!(
        error.stderr,
        "Ungültiger Ausdruck: Unbekannte Variable 'foo'\n"
    );
    assert_eq!(error.code, 1);
}

#[test]
fn unusable_expressions_end_with_an_error() {
    let long = "1".repeat(MAX_EXPRESSION_BYTES + 1);

    for (input, code) in [
        ("", "empty_expression"),
        (" ; ", "empty_expression"),
        ("f(a) = 2a", "empty_expression"),
        (&long, "expression_too_long"),
        ("1 \" 2", "unexpected_char"),
    ] {
        let (report, exit) = eval_json(input);
        assert_eq!((&report["code"], exit), (&json!(code), 1));
    }
}

#[test]
fn wrong_usage_is_reported_in_the_requested_form() {
    for (args, code) in [
        (&["calc", "--json"][..], "unknown_command"),
        (&["--json"], "unknown_option"),
        (&["eval", "--json"], "missing_expression"),
        (&["eval", "--json", "--"], "missing_expression"),
        (&["eval", "--json", "1+1"], "unexpected_argument"),
        (&["eval", "--json", "--", "1", "+"], "unexpected_argument"),
        (&["eval", "--json", "-1"], "unknown_option"),
        (
            &["eval", "--json", "--lang", "fr", "--", "1"],
            "invalid_language",
        ),
        (
            &["eval", "--json", "--stdin", "--", "1"],
            "conflicting_input",
        ),
        (&["show", "--json", "--", "1"], "unknown_option"),
        (&["help", "--json"], "unexpected_argument"),
    ] {
        let output = run(args);
        let report = parse_json(&output);
        assert_eq!(
            (&report["code"], output.code),
            (&json!(code), 2),
            "{args:?}"
        );
        assert_eq!(report["input"], Value::Null);
    }
    let plain = run(&["calc"]);
    assert!(plain.stdout.is_empty() && plain.stderr.contains("arithm help"));
}

#[test]
fn stdin_drops_only_what_shells_add() {
    let read = |bytes: &[u8]| {
        let host = FakeHost {
            stdin: bytes.to_vec(),
            ..FakeHost::default()
        };
        let output = host.run(&["eval", "--json", "--stdin"]);
        parse_json(&output)
    };
    assert_eq!(read("\u{feff}2 × 3\r\n".as_bytes())["input"], "2 × 3");
    assert_eq!(read(b"a = 2;\na^2")["value"], 4.0);
    assert_eq!(read(b"\xff")["code"], "invalid_utf8");
    assert_eq!(read(b"")["code"], "empty_expression");
    let long = vec![b'1'; MAX_EXPRESSION_BYTES + 16];
    assert_eq!(read(&long)["code"], "expression_too_long");
}

#[test]
fn window_commands_confirm_what_is_shown() {
    let host = FakeHost::default();
    assert_eq!(host.run(&[]), Output::default());
    assert_eq!(*host.opened.borrow(), 1);

    assert_eq!(
        host.run(&["show", "--", "sin(x)"]).stdout,
        "Arithm now shows this expression in its window.\n"
    );
    let output = host.run(&["eval", "--show", "--json", "--", "-x"]);
    assert_eq!(parse_json(&output)["shown"], true);
    assert_eq!(
        host.run(&["eval", "--show", "--", "1+1"]).stdout,
        "2\nArithm now shows this expression in its window.\n"
    );
    // Neither an invalid expression nor a plain calculation reaches the window.
    assert_eq!(host.run(&["show", "--", "1+"]).code, 1);
    assert_eq!(host.run(&["eval", "--", "x"]).code, 0);
    assert_eq!(*host.shown.borrow(), ["sin(x)", "-x", "1+1"]);

    let broken = FakeHost {
        window_fails: true,
        ..FakeHost::default()
    };
    assert_eq!(broken.run(&[]).code, 3);
    assert_eq!(broken.run(&["show", "--", "x"]).code, 3);
    let output = broken.run(&["eval", "--show", "--json", "--", "x"]);
    let report = parse_json(&output);
    assert_eq!(
        (&report["code"], output.code),
        (&json!("window_unavailable"), 3)
    );
    assert_eq!(
        (&report["ok"], &report["shown"]),
        (&json!(false), &json!(false))
    );
}

/// Lines of a section of the help, up to the next heading.
fn help_section(heading: &str) -> Vec<&'static str> {
    HELP.lines()
        .skip_while(|line| *line != heading)
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' '))
        .collect()
}

#[test]
fn help_lists_exactly_the_known_functions_and_constants() {
    let names = |heading: &str| -> BTreeSet<&str> {
        help_section(heading)
            .into_iter()
            .filter_map(|line| line.trim().split("  ").next())
            .flat_map(|names| names.split('(').next().unwrap().split_whitespace())
            .collect()
    };
    assert_eq!(
        names("FUNCTIONS"),
        BUILTIN_FUNCTIONS.iter().copied().collect()
    );
    assert_eq!(
        names("CONSTANTS"),
        BUILTIN_CONSTANTS.iter().map(|(name, _)| *name).collect()
    );
}

#[test]
fn help_examples_give_the_stated_results() {
    let mut count = 0;
    for line in help_section("EXAMPLES") {
        let Some(rest) = line.trim().strip_prefix("arithm eval -- \"") else {
            continue;
        };
        let (expression, expected) = rest.split_once('"').expect("closing quote");
        let output = run(&["eval", "--", expression]);
        assert_eq!(output.stdout.trim_end(), expected.trim(), "{expression}");
        count += 1;
    }
    assert!(count >= 10);
    // The JSON samples are real output as well.
    for line in HELP.lines().filter(|line| line.starts_with("  {")) {
        let sample: Value = serde_json::from_str(line.trim()).expect("valid JSON");
        let input = sample["input"].as_str().unwrap();
        let mut args = vec!["eval", "--json"];
        if sample["shown"] == true {
            args.push("--show");
        }
        args.extend(["--", input]);
        assert_eq!(run(&args).stdout.trim_end(), line.trim());
    }
}

#[test]
fn help_names_every_error_code() {
    let name = String::new;
    let kinds = [
        DiagnosticKind::ExpectedColonEqual,
        DiagnosticKind::InvalidNumber(name()),
        DiagnosticKind::UnexpectedChar('?'),
        DiagnosticKind::ExpectedSemicolonOrEnd,
        DiagnosticKind::InvalidFunctionParam,
        DiagnosticKind::InvalidAssignTarget,
        DiagnosticKind::ExpectedClosingParenAfterArgs(name()),
        DiagnosticKind::ExpectedClosingParenTuple,
        DiagnosticKind::UnclosedOpeningParen,
        DiagnosticKind::ExpectedOperand,
        DiagnosticKind::RecursionLimit,
        DiagnosticKind::UnknownVariable(name()),
        DiagnosticKind::UnknownFunction(name()),
        DiagnosticKind::WrongArgCount {
            name: name(),
            expected: 1,
            got: 2,
        },
        DiagnosticKind::WrongArgCountRange {
            name: name(),
            min: 1,
            max: 2,
        },
        DiagnosticKind::MinOneArg(name()),
        DiagnosticKind::TupleInScalar,
        DiagnosticKind::RangeMustBeNumber(name()),
        DiagnosticKind::RangeMustBeFinite(name()),
        DiagnosticKind::UnsupportedVarCombination(name()),
        DiagnosticKind::IncompatiblePlotVars,
        DiagnosticKind::ParametricSingleParam,
    ];
    let errors = [
        CliError::UnknownCommand(name()),
        CliError::UnknownOption(name()),
        CliError::UnexpectedArgument(name()),
        CliError::MissingExpression,
        CliError::ConflictingInput,
        CliError::InvalidLanguage(name()),
        CliError::InputTimeout,
        CliError::EmptyExpression,
        CliError::ExpressionTooLong,
        CliError::InvalidUtf8,
        CliError::WindowUnavailable,
    ];
    let codes: BTreeSet<&str> = (kinds.iter().map(DiagnosticKind::code))
        .chain(errors.iter().map(CliError::code))
        .collect();
    assert_eq!(codes.len(), kinds.len() + errors.len());
    let listed: BTreeSet<&str> = help_section("JSON OUTPUT (--json)")
        .into_iter()
        .skip_while(|line| !line.contains("Codes with exit code 1"))
        .filter(|line| !line.contains(':') && !line.contains("Code"))
        .flat_map(|line| line.split([',', ' ']))
        .filter(|word| !word.is_empty())
        .collect();
    assert_eq!(listed, codes);
}
