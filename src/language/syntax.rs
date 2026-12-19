//! Source-preserving lexer and Pratt parser. Tokenization is linear in
//! input bytes. Depth limits cover grouping, recursive right operands,
//! unary runs and *left*-nested operator chains (including their drop).
use super::{MAX_BINDINGS, MAX_DEPTH, MAX_TOKENS, Span};
use crate::diagnostic::{Diagnostic, Result};
use theo_io::MAX_PARTS;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind<'a> {
    Name(&'a str),
    Number(&'a str, &'a str),
    Symbol(char),
    End,
}
#[derive(Clone, Copy, Debug)]
struct Token<'a> {
    kind: Kind<'a>,
    span: Span,
}

struct Lexer<'a> {
    text: &'a str,
    pos: usize,
    line: usize,
    col: usize,
    nesting: usize,
}
impl<'a> Lexer<'a> {
    fn mark(&self) -> Span {
        Span {
            at: self.pos,
            end: self.pos,
            line: self.line,
            col: self.col,
        }
    }
    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }
    fn advance(&mut self) {
        let Some(c) = self.peek() else { return };
        self.pos += c.len_utf8();
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
    }
    fn digits(&mut self) -> bool {
        let at = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.advance();
        }
        self.pos > at
    }
    fn number(&mut self, start: Span) -> Result<Kind<'a>> {
        let mut decimal = self.digits();
        if self.peek() == Some('.') {
            self.advance();
            decimal |= self.digits();
        }
        if !decimal {
            return Err(start.through(self.mark()).error("decimal number"));
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.advance();
            if matches!(self.peek(), Some('+' | '-')) {
                self.advance();
            }
            if !self.digits() {
                return Err(start.through(self.mark()).error("exponent digits"));
            }
        }
        let end = self.pos;
        if end - start.at > 128 {
            return Err(start
                .through(self.mark())
                .annotate(Diagnostic::limit("number bytes", 128)));
        }
        while self.peek().is_some_and(|c| c.is_alphabetic() || c == '°') {
            self.advance();
        }
        let unit = &self.text[end..self.pos];
        if unit.len() > 16 {
            return Err(start.through(self.mark()).error("unit"));
        }
        Ok(Kind::Number(&self.text[start.at..end], unit))
    }
    fn next(&mut self) -> Result<Token<'a>> {
        loop {
            let start = self.mark();
            let Some(c) = self.peek() else {
                return Ok(Token {
                    kind: Kind::End,
                    span: start,
                });
            };
            let kind = match c {
                '#' => {
                    while !matches!(self.peek(), None | Some('\n')) {
                        self.advance();
                    }
                    continue;
                }
                '\n' if self.nesting == 0 => {
                    self.advance();
                    Kind::Symbol(';')
                }
                c if c.is_whitespace() => {
                    self.advance();
                    continue;
                }
                '0'..='9' | '.' => self.number(start)?,
                c if c == '_' || c.is_alphabetic() => {
                    while self.peek().is_some_and(|q| q == '_' || q.is_alphanumeric()) {
                        self.advance();
                    }
                    if self.pos - start.at > 64 {
                        return Err(start
                            .through(self.mark())
                            .annotate(Diagnostic::limit("identifier bytes", 64)));
                    }
                    Kind::Name(&self.text[start.at..self.pos])
                }
                '(' | '[' | ')' | ']' | '=' | ',' | ';' | '+' | '-' | '*' | '/' | '&' | '@' => {
                    self.advance();
                    match c {
                        '(' | '[' => self.nesting += 1,
                        ')' | ']' => self.nesting = self.nesting.saturating_sub(1),
                        _ => {}
                    }
                    Kind::Symbol(c)
                }
                _ => {
                    self.advance();
                    return Err(start.through(self.mark()).error("v3 token"));
                }
            };
            return Ok(Token {
                kind,
                span: start.through(self.mark()),
            });
        }
    }
}

#[derive(Debug)]
pub(super) struct Expr<'a> {
    pub kind: ExprKind<'a>,
    pub span: Span,
    height: usize,
}
#[derive(Debug)]
pub(super) enum ExprKind<'a> {
    Number(&'a str, &'a str),
    Name(&'a str),
    Unary(char, Box<Expr<'a>>),
    Binary(char, Box<Expr<'a>>, Box<Expr<'a>>),
    Call(&'a str, Vec<Argument<'a>>),
    Array(Vec<Expr<'a>>),
}
#[derive(Debug)]
pub(super) struct Argument<'a> {
    pub label: Option<(&'a str, Span)>,
    pub expr: Expr<'a>,
}
pub(super) struct Program<'a> {
    pub bindings: Vec<(&'a str, Span, Expr<'a>)>,
    pub result: Expr<'a>,
}
impl<'a> Expr<'a> {
    fn new(kind: ExprKind<'a>, span: Span) -> Result<Self> {
        use ExprKind::*;
        let height = 1 + match &kind {
            Number(..) | Name(..) => 0,
            Unary(_, e) => e.height,
            Binary(_, l, r) => l.height.max(r.height),
            Call(_, args) => args.iter().map(|a| a.expr.height).max().unwrap_or(0),
            Array(items) => items.iter().map(|e| e.height).max().unwrap_or(0),
        };
        if height > MAX_DEPTH {
            return Err(span.annotate(Diagnostic::limit("expression depth", MAX_DEPTH)));
        }
        Ok(Self { kind, span, height })
    }
}
struct Parser<'a> {
    words: Vec<Token<'a>>,
    i: usize,
}
impl<'a> Parser<'a> {
    fn peek(&self) -> Token<'a> {
        self.words[self.i]
    }
    fn next(&mut self) -> Token<'a> {
        let t = self.peek();
        if t.kind != Kind::End {
            self.i += 1;
        }
        t
    }
    fn has(&self, c: char) -> bool {
        self.peek().kind == Kind::Symbol(c)
    }
    fn take(&mut self, c: char) -> bool {
        if self.has(c) {
            self.next();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, c: char) -> Result<Span> {
        let s = self.peek().span;
        if self.take(c) {
            Ok(s)
        } else {
            Err(s.error(&c.to_string()))
        }
    }
    fn separators(&mut self) {
        while self.take(';') {}
    }
    fn binding(&mut self) -> Option<(&'a str, Span)> {
        let token = self.peek();
        if let Kind::Name(name) = token.kind {
            if self.words[self.i + 1].kind == Kind::Symbol('=') {
                self.i += 2;
                return Some((name, token.span));
            }
        }
        None
    }
    fn arguments(&mut self, depth: usize) -> Result<Vec<Argument<'a>>> {
        let mut args = vec![];
        while !self.has(')') {
            if args.len() >= MAX_PARTS {
                return Err(self
                    .peek()
                    .span
                    .annotate(Diagnostic::limit("arguments", MAX_PARTS)));
            }
            args.push(Argument {
                label: self.binding(),
                expr: self.expr(0, depth + 1)?,
            });
            if !self.take(',') {
                break;
            }
        }
        Ok(args)
    }
    fn atom(&mut self, depth: usize) -> Result<Expr<'a>> {
        use ExprKind::*;
        let Token { kind, span } = self.next();
        match kind {
            Kind::Number(raw, unit) => Expr::new(Number(raw, unit), span),
            Kind::Name(n) if self.take('(') => {
                let args = self.arguments(depth)?;
                let end = self.expect(')')?;
                Expr::new(Call(n, args), span.through(end))
            }
            Kind::Name(n) => Expr::new(Name(n), span),
            Kind::Symbol(c @ ('+' | '-')) => {
                let body = self.expr(5, depth + 1)?;
                let full = span.through(body.span);
                Expr::new(Unary(c, Box::new(body)), full)
            }
            Kind::Symbol('(') => {
                let mut e = self.expr(0, depth + 1)?;
                e.span = span.through(self.expect(')')?);
                Ok(e)
            }
            Kind::Symbol('[') => {
                let mut items = Vec::new();
                while !self.has(']') {
                    if items.len() >= MAX_PARTS {
                        return Err(self
                            .peek()
                            .span
                            .annotate(Diagnostic::limit("items", MAX_PARTS)));
                    }
                    items.push(self.expr(0, depth + 1)?);
                    if !self.take(',') {
                        break;
                    }
                }
                let end = self.expect(']')?;
                Expr::new(Array(items), span.through(end))
            }
            _ => Err(span.error("expression")),
        }
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<Expr<'a>> {
        if depth >= MAX_DEPTH {
            return Err(self
                .peek()
                .span
                .annotate(Diagnostic::limit("expression depth", MAX_DEPTH)));
        }
        let mut left = self.atom(depth)?;
        while let Kind::Symbol(c) = self.peek().kind {
            let precedence = match c {
                '+' | '-' => 1,
                '&' => 2,
                '@' => 3,
                '*' | '/' => 4,
                _ => break,
            };
            if precedence < min {
                break;
            }
            self.next();
            let right = self.expr(precedence + 1, depth + 1)?;
            let full = left.span.through(right.span);
            left = Expr::new(ExprKind::Binary(c, Box::new(left), Box::new(right)), full)?;
        }
        Ok(left)
    }
    fn program(mut self) -> Result<Program<'a>> {
        self.separators();
        let marker = self.next();
        if marker.kind != Kind::Name("v3") {
            return Err(marker.span.error("v3"));
        }
        self.expect(';')?;
        self.separators();
        let mut bindings = Vec::new();
        loop {
            let keyword = self.peek().kind == Kind::Name("let");
            if keyword {
                self.next();
            }
            let Some((name, span)) = self.binding() else {
                if keyword {
                    return Err(self.peek().span.error("name ="));
                }
                break;
            };
            if bindings.len() >= MAX_BINDINGS {
                return Err(span.annotate(Diagnostic::limit("bindings", MAX_BINDINGS)));
            }
            let expr = self.expr(0, 0)?;
            self.expect(';')?;
            self.separators();
            bindings.push((name, span, expr));
        }
        let result = self.expr(0, 0)?;
        self.separators();
        if self.peek().kind != Kind::End {
            return Err(self.peek().span.error("end after result"));
        }
        Ok(Program { bindings, result })
    }
}

pub(super) fn parse(text: &str) -> Result<Program<'_>> {
    let mut lexer = Lexer {
        text,
        pos: 0,
        line: 1,
        col: 1,
        nesting: 0,
    };
    let mut words = vec![];
    loop {
        let token = lexer.next()?;
        if words.len() >= MAX_TOKENS {
            return Err(token.span.annotate(Diagnostic::limit("tokens", MAX_TOKENS)));
        }
        words.push(token);
        if token.kind == Kind::End {
            break;
        }
    }
    Parser { words, i: 0 }.program()
}
