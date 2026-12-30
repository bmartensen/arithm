use std::collections::{BTreeSet, HashSet};

use crate::math::ast::{BinOp, CompareOp, Diagnostic, DiagnosticKind, Expr, Program, Stmt};
use crate::math::eval::{
    EvalEnv, UserFunction, builtin_constant, is_builtin_function, validate_builtin_arity,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoundsOverride {
    pub x_min: Option<f64>,
    pub x_max: Option<f64>,
    pub y_min: Option<f64>,
    pub y_max: Option<f64>,
    pub t_min: Option<f64>,
    pub t_max: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Explicit1DItem {
    pub label: String,
    pub show_label: bool,
    pub expr: Expr,
}

#[derive(Debug, Clone)]
pub struct Parametric2DItem {
    pub label: String,
    pub param: String,
    pub x_expr: Expr,
    pub y_expr: Expr,
}

#[derive(Debug, Clone)]
pub struct Polar2DItem {
    pub label: String,
    pub param: String,
    pub r_expr: Expr,
}

#[derive(Debug, Clone)]
pub struct Field2DItem {
    pub label: String,
    pub expr: Expr,
}

#[derive(Debug, Clone)]
pub struct Implicit2DItem {
    pub label: String,
    pub op: CompareOp,
    /// Zero-level expression: `left - right`.
    pub diff_expr: Expr,
}

#[derive(Debug, Clone)]
pub struct PlotScene {
    pub env: EvalEnv,
    pub bounds: BoundsOverride,
    pub field: Option<Field2DItem>,
    pub implicits: Vec<Implicit2DItem>,
    pub curves_1d: Vec<Explicit1DItem>,
    pub parametrics: Vec<Parametric2DItem>,
    pub polars: Vec<Polar2DItem>,
}

impl PlotScene {
    pub fn is_empty(&self) -> bool {
        self.field.is_none()
            && self.implicits.is_empty()
            && self.curves_1d.is_empty()
            && self.parametrics.is_empty()
            && self.polars.is_empty()
    }

    /// Name of the plot type of every item, in a fixed order by type.
    pub fn item_kinds(&self) -> Vec<&'static str> {
        [
            ("explicit", self.curves_1d.len()),
            ("parametric", self.parametrics.len()),
            ("polar", self.polars.len()),
            ("field", usize::from(self.field.is_some())),
            ("implicit", self.implicits.len()),
        ]
        .into_iter()
        .flat_map(|(kind, count)| std::iter::repeat_n(kind, count))
        .collect()
    }

    /// Evaluate every item once, so that one beyond the evaluation limits is an error
    /// instead of an empty plot that is slow to compute.
    fn ensure_within_limits(&self) -> Result<(), Diagnostic> {
        let exprs = (self.curves_1d.iter().map(|c| &c.expr))
            .chain(self.parametrics.iter().flat_map(|p| [&p.x_expr, &p.y_expr]))
            .chain(self.polars.iter().map(|p| &p.r_expr))
            .chain(self.field.iter().map(|f| &f.expr))
            .chain(self.implicits.iter().map(|i| &i.diff_expr));
        for expr in exprs {
            if let Err(diag) = self.env.probe(expr)
                && diag.kind == DiagnosticKind::RecursionLimit
            {
                return Err(diag);
            }
        }
        Ok(())
    }

    pub fn has_multiple_items(&self) -> bool {
        let count = usize::from(self.field.is_some())
            + self.implicits.len()
            + self.curves_1d.len()
            + self.parametrics.len()
            + self.polars.len();
        count > 1
    }
}

#[derive(Debug, Clone)]
pub enum EvalOutcome {
    Empty,
    Scalar { value: f64, formatted: String },
    Plot(Box<PlotScene>),
}

pub fn classify_and_evaluate(program: &Program) -> Result<EvalOutcome, Diagnostic> {
    let mut current = 0;
    classify_statements(program, &mut current).map_err(|mut diag| {
        // Evaluation works on the AST without positions, so point at the failing statement.
        if diag.span.is_none() {
            diag.span = program.spans.get(current).copied();
        }
        diag
    })
}

fn classify_statements(program: &Program, current: &mut usize) -> Result<EvalOutcome, Diagnostic> {
    if program.statements.is_empty() {
        return Ok(EvalOutcome::Empty);
    }

    let mut env = EvalEnv::default();
    let mut bounds = BoundsOverride::default();
    let mut field: Option<Field2DItem> = None;
    let mut implicits: Vec<Implicit2DItem> = Vec::new();
    let mut curves_1d: Vec<Explicit1DItem> = Vec::new();
    let mut parametrics: Vec<Parametric2DItem> = Vec::new();
    let mut polars: Vec<Polar2DItem> = Vec::new();
    let mut last_scalar: Option<f64> = None;
    let mut pending_func_defs: Vec<(String, Vec<String>, Expr)> = Vec::new();
    let mut referenced_funcs: HashSet<String> = HashSet::new();

    for (index, stmt) in program.statements.iter().enumerate() {
        *current = index;
        match stmt {
            Stmt::Assign { name, expr } => {
                let allow_tuple = !is_range_var(name);
                validate_expr(expr, &env, &mut referenced_funcs, allow_tuple)?;
                let free = collect_free_vars(expr, &env, &[]);
                if is_range_var(name) {
                    ensure_no_unknown_vars(&free, &["x", "y", "t", "theta"])?;
                    if !free.is_empty() {
                        return Err(Diagnostic::new(
                            DiagnosticKind::RangeMustBeNumber(name.clone()),
                            None,
                        ));
                    }
                    let val = env.eval_scalar(expr)?;
                    if !val.is_finite() {
                        return Err(Diagnostic::new(
                            DiagnosticKind::RangeMustBeFinite(name.clone()),
                            None,
                        ));
                    }
                    set_range_var(&mut bounds, name, val);
                    env.expr_vars.remove(name);
                    env.vars.insert(name.clone(), val);
                    continue;
                }

                // Polar assignment: `r = 1 + cos(theta)` or `r = 2 + sin(t)`
                if name == "r" && (free.contains("theta") || free.contains("t")) {
                    ensure_no_unknown_vars(&free, &["theta", "t"])?;
                    let param = if free.contains("theta") { "theta" } else { "t" };
                    polars.push(Polar2DItem {
                        label: format!("r({param})"),
                        param: param.to_owned(),
                        r_expr: expr.clone(),
                    });
                    continue;
                }

                // Tuple assignment: e.g. `p = (cos(t), sin(t))`
                if let Expr::Tuple(x_expr, y_expr) = expr {
                    let param = detect_parametric_var(&free)?;
                    parametrics.push(Parametric2DItem {
                        label: format!("{name}({param})"),
                        param,
                        x_expr: (**x_expr).clone(),
                        y_expr: (**y_expr).clone(),
                    });
                    continue;
                }

                if free.is_empty() {
                    let val = env.eval_scalar(expr)?;
                    env.expr_vars.remove(name);
                    env.vars.insert(name.clone(), val);
                    last_scalar = Some(val);
                } else if free.len() == 1 && free.contains("x") {
                    let label = if name == "y" {
                        "y(x)".to_owned()
                    } else {
                        format!("{name}(x)")
                    };
                    curves_1d.push(Explicit1DItem {
                        label,
                        show_label: name != "y",
                        expr: expr.clone(),
                    });
                    env.vars.remove(name);
                    env.expr_vars.insert(name.clone(), expr.clone());
                } else if only_xy(&free) {
                    field = Some(Field2DItem {
                        label: format!("{name}(x, y)"),
                        expr: expr.clone(),
                    });
                    env.vars.remove(name);
                    env.expr_vars.insert(name.clone(), expr.clone());
                } else {
                    ensure_no_unknown_vars(&free, &["x", "y", "t", "theta"])?;
                    return Err(Diagnostic::new(
                        DiagnosticKind::UnsupportedVarCombination(name.clone()),
                        None,
                    ));
                }
            }
            Stmt::FuncDef { name, params, expr } => {
                validate_expr(expr, &env, &mut referenced_funcs, false)?;
                let param_refs: Vec<&str> = params.iter().map(String::as_str).collect();
                let free = collect_free_vars(expr, &env, &param_refs);
                ensure_no_unknown_vars(&free, &[])?;
                env.funcs.insert(
                    name.clone(),
                    UserFunction {
                        params: params.clone(),
                        body: expr.clone(),
                    },
                );
                pending_func_defs.push((name.clone(), params.clone(), expr.clone()));
            }
            Stmt::Relation {
                op,
                left,
                right,
                source,
            } => {
                validate_expr(left, &env, &mut referenced_funcs, false)?;
                validate_expr(right, &env, &mut referenced_funcs, false)?;
                let mut free = collect_free_vars(left, &env, &[]);
                free.extend(collect_free_vars(right, &env, &[]));
                ensure_no_unknown_vars(&free, &["x", "y"])?;
                if free.is_empty() {
                    let l = env.eval_scalar(left)?;
                    let r = env.eval_scalar(right)?;
                    let holds = match op {
                        CompareOp::Eq => (l - r).abs() <= 1e-12 * (1.0 + l.abs().max(r.abs())),
                        CompareOp::Lt => l < r,
                        CompareOp::Le => l <= r,
                        CompareOp::Gt => l > r,
                        CompareOp::Ge => l >= r,
                    };
                    last_scalar = Some(if holds { 1.0 } else { 0.0 });
                } else {
                    let diff_expr = Expr::Binary {
                        op: BinOp::Sub,
                        left: Box::new(left.clone()),
                        right: Box::new(right.clone()),
                    };
                    implicits.push(Implicit2DItem {
                        label: source.clone(),
                        op: *op,
                        diff_expr,
                    });
                }
            }
            Stmt::Expr { expr, source } => {
                validate_expr(expr, &env, &mut referenced_funcs, true)?;
                let free = collect_free_vars(expr, &env, &[]);

                if let Expr::Tuple(x_expr, y_expr) = expr {
                    let param = detect_parametric_var(&free)?;
                    parametrics.push(Parametric2DItem {
                        label: source.clone(),
                        param,
                        x_expr: (**x_expr).clone(),
                        y_expr: (**y_expr).clone(),
                    });
                    continue;
                }

                if free.is_empty() {
                    let val = env.eval_scalar(expr)?;
                    last_scalar = Some(val);
                } else if free.len() == 1 && free.contains("x") {
                    curves_1d.push(Explicit1DItem {
                        label: source.clone(),
                        show_label: false,
                        expr: expr.clone(),
                    });
                } else if free.len() == 1 && free.contains("theta") {
                    polars.push(Polar2DItem {
                        label: source.clone(),
                        param: "theta".to_owned(),
                        r_expr: expr.clone(),
                    });
                } else if only_xy(&free) {
                    field = Some(Field2DItem {
                        label: source.clone(),
                        expr: expr.clone(),
                    });
                } else {
                    ensure_no_unknown_vars(&free, &["x", "y", "theta"])?;
                    return Err(Diagnostic::new(DiagnosticKind::IncompatiblePlotVars, None));
                }
            }
        }
    }

    // Plot unreferenced function definitions like `f(x) = sin(x)` or `f(x, y) = sin(x)*cos(y)`.
    for (name, params, body) in pending_func_defs {
        if referenced_funcs.contains(&name) {
            continue;
        }
        match params.as_slice() {
            [p] if p == "x" => {
                curves_1d.push(Explicit1DItem {
                    label: format!("{name}(x)"),
                    show_label: true,
                    expr: body,
                });
            }
            [p] if p == "theta" => {
                polars.push(Polar2DItem {
                    label: format!("{name}(theta)"),
                    param: "theta".to_owned(),
                    r_expr: body,
                });
            }
            [p1, p2] if p1 == "x" && p2 == "y" => {
                field = Some(Field2DItem {
                    label: format!("{name}(x, y)"),
                    expr: body,
                });
            }
            _ => {}
        }
    }

    let scene = PlotScene {
        env,
        bounds,
        field,
        implicits,
        curves_1d,
        parametrics,
        polars,
    };

    if !scene.is_empty() {
        scene.ensure_within_limits()?;
        return Ok(EvalOutcome::Plot(Box::new(scene)));
    }

    if let Some(value) = last_scalar {
        return Ok(EvalOutcome::Scalar {
            value,
            formatted: format_scalar(value),
        });
    }

    Ok(EvalOutcome::Empty)
}

pub fn format_scalar(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "∞".to_owned()
        } else {
            "-∞".to_owned()
        };
    }
    // Snap negligible negative zero to positive zero.
    let v = if value == 0.0 { 0.0 } else { value };
    let abs = v.abs();
    if abs != 0.0 && !(1e-6..1e12).contains(&abs) {
        let s = format!("{v:.10e}");
        return trim_scientific(&s);
    }
    // Format with up to 12 significant digits and strip trailing zeros.
    let s = format!("{v:.12}");
    if s.contains('.') {
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed == "-0" {
            "0".to_owned()
        } else {
            trimmed.to_owned()
        }
    } else {
        s
    }
}

fn trim_scientific(s: &str) -> String {
    if let Some((mantissa, exp)) = s.split_once('e') {
        let trimmed = mantissa.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed}e{exp}")
    } else {
        s.to_owned()
    }
}

fn is_range_var(name: &str) -> bool {
    matches!(
        name,
        "x_min" | "x_max" | "y_min" | "y_max" | "t_min" | "t_max"
    )
}

fn set_range_var(bounds: &mut BoundsOverride, name: &str, val: f64) {
    match name {
        "x_min" => bounds.x_min = Some(val),
        "x_max" => bounds.x_max = Some(val),
        "y_min" => bounds.y_min = Some(val),
        "y_max" => bounds.y_max = Some(val),
        "t_min" => bounds.t_min = Some(val),
        "t_max" => bounds.t_max = Some(val),
        _ => {}
    }
}

fn only_xy(vars: &BTreeSet<String>) -> bool {
    !vars.is_empty() && vars.iter().all(|v| v == "x" || v == "y")
}

fn detect_parametric_var(free: &BTreeSet<String>) -> Result<String, Diagnostic> {
    if free.is_empty() {
        return Ok("t".to_owned());
    }
    if free.len() == 1 {
        let only = free.iter().next().unwrap();
        if matches!(only.as_str(), "t" | "theta" | "x") {
            return Ok(only.clone());
        }
    }
    ensure_no_unknown_vars(free, &["t", "theta", "x"])?;
    Err(Diagnostic::new(DiagnosticKind::ParametricSingleParam, None))
}

fn ensure_no_unknown_vars(free: &BTreeSet<String>, allowed: &[&str]) -> Result<(), Diagnostic> {
    for name in free {
        if !allowed.contains(&name.as_str()) {
            return Err(Diagnostic::new(
                DiagnosticKind::UnknownVariable(name.clone()),
                None,
            ));
        }
    }
    Ok(())
}

fn collect_free_vars(expr: &Expr, env: &EvalEnv, bound: &[&str]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut visited_expr_vars = HashSet::new();
    collect_free_vars_inner(expr, env, bound, &mut visited_expr_vars, &mut out);
    out
}

fn collect_free_vars_inner(
    expr: &Expr,
    env: &EvalEnv,
    bound: &[&str],
    visited: &mut HashSet<String>,
    out: &mut BTreeSet<String>,
) {
    match expr {
        Expr::Number(_) => {}
        Expr::Ident(name) => {
            if bound.contains(&name.as_str())
                || env.vars.contains_key(name)
                || builtin_constant(name).is_some()
            {
                return;
            }
            if let Some(sub) = env.expr_vars.get(name) {
                if visited.insert(name.clone()) {
                    collect_free_vars_inner(sub, env, bound, visited, out);
                }
                return;
            }
            out.insert(name.clone());
        }
        Expr::Unary { expr, .. } | Expr::Factorial(expr) => {
            collect_free_vars_inner(expr, env, bound, visited, out);
        }
        Expr::Binary { left, right, .. } | Expr::Tuple(left, right) => {
            collect_free_vars_inner(left, env, bound, visited, out);
            collect_free_vars_inner(right, env, bound, visited, out);
        }
        Expr::Call { args, .. } => {
            for arg in args {
                collect_free_vars_inner(arg, env, bound, visited, out);
            }
        }
    }
}

fn validate_expr(
    expr: &Expr,
    env: &EvalEnv,
    referenced_funcs: &mut HashSet<String>,
    allow_top_level_tuple: bool,
) -> Result<(), Diagnostic> {
    match expr {
        Expr::Number(_) | Expr::Ident(_) => Ok(()),
        Expr::Unary { expr, .. } | Expr::Factorial(expr) => {
            validate_expr(expr, env, referenced_funcs, false)
        }
        Expr::Binary { left, right, .. } => {
            validate_expr(left, env, referenced_funcs, false)?;
            validate_expr(right, env, referenced_funcs, false)
        }
        Expr::Tuple(left, right) => {
            if !allow_top_level_tuple {
                return Err(Diagnostic::new(DiagnosticKind::TupleInScalar, None));
            }
            validate_expr(left, env, referenced_funcs, false)?;
            validate_expr(right, env, referenced_funcs, false)
        }
        Expr::Call { name, args } => {
            for arg in args {
                validate_expr(arg, env, referenced_funcs, false)?;
            }
            if let Some(user_fn) = env.funcs.get(name) {
                if user_fn.params.len() != args.len() {
                    return Err(Diagnostic::new(
                        DiagnosticKind::WrongArgCount {
                            name: name.clone(),
                            expected: user_fn.params.len(),
                            got: args.len(),
                        },
                        None,
                    ));
                }
                referenced_funcs.insert(name.clone());
                Ok(())
            } else if is_builtin_function(name) {
                validate_builtin_arity(name, args.len())
            } else {
                Err(Diagnostic::new(
                    DiagnosticKind::UnknownFunction(name.clone()),
                    None,
                ))
            }
        }
    }
}
