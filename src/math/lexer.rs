use crate::math::ast::{Diagnostic, DiagnosticKind, Span};

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Bang,
    LParen,
    RParen,
    Comma,
    Semicolon,
    Assign,     // =
    EqEq,       // ==
    ColonEqual, // :=
    Lt,         // <
    Le,         // <= or ≤
    Gt,         // >
    Ge,         // >= or ≥
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

const MAX_TOKENS: usize = 2048;

pub fn tokenize(input: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut tokens = Vec::new();
    let mut chars = input.char_indices().peekable();

    while let Some(&(start, ch)) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if tokens.len() >= MAX_TOKENS {
            return Err(Diagnostic::new(
                DiagnosticKind::RecursionLimit,
                Some(Span::new(start, start + ch.len_utf8())),
            ));
        }

        match ch {
            '+' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Plus,
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            '-' | '−' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Minus,
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            '*' | '×' | '·' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Star,
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            '/' | '÷' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Slash,
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            '%' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Percent,
                    span: Span::new(start, start + 1),
                });
            }
            '^' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Caret,
                    span: Span::new(start, start + 1),
                });
            }
            '!' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Bang,
                    span: Span::new(start, start + 1),
                });
            }
            '(' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::LParen,
                    span: Span::new(start, start + 1),
                });
            }
            ')' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::RParen,
                    span: Span::new(start, start + 1),
                });
            }
            ',' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Comma,
                    span: Span::new(start, start + 1),
                });
            }
            ';' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Semicolon,
                    span: Span::new(start, start + 1),
                });
            }
            '=' => {
                chars.next();
                if let Some(&(_, '=')) = chars.peek() {
                    chars.next();
                    tokens.push(Token {
                        kind: TokenKind::EqEq,
                        span: Span::new(start, start + 2),
                    });
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Assign,
                        span: Span::new(start, start + 1),
                    });
                }
            }
            ':' => {
                chars.next();
                if let Some(&(_, '=')) = chars.peek() {
                    chars.next();
                    tokens.push(Token {
                        kind: TokenKind::ColonEqual,
                        span: Span::new(start, start + 2),
                    });
                } else {
                    return Err(Diagnostic::new(
                        DiagnosticKind::ExpectedColonEqual,
                        Some(Span::new(start, start + 1)),
                    ));
                }
            }
            '<' => {
                chars.next();
                if let Some(&(_, '=')) = chars.peek() {
                    chars.next();
                    tokens.push(Token {
                        kind: TokenKind::Le,
                        span: Span::new(start, start + 2),
                    });
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Lt,
                        span: Span::new(start, start + 1),
                    });
                }
            }
            '>' => {
                chars.next();
                if let Some(&(_, '=')) = chars.peek() {
                    chars.next();
                    tokens.push(Token {
                        kind: TokenKind::Ge,
                        span: Span::new(start, start + 2),
                    });
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Gt,
                        span: Span::new(start, start + 1),
                    });
                }
            }
            '≤' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Le,
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            '≥' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Ge,
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            'π' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Ident("pi".to_owned()),
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            'τ' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Ident("tau".to_owned()),
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            'θ' => {
                chars.next();
                tokens.push(Token {
                    kind: TokenKind::Ident("theta".to_owned()),
                    span: Span::new(start, start + ch.len_utf8()),
                });
            }
            c if c.is_ascii_digit() || c == '.' => {
                let mut end = start;
                let mut saw_dot = false;
                let mut saw_digit = false;

                while let Some(&(idx, c)) = chars.peek() {
                    if c.is_ascii_digit() {
                        saw_digit = true;
                        chars.next();
                        end = idx + 1;
                    } else if c == '.' && !saw_dot {
                        saw_dot = true;
                        chars.next();
                        end = idx + 1;
                    } else {
                        break;
                    }
                }

                if !saw_digit {
                    return Err(Diagnostic::new(
                        DiagnosticKind::InvalidNumber(input[start..end].to_owned()),
                        Some(Span::new(start, end)),
                    ));
                }

                // Optional scientific notation: e.g. 1e-3, 2.5E+6
                if let Some(&(e_idx, e_ch)) = chars.peek()
                    && (e_ch == 'e' || e_ch == 'E')
                {
                    let rest = &input[e_idx + 1..];
                    let has_exp_digits = rest.starts_with(|c: char| c.is_ascii_digit())
                        || ((rest.starts_with('+') || rest.starts_with('-'))
                            && rest[1..].starts_with(|c: char| c.is_ascii_digit()));
                    if has_exp_digits {
                        chars.next();
                        end = e_idx + 1;
                        if let Some(&(s_idx, s_ch)) = chars.peek()
                            && (s_ch == '+' || s_ch == '-')
                        {
                            chars.next();
                            end = s_idx + 1;
                        }
                        while let Some(&(d_idx, d_ch)) = chars.peek() {
                            if d_ch.is_ascii_digit() {
                                chars.next();
                                end = d_idx + 1;
                            } else {
                                break;
                            }
                        }
                    }
                }

                // Reject malformed numbers with an extra decimal point such as `1.2.3` or `1e2.3`.
                if let Some(&(_, '.')) = chars.peek() {
                    while let Some(&(idx, ch)) = chars.peek() {
                        if ch.is_ascii_digit() || ch == '.' {
                            chars.next();
                            end = idx + 1;
                        } else {
                            break;
                        }
                    }
                    return Err(Diagnostic::new(
                        DiagnosticKind::InvalidNumber(input[start..end].to_owned()),
                        Some(Span::new(start, end)),
                    ));
                }

                let slice = &input[start..end];
                let value = slice.parse::<f64>().map_err(|_| {
                    Diagnostic::new(
                        DiagnosticKind::InvalidNumber(slice.to_owned()),
                        Some(Span::new(start, end)),
                    )
                })?;
                tokens.push(Token {
                    kind: TokenKind::Number(value),
                    span: Span::new(start, end),
                });
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut end = start;
                while let Some(&(idx, c)) = chars.peek() {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        chars.next();
                        end = idx + 1;
                    } else {
                        break;
                    }
                }
                tokens.push(Token {
                    kind: TokenKind::Ident(input[start..end].to_owned()),
                    span: Span::new(start, end),
                });
            }
            other => {
                return Err(Diagnostic::new(
                    DiagnosticKind::UnexpectedChar(other),
                    Some(Span::new(start, start + other.len_utf8())),
                ));
            }
        }
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::new(input.len(), input.len()),
    });

    Ok(tokens)
}
