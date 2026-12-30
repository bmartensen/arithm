pub mod ast;
pub mod classify;
pub mod eval;
pub mod lexer;
pub mod parser;

pub use ast::{CompareOp, Diagnostic, DiagnosticKind, Expr, Span};
pub use classify::{
    BoundsOverride, EvalOutcome, Explicit1DItem, Field2DItem, Implicit2DItem, Parametric2DItem,
    PlotScene, Polar2DItem, classify_and_evaluate, format_scalar,
};
pub use eval::{BUILTIN_CONSTANTS, BUILTIN_FUNCTIONS, EvalEnv};
use lexer::TokenKind;
pub use parser::parse_program;

/// Parse and evaluate or classify a user input expression string.
pub fn evaluate_input(input: &str) -> Result<EvalOutcome, Diagnostic> {
    if input.trim().is_empty() {
        return Ok(EvalOutcome::Empty);
    }
    let program = parse_program(input)?;
    classify_and_evaluate(&program).map_err(|diag| narrow_to_unknown_name(input, diag))
}

/// Narrow the span of an unknown name from its statement to the name itself. The right side of
/// `=` or `:=` comes first, because a name on the left side may be the one being defined.
fn narrow_to_unknown_name(input: &str, mut diag: Diagnostic) -> Diagnostic {
    let (DiagnosticKind::UnknownVariable(name) | DiagnosticKind::UnknownFunction(name)) =
        &diag.kind
    else {
        return diag;
    };
    let Some(stmt) = diag.span else {
        return diag;
    };
    let Ok(tokens) = lexer::tokenize(&input[stmt.start..stmt.end]) else {
        return diag;
    };
    let is_name = |token: &&lexer::Token| matches!(&token.kind, TokenKind::Ident(n) if n == name);
    let right_side = tokens
        .iter()
        .position(|t| matches!(t.kind, TokenKind::Assign | TokenKind::ColonEqual))
        .map_or(0, |i| i + 1);
    if let Some(token) = tokens[right_side..]
        .iter()
        .find(is_name)
        .or_else(|| tokens.iter().find(is_name))
    {
        diag.span = Some(Span::new(
            stmt.start + token.span.start,
            stmt.start + token.span.end,
        ));
    }
    diag
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(input: &str) -> f64 {
        match evaluate_input(input).expect("expected valid scalar") {
            EvalOutcome::Scalar { value, .. } => value,
            other => panic!("expected scalar for '{input}', got {other:?}"),
        }
    }

    fn plot(input: &str) -> PlotScene {
        match evaluate_input(input).expect("expected valid plot") {
            EvalOutcome::Plot(scene) => *scene,
            other => panic!("expected plot for '{input}', got {other:?}"),
        }
    }

    fn err_kind(input: &str) -> DiagnosticKind {
        evaluate_input(input)
            .expect_err(&format!("expected error for '{input}'"))
            .kind
    }

    fn err_text(input: &str) -> &str {
        let span = evaluate_input(input).expect_err(input).span.expect(input);
        &input[span.start..span.end]
    }

    #[test]
    fn error_spans_point_at_the_cause() {
        assert_eq!(err_text("foo+1"), "foo");
        assert_eq!(err_text("π × foo"), "foo");
        assert_eq!(err_text("1; foo = foo + 1"), "foo");
        assert_eq!(
            evaluate_input("foo = foo + 1").unwrap_err().span,
            Some(Span::new(6, 9))
        );
        assert_eq!(err_text("f(a) = a; 2 + g(1)"), "g");
        assert_eq!(err_text("sin(1); 2*sin(1, 2); 3"), "2*sin(1, 2)");
        assert_eq!(err_text("(1+2"), "(");
    }

    #[test]
    fn exponential_function_chains_hit_the_step_limit() {
        let chain = |last: &str| {
            let mut input = "f0(a) = a".to_owned();
            for i in 1..30 {
                input += &format!("; f{i}(a) = f{0}(a) + f{0}(a)", i - 1);
            }
            format!("{input}; {last}")
        };
        assert_eq!(scalar("f(a) = a + a; g(a) = f(a) + f(a); g(1)"), 4.0);
        assert_eq!(err_kind(&chain("f29(1)")), DiagnosticKind::RecursionLimit);
        assert_eq!(err_kind(&chain("f29(x)")), DiagnosticKind::RecursionLimit);
    }

    #[test]
    fn scalar_arithmetic_and_precedence() {
        assert_eq!(scalar("1+1"), 2.0);
        assert_eq!(scalar("2 + 3 * 4"), 14.0);
        assert_eq!(scalar("(2 + 3) * 4"), 20.0);
        assert_eq!(scalar("2^3^2"), 512.0); // right-associative
        assert_eq!(scalar("-2^2"), -4.0);
        assert_eq!(scalar("(-2)^2"), 4.0);
        assert_eq!(scalar("(-2)^3"), -8.0);
        assert_eq!(scalar("2^-3"), 0.125);
        assert_eq!(scalar("--5"), 5.0);
        assert_eq!(scalar("+-5"), -5.0);
        assert_eq!(scalar("-+5"), -5.0);
        assert_eq!(scalar("0^0"), 1.0);
        assert_eq!(scalar("5!"), 120.0);
        assert_eq!(scalar("0!"), 1.0);
        assert_eq!(scalar("-5!"), -120.0);
        assert_eq!(scalar("2^3!"), 64.0);
        assert_eq!(scalar("2!^3"), 8.0);
        assert_eq!(scalar("3!!"), 720.0);
        assert_eq!(scalar("10 % 3"), 1.0);
        assert_eq!(scalar("10 / 2 / 5"), 1.0);
        assert_eq!(scalar("10 - 3 - 2"), 5.0);
    }

    #[test]
    fn all_builtin_functions_and_constants() {
        use std::f64::consts::{E, FRAC_PI_2, FRAC_PI_4, PI, TAU};

        assert!((scalar("pi") - PI).abs() < 1e-12);
        assert!((scalar("PI") - PI).abs() < 1e-12);
        assert!((scalar("e") - E).abs() < 1e-12);
        assert!((scalar("E") - E).abs() < 1e-12);
        assert!((scalar("tau") - TAU).abs() < 1e-12);
        assert!((scalar("TAU") - TAU).abs() < 1e-12);

        assert!((scalar("sin(pi/2)") - 1.0).abs() < 1e-12);
        assert!((scalar("SIN(pi/2)") - 1.0).abs() < 1e-12);
        assert!((scalar("cos(pi)") + 1.0).abs() < 1e-12);
        assert!((scalar("tan(pi/4)") - 1.0).abs() < 1e-12);
        assert!((scalar("asin(1)") - FRAC_PI_2).abs() < 1e-12);
        assert!((scalar("acos(0)") - FRAC_PI_2).abs() < 1e-12);
        assert!((scalar("atan(1)") - FRAC_PI_4).abs() < 1e-12);
        assert!((scalar("atan2(1, 1)") - FRAC_PI_4).abs() < 1e-12);

        assert!((scalar("sinh(0)")).abs() < 1e-12);
        assert!((scalar("cosh(0)") - 1.0).abs() < 1e-12);
        assert!((scalar("tanh(0)")).abs() < 1e-12);

        assert_eq!(scalar("sqrt(9)"), 3.0);
        assert_eq!(scalar("cbrt(-8)"), -2.0);
        assert_eq!(scalar("abs(-4.5)"), 4.5);
        assert_eq!(scalar("sign(-7)"), -1.0);
        assert_eq!(scalar("sign(0)"), 0.0);
        assert_eq!(scalar("sign(7)"), 1.0);
        assert_eq!(scalar("sgn(-2)"), -1.0);
        assert_eq!(scalar("floor(2.9)"), 2.0);
        assert_eq!(scalar("floor(-2.1)"), -3.0);
        assert_eq!(scalar("ceil(2.1)"), 3.0);
        assert_eq!(scalar("round(2.6)"), 3.0);

        assert!((scalar("exp(1)") - E).abs() < 1e-12);
        assert!((scalar("ln(e^3)") - 3.0).abs() < 1e-12);
        assert!((scalar("log(1000)") - 3.0).abs() < 1e-12);
        assert!((scalar("log(8, 2)") - 3.0).abs() < 1e-12);
        assert!((scalar("log10(1000)") - 3.0).abs() < 1e-12);
        assert!((scalar("log2(1024)") - 10.0).abs() < 1e-12);

        assert_eq!(scalar("min(3, -1, 5)"), -1.0);
        assert_eq!(scalar("min(42)"), 42.0);
        assert_eq!(scalar("max(3, -1, 5)"), 5.0);
        assert_eq!(scalar("max(-7)"), -7.0);
        assert_eq!(scalar("clamp(15, 0, 10)"), 10.0);
        assert_eq!(scalar("clamp(-5, 0, 10)"), 0.0);
        assert_eq!(scalar("clamp(5, 0, 10)"), 5.0);
        assert_eq!(scalar("mod(7, 3)"), 1.0);
        assert_eq!(scalar("mod(-1, 3)"), 2.0);
    }

    #[test]
    fn scientific_notation_and_number_literals() {
        assert!((scalar(".5") - 0.5).abs() < 1e-12);
        assert_eq!(scalar("5."), 5.0);
        assert!((scalar("1e-3") - 0.001).abs() < 1e-15);
        assert_eq!(scalar("2.5E+6"), 2_500_000.0);
        assert_eq!(scalar("1e0"), 1.0);
        assert!((scalar("2e") - 2.0 * std::f64::consts::E).abs() < 1e-12);
        assert!((scalar("2e^2") - 2.0 * std::f64::consts::E.powi(2)).abs() < 1e-12);
        assert!(scalar("1e999").is_infinite());

        let s = plot("1e-2x");
        assert!((s.env.eval_1d(&s.curves_1d[0].expr, "x", 50.0) - 0.5).abs() < 1e-12);

        assert!(matches!(err_kind("."), DiagnosticKind::InvalidNumber(_)));
        assert!(matches!(err_kind("..5"), DiagnosticKind::InvalidNumber(_)));
        assert!(matches!(
            err_kind("1.2.3"),
            DiagnosticKind::InvalidNumber(ref s) if s == "1.2.3"
        ));
        assert!(matches!(
            err_kind("1e2.3"),
            DiagnosticKind::InvalidNumber(ref s) if s == "1e2.3"
        ));
        assert_eq!(err_kind("2 3"), DiagnosticKind::ExpectedSemicolonOrEnd);
        assert_eq!(err_kind("1 2 3"), DiagnosticKind::ExpectedSemicolonOrEnd);
    }

    #[test]
    fn implicit_multiplication_variables_and_user_functions() {
        assert_eq!(scalar("a = 3; 2a + 1"), 7.0);
        assert_eq!(scalar("a = 4; 2(a + 1)"), 10.0);
        assert_eq!(scalar("(2+1)(3+1)"), 12.0);
        assert!((scalar("2sin(pi/6)") - 1.0).abs() < 1e-12);
        assert!((scalar("sin(pi/2)cos(0)") - 1.0).abs() < 1e-12);
        assert!((scalar("pi(2)") - std::f64::consts::TAU).abs() < 1e-12);
        assert!((scalar("PI(2)") - std::f64::consts::TAU).abs() < 1e-12);

        let poly = plot("x(x + 1)");
        assert_eq!(poly.env.eval_1d(&poly.curves_1d[0].expr, "x", 3.0), 12.0);

        // User functions: single-arg, multi-arg, composed, and unreferenced plot defs.
        assert_eq!(scalar("f(u) = u^2 + 1; f(4)"), 17.0);
        assert_eq!(scalar("hyp(a, b) = sqrt(a^2 + b^2); hyp(3, 4)"), 5.0);
        assert_eq!(scalar("f(u) = u + 1; g(v) = f(v) * 2; g(5)"), 12.0);

        let fn_1d = plot("f(x) = x^2");
        assert_eq!(fn_1d.curves_1d.len(), 1);
        assert_eq!(fn_1d.curves_1d[0].label, "f(x)");

        let fn_polar = plot("f(theta) = 1 + cos(theta)");
        assert_eq!(fn_polar.polars.len(), 1);

        let fn_2d = plot("f(x, y) = x * y");
        assert!(fn_2d.field.is_some());

        // Variable reassignment between scalar and expression variables must not leave stale shadowing.
        assert_eq!(scalar("a = 5; a = 9; a"), 9.0);
        let reassigned_to_expr = plot("a = 5; a = sin(x); a + 1");
        assert_eq!(reassigned_to_expr.curves_1d.len(), 2);
        let val = reassigned_to_expr.env.eval_1d(
            &reassigned_to_expr.curves_1d[1].expr,
            "x",
            std::f64::consts::FRAC_PI_2,
        );
        assert!((val - 2.0).abs() < 1e-12);

        let reassigned_to_scalar = plot("a = sin(x); a = 5; y = a + x");
        assert_eq!(reassigned_to_scalar.curves_1d.len(), 2);
        assert_eq!(
            reassigned_to_scalar
                .env
                .eval_1d(&reassigned_to_scalar.curves_1d[1].expr, "x", 3.0),
            8.0
        );
    }

    #[test]
    fn equality_and_scalar_relations() {
        assert_eq!(scalar("a = 5; a == 5"), 1.0);
        assert_eq!(scalar("a = 5; a == 6"), 0.0);
        assert_eq!(scalar("a = 5; a == 6; a"), 5.0); // `==` must not overwrite `a`
        assert_eq!(scalar("0.1 + 0.2 == 0.3"), 1.0);
        assert_eq!(scalar("3 < 4"), 1.0);
        assert_eq!(scalar("4 < 4"), 0.0);
        assert_eq!(scalar("4 <= 4"), 1.0);
        assert_eq!(scalar("5 > 6"), 0.0);
        assert_eq!(scalar("5 >= 5"), 1.0);

        let implicit_eq = plot("y == sin(x)");
        assert_eq!(implicit_eq.implicits.len(), 1);
        assert!(implicit_eq.curves_1d.is_empty());

        let implicit_y = plot("y = y^2 + x");
        assert_eq!(implicit_y.implicits.len(), 1);

        let vertical = plot("x = 2");
        assert_eq!(vertical.implicits.len(), 1);
    }

    #[test]
    fn explicit_1d_and_legacy_syntax() {
        let s1 = plot("sin(x)");
        assert_eq!(s1.curves_1d.len(), 1);
        assert!(!s1.curves_1d[0].show_label);

        let s2 = plot("g := sin(x); h := cos(x)");
        assert_eq!(s2.curves_1d.len(), 2);
        assert_eq!(s2.curves_1d[0].label, "g(x)");
        assert_eq!(s2.curves_1d[1].label, "h(x)");

        let s3 = plot("a = 2; sin(a*x); x_min = 0; x_max = 10; y_min = -2; y_max = 2");
        assert_eq!(s3.curves_1d.len(), 1);
        assert_eq!(s3.bounds.x_min, Some(0.0));
        assert_eq!(s3.bounds.x_max, Some(10.0));
        assert_eq!(s3.bounds.y_min, Some(-2.0));
        assert_eq!(s3.bounds.y_max, Some(2.0));
        let y_val = s3
            .env
            .eval_1d(&s3.curves_1d[0].expr, "x", std::f64::consts::FRAC_PI_4);
        assert!((y_val - 1.0).abs() < 1e-12);

        let s4 = plot("y = 2x + 1");
        assert_eq!(s4.curves_1d.len(), 1);
        assert_eq!(s4.env.eval_1d(&s4.curves_1d[0].expr, "x", 3.0), 7.0);
    }

    #[test]
    fn parametric_polar_field_and_implicit_modes() {
        let p = plot("(cos(t), sin(t)); t_min = 0; t_max = pi");
        assert_eq!(p.parametrics.len(), 1);
        assert_eq!(p.parametrics[0].param, "t");
        assert_eq!(p.bounds.t_min, Some(0.0));
        assert!((p.bounds.t_max.unwrap() - std::f64::consts::PI).abs() < 1e-12);

        let p_named = plot("p = (cos(t), sin(t))");
        assert_eq!(p_named.parametrics.len(), 1);
        assert_eq!(p_named.parametrics[0].label, "p(t)");

        let pol = plot("r = 1 + cos(theta)");
        assert_eq!(pol.polars.len(), 1);
        assert_eq!(pol.polars[0].param, "theta");

        let pol_bare = plot("1 + cos(theta)");
        assert_eq!(pol_bare.polars.len(), 1);

        let f = plot("sin(x)*cos(y)");
        assert!(f.field.is_some());
        let z = f
            .env
            .eval_2d(&f.field.unwrap().expr, std::f64::consts::FRAC_PI_2, 0.0);
        assert!((z - 1.0).abs() < 1e-12);

        let imp = plot("x^2 + y^2 = 1");
        assert_eq!(imp.implicits.len(), 1);
        assert_eq!(imp.implicits[0].op, CompareOp::Eq);

        let ineq = plot("x^2 + y^2 <= 4");
        assert_eq!(ineq.implicits.len(), 1);
        assert_eq!(ineq.implicits[0].op, CompareOp::Le);
    }

    #[test]
    fn diagnostics_and_error_cases() {
        assert_eq!(err_kind("a : 2"), DiagnosticKind::ExpectedColonEqual);
        assert_eq!(err_kind("2 @ 3"), DiagnosticKind::UnexpectedChar('@'));
        assert_eq!(
            err_kind("1 < x < 2"),
            DiagnosticKind::ExpectedSemicolonOrEnd
        );
        assert_eq!(
            err_kind("a = b = 1"),
            DiagnosticKind::ExpectedSemicolonOrEnd
        );
        assert_eq!(err_kind("1 + 2)"), DiagnosticKind::ExpectedSemicolonOrEnd);
        assert_eq!(err_kind("f(1) := 2"), DiagnosticKind::InvalidFunctionParam);
        assert_eq!(err_kind("1 := 2"), DiagnosticKind::InvalidAssignTarget);
        assert_eq!(err_kind("sin(x) := 2"), DiagnosticKind::InvalidAssignTarget);
        assert_eq!(
            err_kind("sin(1 2)"),
            DiagnosticKind::ExpectedClosingParenAfterArgs("sin".to_owned())
        );
        assert_eq!(
            err_kind("(1, 2, 3)"),
            DiagnosticKind::ExpectedClosingParenTuple
        );
        assert_eq!(err_kind("(1 + 2"), DiagnosticKind::UnclosedOpeningParen);
        assert_eq!(err_kind("1 +"), DiagnosticKind::ExpectedOperand);
        assert_eq!(err_kind("()"), DiagnosticKind::ExpectedOperand);
        assert_eq!(err_kind("min(1, 2,)"), DiagnosticKind::ExpectedOperand);
        assert_eq!(err_kind("min(,1)"), DiagnosticKind::ExpectedOperand);
        assert_eq!(err_kind("sin("), DiagnosticKind::ExpectedOperand);
        assert_eq!(
            err_kind("unknown_var + 1"),
            DiagnosticKind::UnknownVariable("unknown_var".to_owned())
        );
        assert_eq!(
            err_kind("f(u) = u + z"),
            DiagnosticKind::UnknownVariable("z".to_owned())
        );
        assert_eq!(
            err_kind("unknown_fn(2)"),
            DiagnosticKind::UnknownFunction("unknown_fn".to_owned())
        );
        assert_eq!(
            err_kind("unknown_fn(x)"),
            DiagnosticKind::UnknownFunction("unknown_fn".to_owned())
        );

        // Builtin and user function arity must be validated for both scalars and plots.
        assert_eq!(
            err_kind("sin()"),
            DiagnosticKind::WrongArgCount {
                name: "sin".to_owned(),
                expected: 1,
                got: 0
            }
        );
        assert_eq!(
            err_kind("sin(x, 2)"),
            DiagnosticKind::WrongArgCount {
                name: "sin".to_owned(),
                expected: 1,
                got: 2
            }
        );
        assert_eq!(
            err_kind("atan2(x)"),
            DiagnosticKind::WrongArgCount {
                name: "atan2".to_owned(),
                expected: 2,
                got: 1
            }
        );
        assert_eq!(
            err_kind("clamp(x, 0)"),
            DiagnosticKind::WrongArgCount {
                name: "clamp".to_owned(),
                expected: 3,
                got: 2
            }
        );
        assert_eq!(
            err_kind("log()"),
            DiagnosticKind::WrongArgCountRange {
                name: "log".to_owned(),
                min: 1,
                max: 2
            }
        );
        assert_eq!(
            err_kind("log(x, 2, 3)"),
            DiagnosticKind::WrongArgCountRange {
                name: "log".to_owned(),
                min: 1,
                max: 2
            }
        );
        assert_eq!(
            err_kind("min()"),
            DiagnosticKind::MinOneArg("min".to_owned())
        );
        assert_eq!(
            err_kind("max()"),
            DiagnosticKind::MinOneArg("max".to_owned())
        );
        assert_eq!(
            err_kind("f(a) = a; f(1, 2)"),
            DiagnosticKind::WrongArgCount {
                name: "f".to_owned(),
                expected: 1,
                got: 2
            }
        );

        // Nested tuples and invalid ranges / variable combinations.
        assert_eq!(err_kind("(1, 2) + 3"), DiagnosticKind::TupleInScalar);
        assert_eq!(err_kind("(x, 1) + 2"), DiagnosticKind::TupleInScalar);
        assert_eq!(err_kind("sin((t, t))"), DiagnosticKind::TupleInScalar);
        assert_eq!(err_kind("((t, t), t)"), DiagnosticKind::TupleInScalar);
        assert_eq!(err_kind("x_min = (1, 2)"), DiagnosticKind::TupleInScalar);
        assert_eq!(
            err_kind("x_min = x"),
            DiagnosticKind::RangeMustBeNumber("x_min".to_owned())
        );
        assert_eq!(
            err_kind("x_min = 1/0"),
            DiagnosticKind::RangeMustBeFinite("x_min".to_owned())
        );
        assert_eq!(
            err_kind("z = x + t"),
            DiagnosticKind::UnsupportedVarCombination("z".to_owned())
        );
        assert_eq!(err_kind("x + theta"), DiagnosticKind::IncompatiblePlotVars);
        assert_eq!(
            err_kind("(t, theta)"),
            DiagnosticKind::ParametricSingleParam
        );
    }

    #[test]
    fn domain_safety_and_nan_propagation() {
        assert!(scalar("1 / 0").is_infinite());
        assert!(scalar("-1 / 0").is_infinite());
        assert!(scalar("0 / 0").is_nan());
        assert!(scalar("10 % 0").is_nan());
        assert!(scalar("mod(10, 0)").is_nan());
        assert!(scalar("sqrt(-1)").is_nan());
        assert!(scalar("ln(-1)").is_nan());
        assert!(scalar("asin(2)").is_nan());
        assert!(scalar("(-1)!").is_nan());
        assert!(scalar("0.5!").is_nan());
        assert!(scalar("(1/0)!").is_nan());
        assert!(scalar("170!").is_finite());
        assert!(scalar("171!").is_infinite());
        assert!(scalar("1e20!").is_infinite());

        // `clamp`, `min`, and `max` must never panic or fabricate +/-inf on NaN inputs.
        assert!(scalar("clamp(5, sqrt(-1), 10)").is_nan());
        assert!(scalar("clamp(5, 0, sqrt(-1))").is_nan());
        assert!(scalar("clamp(sqrt(-1), 0, 10)").is_nan());
        assert!(scalar("clamp(5, 10, 0)").is_nan());
        assert!(scalar("min(sqrt(-1))").is_nan());
        assert!(scalar("max(sqrt(-1))").is_nan());
        assert!(scalar("min(sqrt(-1), 5)").is_nan());
        assert!(scalar("max(5, sqrt(-1))").is_nan());
        assert!(scalar("sign(sqrt(-1))").is_nan());
    }

    #[test]
    fn deep_nesting_long_chains_and_recursion_hardening() {
        // Empty and semicolon-only inputs.
        assert!(matches!(evaluate_input("").unwrap(), EvalOutcome::Empty));
        assert!(matches!(evaluate_input("   ").unwrap(), EvalOutcome::Empty));
        assert!(matches!(evaluate_input(";;;").unwrap(), EvalOutcome::Empty));
        assert_eq!(scalar("; 1 + 1 ;"), 2.0);

        // Long flat chains must work without tripping call-recursion limits.
        let sum_100 = vec!["1"; 100].join("+");
        assert_eq!(scalar(&sum_100), 100.0);
        let prod_100 = vec!["1"; 100].join("*");
        assert_eq!(scalar(&prod_100), 1.0);

        // Deep nesting must return RecursionLimit cleanly without overflowing the stack.
        let deep_parens = format!("{}1{}", "(".repeat(500), ")".repeat(500));
        assert_eq!(err_kind(&deep_parens), DiagnosticKind::RecursionLimit);

        let deep_unary = format!("{}1", "-".repeat(500));
        assert_eq!(err_kind(&deep_unary), DiagnosticKind::RecursionLimit);

        let deep_pow = vec!["2"; 500].join("^");
        assert_eq!(err_kind(&deep_pow), DiagnosticKind::RecursionLimit);

        let deep_calls = format!("{}1{}", "sin(".repeat(200), ")".repeat(200));
        assert_eq!(err_kind(&deep_calls), DiagnosticKind::RecursionLimit);

        let huge_flat = vec!["1"; 3000].join("+");
        assert_eq!(err_kind(&huge_flat), DiagnosticKind::RecursionLimit);

        // Cyclic function definitions and expression variables must terminate safely.
        assert_eq!(
            err_kind("f(x) = x; f(x) = f(x) + 1; f(1)"),
            DiagnosticKind::RecursionLimit
        );
        assert_eq!(
            err_kind("f(x) = x; g(x) = f(x); f(x) = g(x); f(1)"),
            DiagnosticKind::RecursionLimit
        );
        assert_eq!(
            err_kind("a = x; a = a + 1; a + 1"),
            DiagnosticKind::RecursionLimit
        );
        assert_eq!(err_kind("a = x; a = a + 1"), DiagnosticKind::RecursionLimit);
    }

    #[test]
    fn scalar_formatting() {
        assert_eq!(format_scalar(2.0), "2");
        assert_eq!(format_scalar(-0.0), "0");
        assert_eq!(format_scalar(0.25), "0.25");
        assert_eq!(format_scalar(0.1 + 0.2), "0.3");
        assert_eq!(format_scalar(1e-7), "1e-7");
        assert_eq!(format_scalar(1e12), "1e12");
        assert_eq!(format_scalar(f64::INFINITY), "∞");
        assert_eq!(format_scalar(f64::NEG_INFINITY), "-∞");
        assert_eq!(format_scalar(f64::NAN), "NaN");
    }

    #[test]
    fn unicode_and_combined_expressions() {
        assert!((scalar("2 × π ÷ τ") - 1.0).abs() < 1e-12);
        assert_eq!(scalar("3 · 4"), 12.0);
        assert_eq!(scalar("5 − 3"), 2.0);
        assert_eq!(scalar("4 ≤ 4"), 1.0);
        assert_eq!(scalar("5 ≥ 6"), 0.0);

        let combined = plot("x^2 + y^2 ≤ 4; y = x");
        assert_eq!(combined.implicits.len(), 1);
        assert_eq!(combined.implicits[0].op, CompareOp::Le);
        assert_eq!(combined.curves_1d.len(), 1);

        let polar_unicode = plot("r = 1 + cos(θ)");
        assert_eq!(polar_unicode.polars.len(), 1);
    }
}
