//! Hand-written tokenizer with Python's INDENT / DEDENT handling.

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Name(String),
    Kw(&'static str),
    Int(i64),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    /// raw body of an f-string, and whether it was an `rf` string
    FStr(String, bool),
    Op(&'static str),
    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

#[derive(Clone, Debug)]
pub struct SynErr {
    pub kind: &'static str,
    pub msg: String,
    pub line: u32,
}

impl SynErr {
    pub fn new(msg: impl Into<String>, line: u32) -> SynErr {
        SynErr {
            kind: "SyntaxError",
            msg: msg.into(),
            line,
        }
    }
    pub fn indent(msg: impl Into<String>, line: u32) -> SynErr {
        SynErr {
            kind: "IndentationError",
            msg: msg.into(),
            line,
        }
    }
}

const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

const OPS3: &[&str] = &["**=", "//=", ">>=", "<<=", "..."];
const OPS2: &[&str] = &[
    "->", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "**", "//",
    "<<", ">>",
];
const OPS1: &[&str] = &[
    "+", "-", "*", "/", "%", "@", "&", "|", "^", "~", "<", ">", "(", ")", "[", "]", "{", "}", ",",
    ":", ".", ";", "=",
];

thread_local! {
    /// Added to every line number (used to tell project modules apart from the main file).
    pub static LINE_OFFSET: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The source split into lines the same way `tokenize` counts them (BOM stripped; LF, CRLF or CR endings).
pub fn source_lines(src: &str) -> Vec<String> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    src.replace("\r\n", "\n")
        .split(['\n', '\r'])
        .map(|s| s.to_string())
        .collect()
}

pub fn tokenize(src: &str) -> Result<Vec<Token>, SynErr> {
    // Files saved by Windows editors may start with a UTF-8 BOM and use CRLF (or, rarely, bare CR) line
    // endings: normalise both so the rest of the lexer only ever sees '\n'.
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut chars: Vec<char> = Vec::with_capacity(src.len());
    let mut it = src.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\r' {
            if it.peek() == Some(&'\n') {
                it.next();
            }
            chars.push('\n');
        } else {
            chars.push(c);
        }
    }
    let mut toks: Vec<Token> = Vec::new();
    let mut i = 0usize;
    let mut line = 1u32 + LINE_OFFSET.with(|o| o.get());
    let mut indents: Vec<usize> = vec![0];
    let mut brackets: Vec<(char, u32)> = Vec::new();
    let mut at_line_start = true;
    let n = chars.len();

    while i < n {
        if at_line_start && brackets.is_empty() {
            // measure indentation
            let mut col = 0usize;
            let mut j = i;
            while j < n {
                match chars[j] {
                    ' ' => col += 1,
                    '\t' => col = (col / 8 + 1) * 8,
                    '\x0c' => col = 0,
                    _ => break,
                }
                j += 1;
            }
            if j >= n {
                break;
            }
            match chars[j] {
                '#' => {
                    while j < n && chars[j] != '\n' {
                        j += 1;
                    }
                    i = j;
                    if i < n {
                        i += 1;
                        line += 1;
                    }
                    continue;
                }
                '\n' => {
                    i = j + 1;
                    line += 1;
                    continue;
                }
                '\r' => {
                    i = j + 1;
                    continue;
                }
                '\\' if j + 1 < n && (chars[j + 1] == '\n') => {
                    // a line holding only a continuation: treat as blank
                }
                _ => {}
            }
            i = j;
            let cur = *indents.last().unwrap();
            if col > cur {
                indents.push(col);
                toks.push(Token {
                    tok: Tok::Indent,
                    line,
                });
            } else if col < cur {
                while col < *indents.last().unwrap() {
                    indents.pop();
                    toks.push(Token {
                        tok: Tok::Dedent,
                        line,
                    });
                }
                if col != *indents.last().unwrap() {
                    return Err(SynErr::indent(
                        "unindent does not match any outer indentation level",
                        line,
                    ));
                }
            }
            at_line_start = false;
        }
        let c = chars[i];
        match c {
            ' ' | '\t' | '\x0c' | '\r' => {
                i += 1;
            }
            '\n' => {
                i += 1;
                if brackets.is_empty() {
                    toks.push(Token {
                        tok: Tok::Newline,
                        line,
                    });
                    at_line_start = true;
                }
                line += 1;
            }
            '#' => {
                while i < n && chars[i] != '\n' {
                    i += 1;
                }
            }
            '\\' => {
                if i + 1 < n && chars[i + 1] == '\n' {
                    i += 2;
                    line += 1;
                } else if i + 2 < n && chars[i + 1] == '\r' && chars[i + 2] == '\n' {
                    i += 3;
                    line += 1;
                } else {
                    return Err(SynErr::new(
                        "unexpected character after line continuation character",
                        line,
                    ));
                }
            }
            _ if c.is_ascii_digit() || (c == '.' && i + 1 < n && chars[i + 1].is_ascii_digit()) => {
                let (tok, ni) = lex_number(&chars, i, line)?;
                toks.push(Token { tok, line });
                i = ni;
            }
            _ if c.is_alphabetic() || c == '_' => {
                let mut j = i;
                while j < n && (chars[j].is_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                let word: String = chars[i..j].iter().collect();
                // string prefixes
                if j < n && (chars[j] == '"' || chars[j] == '\'') && word.len() <= 2 {
                    let lw = word.to_ascii_lowercase();
                    if matches!(
                        lw.as_str(),
                        "r" | "b" | "f" | "u" | "br" | "rb" | "fr" | "rf"
                    ) {
                        let (tok, ni, nl) = lex_string(&chars, j, line, &lw)?;
                        toks.push(Token { tok, line });
                        line = nl;
                        i = ni;
                        continue;
                    }
                }
                i = j;
                if let Some(k) = KEYWORDS.iter().find(|k| **k == word) {
                    toks.push(Token {
                        tok: Tok::Kw(k),
                        line,
                    });
                } else {
                    toks.push(Token {
                        tok: Tok::Name(word),
                        line,
                    });
                }
            }
            '"' | '\'' => {
                let (tok, ni, nl) = lex_string(&chars, i, line, "")?;
                toks.push(Token { tok, line });
                line = nl;
                i = ni;
            }
            _ => {
                let rest: String = chars[i..(i + 3).min(n)].iter().collect();
                let mut found: Option<&'static str> = None;
                for list in [OPS3, OPS2, OPS1] {
                    for op in list {
                        if rest.starts_with(op) {
                            found = Some(op);
                            break;
                        }
                    }
                    if found.is_some() {
                        break;
                    }
                }
                match found {
                    Some(op) => {
                        match op {
                            "(" | "[" | "{" => brackets.push((op.chars().next().unwrap(), line)),
                            ")" | "]" | "}" => {
                                let want = match op {
                                    ")" => '(',
                                    "]" => '[',
                                    _ => '{',
                                };
                                match brackets.pop() {
                                    None => return Err(SynErr::new(format!("unmatched '{}'", op), line)),
                                    Some((o, ol)) if o != want => {
                                        return Err(SynErr::new(
                                            format!(
                                                "closing parenthesis '{}' does not match opening parenthesis '{}'{}",
                                                op,
                                                o,
                                                if ol != line { format!(" on line {}", ol) } else { String::new() }
                                            ),
                                            line,
                                        ))
                                    }
                                    _ => {}
                                }
                            }
                            _ => {}
                        }
                        toks.push(Token {
                            tok: Tok::Op(op),
                            line,
                        });
                        i += op.len();
                    }
                    None => {
                        let msg = if c == '!' || c == '$' || c == '?' || c == '`' {
                            "invalid syntax".to_string()
                        } else {
                            format!("invalid character '{}' (U+{:04X})", c, c as u32)
                        };
                        return Err(SynErr::new(msg, line));
                    }
                }
            }
        }
    }
    if let Some((o, ol)) = brackets.last() {
        return Err(SynErr::new(format!("'{}' was never closed", o), *ol));
    }
    if !matches!(toks.last().map(|t| &t.tok), Some(Tok::Newline) | None) {
        toks.push(Token {
            tok: Tok::Newline,
            line,
        });
    }
    while indents.len() > 1 {
        indents.pop();
        toks.push(Token {
            tok: Tok::Dedent,
            line,
        });
    }
    toks.push(Token {
        tok: Tok::Eof,
        line,
    });
    Ok(toks)
}

fn lex_number(chars: &[char], start: usize, line: u32) -> Result<(Tok, usize), SynErr> {
    let n = chars.len();
    let mut i = start;
    let radix = if chars[i] == '0' && i + 1 < n {
        match chars[i + 1] {
            'x' | 'X' => 16,
            'o' | 'O' => 8,
            'b' | 'B' => 2,
            _ => 10,
        }
    } else {
        10
    };
    if radix != 10 {
        i += 2;
        let s = i;
        while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
            i += 1;
        }
        let digits: String = chars[s..i].iter().filter(|c| **c != '_').collect();
        return match i64::from_str_radix(&digits, radix) {
            Ok(v) => Ok((Tok::Int(v), i)),
            Err(_) => Err(SynErr::new(
                match radix {
                    16 => "invalid hexadecimal literal",
                    8 => "invalid octal literal",
                    _ => "invalid binary literal",
                },
                line,
            )),
        };
    }
    let mut is_float = false;
    while i < n && (chars[i].is_ascii_digit() || chars[i] == '_') {
        i += 1;
    }
    if i < n && chars[i] == '.' {
        is_float = true;
        i += 1;
        while i < n && (chars[i].is_ascii_digit() || chars[i] == '_') {
            i += 1;
        }
    }
    if i < n && (chars[i] == 'e' || chars[i] == 'E') {
        let mut j = i + 1;
        if j < n && (chars[j] == '+' || chars[j] == '-') {
            j += 1;
        }
        if j < n && chars[j].is_ascii_digit() {
            while j < n && chars[j].is_ascii_digit() {
                j += 1;
            }
            is_float = true;
            i = j;
        }
    }
    if i < n && (chars[i].is_alphabetic() || chars[i] == '_') {
        return Err(SynErr::new("invalid decimal literal", line));
    }
    let text: String = chars[start..i].iter().filter(|c| **c != '_').collect();
    if is_float {
        text.parse::<f64>()
            .map(|f| (Tok::Float(f), i))
            .map_err(|_| SynErr::new("invalid number", line))
    } else {
        match text.parse::<i64>() {
            Ok(v) => Ok((Tok::Int(v), i)),
            Err(_) => text
                .parse::<f64>()
                .map(|f| (Tok::Float(f), i))
                .map_err(|_| SynErr::new("invalid number", line)),
        }
    }
}

/// Lex a string starting at the opening quote.  Returns (token, next index, line after).
fn lex_string(
    chars: &[char],
    start: usize,
    line: u32,
    prefix: &str,
) -> Result<(Tok, usize, u32), SynErr> {
    let n = chars.len();
    let q = chars[start];
    let triple = start + 2 < n && chars[start + 1] == q && chars[start + 2] == q;
    let mut i = start + if triple { 3 } else { 1 };
    let raw = prefix.contains('r');
    let is_f = prefix.contains('f');
    let is_b = prefix.contains('b');
    let mut cur_line = line;
    let mut body = String::new();
    loop {
        if i >= n {
            return Err(SynErr::new(
                if triple {
                    format!(
                        "unterminated triple-quoted string literal (detected at line {})",
                        cur_line
                    )
                } else {
                    format!(
                        "unterminated string literal (detected at line {})",
                        cur_line
                    )
                },
                line,
            ));
        }
        let c = chars[i];
        if c == q {
            if triple {
                if i + 2 < n && chars[i + 1] == q && chars[i + 2] == q {
                    i += 3;
                    break;
                }
                body.push(c);
                i += 1;
                continue;
            }
            i += 1;
            break;
        }
        if c == '\n' {
            if !triple {
                return Err(SynErr::new(
                    format!(
                        "unterminated string literal (detected at line {})",
                        cur_line
                    ),
                    line,
                ));
            }
            cur_line += 1;
            body.push(c);
            i += 1;
            continue;
        }
        if c == '\\' && i + 1 < n {
            // keep escapes verbatim here; decode afterwards (f-strings decode later, per literal part)
            body.push(c);
            body.push(chars[i + 1]);
            if chars[i + 1] == '\n' {
                cur_line += 1;
            }
            i += 2;
            continue;
        }
        body.push(c);
        i += 1;
    }
    if is_f {
        return Ok((Tok::FStr(body, raw), i, cur_line));
    }
    let text = if raw { body } else { unescape(&body) };
    if is_b {
        Ok((
            Tok::Bytes(text.chars().map(|c| c as u32 as u8).collect()),
            i,
            cur_line,
        ))
    } else {
        Ok((Tok::Str(text), i, cur_line))
    }
}

/// Decode Python backslash escapes.
pub fn unescape(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c != '\\' || i + 1 >= cs.len() {
            out.push(c);
            i += 1;
            continue;
        }
        let e = cs[i + 1];
        i += 2;
        match e {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '0'..='7' => {
                let mut v = e.to_digit(8).unwrap();
                let mut k = 0;
                while k < 2 && i < cs.len() && cs[i].is_digit(8) {
                    v = v * 8 + cs[i].to_digit(8).unwrap();
                    i += 1;
                    k += 1;
                }
                out.push(char::from_u32(v).unwrap_or('?'));
            }
            'a' => out.push('\x07'),
            'b' => out.push('\x08'),
            'f' => out.push('\x0c'),
            'v' => out.push('\x0b'),
            '\\' => out.push('\\'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            '\n' => {}
            'x' | 'u' | 'U' => {
                let len = match e {
                    'x' => 2,
                    'u' => 4,
                    _ => 8,
                };
                let hex: String = cs[i..(i + len).min(cs.len())].iter().collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(ch) if hex.len() == len => {
                        out.push(ch);
                        i += len;
                    }
                    _ => {
                        out.push('\\');
                        out.push(e);
                    }
                }
            }
            _ => {
                out.push('\\');
                out.push(e);
            }
        }
    }
    out
}
