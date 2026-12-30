use std::collections::HashMap;
use std::f64::consts::{E, PI, TAU};

use crate::math::ast::{BinOp, Diagnostic, DiagnosticKind, Expr, UnaryOp};

const MAX_CALL_DEPTH: usize = 32;
const MAX_AST_DEPTH: usize = 256;
/// Upper bound of visited nodes per evaluation. Functions that call each other several times
/// grow exponentially, which the depth limits alone do not stop.
const MAX_EVAL_STEPS: u32 = 20_000;

/// Names of all built-in functions in lower case.
pub const BUILTIN_FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "sqrt", "cbrt",
    "abs", "sign", "sgn", "floor", "ceil", "round", "exp", "ln", "log", "log10", "log2", "min",
    "max", "clamp", "mod",
];

/// Names and values of all built-in constants in lower case.
pub const BUILTIN_CONSTANTS: &[(&str, f64)] = &[("pi", PI), ("e", E), ("tau", TAU)];

#[derive(Debug, Clone)]
pub struct UserFunction {
    pub params: Vec<String>,
    pub body: Expr,
}

#[derive(Debug, Clone, Default)]
pub struct EvalEnv {
    pub vars: HashMap<String, f64>,
    pub expr_vars: HashMap<String, Expr>,
    pub funcs: HashMap<String, UserFunction>,
}

impl EvalEnv {
    pub fn eval_scalar(&self, expr: &Expr) -> Result<f64, Diagnostic> {
        self.eval_with_bindings(expr, &[], 0, 0, &mut 0)
    }

    pub fn eval_1d(&self, expr: &Expr, var_name: &str, value: f64) -> f64 {
        self.eval_with_bindings(expr, &[(var_name, value)], 0, 0, &mut 0)
            .unwrap_or(f64::NAN)
    }

    pub fn eval_2d(&self, expr: &Expr, x: f64, y: f64) -> f64 {
        self.eval_with_bindings(expr, &[("x", x), ("y", y)], 0, 0, &mut 0)
            .unwrap_or(f64::NAN)
    }

    /// Evaluate at one arbitrary point to find errors that do not depend on the position.
    pub fn probe(&self, expr: &Expr) -> Result<f64, Diagnostic> {
        let point = [("x", 1.0), ("y", 1.0), ("t", 1.0), ("theta", 1.0)];
        self.eval_with_bindings(expr, &point, 0, 0, &mut 0)
    }

    fn eval_with_bindings(
        &self,
        expr: &Expr,
        bindings: &[(&str, f64)],
        call_depth: usize,
        ast_depth: usize,
        steps: &mut u32,
    ) -> Result<f64, Diagnostic> {
        *steps += 1;
        if call_depth > MAX_CALL_DEPTH || ast_depth > MAX_AST_DEPTH || *steps > MAX_EVAL_STEPS {
            return Err(Diagnostic::new(DiagnosticKind::RecursionLimit, None));
        }

        match expr {
            Expr::Number(n) => Ok(*n),
            Expr::Ident(name) => {
                // Local bindings (function parameters, x, y, t, theta) take precedence.
                for &(b_name, b_val) in bindings.iter().rev() {
                    if b_name == name {
                        return Ok(b_val);
                    }
                }
                if let Some(&v) = self.vars.get(name) {
                    return Ok(v);
                }
                if let Some(sub_expr) = self.expr_vars.get(name) {
                    return self.eval_with_bindings(
                        sub_expr,
                        bindings,
                        call_depth + 1,
                        ast_depth + 1,
                        steps,
                    );
                }
                if let Some(c) = builtin_constant(name) {
                    return Ok(c);
                }
                Err(Diagnostic::new(
                    DiagnosticKind::UnknownVariable(name.clone()),
                    None,
                ))
            }
            Expr::Unary { op, expr } => {
                let val =
                    self.eval_with_bindings(expr, bindings, call_depth, ast_depth + 1, steps)?;
                Ok(match op {
                    UnaryOp::Pos => val,
                    UnaryOp::Neg => -val,
                })
            }
            Expr::Factorial(inner) => {
                let val =
                    self.eval_with_bindings(inner, bindings, call_depth, ast_depth + 1, steps)?;
                Ok(factorial(val))
            }
            Expr::Binary { .. } => {
                // Walk left-associative binary spines iteratively so long flat chains (e.g.
                // 100-term sums) do not consume call stack or trip nesting limits.
                let mut spine: Vec<(BinOp, &Expr)> = Vec::new();
                let mut cur = expr;
                while let Expr::Binary { op, left, right } = cur {
                    spine.push((*op, right));
                    cur = left;
                }
                let mut acc =
                    self.eval_with_bindings(cur, bindings, call_depth, ast_depth + 1, steps)?;
                for (op, right) in spine.into_iter().rev() {
                    let r =
                        self.eval_with_bindings(right, bindings, call_depth, ast_depth + 1, steps)?;
                    acc = match op {
                        BinOp::Add => acc + r,
                        BinOp::Sub => acc - r,
                        BinOp::Mul => acc * r,
                        BinOp::Div => acc / r,
                        BinOp::Mod => acc % r,
                        BinOp::Pow => acc.powf(r),
                    };
                }
                Ok(acc)
            }
            Expr::Call { name, args } => {
                let mut evaluated = Vec::with_capacity(args.len());
                for arg in args {
                    evaluated.push(self.eval_with_bindings(
                        arg,
                        bindings,
                        call_depth,
                        ast_depth + 1,
                        steps,
                    )?);
                }
                if let Some(user_fn) = self.funcs.get(name) {
                    if user_fn.params.len() != evaluated.len() {
                        return Err(Diagnostic::new(
                            DiagnosticKind::WrongArgCount {
                                name: name.clone(),
                                expected: user_fn.params.len(),
                                got: evaluated.len(),
                            },
                            None,
                        ));
                    }
                    let mut nested = Vec::with_capacity(bindings.len() + evaluated.len());
                    nested.extend_from_slice(bindings);
                    for (p, v) in user_fn.params.iter().zip(evaluated.iter()) {
                        nested.push((p.as_str(), *v));
                    }
                    return self.eval_with_bindings(
                        &user_fn.body,
                        &nested,
                        call_depth + 1,
                        ast_depth + 1,
                        steps,
                    );
                }
                eval_builtin_function(name, &evaluated)
            }
            Expr::Tuple(_, _) => Err(Diagnostic::new(DiagnosticKind::TupleInScalar, None)),
        }
    }
}

pub fn builtin_constant(name: &str) -> Option<f64> {
    BUILTIN_CONSTANTS
        .iter()
        .find(|(constant, _)| constant.eq_ignore_ascii_case(name))
        .map(|&(_, value)| value)
}

pub fn is_builtin_function(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    BUILTIN_FUNCTIONS.contains(&lower.as_str())
}

pub fn validate_builtin_arity(name: &str, arg_count: usize) -> Result<(), Diagnostic> {
    let lower = name.to_ascii_lowercase();
    let expect = |n: usize| -> Result<(), Diagnostic> {
        if arg_count != n {
            Err(Diagnostic::new(
                DiagnosticKind::WrongArgCount {
                    name: name.to_owned(),
                    expected: n,
                    got: arg_count,
                },
                None,
            ))
        } else {
            Ok(())
        }
    };

    match lower.as_str() {
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "sqrt"
        | "cbrt" | "abs" | "sign" | "sgn" | "floor" | "ceil" | "round" | "exp" | "ln" | "log10"
        | "log2" => expect(1),
        "atan2" | "mod" => expect(2),
        "clamp" => expect(3),
        "log" => {
            if matches!(arg_count, 1 | 2) {
                Ok(())
            } else {
                Err(Diagnostic::new(
                    DiagnosticKind::WrongArgCountRange {
                        name: name.to_owned(),
                        min: 1,
                        max: 2,
                    },
                    None,
                ))
            }
        }
        "min" | "max" => {
            if arg_count >= 1 {
                Ok(())
            } else {
                Err(Diagnostic::new(DiagnosticKind::MinOneArg(lower), None))
            }
        }
        _ => Err(Diagnostic::new(
            DiagnosticKind::UnknownFunction(name.to_owned()),
            None,
        )),
    }
}

fn eval_builtin_function(name: &str, args: &[f64]) -> Result<f64, Diagnostic> {
    validate_builtin_arity(name, args.len())?;
    let lower = name.to_ascii_lowercase();

    let result = match lower.as_str() {
        "sin" => args[0].sin(),
        "cos" => args[0].cos(),
        "tan" => args[0].tan(),
        "asin" => args[0].asin(),
        "acos" => args[0].acos(),
        "atan" => args[0].atan(),
        "atan2" => args[0].atan2(args[1]),
        "sinh" => args[0].sinh(),
        "cosh" => args[0].cosh(),
        "tanh" => args[0].tanh(),
        "sqrt" => args[0].sqrt(),
        "cbrt" => args[0].cbrt(),
        "abs" => args[0].abs(),
        "sign" | "sgn" => {
            if args[0].is_nan() {
                f64::NAN
            } else if args[0] > 0.0 {
                1.0
            } else if args[0] < 0.0 {
                -1.0
            } else {
                0.0
            }
        }
        "floor" => args[0].floor(),
        "ceil" => args[0].ceil(),
        "round" => args[0].round(),
        "exp" => args[0].exp(),
        "ln" => args[0].ln(),
        "log10" => args[0].log10(),
        "log2" => args[0].log2(),
        "log" => match args.len() {
            1 => args[0].log10(),
            2 => args[0].log(args[1]),
            _ => unreachable!(),
        },
        "min" => {
            if args.iter().any(|v| v.is_nan()) {
                f64::NAN
            } else {
                args.iter().copied().fold(f64::INFINITY, f64::min)
            }
        }
        "max" => {
            if args.iter().any(|v| v.is_nan()) {
                f64::NAN
            } else {
                args.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            }
        }
        "clamp" => {
            if args[1].is_nan() || args[2].is_nan() || args[1] > args[2] {
                f64::NAN
            } else {
                args[0].clamp(args[1], args[2])
            }
        }
        "mod" => args[0].rem_euclid(args[1]),
        _ => unreachable!(),
    };

    Ok(result)
}

fn factorial(n: f64) -> f64 {
    if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
        return f64::NAN;
    }
    if n > 170.0 {
        return f64::INFINITY;
    }
    let k = n as u64;
    let mut acc = 1.0_f64;
    for i in 2..=k {
        acc *= i as f64;
    }
    acc
}
