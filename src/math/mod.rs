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
pub use eval::EvalEnv;
pub use parser::parse_program;

/// Parse and evaluate or classify a user input expression string.
pub fn evaluate_input(input: &str) -> Result<EvalOutcome, Diagnostic> {
    if input.trim().is_empty() {
        return Ok(EvalOutcome::Empty);
    }
    let program = parse_program(input)?;
    classify_and_evaluate(&program)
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

    #[test]
    fn scalar_arithmetic_and_precedence() {
        assert_eq!(scalar("1+1"), 2.0);
        assert_eq!(scalar("2 + 3 * 4"), 14.0);
        assert_eq!(scalar("(2 + 3) * 4"), 20.0);
        assert_eq!(scalar("2^3^2"), 512.0); // right-associative
        assert_eq!(scalar("-2^2"), -4.0);
        assert_eq!(scalar("2^-3"), 0.125);
        assert_eq!(scalar("5!"), 120.0);
        assert_eq!(scalar("0!"), 1.0);
        assert_eq!(scalar("10 % 3"), 1.0);
        assert!((scalar("sin(pi/2)") - 1.0).abs() < 1e-12);
        assert!((scalar("ln(e^3)") - 3.0).abs() < 1e-12);
        assert!((scalar("log10(1000)") - 3.0).abs() < 1e-12);
        assert!((scalar("log2(1024)") - 10.0).abs() < 1e-12);
        assert!((scalar("log(8, 2)") - 3.0).abs() < 1e-12);
        assert_eq!(scalar("clamp(15, 0, 10)"), 10.0);
        assert_eq!(scalar("min(3, -1, 5)"), -1.0);
        assert_eq!(scalar("max(3, -1, 5)"), 5.0);
    }

    #[test]
    fn implicit_multiplication_and_variables() {
        assert_eq!(scalar("a = 3; 2a + 1"), 7.0);
        assert_eq!(scalar("a = 4; 2(a + 1)"), 10.0);
        assert_eq!(scalar("(2+1)(3+1)"), 12.0);
        assert!((scalar("2sin(pi/6)") - 1.0).abs() < 1e-12);
        assert_eq!(scalar("f(u) = u^2 + 1; f(4)"), 17.0);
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
        let p = plot("(cos(t), sin(t))");
        assert_eq!(p.parametrics.len(), 1);
        assert_eq!(p.parametrics[0].param, "t");

        let pol = plot("r = 1 + cos(theta)");
        assert_eq!(pol.polars.len(), 1);
        assert_eq!(pol.polars[0].param, "theta");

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
    fn diagnostics_and_domain_safety() {
        assert!(evaluate_input("1 +").is_err());
        assert!(evaluate_input("sin(").is_err());
        assert!(evaluate_input("unknown_var + 1").is_err());
        assert!(evaluate_input("unknown_fn(2)").is_err());
        assert!(scalar("1 / 0").is_infinite());
        assert!(scalar("sqrt(-1)").is_nan());
        assert!(scalar("(-1)!").is_nan());
    }

    #[test]
    fn scalar_formatting() {
        assert_eq!(format_scalar(2.0), "2");
        assert_eq!(format_scalar(-0.0), "0");
        assert_eq!(format_scalar(0.25), "0.25");
        assert_eq!(format_scalar(f64::INFINITY), "∞");
        assert_eq!(format_scalar(f64::NAN), "NaN");
    }

    #[test]
    fn unicode_and_combined_expressions() {
        assert!((scalar("2 × π ÷ τ") - 1.0).abs() < 1e-12);
        assert_eq!(scalar("5 − 3"), 2.0);

        let combined = plot("x^2 + y^2 ≤ 4; y = x");
        assert_eq!(combined.implicits.len(), 1);
        assert_eq!(combined.implicits[0].op, CompareOp::Le);
        assert_eq!(combined.curves_1d.len(), 1);

        let polar_unicode = plot("r = 1 + cos(θ)");
        assert_eq!(polar_unicode.polars.len(), 1);
    }
}
