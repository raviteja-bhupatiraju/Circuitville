//! Format-spec mini language (`format()`, f-strings, `str.format`) and `%` formatting.
use crate::value::*;

pub type FmtErr = (&'static str, String);

#[derive(Default, Clone, Debug)]
pub struct Spec {
    pub fill: Option<char>,
    pub align: Option<char>,
    pub sign: Option<char>,
    pub alt: bool,
    pub zero: bool,
    pub width: Option<usize>,
    pub grouping: Option<char>,
    pub precision: Option<usize>,
    pub ty: Option<char>,
}

pub fn parse_spec(spec: &str) -> Result<Spec, FmtErr> {
    let cs: Vec<char> = spec.chars().collect();
    let mut s = Spec::default();
    let mut i = 0;
    if cs.len() >= 2 && matches!(cs[1], '<' | '>' | '^' | '=') {
        s.fill = Some(cs[0]);
        s.align = Some(cs[1]);
        i = 2;
    } else if !cs.is_empty() && matches!(cs[0], '<' | '>' | '^' | '=') {
        s.align = Some(cs[0]);
        i = 1;
    }
    if i < cs.len() && matches!(cs[i], '+' | '-' | ' ') {
        s.sign = Some(cs[i]);
        i += 1;
    }
    if i < cs.len() && cs[i] == '#' {
        s.alt = true;
        i += 1;
    }
    if i < cs.len() && cs[i] == '0' {
        s.zero = true;
        i += 1;
    }
    let st = i;
    while i < cs.len() && cs[i].is_ascii_digit() {
        i += 1;
    }
    if i > st {
        s.width = cs[st..i].iter().collect::<String>().parse().ok();
    }
    if i < cs.len() && (cs[i] == ',' || cs[i] == '_') {
        s.grouping = Some(cs[i]);
        i += 1;
    }
    if i < cs.len() && cs[i] == '.' {
        i += 1;
        let st = i;
        while i < cs.len() && cs[i].is_ascii_digit() {
            i += 1;
        }
        if i == st {
            return Err(("ValueError", "Format specifier missing precision".into()));
        }
        s.precision = cs[st..i].iter().collect::<String>().parse().ok();
    }
    if i < cs.len() {
        s.ty = Some(cs[i]);
        i += 1;
    }
    if i < cs.len() {
        return Err(("ValueError", "Invalid format specifier".into()));
    }
    if s.width.unwrap_or(0) > 10_000_000 || s.precision.unwrap_or(0) > 10_000_000 {
        return Err((
            "ValueError",
            "format width or precision is too large".into(),
        ));
    }
    Ok(s)
}

fn group_digits(int_part: &str, sep: char) -> String {
    let mut out = String::new();
    let n = int_part.len();
    for (i, c) in int_part.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

fn pad(body: String, sign: &str, s: &Spec, default_align: char) -> String {
    let width = s.width.unwrap_or(0);
    let len = body.chars().count() + sign.chars().count();
    if len >= width {
        return format!("{}{}", sign, body);
    }
    let (fill, align) = if s.zero && s.fill.is_none() && s.align.is_none() {
        ('0', '=')
    } else {
        (s.fill.unwrap_or(' '), s.align.unwrap_or(default_align))
    };
    let padn = width - len;
    let f = |n: usize| std::iter::repeat_n(fill, n).collect::<String>();
    match align {
        '<' => format!("{}{}{}", sign, body, f(padn)),
        '^' => format!("{}{}{}{}", f(padn / 2), sign, body, f(padn - padn / 2)),
        '=' => format!("{}{}{}", sign, f(padn), body),
        _ => format!("{}{}{}", f(padn), sign, body),
    }
}

pub fn fmt_exp(f: f64, prec: usize, upper: bool) -> String {
    let s = format!("{:.*e}", prec, f);
    let (m, e) = s.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap();
    let r = format!("{}e{}{:02}", m, if e < 0 { '-' } else { '+' }, e.abs());
    if upper {
        r.to_uppercase()
    } else {
        r
    }
}

pub fn fmt_general(f: f64, prec: usize, upper: bool, alt: bool) -> String {
    let p = if prec == 0 { 1 } else { prec };
    if f == 0.0 {
        return if alt {
            format!("{:.*}", p - 1, 0.0)
        } else {
            "0".into()
        };
    }
    let es = format!("{:.*e}", p - 1, f);
    let x: i32 = es.split_once('e').unwrap().1.parse().unwrap();
    let mut out;
    if x >= -4 && x < p as i32 {
        out = format!("{:.*}", (p as i32 - 1 - x).max(0) as usize, f);
        if !alt && out.contains('.') {
            out = out.trim_end_matches('0').trim_end_matches('.').to_string();
        }
    } else {
        let s = fmt_exp(f, p - 1, false);
        let (m, e) = s.split_once('e').unwrap();
        let m = if !alt && m.contains('.') {
            m.trim_end_matches('0').trim_end_matches('.')
        } else {
            m
        };
        out = format!("{}e{}", m, e);
    }
    if upper {
        out.to_uppercase()
    } else {
        out
    }
}

fn sign_str(neg: bool, s: &Spec) -> &'static str {
    if neg {
        "-"
    } else {
        match s.sign {
            Some('+') => "+",
            Some(' ') => " ",
            _ => "",
        }
    }
}

pub fn format_float(f: f64, s: &Spec) -> Result<String, FmtErr> {
    let ty = s.ty.unwrap_or('\0');
    let neg = f.is_sign_negative() && !f.is_nan();
    let a = f.abs();
    let mut body = if a.is_nan() {
        "nan".to_string()
    } else if a.is_infinite() {
        "inf".to_string()
    } else {
        match ty {
            'f' | 'F' => format!("{:.*}", s.precision.unwrap_or(6), a),
            'e' | 'E' => fmt_exp(a, s.precision.unwrap_or(6), ty == 'E'),
            'g' | 'G' => fmt_general(a, s.precision.unwrap_or(6), ty == 'G', s.alt),
            'n' => fmt_general(a, s.precision.unwrap_or(6), false, s.alt),
            '%' => format!("{:.*}%", s.precision.unwrap_or(6), a * 100.0),
            '\0' => match s.precision {
                Some(p) => {
                    let g = fmt_general(a, p, false, false);
                    if g.contains('e') || g.contains('.') || g.contains("inf") || g.contains("nan")
                    {
                        g
                    } else {
                        format!("{}.0", g)
                    }
                }
                None => float_repr(a),
            },
            c => {
                return Err((
                    "ValueError",
                    format!("Unknown format code '{}' for object of type 'float'", c),
                ))
            }
        }
    };
    if let Some(g) = s.grouping {
        let (ip, rest) = match body.find(|c: char| !c.is_ascii_digit()) {
            Some(p) => (body[..p].to_string(), body[p..].to_string()),
            None => (body.clone(), String::new()),
        };
        body = format!("{}{}", group_digits(&ip, g), rest);
    }
    let sign = sign_str(neg, s);
    Ok(pad(body, sign, s, '>'))
}

pub fn format_int(i: i64, s: &Spec) -> Result<String, FmtErr> {
    let ty = s.ty.unwrap_or('d');
    match ty {
        'd' | 'n' | 'x' | 'X' | 'o' | 'b' | 'c' => {}
        'e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%' => return format_float(i as f64, s),
        c => {
            return Err((
                "ValueError",
                format!("Unknown format code '{}' for object of type 'int'", c),
            ))
        }
    }
    if s.precision.is_some() {
        return Err((
            "ValueError",
            "Precision not allowed in integer format specifier".into(),
        ));
    }
    let neg = i < 0;
    let a = i.unsigned_abs();
    let mut body = match ty {
        'x' => format!("{}{:x}", if s.alt { "0x" } else { "" }, a),
        'X' => format!("{}{:X}", if s.alt { "0X" } else { "" }, a),
        'o' => format!("{}{:o}", if s.alt { "0o" } else { "" }, a),
        'b' => format!("{}{:b}", if s.alt { "0b" } else { "" }, a),
        'c' => match u32::try_from(i).ok().and_then(char::from_u32) {
            Some(c) => c.to_string(),
            None => return Err(("OverflowError", "%c arg not in range(0x110000)".into())),
        },
        _ => a.to_string(),
    };
    if let Some(g) = s.grouping {
        body = group_digits(&body, g);
    }
    Ok(pad(body, sign_str(neg, s), s, '>'))
}

pub fn format_str(st: &str, s: &Spec) -> Result<String, FmtErr> {
    match s.ty {
        None | Some('s') => {}
        Some(c) => {
            return Err((
                "ValueError",
                format!("Unknown format code '{}' for object of type 'str'", c),
            ))
        }
    }
    if s.sign.is_some() {
        return Err((
            "ValueError",
            "Sign not allowed in string format specifier".into(),
        ));
    }
    let body: String = match s.precision {
        Some(p) => st.chars().take(p).collect(),
        None => st.to_string(),
    };
    let mut s2 = s.clone();
    s2.zero = s.zero && s.fill.is_none();
    if s2.zero && s.align.is_none() {
        s2.fill = Some('0');
        s2.zero = false;
    }
    Ok(pad(body, "", &s2, '<'))
}

/// `format(value, spec)` for built-in types. `strf` converts to str for the generic case.
pub fn format_value(
    v: &Value,
    spec: &str,
    strf: &mut dyn FnMut(&Value) -> Result<String, FmtErr>,
) -> Result<String, FmtErr> {
    if spec.is_empty() {
        return strf(v);
    }
    let s = parse_spec(spec)?;
    match v {
        Value::Int(i) => format_int(*i, &s),
        Value::Bool(b) => {
            if s.ty.is_none() {
                format_str(if *b { "True" } else { "False" }, &s)
            } else {
                format_int(*b as i64, &s)
            }
        }
        Value::Float(f) => format_float(*f, &s),
        Value::Str(st) => format_str(st, &s),
        other => {
            let st = strf(other)?;
            if s.ty.is_some() {
                return Err((
                    "TypeError",
                    format!(
                        "unsupported format string passed to {}.__format__",
                        type_name(other)
                    ),
                ));
            }
            format_str(&st, &s)
        }
    }
}

/// printf-style `%` formatting.
pub fn percent_format(
    fmt: &str,
    args: &Value,
    strf: &mut dyn FnMut(&Value, bool) -> Result<String, FmtErr>,
) -> Result<String, FmtErr> {
    let (items, is_tuple): (Vec<Value>, bool) = match args {
        Value::Tuple(t) => (t.to_vec(), true),
        other => (vec![other.clone()], false),
    };
    let dict_arg = if let Value::Dict(d) = args {
        Some(d.clone())
    } else {
        None
    };
    let cs: Vec<char> = fmt.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut argi = 0;
    while i < cs.len() {
        let c = cs[i];
        if c != '%' {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        if i >= cs.len() {
            return Err(("ValueError", "incomplete format".into()));
        }
        let mut key: Option<String> = None;
        if cs[i] == '(' {
            let st = i + 1;
            while i < cs.len() && cs[i] != ')' {
                i += 1;
            }
            key = Some(cs[st..i.min(cs.len())].iter().collect());
            i += 1;
        }
        let mut sp = Spec::default();
        let mut left = false;
        while i < cs.len() && matches!(cs[i], '-' | '+' | ' ' | '#' | '0') {
            match cs[i] {
                '-' => left = true,
                '+' => sp.sign = Some('+'),
                ' ' => {
                    if sp.sign.is_none() {
                        sp.sign = Some(' ')
                    }
                }
                '#' => sp.alt = true,
                _ => sp.zero = true,
            }
            i += 1;
        }
        let next_arg = |argi: &mut usize| -> Result<Value, FmtErr> {
            let v = items.get(*argi).cloned();
            *argi += 1;
            v.ok_or((
                "TypeError",
                "not enough arguments for format string".to_string(),
            ))
        };
        if i < cs.len() && cs[i] == '*' {
            let w = next_arg(&mut argi)?;
            let w = as_i64(&w).unwrap_or(0);
            if w < 0 {
                left = true;
            }
            sp.width = Some(w.unsigned_abs() as usize);
            i += 1;
        } else {
            let st = i;
            while i < cs.len() && cs[i].is_ascii_digit() {
                i += 1;
            }
            if i > st {
                sp.width = cs[st..i].iter().collect::<String>().parse().ok();
            }
        }
        if i < cs.len() && cs[i] == '.' {
            i += 1;
            if i < cs.len() && cs[i] == '*' {
                let p = next_arg(&mut argi)?;
                sp.precision = as_i64(&p).map(|x| x.max(0) as usize);
                i += 1;
            } else {
                let st = i;
                while i < cs.len() && cs[i].is_ascii_digit() {
                    i += 1;
                }
                sp.precision = Some(cs[st..i].iter().collect::<String>().parse().unwrap_or(0));
            }
        }
        while i < cs.len() && matches!(cs[i], 'l' | 'h' | 'L') {
            i += 1;
        }
        if sp.width.unwrap_or(0) > 10_000_000 || sp.precision.unwrap_or(0) > 10_000_000 {
            return Err(("ValueError", "format width or precision is too large".into()));
        }
        if i >= cs.len() {
            return Err(("ValueError", "incomplete format".into()));
        }
        let conv = cs[i];
        i += 1;
        if conv == '%' {
            out.push('%');
            continue;
        }
        let arg = if let Some(k) = key {
            match &dict_arg {
                Some(d) => {
                    let hk = HKey::Str(std::rc::Rc::from(k.as_str()));
                    match d.borrow().get_k(&hk) {
                        Some(v) => v.clone(),
                        None => return Err(("KeyError", str_repr(&k))),
                    }
                }
                None => return Err(("TypeError", "format requires a mapping".into())),
            }
        } else {
            next_arg(&mut argi)?
        };
        if left {
            sp.align = Some('<');
            sp.zero = false;
        }
        let piece = match conv {
            'd' | 'i' | 'u' => {
                sp.ty = Some('d');
                match &arg {
                    Value::Int(_) | Value::Bool(_) => format_int(as_i64(&arg).unwrap(), &sp)?,
                    Value::Float(f) => format_int(f.trunc() as i64, &sp)?,
                    other => {
                        return Err((
                            "TypeError",
                            format!(
                                "%d format: a real number is required, not {}",
                                type_name(other)
                            ),
                        ))
                    }
                }
            }
            'x' | 'X' | 'o' => {
                sp.ty = Some(conv);
                match as_i64(&arg) {
                    Some(n) => format_int(n, &sp)?,
                    None => {
                        return Err((
                            "TypeError",
                            format!(
                                "%{} format: an integer is required, not {}",
                                conv,
                                type_name(&arg)
                            ),
                        ))
                    }
                }
            }
            'f' | 'F' | 'e' | 'E' | 'g' | 'G' => {
                sp.ty = Some(conv);
                match as_f64(&arg) {
                    Some(f) => format_float(f, &sp)?,
                    None => {
                        return Err((
                            "TypeError",
                            format!("must be real number, not {}", type_name(&arg)),
                        ));
                    }
                }
            }
            'c' => match &arg {
                Value::Int(n) => match u32::try_from(*n).ok().and_then(char::from_u32) {
                    Some(c) => c.to_string(),
                    None => return Err(("OverflowError", "%c arg not in range(0x110000)".into())),
                },
                Value::Str(s) => s.chars().take(1).collect(),
                _ => return Err(("TypeError", "%c requires int or char".into())),
            },
            's' | 'r' | 'a' => {
                let st = strf(&arg, conv != 's')?;
                sp.ty = None;
                format_str(&st, &sp)?
            }
            c => {
                return Err((
                    "ValueError",
                    format!("unsupported format character '{}' (0x{:x})", c, c as u32),
                ))
            }
        };
        out.push_str(&piece);
    }
    if is_tuple && argi < items.len() {
        return Err((
            "TypeError",
            "not all arguments converted during string formatting".into(),
        ));
    }
    if !is_tuple && argi == 0 && dict_arg.is_none() && !items.is_empty() {
        return Err((
            "TypeError",
            "not all arguments converted during string formatting".into(),
        ));
    }
    Ok(out)
}
