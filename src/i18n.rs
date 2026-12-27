use serde::{Deserialize, Serialize};

use crate::math::{Diagnostic, DiagnosticKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LanguagePreference {
    #[default]
    System,
    English,
    German,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    German,
}

impl Language {
    pub fn resolve(pref: LanguagePreference) -> Self {
        match pref {
            LanguagePreference::English => Self::English,
            LanguagePreference::German => Self::German,
            LanguagePreference::System => Self::from_system_locale(),
        }
    }

    pub fn from_system_locale() -> Self {
        let locale = sys_locale::get_locale().unwrap_or_default();
        if locale.to_ascii_lowercase().starts_with("de") {
            Self::German
        } else {
            Self::English
        }
    }

    pub const fn strings(self) -> &'static Strings {
        match self {
            Self::English => &EN,
            Self::German => &DE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExampleKind {
    Scalar,
    Curve1D,
    ParametricPolar,
    Field2D,
    Implicit,
}

pub struct ExampleEntry {
    pub label: &'static str,
    pub expression: &'static str,
    pub kind: ExampleKind,
}

pub struct Strings {
    pub empty_output: &'static str,
    pub invalid_expression: &'static str,
    pub copy_result: &'static str,
    pub copy_plot: &'static str,
    pub copied: &'static str,
    pub reset_view: &'static str,
    pub toggle_panel: &'static str,
    pub info_button: &'static str,
    pub recent_heading: &'static str,
    pub no_recent: &'static str,
    pub clear_history: &'static str,
    pub examples_heading: &'static str,
    pub settings_heading: &'static str,
    pub theme_label: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub language_label: &'static str,
    pub language_system: &'static str,
    pub info_title: &'static str,
    pub tab_syntax: &'static str,
    pub tab_about: &'static str,
    pub tab_licenses: &'static str,
    pub about_summary: &'static str,
    pub about_copyright: &'static str,
    pub version_label: &'static str,
    pub close_label: &'static str,
    pub range_prefix: &'static str,
    pub field_prefix: &'static str,
    pub implicit_prefix: &'static str,
    pub parametric_prefix: &'static str,
    pub polar_prefix: &'static str,
    pub syntax_rows: &'static [(&'static str, &'static str)],
    pub examples: &'static [ExampleEntry],
}

impl Language {
    pub fn format_diagnostic(self, diag: &Diagnostic) -> String {
        match self {
            Self::English => match &diag.kind {
                DiagnosticKind::ExpectedColonEqual => {
                    "Expected ':=' assignment operator".to_owned()
                }
                DiagnosticKind::InvalidNumber(s) => format!("Invalid number '{s}'"),
                DiagnosticKind::UnexpectedChar(c) => format!("Unexpected character '{c}'"),
                DiagnosticKind::ExpectedSemicolonOrEnd => {
                    "Expected ';' or end of expression".to_owned()
                }
                DiagnosticKind::InvalidFunctionParam => {
                    "Function parameters must be variable names".to_owned()
                }
                DiagnosticKind::InvalidAssignTarget => {
                    "Left side of ':=' must be a variable or function definition".to_owned()
                }
                DiagnosticKind::ExpectedClosingParenAfterArgs(name) => {
                    format!("Expected closing parenthesis after arguments to '{name}'")
                }
                DiagnosticKind::ExpectedClosingParenTuple => {
                    "Expected closing parenthesis for coordinate tuple".to_owned()
                }
                DiagnosticKind::UnclosedOpeningParen => "Unclosed opening parenthesis".to_owned(),
                DiagnosticKind::ExpectedOperand => {
                    "Expected a number, variable, function, or opening parenthesis".to_owned()
                }
                DiagnosticKind::RecursionLimit => {
                    "Maximum nesting or recursion depth exceeded".to_owned()
                }
                DiagnosticKind::UnknownVariable(name) => format!("Unknown variable '{name}'"),
                DiagnosticKind::UnknownFunction(name) => format!("Unknown function '{name}'"),
                DiagnosticKind::WrongArgCount {
                    name,
                    expected,
                    got,
                } => {
                    let noun = if *expected == 1 {
                        "argument"
                    } else {
                        "arguments"
                    };
                    format!("Function '{name}' expects {expected} {noun}, got {got}")
                }
                DiagnosticKind::WrongArgCountRange { name, min, max } => {
                    format!("Function '{name}' expects {min} or {max} arguments")
                }
                DiagnosticKind::MinOneArg(name) => {
                    format!("Function '{name}' expects at least 1 argument")
                }
                DiagnosticKind::TupleInScalar => {
                    "Coordinate tuple cannot be used inside a scalar expression".to_owned()
                }
                DiagnosticKind::RangeMustBeNumber(name) => {
                    format!("Range setting '{name}' must evaluate to a number")
                }
                DiagnosticKind::RangeMustBeFinite(name) => {
                    format!("Range setting '{name}' must be finite")
                }
                DiagnosticKind::UnsupportedVarCombination(name) => {
                    format!("Unsupported variable combination in '{name}'")
                }
                DiagnosticKind::IncompatiblePlotVars => {
                    "Cannot combine those plot variables in a single expression".to_owned()
                }
                DiagnosticKind::ParametricSingleParam => {
                    "Parametric curve must use one parameter (t or theta)".to_owned()
                }
            },
            Self::German => match &diag.kind {
                DiagnosticKind::ExpectedColonEqual => "Zuweisungsoperator ':=' erwartet".to_owned(),
                DiagnosticKind::InvalidNumber(s) => format!("Ungültige Zahl '{s}'"),
                DiagnosticKind::UnexpectedChar(c) => format!("Unerwartetes Zeichen '{c}'"),
                DiagnosticKind::ExpectedSemicolonOrEnd => {
                    "';' oder Ende des Ausdrucks erwartet".to_owned()
                }
                DiagnosticKind::InvalidFunctionParam => {
                    "Funktionsparameter müssen Variablennamen sein".to_owned()
                }
                DiagnosticKind::InvalidAssignTarget => {
                    "Links von ':=' muss eine Variable oder Funktionsdefinition stehen".to_owned()
                }
                DiagnosticKind::ExpectedClosingParenAfterArgs(name) => {
                    format!("Schließende Klammer nach den Argumenten von '{name}' erwartet")
                }
                DiagnosticKind::ExpectedClosingParenTuple => {
                    "Schließende Klammer für Koordinatenpaar erwartet".to_owned()
                }
                DiagnosticKind::UnclosedOpeningParen => "Nicht geschlossene Klammer".to_owned(),
                DiagnosticKind::ExpectedOperand => {
                    "Zahl, Variable, Funktion oder öffnende Klammer erwartet".to_owned()
                }
                DiagnosticKind::RecursionLimit => {
                    "Maximale Verschachtelungstiefe überschritten".to_owned()
                }
                DiagnosticKind::UnknownVariable(name) => format!("Unbekannte Variable '{name}'"),
                DiagnosticKind::UnknownFunction(name) => format!("Unbekannte Funktion '{name}'"),
                DiagnosticKind::WrongArgCount {
                    name,
                    expected,
                    got,
                } => {
                    let noun = if *expected == 1 {
                        "Argument"
                    } else {
                        "Argumente"
                    };
                    format!("Funktion '{name}' erwartet {expected} {noun}, erhalten: {got}")
                }
                DiagnosticKind::WrongArgCountRange { name, min, max } => {
                    format!("Funktion '{name}' erwartet {min} oder {max} Argumente")
                }
                DiagnosticKind::MinOneArg(name) => {
                    format!("Funktion '{name}' erwartet mindestens 1 Argument")
                }
                DiagnosticKind::TupleInScalar => {
                    "Koordinatenpaar kann nicht in einem Skalarausdruck verwendet werden".to_owned()
                }
                DiagnosticKind::RangeMustBeNumber(name) => {
                    format!("Bereichsangabe '{name}' muss eine Zahl ergeben")
                }
                DiagnosticKind::RangeMustBeFinite(name) => {
                    format!("Bereichsangabe '{name}' muss endlich sein")
                }
                DiagnosticKind::UnsupportedVarCombination(name) => {
                    format!("Nicht unterstützte Variablenkombination in '{name}'")
                }
                DiagnosticKind::IncompatiblePlotVars => {
                    "Diese Plot-Variablen können nicht gemeinsam verwendet werden".to_owned()
                }
                DiagnosticKind::ParametricSingleParam => {
                    "Parametrische Kurve darf nur einen Parameter verwenden (t oder theta)"
                        .to_owned()
                }
            },
        }
    }
}

pub const EN: Strings = Strings {
    empty_output: "Enter an expression",
    invalid_expression: "Invalid expression",
    copy_result: "Copy result (Ctrl+Shift+C)",
    copy_plot: "Copy plot (Ctrl+Shift+C)",
    copied: "Copied",
    reset_view: "Reset view",
    toggle_panel: "History & examples",
    info_button: "Info & syntax (F1)",
    recent_heading: "Recent",
    no_recent: "(No entries)",
    clear_history: "Clear",
    examples_heading: "Examples",
    settings_heading: "Appearance",
    theme_label: "Theme",
    theme_system: "System",
    theme_light: "Light",
    theme_dark: "Dark",
    language_label: "Language",
    language_system: "System",
    info_title: "About Arithm",
    tab_syntax: "Syntax",
    tab_about: "About",
    tab_licenses: "Licenses",
    about_summary: "Compact offline calculator and 2D mathematical expression visualizer.",
    about_copyright: "Björn Martensen, MIT License",
    version_label: "Version",
    close_label: "Close",
    range_prefix: "Function",
    field_prefix: "2D field",
    implicit_prefix: "Implicit",
    parametric_prefix: "Parametric",
    polar_prefix: "Polar",
    syntax_rows: &[
        ("1+1, 2^10, 5!", "Arithmetic, power, factorial"),
        ("2x, 2sin(x)", "Implicit multiplication"),
        ("pi, e, tau", "Built-in constants"),
        ("a = 2; sin(a*x)", "Variables and multiple curves"),
        (
            "g := sin(x); h := cos(x)",
            "Named curves (legacy ':=' supported)",
        ),
        (
            "x_min = 0; x_max = 10",
            "Custom plot bounds (x_min/max, y_min/max)",
        ),
        ("(cos(t), sin(t))", "Parametric curve in t (t_min/t_max)"),
        ("r = 1 + cos(theta)", "Polar curve in theta"),
        ("sin(x)*cos(y)", "2D scalar field (heatmap & contours)"),
        ("x^2 + y^2 = 1", "Implicit 2D curve (=, <, <=, >, >=)"),
    ],
    examples: &[
        ExampleEntry {
            label: "Golden ratio",
            expression: "(1 + sqrt(5)) / 2",
            kind: ExampleKind::Scalar,
        },
        ExampleEntry {
            label: "sin & cos",
            expression: "g := sin(x); h := cos(x)",
            kind: ExampleKind::Curve1D,
        },
        ExampleEntry {
            label: "Damped wave",
            expression: "exp(-0.2*x^2) * cos(4x)",
            kind: ExampleKind::Curve1D,
        },
        ExampleEntry {
            label: "tan(x)",
            expression: "tan(x)",
            kind: ExampleKind::Curve1D,
        },
        ExampleEntry {
            label: "Lissajous",
            expression: "(sin(3t), sin(2t))",
            kind: ExampleKind::ParametricPolar,
        },
        ExampleEntry {
            label: "Cardioid",
            expression: "r = 1 + cos(theta)",
            kind: ExampleKind::ParametricPolar,
        },
        ExampleEntry {
            label: "2D wave field",
            expression: "sin(x) * cos(y)",
            kind: ExampleKind::Field2D,
        },
        ExampleEntry {
            label: "Unit circle",
            expression: "x^2 + y^2 = 1",
            kind: ExampleKind::Implicit,
        },
        ExampleEntry {
            label: "Disk region",
            expression: "x^2 + y^2 <= 4",
            kind: ExampleKind::Implicit,
        },
    ],
};

pub const DE: Strings = Strings {
    empty_output: "Ausdruck eingeben",
    invalid_expression: "Ungültiger Ausdruck",
    copy_result: "Ergebnis kopieren (Strg+Umschalt+C)",
    copy_plot: "Grafik kopieren (Strg+Umschalt+C)",
    copied: "Kopiert",
    reset_view: "Ansicht zurücksetzen",
    toggle_panel: "Verlauf & Beispiele",
    info_button: "Info & Syntax (F1)",
    recent_heading: "Verlauf",
    no_recent: "(Keine Einträge)",
    clear_history: "Leeren",
    examples_heading: "Beispiele",
    settings_heading: "Darstellung",
    theme_label: "Design",
    theme_system: "System",
    theme_light: "Hell",
    theme_dark: "Dunkel",
    language_label: "Sprache",
    language_system: "System",
    info_title: "Über Arithm",
    tab_syntax: "Syntax",
    tab_about: "Über",
    tab_licenses: "Lizenzen",
    about_summary: "Kompakter Offline-Rechner und 2D-Visualisierer für mathematische Ausdrücke.",
    about_copyright: "Björn Martensen, MIT-Lizenz",
    version_label: "Version",
    close_label: "Schließen",
    range_prefix: "Funktion",
    field_prefix: "2D-Feld",
    implicit_prefix: "Implizit",
    parametric_prefix: "Parametrisch",
    polar_prefix: "Polar",
    syntax_rows: &[
        ("1+1, 2^10, 5!", "Grundrechenarten, Potenz, Fakultät"),
        ("2x, 2sin(x)", "Implizite Multiplikation"),
        ("pi, e, tau", "Eingebaute Konstanten"),
        ("a = 2; sin(a*x)", "Variablen und mehrere Kurven"),
        (
            "g := sin(x); h := cos(x)",
            "Benannte Kurven (':=' kompatibel)",
        ),
        (
            "x_min = 0; x_max = 10",
            "Eigene Achsenbereiche (x_min/max, y_min/max)",
        ),
        ("(cos(t), sin(t))", "Parametrische Kurve in t (t_min/t_max)"),
        ("r = 1 + cos(theta)", "Polarkurve in theta"),
        ("sin(x)*cos(y)", "2D-Skalarfeld (Heatmap & Konturen)"),
        ("x^2 + y^2 = 1", "Implizite 2D-Kurve (=, <, <=, >, >=)"),
    ],
    examples: &[
        ExampleEntry {
            label: "Goldener Schnitt",
            expression: "(1 + sqrt(5)) / 2",
            kind: ExampleKind::Scalar,
        },
        ExampleEntry {
            label: "sin & cos",
            expression: "g := sin(x); h := cos(x)",
            kind: ExampleKind::Curve1D,
        },
        ExampleEntry {
            label: "Gedämpfte Welle",
            expression: "exp(-0.2*x^2) * cos(4x)",
            kind: ExampleKind::Curve1D,
        },
        ExampleEntry {
            label: "tan(x)",
            expression: "tan(x)",
            kind: ExampleKind::Curve1D,
        },
        ExampleEntry {
            label: "Lissajous",
            expression: "(sin(3t), sin(2t))",
            kind: ExampleKind::ParametricPolar,
        },
        ExampleEntry {
            label: "Kardioide",
            expression: "r = 1 + cos(theta)",
            kind: ExampleKind::ParametricPolar,
        },
        ExampleEntry {
            label: "2D-Wellenfeld",
            expression: "sin(x) * cos(y)",
            kind: ExampleKind::Field2D,
        },
        ExampleEntry {
            label: "Einheitskreis",
            expression: "x^2 + y^2 = 1",
            kind: ExampleKind::Implicit,
        },
        ExampleEntry {
            label: "Kreisfläche",
            expression: "x^2 + y^2 <= 4",
            kind: ExampleKind::Implicit,
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn en_and_de_tables_have_matching_cardinality_and_non_empty_entries() {
        assert_eq!(EN.syntax_rows.len(), DE.syntax_rows.len());
        assert_eq!(EN.examples.len(), DE.examples.len());

        for (en, de) in EN.syntax_rows.iter().zip(DE.syntax_rows.iter()) {
            assert_eq!(en.0, de.0);
            assert!(!en.1.is_empty());
            assert!(!de.1.is_empty());
        }
        for (en, de) in EN.examples.iter().zip(DE.examples.iter()) {
            assert_eq!(en.expression, de.expression);
            assert_eq!(en.kind, de.kind);
            assert!(!en.label.is_empty());
            assert!(!de.label.is_empty());
        }
        assert!(!EN.empty_output.is_empty() && !DE.empty_output.is_empty());
        assert!(!EN.about_summary.is_empty() && !DE.about_summary.is_empty());
        assert!(!EN.about_copyright.is_empty() && !DE.about_copyright.is_empty());
    }

    #[test]
    fn diagnostics_localize_cleanly_in_english_and_german() {
        let diag = Diagnostic::new(DiagnosticKind::ExpectedOperand, None);
        let en = Language::English.format_diagnostic(&diag);
        let de = Language::German.format_diagnostic(&diag);
        assert!(en.contains("parenthesis"));
        assert!(!en.contains("'('"));
        assert!(de.contains("Klammer"));
        assert!(!de.contains("'('"));
        assert_ne!(en, de);
    }
}
