use crate::math::ast::{
    BinOp, CompareOp, Diagnostic, DiagnosticKind, Expr, Program, Span, Stmt, UnaryOp,
};
use crate::math::eval::is_builtin_function;
use crate::math::lexer::{Token, TokenKind, tokenize};

const MAX_PARSE_DEPTH: usize = 128;

pub fn parse_program(input: &str) -> Result<Program, Diagnostic> {
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        input,
        tokens,
        pos: 0,
        depth: 0,
    };
    parser.parse_program()
}

struct Parser<'a> {
    input: &'a str,
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn enter_depth(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            return Err(Diagnostic::new(DiagnosticKind::RecursionLimit, Some(span)));
        }
        Ok(())
    }

    fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.tokens[self.pos].kind
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn parse_program(&mut self) -> Result<Program, Diagnostic> {
        let mut statements = Vec::new();
        let mut spans = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::Eof) {
            while matches!(self.peek_kind(), TokenKind::Semicolon) {
                self.advance();
            }
            if matches!(self.peek_kind(), TokenKind::Eof) {
                break;
            }
            let start = self.peek().span.start;
            let stmt = self.parse_stmt()?;
            statements.push(stmt);
            spans.push(Span::new(start, self.prev_end(start)));
            match self.peek_kind() {
                TokenKind::Semicolon => {
                    self.advance();
                }
                TokenKind::Eof => break,
                _ => {
                    return Err(Diagnostic::new(
                        DiagnosticKind::ExpectedSemicolonOrEnd,
                        Some(self.peek().span),
                    ));
                }
            }
        }
        Ok(Program { statements, spans })
    }

    fn parse_stmt(&mut self) -> Result<Stmt, Diagnostic> {
        let stmt_start = self.peek().span.start;
        let left = self.parse_expr()?;

        let stmt = match self.peek_kind() {
            TokenKind::ColonEqual => {
                let op_span = self.advance().span;
                let rhs = self.parse_expr()?;
                self.make_assignment(left, rhs, op_span)?
            }
            TokenKind::Assign => {
                self.advance();
                let rhs = self.parse_expr()?;
                let stmt_end = self.prev_end(stmt_start);
                let source = self.input[stmt_start..stmt_end].trim().to_owned();
                self.disambiguate_equals(left, rhs, source)
            }
            TokenKind::EqEq => {
                self.advance();
                let rhs = self.parse_expr()?;
                let stmt_end = self.prev_end(stmt_start);
                let source = self.input[stmt_start..stmt_end].trim().to_owned();
                Stmt::Relation {
                    op: CompareOp::Eq,
                    left,
                    right: rhs,
                    source,
                }
            }
            TokenKind::Lt | TokenKind::Le | TokenKind::Gt | TokenKind::Ge => {
                let op = match self.advance().kind {
                    TokenKind::Lt => CompareOp::Lt,
                    TokenKind::Le => CompareOp::Le,
                    TokenKind::Gt => CompareOp::Gt,
                    TokenKind::Ge => CompareOp::Ge,
                    _ => unreachable!(),
                };
                let rhs = self.parse_expr()?;
                let stmt_end = self.prev_end(stmt_start);
                let source = self.input[stmt_start..stmt_end].trim().to_owned();
                Stmt::Relation {
                    op,
                    left,
                    right: rhs,
                    source,
                }
            }
            _ => {
                let stmt_end = self.prev_end(stmt_start);
                let source = self.input[stmt_start..stmt_end].trim().to_owned();
                Stmt::Expr { expr: left, source }
            }
        };

        Ok(stmt)
    }

    fn prev_end(&self, fallback: usize) -> usize {
        if self.pos > 0 {
            self.tokens[self.pos - 1].span.end
        } else {
            fallback
        }
    }

    fn make_assignment(&self, left: Expr, rhs: Expr, op_span: Span) -> Result<Stmt, Diagnostic> {
        match left {
            Expr::Ident(name) => Ok(Stmt::Assign { name, expr: rhs }),
            Expr::Call { name, args } if !is_builtin_function(&name) => {
                let mut params = Vec::with_capacity(args.len());
                for arg in args {
                    if let Expr::Ident(param) = arg {
                        params.push(param);
                    } else {
                        return Err(Diagnostic::new(
                            DiagnosticKind::InvalidFunctionParam,
                            Some(op_span),
                        ));
                    }
                }
                Ok(Stmt::FuncDef {
                    name,
                    params,
                    expr: rhs,
                })
            }
            _ => Err(Diagnostic::new(
                DiagnosticKind::InvalidAssignTarget,
                Some(op_span),
            )),
        }
    }

    fn disambiguate_equals(&self, left: Expr, rhs: Expr, source: String) -> Stmt {
        match &left {
            // `x = ...` is always a relation (vertical line or sideways curve).
            Expr::Ident(name) if name == "x" => Stmt::Relation {
                op: CompareOp::Eq,
                left,
                right: rhs,
                source,
            },
            // `y = expr` is explicit if `y` does not appear on the right-hand side;
            // otherwise treat it as an implicit relation.
            Expr::Ident(name) if name == "y" => {
                if expr_mentions_ident(&rhs, "y") {
                    Stmt::Relation {
                        op: CompareOp::Eq,
                        left,
                        right: rhs,
                        source,
                    }
                } else {
                    Stmt::Assign {
                        name: name.clone(),
                        expr: rhs,
                    }
                }
            }
            Expr::Ident(name) => Stmt::Assign {
                name: name.clone(),
                expr: rhs,
            },
            Expr::Call { name, args }
                if !is_builtin_function(name)
                    && !args.is_empty()
                    && args.iter().all(|a| matches!(a, Expr::Ident(_))) =>
            {
                let params = args
                    .iter()
                    .filter_map(|a| match a {
                        Expr::Ident(p) => Some(p.clone()),
                        _ => None,
                    })
                    .collect();
                Stmt::FuncDef {
                    name: name.clone(),
                    params,
                    expr: rhs,
                }
            }
            _ => Stmt::Relation {
                op: CompareOp::Eq,
                left,
                right: rhs,
                source,
            },
        }
    }

    fn parse_expr(&mut self) -> Result<Expr, Diagnostic> {
        self.parse_add_sub()
    }

    fn parse_add_sub(&mut self) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_mul_div()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_mul_div()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_mul_div(&mut self) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek_kind() {
                TokenKind::Star => {
                    self.advance();
                    let right = self.parse_unary()?;
                    left = Expr::Binary {
                        op: BinOp::Mul,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                TokenKind::Slash => {
                    self.advance();
                    let right = self.parse_unary()?;
                    left = Expr::Binary {
                        op: BinOp::Div,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                TokenKind::Percent => {
                    self.advance();
                    let right = self.parse_unary()?;
                    left = Expr::Binary {
                        op: BinOp::Mod,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                // Implicit multiplication: e.g. 2x, 2(x+1), (x+1)(x-1), 2sin(x), pi x
                TokenKind::Ident(_) | TokenKind::LParen => {
                    let right = self.parse_power()?;
                    left = Expr::Binary {
                        op: BinOp::Mul,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, Diagnostic> {
        match self.peek_kind() {
            TokenKind::Plus => {
                let span = self.advance().span;
                self.enter_depth(span)?;
                let res = self.parse_unary();
                self.leave_depth();
                let expr = res?;
                Ok(Expr::Unary {
                    op: UnaryOp::Pos,
                    expr: Box::new(expr),
                })
            }
            TokenKind::Minus => {
                let span = self.advance().span;
                self.enter_depth(span)?;
                let res = self.parse_unary();
                self.leave_depth();
                let expr = res?;
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                })
            }
            _ => self.parse_power(),
        }
    }

    /// Right-associative exponentiation. `-x^2` is parsed as `-(x^2)` while `2^-3` is `2^(-3)`.
    fn parse_power(&mut self) -> Result<Expr, Diagnostic> {
        let base = self.parse_postfix()?;
        if matches!(self.peek_kind(), TokenKind::Caret) {
            let span = self.advance().span;
            self.enter_depth(span)?;
            let res = self.parse_unary();
            self.leave_depth();
            let exponent = res?;
            Ok(Expr::Binary {
                op: BinOp::Pow,
                left: Box::new(base),
                right: Box::new(exponent),
            })
        } else {
            Ok(base)
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_primary()?;
        while matches!(self.peek_kind(), TokenKind::Bang) {
            self.advance();
            expr = Expr::Factorial(Box::new(expr));
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, Diagnostic> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Number(n) => {
                self.advance();
                Ok(Expr::Number(n))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if matches!(self.peek_kind(), TokenKind::LParen) {
                    // Treat `x(x+1)` or `y(y-1)` as implicit multiplication unless `x`/`y` is not
                    // a built-in function — wait: `f(x) = ...` is handled as a call!
                    if matches!(name.as_str(), "x" | "y" | "t" | "theta")
                        || matches!(name.to_ascii_lowercase().as_str(), "pi" | "e" | "tau")
                    {
                        return Ok(Expr::Ident(name));
                    }
                    let open_span = self.advance().span; // consume '('
                    self.enter_depth(open_span)?;
                    let mut args = Vec::new();
                    let parse_res = (|| -> Result<(), Diagnostic> {
                        if !matches!(self.peek_kind(), TokenKind::RParen) {
                            loop {
                                args.push(self.parse_expr()?);
                                if matches!(self.peek_kind(), TokenKind::Comma) {
                                    self.advance();
                                } else {
                                    break;
                                }
                            }
                        }
                        if !matches!(self.peek_kind(), TokenKind::RParen) {
                            return Err(Diagnostic::new(
                                DiagnosticKind::ExpectedClosingParenAfterArgs(name.clone()),
                                Some(self.peek().span),
                            ));
                        }
                        self.advance();
                        Ok(())
                    })();
                    self.leave_depth();
                    parse_res?;
                    Ok(Expr::Call { name, args })
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            TokenKind::LParen => {
                let open_span = self.advance().span;
                self.enter_depth(open_span)?;
                let parse_res = (|| -> Result<Expr, Diagnostic> {
                    let first = self.parse_expr()?;
                    if matches!(self.peek_kind(), TokenKind::Comma) {
                        self.advance();
                        let second = self.parse_expr()?;
                        if !matches!(self.peek_kind(), TokenKind::RParen) {
                            return Err(Diagnostic::new(
                                DiagnosticKind::ExpectedClosingParenTuple,
                                Some(self.peek().span),
                            ));
                        }
                        self.advance();
                        Ok(Expr::Tuple(Box::new(first), Box::new(second)))
                    } else {
                        if !matches!(self.peek_kind(), TokenKind::RParen) {
                            return Err(Diagnostic::new(
                                DiagnosticKind::UnclosedOpeningParen,
                                Some(open_span),
                            ));
                        }
                        self.advance();
                        Ok(first)
                    }
                })();
                self.leave_depth();
                parse_res
            }
            _ => Err(Diagnostic::new(
                DiagnosticKind::ExpectedOperand,
                Some(tok.span),
            )),
        }
    }
}

pub fn expr_mentions_ident(expr: &Expr, target: &str) -> bool {
    match expr {
        Expr::Number(_) => false,
        Expr::Ident(name) => name == target,
        Expr::Unary { expr, .. } | Expr::Factorial(expr) => expr_mentions_ident(expr, target),
        Expr::Binary { left, right, .. } | Expr::Tuple(left, right) => {
            expr_mentions_ident(left, target) || expr_mentions_ident(right, target)
        }
        Expr::Call { args, .. } => args.iter().any(|a| expr_mentions_ident(a, target)),
    }
}
