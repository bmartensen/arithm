use std::fmt;

/// Byte range in the original input string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// Typed diagnostic variants so UI layers can render localized, natural error messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticKind {
    ExpectedColonEqual,
    InvalidNumber(String),
    UnexpectedChar(char),
    ExpectedSemicolonOrEnd,
    InvalidFunctionParam,
    InvalidAssignTarget,
    ExpectedClosingParenAfterArgs(String),
    ExpectedClosingParenTuple,
    UnclosedOpeningParen,
    ExpectedOperand,
    RecursionLimit,
    UnknownVariable(String),
    UnknownFunction(String),
    WrongArgCount {
        name: String,
        expected: usize,
        got: usize,
    },
    WrongArgCountRange {
        name: String,
        min: usize,
        max: usize,
    },
    MinOneArg(String),
    TupleInScalar,
    RangeMustBeNumber(String),
    RangeMustBeFinite(String),
    UnsupportedVarCombination(String),
    IncompatiblePlotVars,
    ParametricSingleParam,
}

impl DiagnosticKind {
    /// Stable snake-case name for other programs. Never rename an existing one.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ExpectedColonEqual => "expected_colon_equal",
            Self::InvalidNumber(_) => "invalid_number",
            Self::UnexpectedChar(_) => "unexpected_char",
            Self::ExpectedSemicolonOrEnd => "expected_semicolon_or_end",
            Self::InvalidFunctionParam => "invalid_function_param",
            Self::InvalidAssignTarget => "invalid_assign_target",
            Self::ExpectedClosingParenAfterArgs(_) => "expected_closing_paren_after_args",
            Self::ExpectedClosingParenTuple => "expected_closing_paren_tuple",
            Self::UnclosedOpeningParen => "unclosed_opening_paren",
            Self::ExpectedOperand => "expected_operand",
            Self::RecursionLimit => "recursion_limit",
            Self::UnknownVariable(_) => "unknown_variable",
            Self::UnknownFunction(_) => "unknown_function",
            Self::WrongArgCount { .. } => "wrong_arg_count",
            Self::WrongArgCountRange { .. } => "wrong_arg_count_range",
            Self::MinOneArg(_) => "min_one_arg",
            Self::TupleInScalar => "tuple_in_scalar",
            Self::RangeMustBeNumber(_) => "range_must_be_number",
            Self::RangeMustBeFinite(_) => "range_must_be_finite",
            Self::UnsupportedVarCombination(_) => "unsupported_var_combination",
            Self::IncompatiblePlotVars => "incompatible_plot_vars",
            Self::ParametricSingleParam => "parametric_single_param",
        }
    }
}

/// Structured diagnostic returned when lexing, parsing, or classifying fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub span: Option<Span>,
}

impl Diagnostic {
    pub const fn new(kind: DiagnosticKind, span: Option<Span>) -> Self {
        Self { kind, span }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            DiagnosticKind::ExpectedColonEqual => {
                write!(f, "Expected ':=' assignment operator")
            }
            DiagnosticKind::InvalidNumber(s) => write!(f, "Invalid number '{s}'"),
            DiagnosticKind::UnexpectedChar(c) => write!(f, "Unexpected character '{c}'"),
            DiagnosticKind::ExpectedSemicolonOrEnd => write!(f, "Expected ';' or end of input"),
            DiagnosticKind::InvalidFunctionParam => {
                write!(f, "Function parameters must be variable names")
            }
            DiagnosticKind::InvalidAssignTarget => {
                write!(
                    f,
                    "Left side of ':=' must be a variable or function definition"
                )
            }
            DiagnosticKind::ExpectedClosingParenAfterArgs(name) => {
                write!(
                    f,
                    "Expected closing parenthesis after arguments to '{name}'"
                )
            }
            DiagnosticKind::ExpectedClosingParenTuple => {
                write!(f, "Expected closing parenthesis for coordinate tuple")
            }
            DiagnosticKind::UnclosedOpeningParen => write!(f, "Unclosed opening parenthesis"),
            DiagnosticKind::ExpectedOperand => {
                write!(
                    f,
                    "Expected a number, variable, function, or opening parenthesis"
                )
            }
            DiagnosticKind::RecursionLimit => {
                write!(f, "Maximum nesting or recursion depth exceeded")
            }
            DiagnosticKind::UnknownVariable(name) => write!(f, "Unknown variable '{name}'"),
            DiagnosticKind::UnknownFunction(name) => write!(f, "Unknown function '{name}'"),
            DiagnosticKind::WrongArgCount {
                name,
                expected,
                got,
            } => write!(
                f,
                "Function '{name}' expects {expected} argument(s), got {got}"
            ),
            DiagnosticKind::WrongArgCountRange { name, min, max } => {
                write!(f, "Function '{name}' expects {min} or {max} arguments")
            }
            DiagnosticKind::MinOneArg(name) => {
                write!(f, "Function '{name}' expects at least 1 argument")
            }
            DiagnosticKind::TupleInScalar => {
                write!(
                    f,
                    "Coordinate tuple cannot be used inside a scalar expression"
                )
            }
            DiagnosticKind::RangeMustBeNumber(name) => {
                write!(f, "Range setting '{name}' must evaluate to a number")
            }
            DiagnosticKind::RangeMustBeFinite(name) => {
                write!(f, "Range setting '{name}' must be finite")
            }
            DiagnosticKind::UnsupportedVarCombination(name) => {
                write!(f, "Unsupported variable combination in '{name}'")
            }
            DiagnosticKind::IncompatiblePlotVars => {
                write!(
                    f,
                    "Cannot combine those plot variables in a single expression"
                )
            }
            DiagnosticKind::ParametricSingleParam => {
                write!(f, "Parametric curve must use one parameter (t or theta)")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Pos,
    Neg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Eq,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CompareOp {
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Eq => "=",
            Self::Lt => "<",
            Self::Le => "≤",
            Self::Gt => ">",
            Self::Ge => "≥",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(f64),
    Ident(String),
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Factorial(Box<Expr>),
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
    Tuple(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Assign {
        name: String,
        expr: Expr,
    },
    FuncDef {
        name: String,
        params: Vec<String>,
        expr: Expr,
    },
    Relation {
        op: CompareOp,
        left: Expr,
        right: Expr,
        source: String,
    },
    Expr {
        expr: Expr,
        source: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub statements: Vec<Stmt>,
    /// Byte range of each statement in the input, parallel to `statements`.
    pub spans: Vec<Span>,
}
