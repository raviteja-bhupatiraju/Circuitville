//! Methods of the built-in types (str, list, dict, set, tuple, bytes, numbers).
use crate::ast::Name;
use crate::builtins::{arg_int, arg_str, arity, kwget};
use crate::ops::{check_items, check_str_len};
use crate::interp::Interp;
use crate::value::*;
use std::cell::RefCell;
use std::rc::Rc;

const STR_METHODS: &[&str] = &[
    "upper",
    "lower",
    "capitalize",
    "title",
    "swapcase",
    "strip",
    "lstrip",
    "rstrip",
    "split",
    "rsplit",
    "splitlines",
    "join",
    "replace",
    "startswith",
    "endswith",
    "find",
    "rfind",
    "index",
    "rindex",
    "count",
    "format",
    "zfill",
    "ljust",
    "rjust",
    "center",
    "isdigit",
    "isalpha",
    "isalnum",
    "isspace",
    "isupper",
    "islower",
    "isnumeric",
    "isdecimal",
    "encode",
    "partition",
    "rpartition",
    "expandtabs",
    "isidentifier",
    "casefold",
    "removeprefix",
    "removesuffix",
];
const LIST_METHODS: &[&str] = &[
    "append", "extend", "insert", "pop", "remove", "index", "count", "sort", "reverse", "clear",
    "copy",
];
const TUPLE_METHODS: &[&str] = &["index", "count"];
const DICT_METHODS: &[&str] = &[
    "get",
    "keys",
    "values",
    "items",
    "update",
    "pop",
    "setdefault",
    "clear",
    "copy",
    "popitem",
    "fromkeys",
];
const SET_METHODS: &[&str] = &[
    "add",
    "remove",
    "discard",
    "pop",
    "clear",
    "copy",
    "update",
    "union",
    "intersection",
    "difference",
    "symmetric_difference",
    "issubset",
    "issuperset",
    "isdisjoint",
];
const BYTES_METHODS: &[&str] = &["decode", "hex"];

fn methods_of(v: &Value) -> &'static [&'static str] {
    match v {
        Value::Str(_) => STR_METHODS,
        Value::List(_) => LIST_METHODS,
        Value::Tuple(_) => TUPLE_METHODS,
        Value::Dict(_) => DICT_METHODS,
        Value::Set(_) => SET_METHODS,
        Value::Bytes(_) => BYTES_METHODS,
        Value::Int(_) | Value::Bool(_) => &["bit_length"],
        Value::Float(_) => &["is_integer"],
        Value::Iter(_) => &["__next__", "__iter__"],
        _ => &[],
    }
}

fn char_index(s: &[char], sub: &[char], start: usize, end: usize, reverse: bool) -> Option<usize> {
    if sub.len() > end.saturating_sub(start) {
        return None;
    }
    let last = end - sub.len();
    if reverse {
        (start..=last).rev().find(|&i| s[i..i + sub.len()] == *sub)
    } else {
        (start..=last).find(|&i| s[i..i + sub.len()] == *sub)
    }
}

fn norm_idx(i: i64, len: usize) -> usize {
    let l = len as i64;
    (if i < 0 { (i + l).max(0) } else { i.min(l) }) as usize
}

fn is_ws(c: char) -> bool {
    c.is_whitespace()
}

impl<'h> Interp<'h> {
    pub fn builtin_attr(&mut self, obj: &Value, name: &Name) -> R<Value> {
        if let Value::Builtin(n) = obj {
            if &**name == "__name__" {
                return Ok(Value::Str(n.clone()));
            }
        }
        if methods_of(obj).contains(&&**name) {
            return Ok(Value::Bound(Rc::new((obj.clone(), name.clone()))));
        }
        let mut e = PyErr::new(
            "AttributeError",
            format!("'{}' object has no attribute '{}'", type_name(obj), name),
        );
        let cands: Vec<String> = methods_of(obj).iter().map(|s| s.to_string()).collect();
        e.hint = crate::suggest::suggest(name, &cands);
        Err(Exc::Raise(Box::new(e)))
    }

    pub fn call_method(
        &mut self,
        recv: &Value,
        name: &Name,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        match recv {
            Value::Str(s) => self.str_method(s, name, args, kw),
            Value::List(l) => self.list_method(l, name, args, kw),
            Value::Dict(d) => self.dict_method(d, name, args, kw),
            Value::Set(d) => self.set_method(d, name, args),
            Value::Tuple(t) => match &**name {
                "index" | "count" => {
                    arity::<()>(name, &args, 1, 1)?;
                    let pos: Vec<usize> = t
                        .iter()
                        .enumerate()
                        .filter(|(_, x)| values_eq(x, &args[0]))
                        .map(|(i, _)| i)
                        .collect();
                    if &**name == "count" {
                        Ok(Value::Int(pos.len() as i64))
                    } else {
                        match pos.first() {
                            Some(i) => Ok(Value::Int(*i as i64)),
                            None => err("ValueError", "tuple.index(x): x not in tuple"),
                        }
                    }
                }
                _ => self.builtin_attr(recv, name).map(|_| Value::None),
            },
            Value::Bytes(b) => match &**name {
                "decode" => Ok(new_string(String::from_utf8_lossy(b).to_string())),
                "hex" => Ok(new_string(b.iter().map(|x| format!("{:02x}", x)).collect())),
                _ => self.builtin_attr(recv, name).map(|_| Value::None),
            },
            Value::Int(i) => match &**name {
                "bit_length" => Ok(Value::Int(64 - i.unsigned_abs().leading_zeros() as i64)),
                _ => self.builtin_attr(recv, name).map(|_| Value::None),
            },
            Value::Bool(b) => match &**name {
                "bit_length" => Ok(Value::Int(*b as i64)),
                _ => self.builtin_attr(recv, name).map(|_| Value::None),
            },
            Value::Float(f) => match &**name {
                "is_integer" => Ok(Value::Bool(f.fract() == 0.0 && f.is_finite())),
                _ => self.builtin_attr(recv, name).map(|_| Value::None),
            },
            Value::Iter(it) => match &**name {
                "__next__" => {
                    let x = it.borrow_mut().next_item();
                    x.ok_or_else(|| mk_err("StopIteration", ""))
                }
                "__iter__" => Ok(recv.clone()),
                _ => self.builtin_attr(recv, name).map(|_| Value::None),
            },
            Value::Native(n) => self.native_call_method(recv, n, name, args, kw),
            Value::Builtin(_) | Value::Func(_) | Value::Bound(_) | Value::BoundFn(_) => {
                match &**name {
                    "__call__" => self.call_value(recv, args, kw),
                    _ => err(
                        "AttributeError",
                        format!("'{}' object has no attribute '{}'", type_name(recv), name),
                    ),
                }
            }
            other => err(
                "AttributeError",
                format!("'{}' object has no attribute '{}'", type_name(other), name),
            ),
        }
    }

    // ------------------------------------------------------------ str

    fn str_method(
        &mut self,
        s: &Rc<str>,
        name: &Name,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let n: &str = name;
        let a0s = |args: &Vec<Value>, i: usize| -> R<Rc<str>> {
            arg_str(args.get(i).ok_or_else(|| {
                mk_err(
                    "TypeError",
                    format!("{}() takes at least {} argument", n, i + 1),
                )
            })?)
        };
        Ok(match n {
            "upper" => new_string(s.to_uppercase()),
            "lower" | "casefold" => new_string(s.to_lowercase()),
            "capitalize" => {
                let mut cs = s.chars();
                match cs.next() {
                    Some(f) => new_string(
                        f.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase(),
                    ),
                    None => new_str(""),
                }
            }
            "title" => {
                let mut out = String::new();
                let mut prev_alpha = false;
                for c in s.chars() {
                    if c.is_alphabetic() {
                        if prev_alpha {
                            out.extend(c.to_lowercase());
                        } else {
                            out.extend(c.to_uppercase());
                        }
                        prev_alpha = true;
                    } else {
                        out.push(c);
                        prev_alpha = false;
                    }
                }
                new_string(out)
            }
            "swapcase" => new_string(
                s.chars()
                    .flat_map(|c| {
                        if c.is_uppercase() {
                            c.to_lowercase().collect::<Vec<_>>()
                        } else {
                            c.to_uppercase().collect::<Vec<_>>()
                        }
                    })
                    .collect(),
            ),
            "strip" | "lstrip" | "rstrip" => {
                let chars: Option<Vec<char>> = match args.first() {
                    None | Some(Value::None) => None,
                    Some(v) => Some(arg_str(v)?.chars().collect()),
                };
                let pred = |c: char| match &chars {
                    None => is_ws(c),
                    Some(cs) => cs.contains(&c),
                };
                let r = match n {
                    "strip" => s.trim_matches(pred),
                    "lstrip" => s.trim_start_matches(pred),
                    _ => s.trim_end_matches(pred),
                };
                new_str(r)
            }
            "split" | "rsplit" => {
                let sep = match args.first().cloned().or_else(|| kwget(&kw, "sep")) {
                    None | Some(Value::None) => None,
                    Some(v) => Some(arg_str(&v)?),
                };
                let maxsplit = match args.get(1).cloned().or_else(|| kwget(&kw, "maxsplit")) {
                    Some(v) => arg_int(&v)?,
                    None => -1,
                };
                let parts: Vec<String> = match &sep {
                    None => {
                        if maxsplit < 0 {
                            s.split_whitespace().map(|x| x.to_string()).collect()
                        } else if n == "split" {
                            let mut out = Vec::new();
                            let mut rest = s.trim_start();
                            while !rest.is_empty() {
                                if out.len() as i64 == maxsplit {
                                    out.push(rest.to_string());
                                    break;
                                }
                                let end = rest.find(is_ws).unwrap_or(rest.len());
                                out.push(rest[..end].to_string());
                                rest = rest[end..].trim_start();
                            }
                            out
                        } else {
                            let mut v: Vec<String> =
                                s.split_whitespace().map(|x| x.to_string()).collect();
                            while v.len() as i64 > maxsplit + 1 {
                                let first = v.remove(0);
                                v[0] = format!("{} {}", first, v[0]);
                            }
                            v
                        }
                    }
                    Some(sep) => {
                        if sep.is_empty() {
                            return err("ValueError", "empty separator");
                        }
                        if maxsplit < 0 {
                            s.split(&**sep).map(|x| x.to_string()).collect()
                        } else if n == "split" {
                            s.splitn(maxsplit as usize + 1, &**sep)
                                .map(|x| x.to_string())
                                .collect()
                        } else {
                            let mut v: Vec<String> = s
                                .rsplitn(maxsplit as usize + 1, &**sep)
                                .map(|x| x.to_string())
                                .collect();
                            v.reverse();
                            v
                        }
                    }
                };
                new_list(parts.into_iter().map(new_string).collect())
            }
            "splitlines" => new_list(s.lines().map(new_str).collect()),
            "join" => {
                arity::<()>("join", &args, 1, 1)?;
                let items = self.to_vec(&args[0])?;
                let mut parts = Vec::with_capacity(items.len());
                let mut total = s.len().saturating_mul(items.len());
                for (i, x) in items.iter().enumerate() {
                    match x {
                        Value::Str(p) => {
                            total = total.saturating_add(p.len());
                            check_str_len(total)?;
                            parts.push(p.to_string())
                        }
                        other => {
                            return err(
                                "TypeError",
                                format!(
                                    "sequence item {}: expected str instance, {} found",
                                    i,
                                    type_name(other)
                                ),
                            )
                        }
                    }
                }
                new_string(parts.join(s))
            }
            "replace" => {
                let (old, new) = (a0s(&args, 0)?, a0s(&args, 1)?);
                if new.len() > old.len() {
                    let n = if old.is_empty() { s.chars().count() + 1 } else { s.matches(&*old).count() };
                    check_str_len(s.len().saturating_add(n.saturating_mul(new.len() - old.len())))?;
                }
                match args.get(2) {
                    Some(c) => {
                        let c = arg_int(c)?;
                        if c < 0 {
                            new_string(s.replace(&*old, &new))
                        } else {
                            new_string(s.replacen(&*old, &new, c as usize))
                        }
                    }
                    None => new_string(s.replace(&*old, &new)),
                }
            }
            "startswith" | "endswith" => {
                let start = args.get(1).map(arg_int).transpose()?;
                let hay: String = match start {
                    Some(st) => {
                        let cs: Vec<char> = s.chars().collect();
                        cs[norm_idx(st, cs.len())..].iter().collect()
                    }
                    None => s.to_string(),
                };
                let prefixes: Vec<Rc<str>> = match args.first() {
                    Some(Value::Tuple(t)) => t.iter().map(arg_str).collect::<R<Vec<_>>>()?,
                    Some(v) => {
                        if !matches!(v, Value::Str(_)) {
                            return err(
                                "TypeError",
                                format!(
                                    "{} first arg must be str or a tuple of str, not {}",
                                    n,
                                    type_name(v)
                                ),
                            );
                        }
                        vec![arg_str(v)?]
                    }
                    None => {
                        return err(
                            "TypeError",
                            format!("{}() takes at least 1 argument (0 given)", n),
                        )
                    }
                };
                Value::Bool(prefixes.iter().any(|p| {
                    if n == "startswith" {
                        hay.starts_with(&**p)
                    } else {
                        hay.ends_with(&**p)
                    }
                }))
            }
            "find" | "rfind" | "index" | "rindex" => {
                let sub: Vec<char> = a0s(&args, 0)?.chars().collect();
                let cs: Vec<char> = s.chars().collect();
                let start = match args.get(1) {
                    Some(v) if !matches!(v, Value::None) => norm_idx(arg_int(v)?, cs.len()),
                    _ => 0,
                };
                let end = match args.get(2) {
                    Some(v) if !matches!(v, Value::None) => norm_idx(arg_int(v)?, cs.len()),
                    _ => cs.len(),
                };
                let r = char_index(&cs, &sub, start, end, n.starts_with('r'));
                match (r, n.ends_with("index")) {
                    (Some(i), _) => Value::Int(i as i64),
                    (None, false) => Value::Int(-1),
                    (None, true) => return err("ValueError", "substring not found"),
                }
            }
            "count" => {
                let sub = a0s(&args, 0)?;
                if sub.is_empty() {
                    Value::Int(s.chars().count() as i64 + 1)
                } else {
                    Value::Int(s.matches(&*sub).count() as i64)
                }
            }
            "format" => {
                let r = self.str_format(s, &args, &kw)?;
                check_str_len(r.len())?;
                new_string(r)
            }
            "zfill" => {
                let w = arg_int(args.first().ok_or_else(|| {
                    mk_err("TypeError", "zfill() takes exactly one argument (0 given)")
                })?)?
                .max(0) as usize;
                if w > 10_000_000 {
                    return err("MemoryError", "width too large");
                }
                let len = s.chars().count();
                if len >= w {
                    Value::Str(s.clone())
                } else {
                    let (sign, rest) = match s.chars().next() {
                        Some(c @ ('+' | '-')) => (c.to_string(), &s[1..]),
                        _ => (String::new(), &s[..]),
                    };
                    new_string(format!("{}{}{}", sign, "0".repeat(w - len), rest))
                }
            }
            "ljust" | "rjust" | "center" => {
                let w = arg_int(args.first().ok_or_else(|| {
                    mk_err(
                        "TypeError",
                        format!("{}() takes at least 1 argument (0 given)", n),
                    )
                })?)?
                .max(0) as usize;
                if w > 10_000_000 {
                    return err("MemoryError", "width too large");
                }
                let fill = match args.get(1) {
                    Some(v) => {
                        let f = arg_str(v)?;
                        if f.chars().count() != 1 {
                            return err(
                                "TypeError",
                                "The fill character must be exactly one character long",
                            );
                        }
                        f.chars().next().unwrap()
                    }
                    None => ' ',
                };
                let len = s.chars().count();
                if len >= w {
                    Value::Str(s.clone())
                } else {
                    let total = w - len;
                    let (l, r) = match n {
                        "ljust" => (0, total),
                        "rjust" => (total, 0),
                        _ => {
                            let l = total / 2 + (total & w & 1);
                            (l, total - l)
                        }
                    };
                    new_string(format!(
                        "{}{}{}",
                        fill.to_string().repeat(l),
                        s,
                        fill.to_string().repeat(r)
                    ))
                }
            }
            "isdigit" | "isnumeric" | "isdecimal" => {
                Value::Bool(!s.is_empty() && s.chars().all(|c| c.is_numeric()))
            }
            "isalpha" => Value::Bool(!s.is_empty() && s.chars().all(|c| c.is_alphabetic())),
            "isalnum" => Value::Bool(!s.is_empty() && s.chars().all(|c| c.is_alphanumeric())),
            "isspace" => Value::Bool(!s.is_empty() && s.chars().all(is_ws)),
            "isupper" => Value::Bool(
                s.chars().any(|c| c.is_uppercase()) && !s.chars().any(|c| c.is_lowercase()),
            ),
            "islower" => Value::Bool(
                s.chars().any(|c| c.is_lowercase()) && !s.chars().any(|c| c.is_uppercase()),
            ),
            "isidentifier" => Value::Bool(
                !s.is_empty()
                    && !s.chars().next().unwrap().is_ascii_digit()
                    && s.chars().all(|c| c.is_alphanumeric() || c == '_'),
            ),
            "encode" => Value::Bytes(Rc::new(s.as_bytes().to_vec())),
            "expandtabs" => new_string(s.replace('\t', "        ")),
            "partition" | "rpartition" => {
                let sep = a0s(&args, 0)?;
                if sep.is_empty() {
                    return err("ValueError", "empty separator");
                }
                let r = if n == "partition" {
                    s.find(&*sep)
                } else {
                    s.rfind(&*sep)
                };
                match r {
                    Some(i) => new_tuple(vec![
                        new_str(&s[..i]),
                        Value::Str(sep.clone()),
                        new_str(&s[i + sep.len()..]),
                    ]),
                    None => {
                        if n == "partition" {
                            new_tuple(vec![Value::Str(s.clone()), new_str(""), new_str("")])
                        } else {
                            new_tuple(vec![new_str(""), new_str(""), Value::Str(s.clone())])
                        }
                    }
                }
            }
            "removeprefix" => {
                let p = a0s(&args, 0)?;
                new_str(s.strip_prefix(&*p).unwrap_or(s))
            }
            "removesuffix" => {
                let p = a0s(&args, 0)?;
                new_str(s.strip_suffix(&*p).unwrap_or(s))
            }
            _ => return self.builtin_attr(&Value::Str(s.clone()), name),
        })
    }

    /// `str.format`
    pub fn str_format(&mut self, fmt: &str, args: &[Value], kw: &[(Name, Value)]) -> R<String> {
        let cs: Vec<char> = fmt.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        let mut auto = 0usize;
        while i < cs.len() {
            let c = cs[i];
            if c == '{' {
                if i + 1 < cs.len() && cs[i + 1] == '{' {
                    out.push('{');
                    i += 2;
                    continue;
                }
                let mut depth = 1;
                let mut j = i + 1;
                while j < cs.len() && depth > 0 {
                    match cs[j] {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                if depth != 0 {
                    return err("ValueError", "expected '}' before end of string");
                }
                let field: String = cs[i + 1..j - 1].iter().collect();
                out.push_str(&self.format_field(&field, args, kw, &mut auto)?);
                i = j;
            } else if c == '}' {
                if i + 1 < cs.len() && cs[i + 1] == '}' {
                    out.push('}');
                    i += 2;
                } else {
                    return err("ValueError", "Single '}' encountered in format string");
                }
            } else {
                out.push(c);
                i += 1;
            }
        }
        Ok(out)
    }

    fn format_field(
        &mut self,
        field: &str,
        args: &[Value],
        kw: &[(Name, Value)],
        auto: &mut usize,
    ) -> R<String> {
        // split name / conversion / spec
        let (head, spec) = match field.find(':') {
            Some(p) => (&field[..p], &field[p + 1..]),
            None => (field, ""),
        };
        let (name_part, conv) = match head.find('!') {
            Some(p) => (&head[..p], head[p + 1..].chars().next()),
            None => (head, None),
        };
        // first token of the name
        let split_at = name_part.find(['.', '[']).unwrap_or(name_part.len());
        let (first, rest) = name_part.split_at(split_at);
        let mut v = if first.is_empty() {
            let v = args.get(*auto).cloned().ok_or_else(|| {
                mk_err(
                    "IndexError",
                    "Replacement index out of range for positional args tuple",
                )
            })?;
            *auto += 1;
            v
        } else if let Ok(idx) = first.parse::<usize>() {
            args.get(idx).cloned().ok_or_else(|| {
                mk_err(
                    "IndexError",
                    "Replacement index out of range for positional args tuple",
                )
            })?
        } else {
            kw.iter()
                .find(|(k, _)| &**k == first)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| mk_err("KeyError", str_repr(first)))?
        };
        // accessors
        let rc: Vec<char> = rest.chars().collect();
        let mut k = 0;
        while k < rc.len() {
            if rc[k] == '.' {
                let st = k + 1;
                k += 1;
                while k < rc.len() && rc[k] != '.' && rc[k] != '[' {
                    k += 1;
                }
                let attr: String = rc[st..k].iter().collect();
                v = self.get_attr(&v, &Rc::from(attr.as_str()))?;
            } else if rc[k] == '[' {
                let st = k + 1;
                while k < rc.len() && rc[k] != ']' {
                    k += 1;
                }
                let key: String = rc[st..k].iter().collect();
                k += 1;
                let idx = match key.parse::<i64>() {
                    Ok(i) => Value::Int(i),
                    Err(_) => new_string(key),
                };
                v = self.get_item(&v, &idx)?;
            } else {
                k += 1;
            }
        }
        let v = match conv {
            Some('r') | Some('a') => new_string(self.to_repr(&v)?),
            Some('s') => new_string(self.to_str(&v)?),
            _ => v,
        };
        let spec = if spec.contains('{') {
            self.str_format(spec, args, kw)?
        } else {
            spec.to_string()
        };
        self.format_val(&v, &spec)
    }

    // ------------------------------------------------------------ list

    fn list_method(
        &mut self,
        l: &Rc<RefCell<Vec<Value>>>,
        name: &Name,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let n: &str = name;
        match n {
            "append" => {
                arity::<()>("append", &args, 1, 1)?;
                check_items(l.borrow().len() + 1)?;
                l.borrow_mut().push(args[0].clone());
                Ok(Value::None)
            }
            "extend" => {
                arity::<()>("extend", &args, 1, 1)?;
                let items = self.to_vec(&args[0])?;
                check_items(l.borrow().len() + items.len())?;
                l.borrow_mut().extend(items);
                Ok(Value::None)
            }
            "insert" => {
                arity::<()>("insert", &args, 2, 2)?;
                let len = l.borrow().len();
                check_items(len + 1)?;
                let i = norm_idx(arg_int(&args[0])?, len);
                l.borrow_mut().insert(i, args[1].clone());
                Ok(Value::None)
            }
            "pop" => {
                arity::<()>("pop", &args, 0, 1)?;
                let len = l.borrow().len();
                if len == 0 {
                    return err("IndexError", "pop from empty list");
                }
                let i = match args.first() {
                    Some(v) => {
                        let i = arg_int(v)?;
                        let j = if i < 0 { i + len as i64 } else { i };
                        if j < 0 || j as usize >= len {
                            return err("IndexError", "pop index out of range");
                        }
                        j as usize
                    }
                    None => len - 1,
                };
                Ok(l.borrow_mut().remove(i))
            }
            "remove" => {
                arity::<()>("remove", &args, 1, 1)?;
                let items = l.borrow().clone();
                for (i, x) in items.iter().enumerate() {
                    if self.eq_v(x, &args[0])? {
                        l.borrow_mut().remove(i);
                        return Ok(Value::None);
                    }
                }
                err("ValueError", "list.remove(x): x not in list")
            }
            "index" | "count" => {
                arity::<()>(n, &args, 1, 3)?;
                let items = l.borrow().clone();
                let mut hits = Vec::new();
                for (i, x) in items.iter().enumerate() {
                    if self.eq_v(x, &args[0])? {
                        hits.push(i);
                    }
                }
                if n == "count" {
                    Ok(Value::Int(hits.len() as i64))
                } else {
                    match hits.first() {
                        Some(i) => Ok(Value::Int(*i as i64)),
                        None => err("ValueError", format!("{} is not in list", repr(&args[0]))),
                    }
                }
            }
            "sort" => {
                let items = l.borrow().clone();
                let rev = kwget(&kw, "reverse").map(|v| truthy(&v)).unwrap_or(false);
                let sorted = self.sort_values(items, kwget(&kw, "key"), rev)?;
                *l.borrow_mut() = sorted;
                Ok(Value::None)
            }
            "reverse" => {
                l.borrow_mut().reverse();
                Ok(Value::None)
            }
            "clear" => {
                l.borrow_mut().clear();
                Ok(Value::None)
            }
            "copy" => Ok(new_list(l.borrow().clone())),
            _ => self.builtin_attr(&Value::List(l.clone()), name),
        }
    }

    // ------------------------------------------------------------ dict

    fn dict_method(
        &mut self,
        d: &Rc<RefCell<Dict>>,
        name: &Name,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let n: &str = name;
        match n {
            "get" => {
                arity::<()>("get", &args, 1, 2)?;
                let hk = self.hk(&args[0])?;
                let r = d.borrow().get_k(&hk).cloned();
                Ok(r.unwrap_or_else(|| args.get(1).cloned().unwrap_or(Value::None)))
            }
            "keys" => Ok(new_list(
                d.borrow().iter().map(|(k, _)| k.clone()).collect(),
            )),
            "values" => Ok(new_list(
                d.borrow().iter().map(|(_, v)| v.clone()).collect(),
            )),
            "items" => Ok(new_list(
                d.borrow()
                    .iter()
                    .map(|(k, v)| new_tuple(vec![k.clone(), v.clone()]))
                    .collect(),
            )),
            "update" => {
                if let Some(src) = args.first() {
                    match src {
                        Value::Dict(o) => {
                            let entries = o.borrow().entries_vec();
                            for (k, v) in entries {
                                let hk = self.hk(&k)?;
                                d.borrow_mut().insert_k(hk, k, v);
                            }
                        }
                        other => {
                            for item in self.to_vec(other)? {
                                let pair = self.to_vec(&item)?;
                                if pair.len() != 2 {
                                    return err(
                                        "ValueError",
                                        "dictionary update sequence element has wrong length",
                                    );
                                }
                                let hk = self.hk(&pair[0])?;
                                d.borrow_mut()
                                    .insert_k(hk, pair[0].clone(), pair[1].clone());
                            }
                        }
                    }
                }
                for (k, v) in kw {
                    d.borrow_mut().insert_str(&k, v);
                }
                Ok(Value::None)
            }
            "pop" => {
                arity::<()>("pop", &args, 1, 2)?;
                let hk = self.hk(&args[0])?;
                let r = d.borrow_mut().remove_k(&hk);
                match r {
                    Some(v) => Ok(v),
                    None => match args.get(1) {
                        Some(def) => Ok(def.clone()),
                        None => err("KeyError", repr(&args[0])),
                    },
                }
            }
            "popitem" => {
                let last = d.borrow().last().cloned();
                match last {
                    Some((k, v)) => {
                        let hk = self.hk(&k)?;
                        d.borrow_mut().remove_k(&hk);
                        Ok(new_tuple(vec![k, v]))
                    }
                    None => err("KeyError", "popitem(): dictionary is empty"),
                }
            }
            "setdefault" => {
                arity::<()>("setdefault", &args, 1, 2)?;
                let hk = self.hk(&args[0])?;
                let existing = d.borrow().get_k(&hk).cloned();
                match existing {
                    Some(v) => Ok(v),
                    None => {
                        let v = args.get(1).cloned().unwrap_or(Value::None);
                        d.borrow_mut().insert_k(hk, args[0].clone(), v.clone());
                        Ok(v)
                    }
                }
            }
            "clear" => {
                d.borrow_mut().clear();
                Ok(Value::None)
            }
            "copy" => Ok(Value::Dict(Rc::new(RefCell::new(d.borrow().clone())))),
            "fromkeys" => {
                arity::<()>("fromkeys", &args, 1, 2)?;
                let mut nd = Dict::new();
                for k in self.to_vec(&args[0])? {
                    let hk = self.hk(&k)?;
                    nd.insert_k(hk, k, args.get(1).cloned().unwrap_or(Value::None));
                }
                Ok(Value::Dict(Rc::new(RefCell::new(nd))))
            }
            _ => self.builtin_attr(&Value::Dict(d.clone()), name),
        }
    }

    // ------------------------------------------------------------ set

    fn set_method(&mut self, d: &Rc<RefCell<Dict>>, name: &Name, args: Vec<Value>) -> R<Value> {
        let n: &str = name;
        let other_set = |this: &mut Self, v: &Value| -> R<Dict> {
            let mut o = Dict::new();
            for x in this.to_vec(v)? {
                let hk = this.hk(&x)?;
                o.insert_k(hk, x, Value::None);
            }
            Ok(o)
        };
        match n {
            "add" => {
                arity::<()>("add", &args, 1, 1)?;
                let hk = self.hk(&args[0])?;
                d.borrow_mut().insert_k(hk, args[0].clone(), Value::None);
                Ok(Value::None)
            }
            "remove" | "discard" => {
                arity::<()>(n, &args, 1, 1)?;
                let hk = self.hk(&args[0])?;
                let r = d.borrow_mut().remove_k(&hk);
                if r.is_none() && n == "remove" {
                    return err("KeyError", repr(&args[0]));
                }
                Ok(Value::None)
            }
            "pop" => {
                let first = d.borrow().first().cloned();
                match first {
                    Some((k, _)) => {
                        let hk = self.hk(&k)?;
                        d.borrow_mut().remove_k(&hk);
                        Ok(k)
                    }
                    None => err("KeyError", "pop from an empty set"),
                }
            }
            "clear" => {
                d.borrow_mut().clear();
                Ok(Value::None)
            }
            "copy" => Ok(Value::Set(Rc::new(RefCell::new(d.borrow().clone())))),
            "update" => {
                for a in &args {
                    for x in self.to_vec(a)? {
                        let hk = self.hk(&x)?;
                        d.borrow_mut().insert_k(hk, x, Value::None);
                    }
                }
                Ok(Value::None)
            }
            "union" | "intersection" | "difference" | "symmetric_difference" => {
                arity::<()>(n, &args, 1, 1)?;
                let o = other_set(self, &args[0])?;
                let me = d.borrow().clone();
                let mut out = Dict::new();
                let has = |s: &Dict, k: &Value| s.contains_k(&hkey(k).unwrap());
                match n {
                    "union" => {
                        for (k, _) in me.iter().chain(o.iter()) {
                            out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                        }
                    }
                    "intersection" => {
                        for (k, _) in me.iter().filter(|(k, _)| has(&o, k)) {
                            out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                        }
                    }
                    "difference" => {
                        for (k, _) in me.iter().filter(|(k, _)| !has(&o, k)) {
                            out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                        }
                    }
                    _ => {
                        for (k, _) in me.iter().filter(|(k, _)| !has(&o, k)) {
                            out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                        }
                        for (k, _) in o.iter().filter(|(k, _)| !has(&me, k)) {
                            out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                        }
                    }
                }
                Ok(Value::Set(Rc::new(RefCell::new(out))))
            }
            "issubset" | "issuperset" | "isdisjoint" => {
                arity::<()>(n, &args, 1, 1)?;
                let o = other_set(self, &args[0])?;
                let me = d.borrow();
                let has = |s: &Dict, k: &Value| s.contains_k(&hkey(k).unwrap());
                Ok(Value::Bool(match n {
                    "issubset" => me.iter().all(|(k, _)| has(&o, k)),
                    "issuperset" => o.iter().all(|(k, _)| has(&me, k)),
                    _ => !me.iter().any(|(k, _)| has(&o, k)),
                }))
            }
            _ => self.builtin_attr(&Value::Set(d.clone()), name),
        }
    }
}
