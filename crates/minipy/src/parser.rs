//! Recursive-descent / precedence-climbing parser producing `ast`.
use crate::ast::*;
use crate::lexer::{tokenize, unescape, SynErr, Tok, Token};
use crate::value::Value;
use std::rc::Rc;

type PResult<T> = Result<T, SynErr>;

const MAX_DEPTH: u32 = 250;

pub fn parse_program(src: &str) -> PResult<Vec<Stmt>> {
    let toks = tokenize(src)?;
    let mut p = Parser {
        toks,
        pos: 0,
        depth: 0,
    };
    let mut out = Vec::new();
    loop {
        if p.at_eof() {
            break;
        }
        if p.peek() == &Tok::Newline {
            p.pos += 1;
            continue;
        }
        p.parse_statement(&mut out)?;
    }
    validate(&out, false, false)?;
    Ok(out)
}

/// Compile-time checks CPython does: break / continue / return placement.
fn validate(body: &[Stmt], in_loop: bool, in_func: bool) -> PResult<()> {
    for s in body {
        match &s.kind {
            StmtKind::Break if !in_loop => return Err(SynErr::new("'break' outside loop", s.line)),
            StmtKind::Continue if !in_loop => {
                return Err(SynErr::new("'continue' not properly in loop", s.line))
            }
            StmtKind::Return(_) if !in_func => {
                return Err(SynErr::new("'return' outside function", s.line))
            }
            StmtKind::If(branches, orelse) => {
                for (_, b) in branches {
                    validate(b, in_loop, in_func)?;
                }
                validate(orelse, in_loop, in_func)?;
            }
            StmtKind::While(_, b, o) | StmtKind::For(_, _, b, o) => {
                validate(b, true, in_func)?;
                validate(o, in_loop, in_func)?;
            }
            StmtKind::FuncDef(f) => validate(&f.body, false, true)?,
            StmtKind::ClassDef(_, _, b) => validate(b, false, false)?,
            StmtKind::Try(b, hs, o, f) => {
                validate(b, in_loop, in_func)?;
                for h in hs {
                    validate(&h.body, in_loop, in_func)?;
                }
                validate(o, in_loop, in_func)?;
                validate(f, in_loop, in_func)?;
            }
            StmtKind::With(_, b) => validate(b, in_loop, in_func)?,
            _ => {}
        }
    }
    Ok(())
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    depth: u32,
}

fn name_rc(s: &str) -> Name {
    Rc::from(s)
}

fn binop_for_aug(op: &str) -> Option<BinOp> {
    Some(match op {
        "+=" => BinOp::Add,
        "-=" => BinOp::Sub,
        "*=" => BinOp::Mul,
        "/=" => BinOp::Div,
        "//=" => BinOp::FloorDiv,
        "%=" => BinOp::Mod,
        "**=" => BinOp::Pow,
        ">>=" => BinOp::RShift,
        "<<=" => BinOp::LShift,
        "&=" => BinOp::BitAnd,
        "|=" => BinOp::BitOr,
        "^=" => BinOp::BitXor,
        _ => return None,
    })
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos.min(self.toks.len() - 1)].tok
    }
    fn peek_at(&self, k: usize) -> &Tok {
        &self.toks[(self.pos + k).min(self.toks.len() - 1)].tok
    }
    fn line(&self) -> u32 {
        self.toks[self.pos.min(self.toks.len() - 1)].line
    }
    fn prev_line(&self) -> u32 {
        self.toks[self.pos.saturating_sub(1).min(self.toks.len() - 1)].line
    }
    fn at_eof(&self) -> bool {
        matches!(self.peek(), Tok::Eof)
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn is_op(&self, op: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if *o == op)
    }
    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Tok::Kw(k) if *k == kw)
    }
    fn eat_op(&mut self, op: &str) -> bool {
        if self.is_op(op) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_kw(&mut self, kw: &str) -> bool {
        if self.is_kw(kw) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn err<T>(&self, msg: &str) -> PResult<T> {
        Err(SynErr::new(msg, self.line()))
    }
    fn invalid<T>(&self) -> PResult<T> {
        if matches!(self.peek(), Tok::Indent) {
            return Err(SynErr::indent("unexpected indent", self.line()));
        }
        if matches!(self.peek(), Tok::Dedent) {
            return Err(SynErr::indent(
                "unindent does not match any outer indentation level",
                self.line(),
            ));
        }
        // `print "x"` style hints are produced by the statement parser; this is the generic case.
        let line = if matches!(self.peek(), Tok::Newline | Tok::Eof) {
            self.prev_line()
        } else {
            self.line()
        };
        Err(SynErr::new("invalid syntax", line))
    }
    fn expect_op(&mut self, op: &str) -> PResult<()> {
        if self.eat_op(op) {
            Ok(())
        } else if op == ":" {
            Err(SynErr::new("expected ':'", self.cur_err_line()))
        } else {
            self.invalid()
        }
    }
    fn cur_err_line(&self) -> u32 {
        if matches!(self.peek(), Tok::Newline | Tok::Eof) {
            self.prev_line()
        } else {
            self.line()
        }
    }
    fn expect_name(&mut self) -> PResult<Name> {
        match self.peek().clone() {
            Tok::Name(n) => {
                self.pos += 1;
                Ok(name_rc(&n))
            }
            _ => self.invalid(),
        }
    }
    fn enter(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.err("too many nested parentheses");
        }
        Ok(())
    }
    fn leave(&mut self) {
        self.depth -= 1;
    }

    // ---------------------------------------------------------------- statements

    fn parse_statement(&mut self, out: &mut Vec<Stmt>) -> PResult<()> {
        let line = self.line();
        match self.peek().clone() {
            Tok::Indent => return Err(SynErr::indent("unexpected indent", line)),
            Tok::Kw("if") => {
                let s = self.parse_if()?;
                out.push(s);
            }
            Tok::Kw("while") => {
                self.pos += 1;
                let cond = self.parse_condition()?;
                let body = self.parse_block("'while' statement", line)?;
                let orelse = self.parse_else_block()?;
                out.push(Stmt {
                    line,
                    kind: StmtKind::While(cond, body, orelse),
                });
            }
            Tok::Kw("for") => {
                self.pos += 1;
                let target = self.parse_target_list()?;
                if !self.eat_kw("in") {
                    return self.invalid();
                }
                let iter = self.parse_exprlist()?;
                let body = self.parse_block("'for' statement", line)?;
                let orelse = self.parse_else_block()?;
                out.push(Stmt {
                    line,
                    kind: StmtKind::For(target, iter, body, orelse),
                });
            }
            Tok::Kw("def") => {
                let s = self.parse_def()?;
                out.push(s);
            }
            Tok::Kw("class") => {
                self.pos += 1;
                let name = self.expect_name()?;
                let mut bases = Vec::new();
                if self.eat_op("(") {
                    while !self.is_op(")") {
                        let e = self.parse_expr()?;
                        bases.push(e);
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                    self.expect_op(")")?;
                }
                let body = self.parse_block("class definition", line)?;
                out.push(Stmt {
                    line,
                    kind: StmtKind::ClassDef(name, bases, body),
                });
            }
            Tok::Kw("try") => {
                let s = self.parse_try()?;
                out.push(s);
            }
            Tok::Kw("with") => {
                self.pos += 1;
                let mut items = Vec::new();
                loop {
                    let e = self.parse_expr()?;
                    let target = if self.eat_kw("as") {
                        Some(self.parse_target()?)
                    } else {
                        None
                    };
                    items.push((e, target));
                    if !self.eat_op(",") {
                        break;
                    }
                }
                let body = self.parse_block("'with' statement", line)?;
                out.push(Stmt {
                    line,
                    kind: StmtKind::With(items, body),
                });
            }
            Tok::Op("@") => {
                return Err(SynErr {
                    kind: "NotSupported",
                    msg: "Decorators (@...) are not supported in this simulator yet".into(),
                    line,
                });
            }
            Tok::Kw("async") | Tok::Kw("await") => {
                return Err(SynErr {
                    kind: "NotSupported",
                    msg: "async / await is not supported in this simulator".into(),
                    line,
                });
            }
            Tok::Kw("yield") => {
                return Err(SynErr {
                    kind: "NotSupported",
                    msg: "Generators (yield) are not supported in this simulator yet".into(),
                    line,
                });
            }
            _ => {
                self.parse_simple_line(out)?;
            }
        }
        Ok(())
    }

    fn parse_simple_line(&mut self, out: &mut Vec<Stmt>) -> PResult<()> {
        loop {
            let s = self.parse_simple()?;
            out.push(s);
            if self.eat_op(";") {
                if matches!(self.peek(), Tok::Newline | Tok::Eof) {
                    break;
                }
                continue;
            }
            break;
        }
        match self.peek() {
            Tok::Newline => {
                self.pos += 1;
                Ok(())
            }
            Tok::Eof => Ok(()),
            _ => self.invalid(),
        }
    }

    fn parse_condition(&mut self) -> PResult<Expr> {
        let e = self.parse_expr()?;
        if self.is_op("=") {
            return Err(SynErr::new(
                "invalid syntax. Maybe you meant '==' or ':=' instead of '='?",
                self.line(),
            ));
        }
        Ok(e)
    }

    fn parse_if(&mut self) -> PResult<Stmt> {
        let line = self.line();
        self.pos += 1; // if
        let mut branches = Vec::new();
        let cond = self.parse_condition()?;
        let body = self.parse_block("'if' statement", line)?;
        branches.push((cond, body));
        let mut orelse = Vec::new();
        loop {
            let l = self.line();
            if self.is_kw("elif") {
                self.pos += 1;
                let c = self.parse_condition()?;
                let b = self.parse_block("'elif' statement", l)?;
                branches.push((c, b));
            } else if self.is_kw("else") {
                self.pos += 1;
                orelse = self.parse_block("'else' statement", l)?;
                break;
            } else {
                break;
            }
        }
        Ok(Stmt {
            line,
            kind: StmtKind::If(branches, orelse),
        })
    }

    fn parse_else_block(&mut self) -> PResult<Vec<Stmt>> {
        if self.is_kw("else") {
            let l = self.line();
            self.pos += 1;
            self.parse_block("'else' statement", l)
        } else {
            Ok(Vec::new())
        }
    }

    fn parse_try(&mut self) -> PResult<Stmt> {
        let line = self.line();
        self.pos += 1;
        let body = self.parse_block("'try' statement", line)?;
        let mut handlers = Vec::new();
        let mut orelse = Vec::new();
        let mut finalbody = Vec::new();
        while self.is_kw("except") {
            let hl = self.line();
            self.pos += 1;
            let mut ty = None;
            let mut name = None;
            if !self.is_op(":") {
                ty = Some(self.parse_expr()?);
                if self.eat_kw("as") {
                    name = Some(self.expect_name()?);
                } else if self.is_op(",") {
                    return Err(SynErr::new(
                        "multiple exception types must be parenthesized",
                        self.line(),
                    ));
                }
            }
            let b = self.parse_block("'except' statement", hl)?;
            handlers.push(Handler {
                ty,
                name,
                body: b,
                line: hl,
            });
        }
        if !handlers.is_empty() && self.is_kw("else") {
            let l = self.line();
            self.pos += 1;
            orelse = self.parse_block("'else' statement", l)?;
        }
        if self.is_kw("finally") {
            let l = self.line();
            self.pos += 1;
            finalbody = self.parse_block("'finally' statement", l)?;
        }
        if handlers.is_empty() && finalbody.is_empty() {
            return Err(SynErr::new(
                "expected 'except' or 'finally' block",
                self.line(),
            ));
        }
        Ok(Stmt {
            line,
            kind: StmtKind::Try(body, handlers, orelse, finalbody),
        })
    }

    /// `:` then either an inline simple statement list or NEWLINE INDENT stmts DEDENT.
    fn parse_block(&mut self, what: &str, header_line: u32) -> PResult<Vec<Stmt>> {
        self.expect_op(":")?;
        let mut out = Vec::new();
        if matches!(self.peek(), Tok::Newline) {
            self.pos += 1;
            if !matches!(self.peek(), Tok::Indent) {
                return Err(SynErr::indent(
                    format!(
                        "expected an indented block after {} on line {}",
                        what, header_line
                    ),
                    self.line(),
                ));
            }
            self.pos += 1;
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                return Err(SynErr::indent(
                    "too many levels of indentation",
                    self.line(),
                ));
            }
            loop {
                match self.peek() {
                    Tok::Dedent => {
                        self.pos += 1;
                        break;
                    }
                    Tok::Eof => break,
                    Tok::Newline => {
                        self.pos += 1;
                    }
                    _ => self.parse_statement(&mut out)?,
                }
            }
            self.depth -= 1;
        } else {
            self.parse_simple_line(&mut out)?;
        }
        Ok(out)
    }

    fn parse_def(&mut self) -> PResult<Stmt> {
        let line = self.line();
        self.pos += 1;
        let name = self.expect_name()?;
        self.expect_op("(")?;
        let (params, vararg, kwonly, kwarg) = self.parse_params(")")?;
        self.expect_op(")")?;
        if self.eat_op("->") {
            self.parse_expr()?;
        }
        let body = self.parse_block("function definition", line)?;
        let def = make_funcdef(name, params, vararg, kwonly, kwarg, body, line);
        Ok(Stmt {
            line,
            kind: StmtKind::FuncDef(Rc::new(def)),
        })
    }

    #[allow(clippy::type_complexity)]
    fn parse_params(
        &mut self,
        end: &str,
    ) -> PResult<(Vec<Param>, Option<Name>, Vec<Param>, Option<Name>)> {
        let mut params = Vec::new();
        let mut kwonly = Vec::new();
        let mut vararg = None;
        let mut kwarg = None;
        let mut star_seen = false;
        while !self.is_op(end) {
            if self.eat_op("**") {
                kwarg = Some(self.expect_name()?);
                if end == ")" && self.eat_op(":") {
                    self.parse_expr()?;
                }
            } else if self.eat_op("*") {
                star_seen = true;
                if let Tok::Name(_) = self.peek() {
                    vararg = Some(self.expect_name()?);
                    if end == ")" && self.eat_op(":") {
                        self.parse_expr()?;
                    }
                }
            } else if self.is_op("/") {
                return Err(SynErr {
                    kind: "NotSupported",
                    msg: "positional-only parameters ('/') are not supported".into(),
                    line: self.line(),
                });
            } else {
                let name = self.expect_name()?;
                if end == ")" && self.eat_op(":") {
                    self.parse_expr()?; // annotation, ignored
                }
                let default = if self.eat_op("=") {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                if star_seen {
                    kwonly.push(Param { name, default });
                } else {
                    if default.is_none() && params.iter().any(|p: &Param| p.default.is_some()) {
                        return self.err("non-default argument follows default argument");
                    }
                    params.push(Param { name, default });
                }
            }
            if !self.eat_op(",") {
                break;
            }
        }
        Ok((params, vararg, kwonly, kwarg))
    }

    fn parse_simple(&mut self) -> PResult<Stmt> {
        let line = self.line();
        let kind = match self.peek().clone() {
            Tok::Kw("pass") => {
                self.pos += 1;
                StmtKind::Pass
            }
            Tok::Kw("break") => {
                self.pos += 1;
                StmtKind::Break
            }
            Tok::Kw("continue") => {
                self.pos += 1;
                StmtKind::Continue
            }
            Tok::Kw("return") => {
                self.pos += 1;
                if matches!(self.peek(), Tok::Newline | Tok::Eof) || self.is_op(";") {
                    StmtKind::Return(None)
                } else {
                    StmtKind::Return(Some(self.parse_exprlist()?))
                }
            }
            Tok::Kw("global") | Tok::Kw("nonlocal") => {
                let is_global = self.is_kw("global");
                self.pos += 1;
                let mut names = vec![self.expect_name()?];
                while self.eat_op(",") {
                    names.push(self.expect_name()?);
                }
                if is_global {
                    StmtKind::Global(names)
                } else {
                    StmtKind::Nonlocal(names)
                }
            }
            Tok::Kw("import") => {
                self.pos += 1;
                let mut items = Vec::new();
                loop {
                    let dotted = self.parse_dotted()?;
                    let alias = if self.eat_kw("as") {
                        Some(self.expect_name()?)
                    } else {
                        None
                    };
                    items.push((dotted, alias));
                    if !self.eat_op(",") {
                        break;
                    }
                }
                StmtKind::Import(items)
            }
            Tok::Kw("from") => {
                self.pos += 1;
                let module = self.parse_dotted()?;
                if !self.eat_kw("import") {
                    return self.invalid();
                }
                let mut names = Vec::new();
                if self.eat_op("*") {
                    names.push((name_rc("*"), None));
                } else {
                    let paren = self.eat_op("(");
                    loop {
                        if paren && self.is_op(")") {
                            break;
                        }
                        let n = self.expect_name()?;
                        let alias = if self.eat_kw("as") {
                            Some(self.expect_name()?)
                        } else {
                            None
                        };
                        names.push((n, alias));
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                    if paren {
                        self.expect_op(")")?;
                    }
                }
                StmtKind::FromImport(module, names)
            }
            Tok::Kw("raise") => {
                self.pos += 1;
                if matches!(self.peek(), Tok::Newline | Tok::Eof) || self.is_op(";") {
                    StmtKind::Raise(None, None)
                } else {
                    let e = self.parse_expr()?;
                    let cause = if self.eat_kw("from") {
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    StmtKind::Raise(Some(e), cause)
                }
            }
            Tok::Kw("assert") => {
                self.pos += 1;
                let e = self.parse_expr()?;
                let msg = if self.eat_op(",") {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                StmtKind::Assert(e, msg)
            }
            Tok::Kw("del") => {
                self.pos += 1;
                let mut targets = vec![self.parse_target()?];
                while self.eat_op(",") {
                    if matches!(self.peek(), Tok::Newline) {
                        break;
                    }
                    targets.push(self.parse_target()?);
                }
                StmtKind::Del(targets)
            }
            Tok::Kw("yield") => {
                return Err(SynErr {
                    kind: "NotSupported",
                    msg: "Generators (yield) are not supported in this simulator yet".into(),
                    line,
                });
            }
            _ => return self.parse_expr_stmt(),
        };
        Ok(Stmt { line, kind })
    }

    fn parse_dotted(&mut self) -> PResult<String> {
        let mut s = match self.next() {
            Tok::Name(n) => n,
            _ => {
                self.pos -= 1;
                return self.invalid();
            }
        };
        while self.eat_op(".") {
            match self.next() {
                Tok::Name(n) => {
                    s.push('.');
                    s.push_str(&n);
                }
                _ => {
                    self.pos -= 1;
                    return self.invalid();
                }
            }
        }
        Ok(s)
    }

    fn parse_expr_stmt(&mut self) -> PResult<Stmt> {
        let line = self.line();
        let first = self.parse_star_exprlist()?;
        // python-2 print statement
        if let Expr::Name(n) = &first {
            if &**n == "print"
                && matches!(
                    self.peek(),
                    Tok::Str(_) | Tok::FStr(..) | Tok::Int(_) | Tok::Float(_) | Tok::Name(_)
                )
            {
                return Err(SynErr::new(
                    "Missing parentheses in call to 'print'. Did you mean print(...)?",
                    line,
                ));
            }
        }
        if self.is_op("=") {
            let mut targets = vec![first];
            let mut value;
            loop {
                self.pos += 1; // '='
                value = self.parse_star_exprlist()?;
                if self.is_op("=") {
                    targets.push(value);
                } else {
                    break;
                }
            }
            for t in &targets {
                check_target(t, line, true)?;
            }
            return Ok(Stmt {
                line,
                kind: StmtKind::Assign(targets, value),
            });
        }
        if let Tok::Op(op) = self.peek().clone() {
            if let Some(b) = binop_for_aug(op) {
                check_target(&first, line, false)?;
                if matches!(first, Expr::Tuple(_) | Expr::List(_)) {
                    return Err(SynErr::new(
                        "'tuple' is an illegal expression for augmented assignment",
                        line,
                    ));
                }
                self.pos += 1;
                let value = self.parse_exprlist()?;
                return Ok(Stmt {
                    line,
                    kind: StmtKind::AugAssign(first, b, value),
                });
            }
            if op == ":" && matches!(first, Expr::Name(_) | Expr::Attr(..) | Expr::Subscript(..)) {
                // annotated assignment: `x: int = 5`
                self.pos += 1;
                self.parse_expr()?;
                if self.eat_op("=") {
                    let value = self.parse_exprlist()?;
                    return Ok(Stmt {
                        line,
                        kind: StmtKind::Assign(vec![first], value),
                    });
                }
                return Ok(Stmt {
                    line,
                    kind: StmtKind::Pass,
                });
            }
        }
        Ok(Stmt {
            line,
            kind: StmtKind::Expr(first),
        })
    }

    // ---------------------------------------------------------------- targets

    fn parse_target(&mut self) -> PResult<Expr> {
        let line = self.line();
        let e = self.parse_binary(5)?; // above comparison: no `in` operator inside targets
        check_target(&e, line, false)?;
        Ok(e)
    }

    /// `a, b` or `a` - used by `for` targets.
    fn parse_target_list(&mut self) -> PResult<Expr> {
        let first = self.parse_star_target()?;
        if self.is_op(",") {
            let mut items = vec![first];
            while self.eat_op(",") {
                if self.is_kw("in") {
                    break;
                }
                items.push(self.parse_star_target()?);
            }
            return Ok(Expr::Tuple(items));
        }
        Ok(first)
    }

    fn parse_star_target(&mut self) -> PResult<Expr> {
        if self.eat_op("*") {
            let t = self.parse_target()?;
            return Ok(Expr::Starred(Box::new(t)));
        }
        self.parse_target()
    }

    // ---------------------------------------------------------------- expressions

    /// expression list that may form a tuple without parentheses
    fn parse_exprlist(&mut self) -> PResult<Expr> {
        self.parse_star_exprlist()
    }

    fn parse_star_exprlist(&mut self) -> PResult<Expr> {
        let first = self.parse_star_expr()?;
        if self.is_op(",") {
            let mut items = vec![first];
            while self.eat_op(",") {
                if self.at_expr_end() {
                    break;
                }
                items.push(self.parse_star_expr()?);
            }
            return Ok(Expr::Tuple(items));
        }
        Ok(first)
    }

    fn at_expr_end(&self) -> bool {
        match self.peek() {
            Tok::Newline | Tok::Eof => true,
            Tok::Op(o) => matches!(*o, "=" | ")" | "]" | "}" | ":" | ";"),
            Tok::Kw("in") => true,
            _ => binop_for_aug_tok(self.peek()),
        }
    }

    fn parse_star_expr(&mut self) -> PResult<Expr> {
        if self.eat_op("*") {
            let e = self.parse_binary(5)?;
            return Ok(Expr::Starred(Box::new(e)));
        }
        self.parse_expr()
    }

    pub fn parse_expr(&mut self) -> PResult<Expr> {
        self.enter()?;
        let r = self.parse_expr_inner();
        self.leave();
        r
    }

    fn parse_expr_inner(&mut self) -> PResult<Expr> {
        if self.is_kw("lambda") {
            return self.parse_lambda();
        }
        let body = self.parse_binary(1)?;
        if self.is_kw("if") {
            self.pos += 1;
            let cond = self.parse_binary(1)?;
            if !self.eat_kw("else") {
                return Err(SynErr::new(
                    "expected 'else' after 'if' expression",
                    self.line(),
                ));
            }
            let orelse = self.parse_expr()?;
            return Ok(Expr::IfExp(
                Box::new(cond),
                Box::new(body),
                Box::new(orelse),
            ));
        }
        Ok(body)
    }

    fn parse_lambda(&mut self) -> PResult<Expr> {
        let line = self.line();
        self.pos += 1;
        let (params, vararg, kwonly, kwarg) = self.parse_params(":")?;
        self.expect_op(":")?;
        let body = self.parse_expr()?;
        let stmt = Stmt {
            line,
            kind: StmtKind::Return(Some(body)),
        };
        let def = make_funcdef(
            name_rc("<lambda>"),
            params,
            vararg,
            kwonly,
            kwarg,
            vec![stmt],
            line,
        );
        Ok(Expr::Lambda(Rc::new(def)))
    }

    fn binop_info(&self) -> Option<(u8, Option<BinOp>)> {
        // returns (precedence, binop). Precedence 1=or 2=and 4=comparison.
        match self.peek() {
            Tok::Kw("or") => Some((1, None)),
            Tok::Kw("and") => Some((2, None)),
            Tok::Kw("in") | Tok::Kw("is") => Some((4, None)),
            Tok::Kw("not") => {
                if matches!(self.peek_at(1), Tok::Kw("in")) {
                    Some((4, None))
                } else {
                    None
                }
            }
            Tok::Op(o) => match *o {
                "<" | ">" | "<=" | ">=" | "==" | "!=" => Some((4, None)),
                "|" => Some((5, Some(BinOp::BitOr))),
                "^" => Some((6, Some(BinOp::BitXor))),
                "&" => Some((7, Some(BinOp::BitAnd))),
                "<<" => Some((8, Some(BinOp::LShift))),
                ">>" => Some((8, Some(BinOp::RShift))),
                "+" => Some((9, Some(BinOp::Add))),
                "-" => Some((9, Some(BinOp::Sub))),
                "*" => Some((10, Some(BinOp::Mul))),
                "/" => Some((10, Some(BinOp::Div))),
                "//" => Some((10, Some(BinOp::FloorDiv))),
                "%" => Some((10, Some(BinOp::Mod))),
                "@" => Some((10, Some(BinOp::MatMul))),
                _ => None,
            },
            _ => None,
        }
    }

    fn parse_cmp_op(&mut self) -> Option<CmpOp> {
        let op = match self.peek() {
            Tok::Op("<") => CmpOp::Lt,
            Tok::Op(">") => CmpOp::Gt,
            Tok::Op("<=") => CmpOp::Le,
            Tok::Op(">=") => CmpOp::Ge,
            Tok::Op("==") => CmpOp::Eq,
            Tok::Op("!=") => CmpOp::Ne,
            Tok::Kw("in") => CmpOp::In,
            Tok::Kw("not") => {
                self.pos += 1; // `in` follows (checked by binop_info)
                CmpOp::NotIn
            }
            Tok::Kw("is") => {
                if matches!(self.peek_at(1), Tok::Kw("not")) {
                    self.pos += 1;
                    CmpOp::IsNot
                } else {
                    CmpOp::Is
                }
            }
            _ => return None,
        };
        self.pos += 1;
        Some(op)
    }

    fn parse_binary(&mut self, min: u8) -> PResult<Expr> {
        self.enter()?;
        let r = self.parse_binary_inner(min);
        self.leave();
        r
    }

    fn parse_binary_inner(&mut self, min: u8) -> PResult<Expr> {
        let mut lhs = self.parse_unary()?;
        while let Some((prec, op)) = self.binop_info() {
            if prec < min {
                break;
            }
            match prec {
                1 => {
                    self.pos += 1;
                    let rhs = self.parse_binary(2)?;
                    lhs = Expr::Or(Box::new(lhs), Box::new(rhs));
                }
                2 => {
                    self.pos += 1;
                    let rhs = self.parse_binary(3)?;
                    lhs = Expr::And(Box::new(lhs), Box::new(rhs));
                }
                4 => {
                    let mut chain = Vec::new();
                    while let Some(cop) = self.parse_cmp_op() {
                        let rhs = self.parse_binary(5)?;
                        chain.push((cop, rhs));
                        match self.binop_info() {
                            Some((4, _)) => {}
                            _ => break,
                        }
                    }
                    lhs = Expr::Compare(Box::new(lhs), chain);
                }
                _ => {
                    self.pos += 1;
                    let rhs = self.parse_binary(prec + 1)?;
                    lhs = Expr::Bin(op.unwrap(), Box::new(lhs), Box::new(rhs));
                }
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> PResult<Expr> {
        match self.peek() {
            Tok::Kw("not") => {
                self.pos += 1;
                self.enter()?;
                let e = self.parse_binary(4);
                self.leave();
                Ok(Expr::Unary(UnOp::Not, Box::new(e?)))
            }
            Tok::Op("-") | Tok::Op("+") | Tok::Op("~") => {
                let op = match self.next() {
                    Tok::Op("-") => UnOp::Neg,
                    Tok::Op("+") => UnOp::Pos,
                    _ => UnOp::Invert,
                };
                self.enter()?;
                let e = self.parse_unary();
                self.leave();
                let e = e?;
                if let (UnOp::Neg, Expr::Const(Value::Int(i))) = (op, &e) {
                    if let Some(n) = i.checked_neg() {
                        return Ok(Expr::Const(Value::Int(n)));
                    }
                }
                if let (UnOp::Neg, Expr::Const(Value::Float(f))) = (op, &e) {
                    return Ok(Expr::Const(Value::Float(-*f)));
                }
                Ok(Expr::Unary(op, Box::new(e)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> PResult<Expr> {
        let base = self.parse_postfix()?;
        if self.eat_op("**") {
            self.enter()?;
            let exp = self.parse_unary();
            self.leave();
            return Ok(Expr::Bin(BinOp::Pow, Box::new(base), Box::new(exp?)));
        }
        Ok(base)
    }

    fn parse_postfix(&mut self) -> PResult<Expr> {
        let mut e = self.parse_atom()?;
        loop {
            if self.is_op("(") {
                self.pos += 1;
                let args = self.parse_call_args()?;
                e = Expr::Call(Box::new(e), args);
            } else if self.is_op("[") {
                self.pos += 1;
                let idx = self.parse_subscript()?;
                self.expect_op("]")?;
                e = Expr::Subscript(Box::new(e), Box::new(idx));
            } else if self.is_op(".") {
                self.pos += 1;
                let n = self.expect_name()?;
                e = Expr::Attr(Box::new(e), n);
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn starts_expr(&self) -> bool {
        match self.peek() {
            Tok::Name(_)
            | Tok::Int(_)
            | Tok::Float(_)
            | Tok::Str(_)
            | Tok::FStr(..)
            | Tok::Bytes(_) => true,
            Tok::Kw(k) => matches!(*k, "None" | "True" | "False" | "lambda" | "not"),
            Tok::Op(o) => matches!(*o, "(" | "[" | "{"),
            _ => false,
        }
    }

    fn comma_hint<T>(&self) -> PResult<T> {
        if self.starts_expr() {
            Err(SynErr::new(
                "invalid syntax. Perhaps you forgot a comma?",
                self.line(),
            ))
        } else {
            self.invalid()
        }
    }

    fn parse_call_args(&mut self) -> PResult<Vec<Arg>> {
        let mut args: Vec<Arg> = Vec::new();
        loop {
            if self.is_op(")") {
                break;
            }
            if self.eat_op("**") {
                let v = self.parse_expr()?;
                args.push(Arg {
                    kind: ArgKind::DoubleStar,
                    value: v,
                });
            } else if self.eat_op("*") {
                let v = self.parse_expr()?;
                args.push(Arg {
                    kind: ArgKind::Star,
                    value: v,
                });
            } else if matches!(self.peek(), Tok::Name(_)) && matches!(self.peek_at(1), Tok::Op("="))
            {
                let n = self.expect_name()?;
                self.pos += 1;
                let v = self.parse_expr()?;
                args.push(Arg {
                    kind: ArgKind::Kw(n),
                    value: v,
                });
            } else {
                let v = self.parse_expr()?;
                if self.is_kw("for") {
                    let gens = self.parse_comp_for()?;
                    let comp = Comp {
                        kind: CompKind::Gen,
                        elt: v,
                        val: None,
                        gens,
                    };
                    args.push(Arg {
                        kind: ArgKind::Pos,
                        value: Expr::Comp(Rc::new(comp)),
                    });
                } else {
                    if self.is_op("=") {
                        return Err(SynErr::new(
                            "expression cannot contain assignment, perhaps you meant \"==\"?",
                            self.line(),
                        ));
                    }
                    args.push(Arg {
                        kind: ArgKind::Pos,
                        value: v,
                    });
                }
            }
            if !self.eat_op(",") {
                break;
            }
        }
        if !self.is_op(")") {
            return self.comma_hint();
        }
        self.pos += 1;
        Ok(args)
    }

    fn parse_subscript(&mut self) -> PResult<Expr> {
        let first = self.parse_slice_item()?;
        if self.is_op(",") {
            let mut items = vec![first];
            while self.eat_op(",") {
                if self.is_op("]") {
                    break;
                }
                items.push(self.parse_slice_item()?);
            }
            return Ok(Expr::Tuple(items));
        }
        Ok(first)
    }

    fn parse_slice_item(&mut self) -> PResult<Expr> {
        let lower = if self.is_op(":") {
            None
        } else {
            Some(self.parse_expr()?)
        };
        if !self.is_op(":") {
            return match lower {
                Some(e) => Ok(e),
                None => self.invalid(),
            };
        }
        self.pos += 1;
        let upper = if self.is_op(":") || self.is_op("]") || self.is_op(",") {
            None
        } else {
            Some(Box::new(self.parse_expr()?))
        };
        let step = if self.eat_op(":") {
            if self.is_op("]") || self.is_op(",") {
                None
            } else {
                Some(Box::new(self.parse_expr()?))
            }
        } else {
            None
        };
        Ok(Expr::Slice(lower.map(Box::new), upper, step))
    }

    fn parse_comp_for(&mut self) -> PResult<Vec<CompFor>> {
        let mut gens = Vec::new();
        while self.is_kw("for") {
            self.pos += 1;
            let target = self.parse_target_list()?;
            if !self.eat_kw("in") {
                return self.invalid();
            }
            let iter = self.parse_binary(1)?;
            let mut conds = Vec::new();
            while self.is_kw("if") {
                self.pos += 1;
                conds.push(self.parse_binary(1)?);
            }
            gens.push(CompFor {
                target,
                iter,
                conds,
            });
        }
        Ok(gens)
    }

    fn parse_atom(&mut self) -> PResult<Expr> {
        let line = self.line();
        match self.peek().clone() {
            Tok::Int(i) => {
                self.pos += 1;
                Ok(Expr::Const(Value::Int(i)))
            }
            Tok::Float(f) => {
                self.pos += 1;
                Ok(Expr::Const(Value::Float(f)))
            }
            Tok::Name(n) => {
                self.pos += 1;
                Ok(Expr::Name(name_rc(&n)))
            }
            Tok::Kw("None") => {
                self.pos += 1;
                Ok(Expr::Const(Value::None))
            }
            Tok::Kw("True") => {
                self.pos += 1;
                Ok(Expr::Const(Value::Bool(true)))
            }
            Tok::Kw("False") => {
                self.pos += 1;
                Ok(Expr::Const(Value::Bool(false)))
            }
            Tok::Op("...") => {
                self.pos += 1;
                Ok(Expr::Const(Value::None))
            }
            Tok::Kw("lambda") => self.parse_lambda(),
            Tok::Str(_) | Tok::FStr(..) | Tok::Bytes(_) => self.parse_strings(),
            Tok::Op("(") => {
                self.pos += 1;
                if self.eat_op(")") {
                    return Ok(Expr::Tuple(Vec::new()));
                }
                let first = self.parse_star_expr()?;
                if self.is_kw("for") {
                    let gens = self.parse_comp_for()?;
                    self.expect_close(")", line)?;
                    return Ok(Expr::Comp(Rc::new(Comp {
                        kind: CompKind::Gen,
                        elt: first,
                        val: None,
                        gens,
                    })));
                }
                if self.is_op(",") {
                    let mut items = vec![first];
                    while self.eat_op(",") {
                        if self.is_op(")") {
                            break;
                        }
                        items.push(self.parse_star_expr()?);
                    }
                    self.expect_close(")", line)?;
                    return Ok(Expr::Tuple(items));
                }
                self.expect_close(")", line)?;
                Ok(first)
            }
            Tok::Op("[") => {
                self.pos += 1;
                if self.eat_op("]") {
                    return Ok(Expr::List(Vec::new()));
                }
                let first = self.parse_star_expr()?;
                if self.is_kw("for") {
                    let gens = self.parse_comp_for()?;
                    self.expect_close("]", line)?;
                    return Ok(Expr::Comp(Rc::new(Comp {
                        kind: CompKind::List,
                        elt: first,
                        val: None,
                        gens,
                    })));
                }
                let mut items = vec![first];
                while self.eat_op(",") {
                    if self.is_op("]") {
                        break;
                    }
                    items.push(self.parse_star_expr()?);
                }
                self.expect_close("]", line)?;
                Ok(Expr::List(items))
            }
            Tok::Op("{") => {
                self.pos += 1;
                self.parse_brace(line)
            }
            Tok::Kw("yield") => Err(SynErr {
                kind: "NotSupported",
                msg: "Generators (yield) are not supported in this simulator yet".into(),
                line,
            }),
            Tok::Kw("await") | Tok::Kw("async") => Err(SynErr {
                kind: "NotSupported",
                msg: "async / await is not supported in this simulator".into(),
                line,
            }),
            _ => self.invalid(),
        }
    }

    fn expect_close(&mut self, close: &str, _open_line: u32) -> PResult<()> {
        if self.eat_op(close) {
            Ok(())
        } else {
            self.comma_hint()
        }
    }

    fn parse_brace(&mut self, line: u32) -> PResult<Expr> {
        if self.eat_op("}") {
            return Ok(Expr::Dict(Vec::new()));
        }
        // `{**a, ...}`
        if self.is_op("**") {
            let mut items = Vec::new();
            self.parse_dict_items(&mut items)?;
            self.expect_close("}", line)?;
            return Ok(Expr::Dict(items));
        }
        let first = self.parse_star_expr()?;
        if self.eat_op(":") {
            let val = self.parse_expr()?;
            if self.is_kw("for") {
                let gens = self.parse_comp_for()?;
                self.expect_close("}", line)?;
                return Ok(Expr::Comp(Rc::new(Comp {
                    kind: CompKind::Dict,
                    elt: first,
                    val: Some(val),
                    gens,
                })));
            }
            let mut items = vec![(Some(first), val)];
            if self.eat_op(",") {
                self.parse_dict_items(&mut items)?;
            }
            self.expect_close("}", line)?;
            return Ok(Expr::Dict(items));
        }
        if self.is_kw("for") {
            let gens = self.parse_comp_for()?;
            self.expect_close("}", line)?;
            return Ok(Expr::Comp(Rc::new(Comp {
                kind: CompKind::Set,
                elt: first,
                val: None,
                gens,
            })));
        }
        let mut items = vec![first];
        while self.eat_op(",") {
            if self.is_op("}") {
                break;
            }
            items.push(self.parse_star_expr()?);
        }
        self.expect_close("}", line)?;
        Ok(Expr::Set(items))
    }

    fn parse_dict_items(&mut self, items: &mut Vec<(Option<Expr>, Expr)>) -> PResult<()> {
        while !self.is_op("}") {
            if self.eat_op("**") {
                let e = self.parse_binary(5)?;
                items.push((None, e));
            } else {
                let k = self.parse_expr()?;
                if !self.eat_op(":") {
                    return self.invalid();
                }
                let v = self.parse_expr()?;
                items.push((Some(k), v));
            }
            if !self.eat_op(",") {
                break;
            }
        }
        Ok(())
    }

    fn parse_strings(&mut self) -> PResult<Expr> {
        let line = self.line();
        let mut parts: Vec<FPart> = Vec::new();
        let mut is_f = false;
        let mut is_bytes = false;
        let mut bytes: Vec<u8> = Vec::new();
        let mut text = String::new();
        loop {
            match self.peek().clone() {
                Tok::Str(s) => {
                    self.pos += 1;
                    text.push_str(&s);
                    parts.push(FPart::Lit(s));
                }
                Tok::Bytes(b) => {
                    self.pos += 1;
                    is_bytes = true;
                    bytes.extend(b);
                }
                Tok::FStr(body, raw) => {
                    self.pos += 1;
                    is_f = true;
                    let sub = parse_fstring_body(&body, raw, line, 0)?;
                    parts.extend(sub);
                }
                _ => break,
            }
        }
        if is_bytes {
            return Ok(Expr::Const(Value::Bytes(Rc::new(bytes))));
        }
        if is_f {
            return Ok(Expr::FString(Rc::new(merge_lits(parts))));
        }
        Ok(Expr::Const(Value::Str(Rc::from(text.as_str()))))
    }
}

fn binop_for_aug_tok(t: &Tok) -> bool {
    matches!(t, Tok::Op(o) if binop_for_aug(o).is_some())
}

fn merge_lits(parts: Vec<FPart>) -> Vec<FPart> {
    let mut out: Vec<FPart> = Vec::new();
    for p in parts {
        match (out.last_mut(), p) {
            (Some(FPart::Lit(a)), FPart::Lit(b)) => a.push_str(&b),
            (_, p) => out.push(p),
        }
    }
    out
}

/// Parse the inside of an f-string into literal and expression parts.
fn parse_fstring_body(body: &str, raw: bool, line: u32, depth: u32) -> PResult<Vec<FPart>> {
    if depth > 3 {
        return Err(SynErr::new("f-string: expressions nested too deeply", line));
    }
    let cs: Vec<char> = body.chars().collect();
    let mut parts = Vec::new();
    let mut lit = String::new();
    let mut i = 0;
    let flush = |lit: &mut String, parts: &mut Vec<FPart>| {
        if !lit.is_empty() {
            let t = if raw { lit.clone() } else { unescape(lit) };
            parts.push(FPart::Lit(t));
            lit.clear();
        }
    };
    while i < cs.len() {
        let c = cs[i];
        if c == '{' {
            if i + 1 < cs.len() && cs[i + 1] == '{' {
                lit.push('{');
                i += 2;
                continue;
            }
            flush(&mut lit, &mut parts);
            // find matching close brace
            let mut j = i + 1;
            let mut nest = 0;
            let mut quote: Option<char> = None;
            let mut expr_end: Option<usize> = None; // position of '!' or ':' at top level
            let mut end = None;
            while j < cs.len() {
                let d = cs[j];
                if let Some(q) = quote {
                    if d == q {
                        quote = None;
                    }
                } else if d == '\'' || d == '"' {
                    quote = Some(d);
                } else if d == '(' || d == '[' || d == '{' {
                    nest += 1;
                } else if d == ')' || d == ']' {
                    nest -= 1;
                } else if d == '}' {
                    if nest == 0 {
                        end = Some(j);
                        break;
                    }
                    nest -= 1;
                } else if nest == 0
                    && expr_end.is_none()
                    && (d == ':' || (d == '!' && j + 1 < cs.len() && cs[j + 1] != '='))
                {
                    expr_end = Some(j);
                }
                j += 1;
            }
            let end = match end {
                Some(e) => e,
                None => return Err(SynErr::new("f-string: expecting '}'", line)),
            };
            let ee = expr_end.unwrap_or(end);
            let mut expr_src: String = cs[i + 1..ee].iter().collect();
            let mut debug_eq = false;
            if expr_src.trim_end().ends_with('=')
                && !expr_src.trim_end().ends_with("==")
                && !expr_src.trim_end().ends_with("!=")
            {
                debug_eq = true;
                let t = expr_src.trim_end().trim_end_matches('=').to_string();
                expr_src = t;
            }
            if expr_src.trim().is_empty() {
                return Err(SynErr::new("f-string: empty expression not allowed", line));
            }
            let mut conv = None;
            let mut spec_parts = Vec::new();
            let mut k = ee;
            if k < end && cs[k] == '!' {
                conv = Some(cs.get(k + 1).copied().unwrap_or('s'));
                k += 2;
            }
            if k < end && cs[k] == ':' {
                let spec: String = cs[k + 1..end].iter().collect();
                spec_parts = parse_fstring_body(&spec, true, line, depth + 1)?;
            }
            let e = parse_sub_expr(expr_src.trim(), line)?;
            if debug_eq {
                parts.push(FPart::Lit(format!("{}=", expr_src)));
                if conv.is_none() && spec_parts.is_empty() {
                    conv = Some('r');
                }
            }
            parts.push(FPart::Expr(e, conv, spec_parts));
            i = end + 1;
        } else if c == '}' {
            if i + 1 < cs.len() && cs[i + 1] == '}' {
                lit.push('}');
                i += 2;
            } else {
                return Err(SynErr::new("f-string: single '}' is not allowed", line));
            }
        } else {
            lit.push(c);
            i += 1;
        }
    }
    flush(&mut lit, &mut parts);
    Ok(parts)
}

fn parse_sub_expr(src: &str, line: u32) -> PResult<Expr> {
    let toks = tokenize(&format!("({})", src)).map_err(|mut e| {
        e.line = line;
        e
    })?;
    let toks: Vec<Token> = toks
        .into_iter()
        .map(|mut t| {
            t.line = line;
            t
        })
        .collect();
    let mut p = Parser {
        toks,
        pos: 0,
        depth: 0,
    };
    let e = p.parse_expr().map_err(|mut e| {
        e.msg = format!("f-string: {}", e.msg);
        e.line = line;
        e
    })?;
    Ok(e)
}

fn check_target(e: &Expr, line: u32, allow_tuple: bool) -> PResult<()> {
    let _ = allow_tuple;
    match e {
        Expr::Name(_) | Expr::Attr(..) | Expr::Subscript(..) => Ok(()),
        Expr::Tuple(items) | Expr::List(items) => {
            for i in items {
                check_target(i, line, true)?;
            }
            Ok(())
        }
        Expr::Starred(inner) => check_target(inner, line, true),
        _ => {
            let what = match e {
                Expr::Const(Value::None) => "None",
                Expr::Const(Value::Bool(true)) => "True",
                Expr::Const(Value::Bool(false)) => "False",
                Expr::Const(_) | Expr::FString(_) => "literal",
                Expr::Call(..) => "function call",
                Expr::Compare(..) => "comparison",
                Expr::Lambda(_) => "lambda",
                Expr::Comp(_) => "comprehension",
                Expr::Dict(_) => "dict literal",
                Expr::Set(_) => "set display",
                Expr::IfExp(..) => "conditional expression",
                _ => "expression",
            };
            if matches!(what, "None" | "True" | "False") {
                Err(SynErr::new(format!("cannot assign to {}", what), line))
            } else if matches!(
                what,
                "literal" | "function call" | "expression" | "comparison"
            ) {
                Err(SynErr::new(
                    format!(
                        "cannot assign to {} here. Maybe you meant '==' instead of '='?",
                        what
                    ),
                    line,
                ))
            } else {
                Err(SynErr::new(format!("cannot assign to {}", what), line))
            }
        }
    }
}

// -------------------------------------------------------------------- scope analysis

fn make_funcdef(
    name: Name,
    params: Vec<Param>,
    vararg: Option<Name>,
    kwonly: Vec<Param>,
    kwarg: Option<Name>,
    body: Vec<Stmt>,
    line: u32,
) -> FuncDef {
    let mut locals: NameSet = NameSet::default();
    let mut globals: NameSet = NameSet::default();
    let mut nonlocals: NameSet = NameSet::default();
    collect_scope(&body, &mut locals, &mut globals, &mut nonlocals);
    for p in params.iter().chain(kwonly.iter()) {
        locals.insert(p.name.clone());
    }
    if let Some(v) = &vararg {
        locals.insert(v.clone());
    }
    if let Some(v) = &kwarg {
        locals.insert(v.clone());
    }
    for g in globals.iter().chain(nonlocals.iter()) {
        locals.remove(g);
    }
    FuncDef {
        name,
        params,
        vararg,
        kwonly,
        kwarg,
        body,
        locals,
        globals,
        nonlocals,
        line,
    }
}

fn target_names(e: &Expr, out: &mut NameSet) {
    match e {
        Expr::Name(n) => {
            out.insert(n.clone());
        }
        Expr::Tuple(items) | Expr::List(items) => items.iter().for_each(|i| target_names(i, out)),
        Expr::Starred(i) => target_names(i, out),
        _ => {}
    }
}

fn collect_scope(
    body: &[Stmt],
    locals: &mut NameSet,
    globals: &mut NameSet,
    nonlocals: &mut NameSet,
) {
    for s in body {
        match &s.kind {
            StmtKind::Assign(targets, _) => targets.iter().for_each(|t| target_names(t, locals)),
            StmtKind::AugAssign(t, _, _) => target_names(t, locals),
            StmtKind::If(branches, orelse) => {
                for (_, b) in branches {
                    collect_scope(b, locals, globals, nonlocals);
                }
                collect_scope(orelse, locals, globals, nonlocals);
            }
            StmtKind::While(_, b, o) => {
                collect_scope(b, locals, globals, nonlocals);
                collect_scope(o, locals, globals, nonlocals);
            }
            StmtKind::For(t, _, b, o) => {
                target_names(t, locals);
                collect_scope(b, locals, globals, nonlocals);
                collect_scope(o, locals, globals, nonlocals);
            }
            StmtKind::FuncDef(f) => {
                locals.insert(f.name.clone());
            }
            StmtKind::ClassDef(n, _, _) => {
                locals.insert(n.clone());
            }
            StmtKind::Global(ns) => ns.iter().for_each(|n| {
                globals.insert(n.clone());
            }),
            StmtKind::Nonlocal(ns) => ns.iter().for_each(|n| {
                nonlocals.insert(n.clone());
            }),
            StmtKind::Import(items) => {
                for (dotted, alias) in items {
                    match alias {
                        Some(a) => {
                            locals.insert(a.clone());
                        }
                        None => {
                            locals.insert(name_rc(dotted.split('.').next().unwrap_or(dotted)));
                        }
                    }
                }
            }
            StmtKind::FromImport(_, names) => {
                for (n, alias) in names {
                    locals.insert(alias.clone().unwrap_or_else(|| n.clone()));
                }
            }
            StmtKind::Try(b, hs, o, f) => {
                collect_scope(b, locals, globals, nonlocals);
                for h in hs {
                    if let Some(n) = &h.name {
                        locals.insert(n.clone());
                    }
                    collect_scope(&h.body, locals, globals, nonlocals);
                }
                collect_scope(o, locals, globals, nonlocals);
                collect_scope(f, locals, globals, nonlocals);
            }
            StmtKind::With(items, b) => {
                for (_, t) in items {
                    if let Some(t) = t {
                        target_names(t, locals);
                    }
                }
                collect_scope(b, locals, globals, nonlocals);
            }
            StmtKind::Del(ts) => ts.iter().for_each(|t| target_names(t, locals)),
            _ => {}
        }
    }
}
