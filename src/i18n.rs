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

pub struct SyntaxEntry {
    pub expression: &'static str,
    pub try_expr: &'static str,
    pub description: &'static str,
    pub kind: Option<ExampleKind>,
}

pub struct SyntaxSection {
    pub heading: &'static str,
    pub entries: &'static [SyntaxEntry],
}

pub struct FunctionGroup {
    pub heading: &'static str,
    pub names: &'static str,
}

pub struct ShortcutEntry {
    pub shortcut: &'static str,
    pub description: &'static str,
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
    pub examples_heading: &'static str,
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
    pub syntax_functions_heading: &'static str,
    pub syntax_shortcuts_heading: &'static str,
    pub about_summary: &'static str,
    pub about_author_label: &'static str,
    pub about_author_value: &'static str,
    pub about_license_label: &'static str,
    pub about_license_value: &'static str,
    pub about_source_label: &'static str,
    pub version_label: &'static str,
    pub close_label: &'static str,
    pub licenses_intro: &'static str,
    pub licenses_filter_hint: &'static str,
    pub licenses_view_components: &'static str,
    pub licenses_view_texts: &'static str,
    pub licenses_crates_heading: &'static str,
    pub licenses_fonts_heading: &'static str,
    pub licenses_full_texts_heading: &'static str,
    pub licenses_empty_filter: &'static str,
    pub range_prefix: &'static str,
    pub field_prefix: &'static str,
    pub implicit_prefix: &'static str,
    pub parametric_prefix: &'static str,
    pub polar_prefix: &'static str,
    pub syntax_sections: &'static [SyntaxSection],
    pub function_groups: &'static [FunctionGroup],
    pub shortcuts: &'static [ShortcutEntry],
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
    toggle_panel: "Examples & appearance",
    info_button: "Info & syntax (F1)",
    examples_heading: "Examples",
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
    syntax_functions_heading: "Functions",
    syntax_shortcuts_heading: "Shortcuts",
    about_summary: "Compact offline calculator and 2D mathematical expression visualizer.",
    about_author_label: "Author",
    about_author_value: "Björn Martensen",
    about_license_label: "License",
    about_license_value: "MIT License",
    about_source_label: "Source code",
    version_label: "Version",
    close_label: "Close",
    licenses_intro: "Arithm is released under the MIT License. The Windows build statically links the following open-source components and fallback fonts.",
    licenses_filter_hint: "Filter components or licenses…",
    licenses_view_components: "Components",
    licenses_view_texts: "License texts",
    licenses_crates_heading: "Runtime components",
    licenses_fonts_heading: "Bundled fallback fonts",
    licenses_full_texts_heading: "Full license texts",
    licenses_empty_filter: "No matching components",
    range_prefix: "Function",
    field_prefix: "2D field",
    implicit_prefix: "Implicit",
    parametric_prefix: "Parametric",
    polar_prefix: "Polar",
    syntax_sections: &[
        SyntaxSection {
            heading: "Arithmetic & variables",
            entries: &[
                SyntaxEntry {
                    expression: "1+1, 2^10, 5!",
                    try_expr: "2^10 + 5!",
                    description: "Arithmetic, power, factorial",
                    kind: Some(ExampleKind::Scalar),
                },
                SyntaxEntry {
                    expression: "2x, 2sin(x)",
                    try_expr: "2sin(x)",
                    description: "Implicit multiplication",
                    kind: Some(ExampleKind::Curve1D),
                },
                SyntaxEntry {
                    expression: "pi, e, tau",
                    try_expr: "pi",
                    description: "Built-in constants",
                    kind: Some(ExampleKind::Scalar),
                },
                SyntaxEntry {
                    expression: "a = 2; sin(a*x)",
                    try_expr: "a = 2; sin(a*x)",
                    description: "Variables and multiple curves",
                    kind: Some(ExampleKind::Curve1D),
                },
            ],
        },
        SyntaxSection {
            heading: "Curves & bounds",
            entries: &[
                SyntaxEntry {
                    expression: "g := sin(x); h := cos(x)",
                    try_expr: "g := sin(x); h := cos(x)",
                    description: "Named curves",
                    kind: Some(ExampleKind::Curve1D),
                },
                SyntaxEntry {
                    expression: "x_min = 0; x_max = 10",
                    try_expr: "x_min = 0; x_max = 10; sin(x)",
                    description: "Custom plot bounds",
                    kind: None,
                },
                SyntaxEntry {
                    expression: "(cos(t), sin(t))",
                    try_expr: "(cos(t), sin(t))",
                    description: "Parametric curve in t",
                    kind: Some(ExampleKind::ParametricPolar),
                },
                SyntaxEntry {
                    expression: "r = 1 + cos(theta)",
                    try_expr: "r = 1 + cos(theta)",
                    description: "Polar curve in theta",
                    kind: Some(ExampleKind::ParametricPolar),
                },
            ],
        },
        SyntaxSection {
            heading: "2D fields & implicit",
            entries: &[
                SyntaxEntry {
                    expression: "sin(x)*cos(y)",
                    try_expr: "sin(x)*cos(y)",
                    description: "2D scalar field with contours",
                    kind: Some(ExampleKind::Field2D),
                },
                SyntaxEntry {
                    expression: "x^2 + y^2 = 1",
                    try_expr: "x^2 + y^2 = 1",
                    description: "Implicit 2D curve",
                    kind: Some(ExampleKind::Implicit),
                },
                SyntaxEntry {
                    expression: "x^2 + y^2 <= 4",
                    try_expr: "x^2 + y^2 <= 4",
                    description: "Implicit 2D region",
                    kind: Some(ExampleKind::Implicit),
                },
            ],
        },
    ],
    function_groups: &[
        FunctionGroup {
            heading: "Trigonometry",
            names: "sin, cos, tan, asin, acos, atan, atan2, sinh, cosh, tanh",
        },
        FunctionGroup {
            heading: "Roots & logarithms",
            names: "sqrt, cbrt, exp, ln, log, log2, log10",
        },
        FunctionGroup {
            heading: "Rounding & bounds",
            names: "abs, sign, floor, ceil, round, min, max, clamp, mod",
        },
    ],
    shortcuts: &[
        ShortcutEntry {
            shortcut: "F1",
            description: "Toggle info & syntax",
        },
        ShortcutEntry {
            shortcut: "Esc",
            description: "Close dialog or panel",
        },
        ShortcutEntry {
            shortcut: "Ctrl+Shift+C",
            description: "Copy result or plot",
        },
        ShortcutEntry {
            shortcut: "Double-click",
            description: "Reset plot view",
        },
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
    toggle_panel: "Beispiele & Darstellung",
    info_button: "Info & Syntax (F1)",
    examples_heading: "Beispiele",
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
    syntax_functions_heading: "Funktionen",
    syntax_shortcuts_heading: "Tastenkürzel",
    about_summary: "Kompakter Offline-Rechner und 2D-Visualisierer für mathematische Ausdrücke.",
    about_author_label: "Autor",
    about_author_value: "Björn Martensen",
    about_license_label: "Lizenz",
    about_license_value: "MIT-Lizenz",
    about_source_label: "Quellcode",
    version_label: "Version",
    close_label: "Schließen",
    licenses_intro: "Arithm steht unter der MIT-Lizenz. Die Windows-Version bindet die folgenden Open-Source-Komponenten und Fallback-Schriften statisch ein.",
    licenses_filter_hint: "Komponenten oder Lizenzen filtern…",
    licenses_view_components: "Komponenten",
    licenses_view_texts: "Lizenztexte",
    licenses_crates_heading: "Laufzeit-Komponenten",
    licenses_fonts_heading: "Eingebettete Fallback-Schriften",
    licenses_full_texts_heading: "Vollständige Lizenztexte",
    licenses_empty_filter: "Keine passenden Komponenten",
    range_prefix: "Funktion",
    field_prefix: "2D-Feld",
    implicit_prefix: "Implizit",
    parametric_prefix: "Parametrisch",
    polar_prefix: "Polar",
    syntax_sections: &[
        SyntaxSection {
            heading: "Rechnen & Variablen",
            entries: &[
                SyntaxEntry {
                    expression: "1+1, 2^10, 5!",
                    try_expr: "2^10 + 5!",
                    description: "Grundrechenarten, Potenz, Fakultät",
                    kind: Some(ExampleKind::Scalar),
                },
                SyntaxEntry {
                    expression: "2x, 2sin(x)",
                    try_expr: "2sin(x)",
                    description: "Implizite Multiplikation",
                    kind: Some(ExampleKind::Curve1D),
                },
                SyntaxEntry {
                    expression: "pi, e, tau",
                    try_expr: "pi",
                    description: "Eingebaute Konstanten",
                    kind: Some(ExampleKind::Scalar),
                },
                SyntaxEntry {
                    expression: "a = 2; sin(a*x)",
                    try_expr: "a = 2; sin(a*x)",
                    description: "Variablen und mehrere Kurven",
                    kind: Some(ExampleKind::Curve1D),
                },
            ],
        },
        SyntaxSection {
            heading: "Kurven & Bereiche",
            entries: &[
                SyntaxEntry {
                    expression: "g := sin(x); h := cos(x)",
                    try_expr: "g := sin(x); h := cos(x)",
                    description: "Benannte Kurven",
                    kind: Some(ExampleKind::Curve1D),
                },
                SyntaxEntry {
                    expression: "x_min = 0; x_max = 10",
                    try_expr: "x_min = 0; x_max = 10; sin(x)",
                    description: "Eigene Achsenbereiche",
                    kind: None,
                },
                SyntaxEntry {
                    expression: "(cos(t), sin(t))",
                    try_expr: "(cos(t), sin(t))",
                    description: "Parametrische Kurve in t",
                    kind: Some(ExampleKind::ParametricPolar),
                },
                SyntaxEntry {
                    expression: "r = 1 + cos(theta)",
                    try_expr: "r = 1 + cos(theta)",
                    description: "Polarkurve in theta",
                    kind: Some(ExampleKind::ParametricPolar),
                },
            ],
        },
        SyntaxSection {
            heading: "2D-Felder & Implizit",
            entries: &[
                SyntaxEntry {
                    expression: "sin(x)*cos(y)",
                    try_expr: "sin(x)*cos(y)",
                    description: "2D-Skalarfeld mit Konturen",
                    kind: Some(ExampleKind::Field2D),
                },
                SyntaxEntry {
                    expression: "x^2 + y^2 = 1",
                    try_expr: "x^2 + y^2 = 1",
                    description: "Implizite 2D-Kurve",
                    kind: Some(ExampleKind::Implicit),
                },
                SyntaxEntry {
                    expression: "x^2 + y^2 <= 4",
                    try_expr: "x^2 + y^2 <= 4",
                    description: "Implizite 2D-Fläche",
                    kind: Some(ExampleKind::Implicit),
                },
            ],
        },
    ],
    function_groups: &[
        FunctionGroup {
            heading: "Trigonometrie",
            names: "sin, cos, tan, asin, acos, atan, atan2, sinh, cosh, tanh",
        },
        FunctionGroup {
            heading: "Wurzeln & Logarithmen",
            names: "sqrt, cbrt, exp, ln, log, log2, log10",
        },
        FunctionGroup {
            heading: "Runden & Grenzen",
            names: "abs, sign, floor, ceil, round, min, max, clamp, mod",
        },
    ],
    shortcuts: &[
        ShortcutEntry {
            shortcut: "F1",
            description: "Info & Syntax öffnen",
        },
        ShortcutEntry {
            shortcut: "Esc",
            description: "Dialog oder Leiste schließen",
        },
        ShortcutEntry {
            shortcut: "Strg+Umschalt+C",
            description: "Ergebnis oder Grafik kopieren",
        },
        ShortcutEntry {
            shortcut: "Doppelklick",
            description: "Ansicht zurücksetzen",
        },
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
        assert_eq!(EN.syntax_sections.len(), DE.syntax_sections.len());
        assert_eq!(EN.function_groups.len(), DE.function_groups.len());
        assert_eq!(EN.shortcuts.len(), DE.shortcuts.len());
        assert_eq!(EN.examples.len(), DE.examples.len());

        for (en_sec, de_sec) in EN.syntax_sections.iter().zip(DE.syntax_sections.iter()) {
            assert!(!en_sec.heading.is_empty() && !de_sec.heading.is_empty());
            assert_eq!(en_sec.entries.len(), de_sec.entries.len());
            for (en, de) in en_sec.entries.iter().zip(de_sec.entries.iter()) {
                assert_eq!(en.expression, de.expression);
                assert_eq!(en.try_expr, de.try_expr);
                assert_eq!(en.kind, de.kind);
                assert!(!en.description.is_empty() && !de.description.is_empty());
                assert!(
                    crate::math::evaluate_input(en.try_expr).is_ok(),
                    "syntax try_expr '{}' should evaluate cleanly",
                    en.try_expr
                );
            }
        }
        for (en, de) in EN.function_groups.iter().zip(DE.function_groups.iter()) {
            assert_eq!(en.names, de.names);
            assert!(!en.heading.is_empty() && !de.heading.is_empty());
        }
        for (en, de) in EN.shortcuts.iter().zip(DE.shortcuts.iter()) {
            assert!(!en.shortcut.is_empty() && !de.shortcut.is_empty());
            assert!(!en.description.is_empty() && !de.description.is_empty());
        }
        for (en, de) in EN.examples.iter().zip(DE.examples.iter()) {
            assert_eq!(en.expression, de.expression);
            assert_eq!(en.kind, de.kind);
            assert!(!en.label.is_empty());
            assert!(!de.label.is_empty());
        }
        assert!(!EN.empty_output.is_empty() && !DE.empty_output.is_empty());
        assert!(!EN.about_summary.is_empty() && !DE.about_summary.is_empty());
        assert!(!EN.about_author_value.is_empty() && !DE.about_author_value.is_empty());
        assert!(!EN.licenses_intro.is_empty() && !DE.licenses_intro.is_empty());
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
