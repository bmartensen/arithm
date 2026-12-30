//! Command line for people, programs and language models. `help.txt` documents the interface.

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

use serde::Serialize;

use crate::i18n::Language;
use crate::math::{Diagnostic, EvalOutcome, evaluate_input};
use crate::remote::{self, MAX_EXPRESSION_BYTES};

pub const HELP: &str = include_str!("help.txt");

/// Window program next to this one.
const APP_FILE_NAME: &str = "arithm-app.exe";
const SHOW_TIMEOUT: Duration = Duration::from_secs(15);
const STDIN_TIMEOUT: Duration = Duration::from_secs(10);

/// Version of the JSON format. Rises only with incompatible changes.
const SCHEMA: u32 = 1;

/// Run the command line with the arguments after the program name.
pub fn run(args: Vec<OsString>) -> ExitCode {
    let output = execute(&args, &System);
    // A caller that has closed its end no longer needs the output.
    let _ = io::stdout().write_all(output.stdout.as_bytes());
    let _ = io::stdout().flush();
    let _ = io::stderr().write_all(output.stderr.as_bytes());
    ExitCode::from(output.code)
}

/// What the commands need from outside, so that tests can replace it.
trait Host {
    fn open(&self) -> io::Result<()>;
    fn show(&self, expression: &str) -> io::Result<()>;
    fn read_stdin(&self) -> Result<Vec<u8>, CliError>;
}

struct System;

impl System {
    fn app_path() -> io::Result<std::path::PathBuf> {
        Ok(std::env::current_exe()?.with_file_name(APP_FILE_NAME))
    }
}

impl Host for System {
    fn open(&self) -> io::Result<()> {
        remote::start_app(&Self::app_path()?).map(drop)
    }

    fn show(&self, expression: &str) -> io::Result<()> {
        remote::show(&Self::app_path()?, expression, SHOW_TIMEOUT)
    }

    fn read_stdin(&self) -> Result<Vec<u8>, CliError> {
        // On a thread of its own, so that an input that is never closed cannot block the command.
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let limit = MAX_EXPRESSION_BYTES as u64 + 16;
            let _ = io::stdin().take(limit).read_to_end(&mut bytes);
            let _ = sender.send(bytes);
        });
        receiver
            .recv_timeout(STDIN_TIMEOUT)
            .map_err(|_| CliError::InputTimeout)
    }
}

#[derive(Debug, PartialEq)]
enum CliError {
    UnknownCommand(String),
    UnknownOption(String),
    UnexpectedArgument(String),
    MissingExpression,
    ConflictingInput,
    InvalidLanguage(String),
    InputTimeout,
    EmptyExpression,
    ExpressionTooLong,
    InvalidUtf8,
    Expression(Diagnostic),
    WindowUnavailable,
}

impl CliError {
    fn exit_code(&self) -> u8 {
        match self {
            Self::EmptyExpression
            | Self::ExpressionTooLong
            | Self::InvalidUtf8
            | Self::Expression(_) => 1,
            Self::UnknownCommand(_)
            | Self::UnknownOption(_)
            | Self::UnexpectedArgument(_)
            | Self::MissingExpression
            | Self::ConflictingInput
            | Self::InvalidLanguage(_)
            | Self::InputTimeout => 2,
            Self::WindowUnavailable => 3,
        }
    }

    fn code(&self) -> &'static str {
        match self {
            Self::UnknownCommand(_) => "unknown_command",
            Self::UnknownOption(_) => "unknown_option",
            Self::UnexpectedArgument(_) => "unexpected_argument",
            Self::MissingExpression => "missing_expression",
            Self::ConflictingInput => "conflicting_input",
            Self::InvalidLanguage(_) => "invalid_language",
            Self::InputTimeout => "input_timeout",
            Self::EmptyExpression => "empty_expression",
            Self::ExpressionTooLong => "expression_too_long",
            Self::InvalidUtf8 => "invalid_utf8",
            Self::Expression(diag) => diag.kind.code(),
            Self::WindowUnavailable => "window_unavailable",
        }
    }

    fn message(&self, lang: Language) -> String {
        let german = lang == Language::German;
        let text = |en: &str, de: &str| (if german { de } else { en }).to_owned();
        match self {
            Self::UnknownCommand(name) => text(
                &format!("Unknown command '{name}'. 'arithm help' explains all commands"),
                &format!("Unbekannter Befehl '{name}'. 'arithm help' erklärt alle Befehle"),
            ),
            Self::UnknownOption(name) => text(
                &format!("Unknown option '{name}'. Write the expression after --"),
                &format!("Unbekannte Option '{name}'. Der Ausdruck steht nach --"),
            ),
            Self::UnexpectedArgument(arg) => text(
                &format!(
                    "Unexpected argument '{arg}'. Write the expression after -- as one argument in quotes"
                ),
                &format!(
                    "Unerwartetes Argument '{arg}'. Der Ausdruck steht nach -- als ein Argument in Anführungszeichen"
                ),
            ),
            Self::MissingExpression => text(
                "Missing expression. Write it after --, as in: arithm eval -- \"1+1\"",
                "Ausdruck fehlt. Er steht nach --, zum Beispiel: arithm eval -- \"1+1\"",
            ),
            Self::ConflictingInput => text(
                "Use either --stdin or an expression after --",
                "Entweder --stdin oder einen Ausdruck nach -- verwenden",
            ),
            Self::InvalidLanguage(value) => text(
                &format!("Invalid language '{value}'. Use --lang de or --lang en"),
                &format!("Ungültige Sprache '{value}'. Möglich sind --lang de und --lang en"),
            ),
            Self::InputTimeout => text(
                "Standard input was not closed in time",
                "Die Standardeingabe wurde nicht rechtzeitig geschlossen",
            ),
            Self::EmptyExpression => text(
                "Nothing to calculate or plot",
                "Nichts zu berechnen oder darzustellen",
            ),
            Self::ExpressionTooLong => text("Expression is too long", "Ausdruck ist zu lang"),
            Self::InvalidUtf8 => text(
                "Expression is not valid Unicode text",
                "Ausdruck ist kein gültiger Unicode-Text",
            ),
            Self::Expression(diag) => lang.format_diagnostic(diag),
            Self::WindowUnavailable => text(
                "The Arithm window could not be shown",
                "Das Arithm-Fenster konnte nicht angezeigt werden",
            ),
        }
    }
}

#[derive(Debug, Default, PartialEq)]
struct Output {
    stdout: String,
    stderr: String,
    code: u8,
}

impl Output {
    fn text(stdout: String) -> Self {
        Self {
            stdout,
            ..Self::default()
        }
    }
}

#[derive(Serialize)]
struct JsonSpan {
    start: usize,
    end: usize,
}

/// The JSON object. An outer `None` leaves a key out, an inner one writes `null`.
#[derive(Serialize)]
struct Report<'a> {
    schema: u32,
    ok: bool,
    kind: &'static str,
    input: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Option<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    formatted: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plots: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    span: Option<Option<JsonSpan>>,
    shown: bool,
}

impl Report<'_> {
    fn to_line(&self) -> String {
        let json = serde_json::to_string(self).expect("report has only text keys");
        // Escaped to ASCII, so that a caller with another code page reads the same text.
        let mut line = String::with_capacity(json.len() + 1);
        for ch in json.chars() {
            if ch.is_ascii() {
                line.push(ch);
            } else {
                for unit in ch.encode_utf16(&mut [0; 2]) {
                    line.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
        line.push('\n');
        line
    }
}

/// Form and language of the answer. Read before anything else, so that errors in the
/// arguments themselves are reported the same way.
#[derive(Clone, Copy)]
struct Format {
    json: bool,
    lang: Language,
}

impl Format {
    fn from_args(options: &[OsString]) -> Self {
        let german = options
            .windows(2)
            .any(|pair| pair[0] == "--lang" && pair[1] == "de");
        Self {
            json: options.iter().any(|arg| arg == "--json"),
            lang: if german {
                Language::German
            } else {
                Language::English
            },
        }
    }

    fn error(self, error: &CliError, input: Option<&str>) -> Output {
        let message = error.message(self.lang);
        let mut output = Output {
            code: error.exit_code(),
            ..Output::default()
        };
        if self.json {
            let span = match error {
                CliError::Expression(diag) => diag.span,
                _ => None,
            };
            output.stdout = Report {
                schema: SCHEMA,
                ok: false,
                kind: "error",
                input,
                value: None,
                formatted: None,
                plots: None,
                code: Some(error.code()),
                message: Some(message),
                span: Some(span.map(|s| JsonSpan {
                    start: s.start,
                    end: s.end,
                })),
                shown: false,
            }
            .to_line();
        } else {
            output.stderr = if error.exit_code() == 1 {
                format!("{}: {message}\n", self.lang.strings().invalid_expression)
            } else {
                format!("{message}\n")
            };
        }
        output
    }

    fn shown_line(self) -> &'static str {
        match self.lang {
            Language::English => "Arithm now shows this expression in its window.\n",
            Language::German => "Arithm zeigt diesen Ausdruck jetzt im Fenster an.\n",
        }
    }

    fn result(self, outcome: &EvalOutcome, input: &str, shown: bool) -> Output {
        let (kind, value, formatted, plots) = match outcome {
            EvalOutcome::Scalar { value, formatted } => (
                "scalar",
                Some(value.is_finite().then_some(*value)),
                Some(formatted.as_str()),
                None,
            ),
            EvalOutcome::Plot(scene) => ("plot", None, None, Some(scene.item_kinds())),
            EvalOutcome::Empty => return self.error(&CliError::EmptyExpression, Some(input)),
        };
        if self.json {
            return Output::text(
                Report {
                    schema: SCHEMA,
                    ok: true,
                    kind,
                    input: Some(input),
                    value,
                    formatted,
                    plots,
                    code: None,
                    message: None,
                    span: None,
                    shown,
                }
                .to_line(),
            );
        }
        let mut text = match (formatted, plots) {
            (Some(formatted), _) => format!("{formatted}\n"),
            (None, plots) => format!("plot: {}\n", plots.unwrap_or_default().join(", ")),
        };
        if shown {
            text.push_str(self.shown_line());
        }
        Output::text(text)
    }
}

fn execute(args: &[OsString], host: &dyn Host) -> Output {
    let separator = args.iter().position(|arg| arg == "--");
    let (options, expression) = match separator {
        Some(index) => (&args[..index], Some(&args[index + 1..])),
        None => (args, None),
    };
    let format = Format::from_args(options);
    let mut input = None;
    dispatch(options, expression, format, host, &mut input)
        .unwrap_or_else(|error| format.error(&error, input.as_deref()))
}

fn dispatch(
    options: &[OsString],
    expression: Option<&[OsString]>,
    format: Format,
    host: &dyn Host,
    input: &mut Option<String>,
) -> Result<Output, CliError> {
    let lossy = |arg: &OsString| arg.to_string_lossy().into_owned();
    let Some((command, options)) = options.split_first() else {
        if expression.is_some() {
            return Err(CliError::UnknownCommand("--".to_owned()));
        }
        host.open().map_err(|_| CliError::WindowUnavailable)?;
        return Ok(Output::default());
    };
    let command = lossy(command);

    if matches!(command.as_str(), "help" | "--help" | "-h" | "--version") {
        if let Some(extra) = options.first().or(expression.and_then(<[_]>::first)) {
            return Err(CliError::UnexpectedArgument(lossy(extra)));
        }
        return Ok(Output::text(if command == "--version" {
            format!("arithm {}\n", env!("CARGO_PKG_VERSION"))
        } else {
            HELP.replace("\r\n", "\n")
        }));
    }
    let is_eval = command == "eval";
    if !is_eval && command != "show" {
        return Err(if command.starts_with('-') {
            CliError::UnknownOption(command)
        } else {
            CliError::UnknownCommand(command)
        });
    }

    let mut show = !is_eval;
    let mut from_stdin = false;
    let mut options = options.iter().map(lossy);
    while let Some(option) = options.next() {
        match option.as_str() {
            "--help" | "-h" => return Ok(Output::text(HELP.replace("\r\n", "\n"))),
            "--json" if is_eval => {}
            "--show" if is_eval => show = true,
            "--stdin" if is_eval => from_stdin = true,
            "--lang" if is_eval => {
                let value = options.next().unwrap_or_default();
                if value != "de" && value != "en" {
                    return Err(CliError::InvalidLanguage(value));
                }
            }
            _ if option.starts_with('-') => return Err(CliError::UnknownOption(option)),
            _ => return Err(CliError::UnexpectedArgument(option)),
        }
    }

    let text = match (from_stdin, expression) {
        (true, Some(_)) => return Err(CliError::ConflictingInput),
        (true, None) => decode_stdin(host.read_stdin()?)?,
        (false, None | Some([])) => return Err(CliError::MissingExpression),
        (false, Some([single])) => single.to_str().ok_or(CliError::InvalidUtf8)?.to_owned(),
        (false, Some([_, extra, ..])) => {
            return Err(CliError::UnexpectedArgument(lossy(extra)));
        }
    };
    if text.len() > MAX_EXPRESSION_BYTES {
        return Err(CliError::ExpressionTooLong);
    }
    let text = &*input.insert(text);

    let outcome = evaluate_input(text).map_err(CliError::Expression)?;
    if matches!(outcome, EvalOutcome::Empty) {
        return Err(CliError::EmptyExpression);
    }
    if show {
        host.show(text).map_err(|_| CliError::WindowUnavailable)?;
    }
    Ok(if is_eval {
        format.result(&outcome, text, show)
    } else {
        Output::text(format.shown_line().to_owned())
    })
}

/// Remove what shells add around piped text: a byte order mark and the final line break.
fn decode_stdin(bytes: Vec<u8>) -> Result<String, CliError> {
    // The reader stops shortly after the limit, possibly within a character.
    if bytes.len() > MAX_EXPRESSION_BYTES + 8 {
        return Err(CliError::ExpressionTooLong);
    }
    let text = String::from_utf8(bytes).map_err(|_| CliError::InvalidUtf8)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let text = text.strip_suffix('\n').unwrap_or(text);
    Ok(text.strip_suffix('\r').unwrap_or(text).to_owned())
}

#[cfg(test)]
mod tests;
