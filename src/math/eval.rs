use std::collections::HashMap;
use std::f64::consts::{E, PI, TAU};

use crate::math::ast::{BinOp, Diagnostic, DiagnosticKind, Expr, UnaryOp};

const MAX_CALL_DEPTH: usize = 32;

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
        self.eval_with_bindings(expr, &[], 0)
    }

    pub fn eval_1d(&self, expr: &Expr, var_name: &str, value: f64) -> f64 {
        self.eval_with_bindings(expr, &[(var_name, value)], 0)
            .unwrap_or(f64::NAN)
    }

    pub fn eval_2d(&self, expr: &Expr, x: f64, y: f64) -> f64 {
        self.eval_with_bindings(expr, &[("x", x), ("y", y)], 0)
            .unwrap_or(f64::NAN)
    }

    fn eval_with_bindings(
        &self,
        expr: &Expr,
        bindings: &[(&str, f64)],
        depth: usize,
    ) -> Result<f64, Diagnostic> {
        if depth > MAX_CALL_DEPTH {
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
                    return self.eval_with_bindings(sub_expr, bindings, depth + 1);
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
                let val = self.eval_with_bindings(expr, bindings, depth + 1)?;
                Ok(match op {
                    UnaryOp::Pos => val,
                    UnaryOp::Neg => -val,
                })
            }
            Expr::Factorial(inner) => {
                let val = self.eval_with_bindings(inner, bindings, depth + 1)?;
                Ok(factorial(val))
            }
            Expr::Binary { op, left, right } => {
                let l = self.eval_with_bindings(left, bindings, depth + 1)?;
                let r = self.eval_with_bindings(right, bindings, depth + 1)?;
                Ok(match op {
                    BinOp::Add => l + r,
                    BinOp::Sub => l - r,
                    BinOp::Mul => l * r,
                    BinOp::Div => l / r,
                    BinOp::Mod => l % r,
                    BinOp::Pow => l.powf(r),
                })
            }
            Expr::Call { name, args } => {
                let mut evaluated = Vec::with_capacity(args.len());
                for arg in args {
                    evaluated.push(self.eval_with_bindings(arg, bindings, depth + 1)?);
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
                    return self.eval_with_bindings(&user_fn.body, &nested, depth + 1);
                }
                eval_builtin_function(name, &evaluated)
            }
            Expr::Tuple(_, _) => Err(Diagnostic::new(DiagnosticKind::TupleInScalar, None)),
        }
    }
}

pub fn builtin_constant(name: &str) -> Option<f64> {
    match name.to_ascii_lowercase().as_str() {
        "pi" => Some(PI),
        "e" => Some(E),
        "tau" => Some(TAU),
        _ => None,
    }
}

pub fn is_builtin_function(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "sinh"
            | "cosh"
            | "tanh"
            | "sqrt"
            | "cbrt"
            | "abs"
            | "sign"
            | "sgn"
            | "floor"
            | "ceil"
            | "round"
            | "exp"
            | "ln"
            | "log"
            | "log10"
            | "log2"
            | "min"
            | "max"
            | "clamp"
            | "mod"
    )
}

fn eval_builtin_function(name: &str, args: &[f64]) -> Result<f64, Diagnostic> {
    let lower = name.to_ascii_lowercase();
    let expect = |n: usize| -> Result<(), Diagnostic> {
        if args.len() != n {
            Err(Diagnostic::new(
                DiagnosticKind::WrongArgCount {
                    name: name.to_owned(),
                    expected: n,
                    got: args.len(),
                },
                None,
            ))
        } else {
            Ok(())
        }
    };

    let result = match lower.as_str() {
        "sin" => {
            expect(1)?;
            args[0].sin()
        }
        "cos" => {
            expect(1)?;
            args[0].cos()
        }
        "tan" => {
            expect(1)?;
            args[0].tan()
        }
        "asin" => {
            expect(1)?;
            args[0].asin()
        }
        "acos" => {
            expect(1)?;
            args[0].acos()
        }
        "atan" => {
            expect(1)?;
            args[0].atan()
        }
        "atan2" => {
            expect(2)?;
            args[0].atan2(args[1])
        }
        "sinh" => {
            expect(1)?;
            args[0].sinh()
        }
        "cosh" => {
            expect(1)?;
            args[0].cosh()
        }
        "tanh" => {
            expect(1)?;
            args[0].tanh()
        }
        "sqrt" => {
            expect(1)?;
            args[0].sqrt()
        }
        "cbrt" => {
            expect(1)?;
            args[0].cbrt()
        }
        "abs" => {
            expect(1)?;
            args[0].abs()
        }
        "sign" | "sgn" => {
            expect(1)?;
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
        "floor" => {
            expect(1)?;
            args[0].floor()
        }
        "ceil" => {
            expect(1)?;
            args[0].ceil()
        }
        "round" => {
            expect(1)?;
            args[0].round()
        }
        "exp" => {
            expect(1)?;
            args[0].exp()
        }
        "ln" => {
            expect(1)?;
            args[0].ln()
        }
        "log10" => {
            expect(1)?;
            args[0].log10()
        }
        "log2" => {
            expect(1)?;
            args[0].log2()
        }
        "log" => match args.len() {
            1 => args[0].log10(),
            2 => args[0].log(args[1]),
            _ => {
                return Err(Diagnostic::new(
                    DiagnosticKind::WrongArgCountRange {
                        name: name.to_owned(),
                        min: 1,
                        max: 2,
                    },
                    None,
                ));
            }
        },
        "min" => {
            if args.is_empty() {
                return Err(Diagnostic::new(
                    DiagnosticKind::MinOneArg("min".to_owned()),
                    None,
                ));
            }
            args.iter().copied().fold(f64::INFINITY, f64::min)
        }
        "max" => {
            if args.is_empty() {
                return Err(Diagnostic::new(
                    DiagnosticKind::MinOneArg("max".to_owned()),
                    None,
                ));
            }
            args.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        }
        "clamp" => {
            expect(3)?;
            if args[1] > args[2] {
                f64::NAN
            } else {
                args[0].clamp(args[1], args[2])
            }
        }
        "mod" => {
            expect(2)?;
            args[0].rem_euclid(args[1])
        }
        _ => {
            return Err(Diagnostic::new(
                DiagnosticKind::UnknownFunction(name.to_owned()),
                None,
            ));
        }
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
