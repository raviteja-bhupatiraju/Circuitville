//! Built-in functions and types (`print`, `len`, `int`, ...).
use crate::ast::Name;
use crate::interp::Interp;
use crate::ops::{int_floordiv, int_mod};
use crate::value::*;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

pub fn kwget(kw: &[(Name, Value)], name: &str) -> Option<Value> {
    kw.iter()
        .find(|(k, _)| &**k == name)
        .map(|(_, v)| v.clone())
}

pub fn arity<T>(fname: &str, args: &[Value], min: usize, max: usize) -> R<T>
where
    T: Default,
{
    let n = args.len();
    if n < min {
        return err(
            "TypeError",
            format!(
                "{}() takes {} {} argument{} ({} given)",
                fname,
                if min == max { "exactly" } else { "at least" },
                min,
                if min == 1 { "" } else { "s" },
                n
            ),
        );
    }
    if n > max {
        return err(
            "TypeError",
            format!(
                "{}() takes {} {} argument{} ({} given)",
                fname,
                if min == max { "exactly" } else { "at most" },
                max,
                if max == 1 { "" } else { "s" },
                n
            ),
        );
    }
    Ok(T::default())
}

pub fn arg_int(v: &Value) -> R<i64> {
    match v {
        Value::Int(i) => Ok(*i),
        Value::Bool(b) => Ok(*b as i64),
        other => err(
            "TypeError",
            format!(
                "'{}' object cannot be interpreted as an integer",
                type_name(other)
            ),
        ),
    }
}

pub fn arg_f64(v: &Value) -> R<f64> {
    as_f64(v).ok_or_else(|| {
        mk_err(
            "TypeError",
            format!("must be real number, not {}", type_name(v)),
        )
    })
}

pub fn arg_str(v: &Value) -> R<Rc<str>> {
    match v {
        Value::Str(s) => Ok(s.clone()),
        other => err(
            "TypeError",
            format!("must be str, not {}", type_name(other)),
        ),
    }
}

fn parse_int_str(s: &str, base: u32) -> Option<i64> {
    let t = s.trim().replace('_', "");
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r.to_string()),
        None => (false, t.strip_prefix('+').unwrap_or(&t).to_string()),
    };
    let (base, digits) = {
        let lower = t.to_ascii_lowercase();
        if (base == 16 || base == 0) && lower.starts_with("0x") {
            (16, lower[2..].to_string())
        } else if (base == 8 || base == 0) && lower.starts_with("0o") {
            (8, lower[2..].to_string())
        } else if (base == 2 || base == 0) && lower.starts_with("0b") {
            (2, lower[2..].to_string())
        } else {
            (if base == 0 { 10 } else { base }, t)
        }
    };
    if digits.is_empty() || !(2..=36).contains(&base) || digits.starts_with(['+', '-']) {
        return None;
    }
    let v = u64::from_str_radix(&digits, base).ok()?;
    if neg {
        0i64.checked_sub_unsigned(v)
    } else {
        i64::try_from(v).ok()
    }
}

impl<'h> Interp<'h> {
    pub fn call_builtin(
        &mut self,
        name: &str,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        if name.contains('.') {
            return self.call_module_fn(name, args, kw);
        }
        match name {
            "print" => {
                let sep = match kwget(&kw, "sep") {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => " ".to_string(),
                };
                let end = match kwget(&kw, "end") {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => "\n".to_string(),
                };
                let mut out = String::new();
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        out.push_str(&sep);
                    }
                    out.push_str(&self.to_str(a)?);
                }
                out.push_str(&end);
                if let Some(Value::Native(f)) = kwget(&kw, "file") {
                    if f.dev.borrow().kind == crate::gpiozero::Kind::File {
                        self.file_write(&f, &out)?;
                        return Ok(Value::None);
                    }
                }
                let is_err = matches!(kwget(&kw, "file"), Some(Value::Module(m)) if &*m.name == "sys.stderr");
                self.hw.console(&out, is_err);
                Ok(Value::None)
            }
            "len" => {
                arity::<()>("len", &args, 1, 1)?;
                let n = match &args[0] {
                    Value::Str(s) => {
                        if s.is_ascii() {
                            s.len()
                        } else {
                            s.chars().count()
                        }
                    }
                    Value::List(l) => l.borrow().len(),
                    Value::Tuple(t) => t.len(),
                    Value::Dict(d) | Value::Set(d) => d.borrow().len(),
                    Value::Bytes(b) => b.len(),
                    Value::Range(a, b, c) => range_len(*a, *b, *c) as usize,
                    Value::Native(n) => match self.native_iter(n) {
                        Some(v) => v.len(),
                        None => {
                            return err(
                                "TypeError",
                                format!("object of type '{}' has no len()", type_name(&args[0])),
                            )
                        }
                    },
                    Value::Instance(i) => {
                        if let Some(Value::Func(_)) = i.class.find_attr("__len__") {
                            let r =
                                self.call_attr(&args[0], &Rc::from("__len__"), vec![], vec![])?;
                            return Ok(r);
                        }
                        return err(
                            "TypeError",
                            format!("object of type '{}' has no len()", i.class.name),
                        );
                    }
                    other => {
                        return err(
                            "TypeError",
                            format!("object of type '{}' has no len()", type_name(other)),
                        )
                    }
                };
                Ok(Value::Int(n as i64))
            }
            "range" => {
                let ints: Vec<i64> = args.iter().map(arg_int).collect::<R<Vec<_>>>()?;
                match ints.len() {
                    1 => Ok(Value::Range(0, ints[0], 1)),
                    2 => Ok(Value::Range(ints[0], ints[1], 1)),
                    3 => {
                        if ints[2] == 0 {
                            return err("ValueError", "range() arg 3 must not be zero");
                        }
                        Ok(Value::Range(ints[0], ints[1], ints[2]))
                    }
                    0 => err("TypeError", "range expected at least 1 argument, got 0"),
                    n => err(
                        "TypeError",
                        format!("range expected at most 3 arguments, got {}", n),
                    ),
                }
            }
            "int" => self.b_int(args, kw),
            "float" => {
                arity::<()>("float", &args, 0, 1)?;
                match args.first() {
                    None => Ok(Value::Float(0.0)),
                    Some(Value::Float(f)) => Ok(Value::Float(*f)),
                    Some(Value::Int(i)) => Ok(Value::Float(*i as f64)),
                    Some(Value::Bool(b)) => Ok(Value::Float(*b as i64 as f64)),
                    Some(Value::Str(s)) => {
                        let t = s.trim().replace('_', "");
                        let lower = t.to_ascii_lowercase();
                        let ok_shape = !lower.is_empty()
                            && lower.chars().all(|c| {
                                c.is_ascii_digit()
                                    || matches!(
                                        c,
                                        '.' | 'e' | '+' | '-' | 'i' | 'n' | 'f' | 'a' | 't' | 'y'
                                    )
                            });
                        match (ok_shape, t.parse::<f64>()) {
                            (true, Ok(f)) => Ok(Value::Float(f)),
                            _ => err(
                                "ValueError",
                                format!("could not convert string to float: {}", str_repr(s)),
                            ),
                        }
                    }
                    Some(other) => err(
                        "TypeError",
                        format!(
                            "float() argument must be a string or a real number, not '{}'",
                            type_name(other)
                        ),
                    ),
                }
            }
            "str" => {
                arity::<()>("str", &args, 0, 1)?;
                match args.first() {
                    None => Ok(new_str("")),
                    Some(Value::Bytes(b)) => Ok(new_string(repr(&Value::Bytes(b.clone())))),
                    Some(v) => Ok(new_string(self.to_str(v)?)),
                }
            }
            "bool" => {
                arity::<()>("bool", &args, 0, 1)?;
                match args.first() {
                    None => Ok(Value::Bool(false)),
                    Some(v) => Ok(Value::Bool(self.truthy_v(v)?)),
                }
            }
            "list" => {
                arity::<()>("list", &args, 0, 1)?;
                match args.first() {
                    None => Ok(new_list(vec![])),
                    Some(v) => Ok(new_list(self.to_vec(v)?)),
                }
            }
            "tuple" => {
                arity::<()>("tuple", &args, 0, 1)?;
                match args.first() {
                    None => Ok(new_tuple(vec![])),
                    Some(Value::Tuple(t)) => Ok(Value::Tuple(t.clone())),
                    Some(v) => Ok(new_tuple(self.to_vec(v)?)),
                }
            }
            "set" | "frozenset" => {
                let mut d = Dict::new();
                if let Some(v) = args.first() {
                    for x in self.to_vec(v)? {
                        let hk = self.hk(&x)?;
                        d.insert_k(hk, x, Value::None);
                    }
                }
                Ok(Value::Set(Rc::new(RefCell::new(d))))
            }
            "dict" => {
                let mut d = Dict::new();
                if let Some(src) = args.first() {
                    match src {
                        Value::Dict(o) => {
                            for (k, v) in o.borrow().iter() {
                                d.insert_k(hkey(k).unwrap(), k.clone(), v.clone());
                            }
                        }
                        other => {
                            for item in self.to_vec(other)? {
                                let pair = self.to_vec(&item)?;
                                if pair.len() != 2 {
                                    return err(
                                        "ValueError",
                                        format!("dictionary update sequence element has length {}; 2 is required", pair.len()),
                                    );
                                }
                                let hk = self.hk(&pair[0])?;
                                d.insert_k(hk, pair[0].clone(), pair[1].clone());
                            }
                        }
                    }
                }
                for (k, v) in kw {
                    d.insert_str(&k, v);
                }
                Ok(Value::Dict(Rc::new(RefCell::new(d))))
            }
            "abs" => {
                arity::<()>("abs", &args, 1, 1)?;
                match &args[0] {
                    Value::Int(i) => i
                        .checked_abs()
                        .map(Value::Int)
                        .ok_or_else(|| mk_err("OverflowError", "integer overflow")),
                    Value::Bool(b) => Ok(Value::Int(*b as i64)),
                    Value::Float(f) => Ok(Value::Float(f.abs())),
                    other => err(
                        "TypeError",
                        format!("bad operand type for abs(): '{}'", type_name(other)),
                    ),
                }
            }
            "min" => self.min_max(args, kw, false),
            "max" => self.min_max(args, kw, true),
            "sum" => {
                arity::<()>("sum", &args, 1, 2)?;
                let items = self.to_vec(&args[0])?;
                let mut acc = args.get(1).cloned().unwrap_or(Value::Int(0));
                for x in items {
                    acc = self.binop(crate::ast::BinOp::Add, acc, x)?;
                }
                Ok(acc)
            }
            "round" => {
                arity::<()>("round", &args, 1, 2)?;
                let nd = match args.get(1) {
                    None | Some(Value::None) => None,
                    Some(v) => Some(arg_int(v)?),
                };
                match (&args[0], nd) {
                    (Value::Int(i), None) => Ok(Value::Int(*i)),
                    (Value::Bool(b), None) => Ok(Value::Int(*b as i64)),
                    (Value::Int(i), Some(n)) => {
                        if n >= 0 {
                            Ok(Value::Int(*i))
                        } else if n < -19 {
                            Ok(Value::Int(0))
                        } else {
                            // exact integer rounding (half to even), no detour through f64
                            let p = 10i128.pow((-n) as u32);
                            let x = *i as i128;
                            let mut q = x.div_euclid(p);
                            let r = x.rem_euclid(p);
                            if 2 * r > p || (2 * r == p && q % 2 != 0) {
                                q += 1;
                            }
                            i64::try_from(q * p).map(Value::Int).or_else(|_| {
                                err("OverflowError", "integer too large for the simulator (64-bit integers only)")
                            })
                        }
                    }
                    (Value::Float(f), None) => {
                        if f.is_nan() {
                            return err("ValueError", "cannot convert float NaN to integer");
                        }
                        if f.is_infinite() {
                            return err(
                                "OverflowError",
                                "cannot convert float infinity to integer",
                            );
                        }
                        let r = f.round_ties_even();
                        if !(-9.223372036854775808e18..9.223372036854775808e18).contains(&r) {
                            return err("OverflowError", "integer too large for the simulator (64-bit integers only)");
                        }
                        Ok(Value::Int(r as i64))
                    }
                    (Value::Float(f), Some(n)) => {
                        if !f.is_finite() {
                            return Ok(Value::Float(*f));
                        }
                        if n >= 0 {
                            let n = n.min(300) as usize;
                            let s = format!("{:.*}", n, f);
                            Ok(Value::Float(s.parse().unwrap_or(*f)))
                        } else {
                            let p = 10f64.powi(-(n.max(-300)) as i32);
                            Ok(Value::Float((f / p).round_ties_even() * p))
                        }
                    }
                    (other, _) => err(
                        "TypeError",
                        format!("type {} doesn't define __round__ method", type_name(other)),
                    ),
                }
            }
            "pow" => {
                arity::<()>("pow", &args, 2, 3)?;
                if let Some(m) = args.get(2) {
                    let (b, e, m) = (arg_int(&args[0])?, arg_int(&args[1])?, arg_int(m)?);
                    if m == 0 {
                        return err("ValueError", "pow() 3rd argument cannot be 0");
                    }
                    if e < 0 {
                        return err(
                            "ValueError",
                            "pow() with negative exponent and modulus is not supported",
                        );
                    }
                    let mut result: i128 = 1;
                    let mut base = (b as i128).rem_euclid(m as i128);
                    let mut e = e;
                    while e > 0 {
                        if e & 1 == 1 {
                            result = result * base % (m as i128);
                        }
                        base = base * base % (m as i128);
                        e >>= 1;
                    }
                    return Ok(Value::Int(result as i64));
                }
                self.binop(crate::ast::BinOp::Pow, args[0].clone(), args[1].clone())
            }
            "divmod" => {
                arity::<()>("divmod", &args, 2, 2)?;
                match (as_i64(&args[0]), as_i64(&args[1])) {
                    (Some(a), Some(b)) => Ok(new_tuple(vec![
                        Value::Int(int_floordiv(a, b)?),
                        Value::Int(int_mod(a, b)?),
                    ])),
                    _ => {
                        let (x, y) = (arg_f64(&args[0])?, arg_f64(&args[1])?);
                        if y == 0.0 {
                            return err("ZeroDivisionError", "float divmod()");
                        }
                        Ok(new_tuple(vec![
                            Value::Float(crate::ops::float_floordiv(x, y)),
                            Value::Float(crate::ops::float_mod(x, y)?),
                        ]))
                    }
                }
            }
            "sorted" => {
                arity::<()>("sorted", &args, 1, 1)?;
                let items = self.to_vec(&args[0])?;
                let rev = kwget(&kw, "reverse").map(|v| truthy(&v)).unwrap_or(false);
                Ok(new_list(self.sort_values(items, kwget(&kw, "key"), rev)?))
            }
            "reversed" => {
                arity::<()>("reversed", &args, 1, 1)?;
                if let Value::Dict(_) | Value::Set(_) = &args[0] {
                    // allowed for dict in 3.8+
                }
                let mut items = self.to_vec(&args[0])?;
                items.reverse();
                Ok(Value::Iter(Rc::new(RefCell::new(IterState::Vec(items, 0)))))
            }
            "enumerate" => {
                let start = match args.get(1).cloned().or_else(|| kwget(&kw, "start")) {
                    Some(v) => arg_int(&v)?,
                    None => 0,
                };
                let items = self.to_vec(args.first().ok_or_else(|| {
                    mk_err(
                        "TypeError",
                        "enumerate() missing required argument 'iterable'",
                    )
                })?)?;
                let out: Vec<Value> = items
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| new_tuple(vec![Value::Int(start + i as i64), v]))
                    .collect();
                Ok(Value::Iter(Rc::new(RefCell::new(IterState::Vec(out, 0)))))
            }
            "zip" => {
                let mut cols = Vec::new();
                for a in &args {
                    cols.push(self.to_vec(a)?);
                }
                let n = cols.iter().map(|c| c.len()).min().unwrap_or(0);
                let out: Vec<Value> = (0..n)
                    .map(|i| new_tuple(cols.iter().map(|c| c[i].clone()).collect()))
                    .collect();
                Ok(Value::Iter(Rc::new(RefCell::new(IterState::Vec(out, 0)))))
            }
            "map" => {
                if args.len() < 2 {
                    return err("TypeError", "map() must have at least two arguments.");
                }
                let mut cols = Vec::new();
                for a in &args[1..] {
                    cols.push(self.to_vec(a)?);
                }
                let n = cols.iter().map(|c| c.len()).min().unwrap_or(0);
                let mut out = Vec::with_capacity(n);
                for i in 0..n {
                    let call_args: Vec<Value> = cols.iter().map(|c| c[i].clone()).collect();
                    out.push(self.call_value(&args[0], call_args, vec![])?);
                }
                Ok(Value::Iter(Rc::new(RefCell::new(IterState::Vec(out, 0)))))
            }
            "filter" => {
                arity::<()>("filter", &args, 2, 2)?;
                let items = self.to_vec(&args[1])?;
                let mut out = Vec::new();
                for x in items {
                    let keep = if matches!(args[0], Value::None) {
                        self.truthy_v(&x)?
                    } else {
                        let r = self.call_value(&args[0], vec![x.clone()], vec![])?;
                        self.truthy_v(&r)?
                    };
                    if keep {
                        out.push(x);
                    }
                }
                Ok(Value::Iter(Rc::new(RefCell::new(IterState::Vec(out, 0)))))
            }
            "any" | "all" => {
                arity::<()>(name, &args, 1, 1)?;
                let want_any = name == "any";
                for x in self.to_vec(&args[0])? {
                    if self.truthy_v(&x)? == want_any {
                        return Ok(Value::Bool(want_any));
                    }
                }
                Ok(Value::Bool(!want_any))
            }
            "isinstance" => {
                arity::<()>("isinstance", &args, 2, 2)?;
                Ok(Value::Bool(self.is_instance(&args[0], &args[1])?))
            }
            "issubclass" => {
                arity::<()>("issubclass", &args, 2, 2)?;
                match (&args[0], &args[1]) {
                    (Value::Class(a), Value::Class(b)) => Ok(Value::Bool(a.is_subclass_of(b))),
                    _ => Ok(Value::Bool(false)),
                }
            }
            "type" => {
                arity::<()>("type", &args, 1, 1)?;
                Ok(match &args[0] {
                    Value::Instance(i) => Value::Class(i.class.clone()),
                    Value::Native(n) => Value::NativeClass(Rc::from(
                        format!("gpiozero.{}", n.dev.borrow().kind.name()).as_str(),
                    )),
                    Value::Class(_) | Value::NativeClass(_) => Value::Builtin(Rc::from("type")),
                    v => Value::Builtin(Rc::from(type_name(v).as_str())),
                })
            }
            "repr" => {
                arity::<()>("repr", &args, 1, 1)?;
                Ok(new_string(self.to_repr(&args[0])?))
            }
            "chr" => {
                arity::<()>("chr", &args, 1, 1)?;
                let i = arg_int(&args[0])?;
                match u32::try_from(i).ok().and_then(char::from_u32) {
                    Some(c) => Ok(new_string(c.to_string())),
                    None => err("ValueError", "chr() arg not in range(0x110000)"),
                }
            }
            "ord" => {
                arity::<()>("ord", &args, 1, 1)?;
                match &args[0] {
                    Value::Str(s) if s.chars().count() == 1 => {
                        Ok(Value::Int(s.chars().next().unwrap() as i64))
                    }
                    Value::Str(s) => err(
                        "TypeError",
                        format!(
                            "ord() expected a character, but string of length {} found",
                            s.chars().count()
                        ),
                    ),
                    other => err(
                        "TypeError",
                        format!(
                            "ord() expected string of length 1, but {} found",
                            type_name(other)
                        ),
                    ),
                }
            }
            "hex" | "bin" | "oct" => {
                arity::<()>(name, &args, 1, 1)?;
                let i = arg_int(&args[0])?;
                let a = i.unsigned_abs();
                let body = match name {
                    "hex" => format!("0x{:x}", a),
                    "bin" => format!("0b{:b}", a),
                    _ => format!("0o{:o}", a),
                };
                Ok(new_string(if i < 0 { format!("-{}", body) } else { body }))
            }
            "format" => {
                arity::<()>("format", &args, 1, 2)?;
                let spec = match args.get(1) {
                    Some(Value::Str(s)) => s.to_string(),
                    _ => String::new(),
                };
                Ok(new_string(self.format_val(&args[0], &spec)?))
            }
            "input" => {
                if let Some(p) = args.first() {
                    let s = self.to_str(p)?;
                    self.hw.console(&s, false);
                }
                err("EOFError", "EOF when reading a line")
            }
            "open" => self.open_file(args, kw),
            "id" => {
                arity::<()>("id", &args, 1, 1)?;
                Ok(Value::Int(match &args[0] {
                    Value::List(l) => Rc::as_ptr(l) as *const u8 as i64,
                    Value::Dict(l) | Value::Set(l) => Rc::as_ptr(l) as *const u8 as i64,
                    Value::Tuple(l) => Rc::as_ptr(l) as *const u8 as i64,
                    Value::Instance(l) => Rc::as_ptr(l) as *const u8 as i64,
                    Value::Native(l) => Rc::as_ptr(l) as *const u8 as i64,
                    Value::Str(s) => s.as_ptr() as i64,
                    Value::Int(i) => *i,
                    _ => 0,
                }))
            }
            "hash" => {
                arity::<()>("hash", &args, 1, 1)?;
                let hk = self.hk(&args[0])?;
                use std::hash::{Hash, Hasher};
                if let HKey::Int(i) = hk {
                    return Ok(Value::Int(i));
                }
                let mut h = std::collections::hash_map::DefaultHasher::new();
                hk.hash(&mut h);
                Ok(Value::Int((h.finish() >> 2) as i64))
            }
            "getattr" => {
                arity::<()>("getattr", &args, 2, 3)?;
                let n = arg_str(&args[1])?;
                match self.get_attr(&args[0], &n) {
                    Ok(v) => Ok(v),
                    Err(Exc::Raise(e)) if &*e.kind == "AttributeError" && args.len() == 3 => {
                        Ok(args[2].clone())
                    }
                    Err(e) => Err(e),
                }
            }
            "hasattr" => {
                arity::<()>("hasattr", &args, 2, 2)?;
                let n = arg_str(&args[1])?;
                match self.get_attr(&args[0], &n) {
                    Ok(_) => Ok(Value::Bool(true)),
                    Err(Exc::Raise(e)) if &*e.kind == "AttributeError" => Ok(Value::Bool(false)),
                    Err(e) => Err(e),
                }
            }
            "setattr" => {
                arity::<()>("setattr", &args, 3, 3)?;
                let n = arg_str(&args[1])?;
                self.set_attr(&args[0], &n, args[2].clone())?;
                Ok(Value::None)
            }
            "callable" => {
                arity::<()>("callable", &args, 1, 1)?;
                Ok(Value::Bool(match &args[0] {
                    Value::Func(_)
                    | Value::Builtin(_)
                    | Value::Bound(_)
                    | Value::BoundFn(_)
                    | Value::Class(_)
                    | Value::NativeClass(_) => true,
                    Value::Instance(i) => i.class.find_attr("__call__").is_some(),
                    _ => false,
                }))
            }
            "iter" => {
                arity::<()>("iter", &args, 1, 1)?;
                if let Value::Iter(_) = &args[0] {
                    return Ok(args[0].clone());
                }
                let it = self.get_iter(&args[0])?;
                Ok(Value::Iter(it))
            }
            "next" => {
                arity::<()>("next", &args, 1, 2)?;
                match &args[0] {
                    Value::Iter(it) => {
                        let x = it.borrow_mut().next_item();
                        match x {
                            Some(v) => Ok(v),
                            None => match args.get(1) {
                                Some(d) => Ok(d.clone()),
                                None => err("StopIteration", ""),
                            },
                        }
                    }
                    Value::Instance(_) => {
                        self.call_attr(&args[0], &Rc::from("__next__"), vec![], vec![])
                    }
                    other => err(
                        "TypeError",
                        format!("'{}' object is not an iterator", type_name(other)),
                    ),
                }
            }
            "bytes" => match args.first() {
                None => Ok(Value::Bytes(Rc::new(vec![]))),
                Some(Value::Int(n)) => {
                    if *n < 0 {
                        return err("ValueError", "negative count");
                    }
                    if *n as u128 > 64 * 1024 * 1024 {
                        return err("MemoryError", "the result would be too large for the simulator");
                    }
                    Ok(Value::Bytes(Rc::new(vec![0; *n as usize])))
                }
                Some(Value::Str(s)) => Ok(Value::Bytes(Rc::new(s.as_bytes().to_vec()))),
                Some(Value::Bytes(b)) => Ok(Value::Bytes(b.clone())),
                Some(other) => {
                    let items = self.to_vec(other)?;
                    let mut out = Vec::new();
                    for x in items {
                        let i = arg_int(&x)?;
                        if !(0..256).contains(&i) {
                            return err("ValueError", "bytes must be in range(0, 256)");
                        }
                        out.push(i as u8);
                    }
                    Ok(Value::Bytes(Rc::new(out)))
                }
            },
            "object" => {
                let c = Rc::new(Class {
                    name: Rc::from("object"),
                    bases: vec![],
                    attrs: RefCell::new(Default::default()),
                    is_exc: false,
                });
                Ok(Value::Instance(Rc::new(Instance {
                    class: c,
                    attrs: RefCell::new(Default::default()),
                })))
            }
            "exit" | "quit" => {
                let mut e = PyErr::new("SystemExit", "");
                if let Some(c) = args.first() {
                    e.msg = str_of(c);
                }
                Err(Exc::Raise(Box::new(e)))
            }
            "globals" | "locals" => {
                let mut d = Dict::new();
                for (k, v) in self.globals.vars.borrow().iter() {
                    d.insert_str(k, v.clone());
                }
                Ok(Value::Dict(Rc::new(RefCell::new(d))))
            }
            "vars" | "dir" => {
                let mut names: Vec<String> = match args.first() {
                    Some(Value::Instance(i)) => {
                        let mut v: Vec<String> =
                            i.attrs.borrow().keys().map(|k| k.to_string()).collect();
                        v.extend(i.class.attrs.borrow().keys().map(|k| k.to_string()));
                        v
                    }
                    Some(Value::Module(m)) => {
                        m.attrs.borrow().keys().map(|k| k.to_string()).collect()
                    }
                    Some(Value::Class(c)) => {
                        c.attrs.borrow().keys().map(|k| k.to_string()).collect()
                    }
                    Some(_) => vec![],
                    None => self
                        .globals
                        .vars
                        .borrow()
                        .keys()
                        .map(|k| k.to_string())
                        .collect(),
                };
                names.sort();
                Ok(new_list(names.iter().map(|s| new_str(s)).collect()))
            }
            "super" => err("RuntimeError", "super(): no arguments"),
            "slice" | "property" | "staticmethod" | "classmethod" | "complex" | "memoryview"
            | "bytearray" => Err(mk_err(
                "NotSupported",
                format!("'{}' is not supported in this simulator yet", name),
            )),
            _ => err("NameError", format!("name '{}' is not defined", name)),
        }
    }

    fn b_int(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let base = match args.get(1).cloned().or_else(|| kwget(&kw, "base")) {
            Some(v) => {
                let b = arg_int(&v)?;
                if b != 0 && !(2..=36).contains(&b) {
                    return err("ValueError", "int() base must be >= 2 and <= 36, or 0");
                }
                b as u32
            }
            None => 10,
        };
        match args.first() {
            None => Ok(Value::Int(0)),
            Some(Value::Int(i)) => Ok(Value::Int(*i)),
            Some(Value::Bool(b)) => Ok(Value::Int(*b as i64)),
            Some(Value::Float(f)) => {
                if f.is_nan() {
                    err("ValueError", "cannot convert float NaN to integer")
                } else if f.is_infinite() {
                    err("OverflowError", "cannot convert float infinity to integer")
                } else if f.abs() >= 9.2e18 {
                    err("OverflowError", "integer too large for the simulator (64-bit integers only)")
                } else {
                    Ok(Value::Int(f.trunc() as i64))
                }
            }
            Some(Value::Str(s)) => match parse_int_str(s, if args.len() > 1 || kw.iter().any(|(k, _)| &**k == "base") { base } else { 10 }) {
                Some(i) => Ok(Value::Int(i)),
                None => err("ValueError", format!("invalid literal for int() with base {}: {}", base, str_repr(s))),
            },
            Some(other) => err(
                "TypeError",
                format!("int() argument must be a string, a bytes-like object or a real number, not '{}'", type_name(other)),
            ),
        }
    }

    fn min_max(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>, is_max: bool) -> R<Value> {
        let fname = if is_max { "max" } else { "min" };
        let items = if args.len() == 1 {
            self.to_vec(&args[0])?
        } else if args.is_empty() {
            return err(
                "TypeError",
                format!("{} expected at least 1 argument, got 0", fname),
            );
        } else {
            args
        };
        if items.is_empty() {
            return match kwget(&kw, "default") {
                Some(d) => Ok(d),
                None => err(
                    "ValueError",
                    format!("{}() arg is an empty sequence", fname),
                ),
            };
        }
        let key = kwget(&kw, "key").filter(|k| !matches!(k, Value::None));
        let mut best = items[0].clone();
        let mut best_key = match &key {
            Some(k) => self.call_value(k, vec![best.clone()], vec![])?,
            None => best.clone(),
        };
        for x in items.into_iter().skip(1) {
            let kx = match &key {
                Some(k) => self.call_value(k, vec![x.clone()], vec![])?,
                None => x.clone(),
            };
            let o = if is_max {
                self.cmp_values(&kx, &best_key, ">")?
            } else {
                self.cmp_values(&kx, &best_key, "<")?
            };
            let better = if is_max {
                o == Some(Ordering::Greater)
            } else {
                o == Some(Ordering::Less)
            };
            if better {
                best = x;
                best_key = kx;
            }
        }
        Ok(best)
    }

    pub fn is_instance(&mut self, v: &Value, ty: &Value) -> R<bool> {
        match ty {
            Value::Tuple(ts) => {
                for t in ts.iter() {
                    if self.is_instance(v, t)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Value::Builtin(n) => Ok(match &**n {
                "int" => matches!(v, Value::Int(_) | Value::Bool(_)),
                "float" => matches!(v, Value::Float(_)),
                "str" => matches!(v, Value::Str(_)),
                "bool" => matches!(v, Value::Bool(_)),
                "list" => matches!(v, Value::List(_)),
                "tuple" => matches!(v, Value::Tuple(_)),
                "dict" => matches!(v, Value::Dict(_)),
                "set" | "frozenset" => matches!(v, Value::Set(_)),
                "bytes" => matches!(v, Value::Bytes(_)),
                "range" => matches!(v, Value::Range(..)),
                "object" => true,
                "type" => matches!(v, Value::Class(_) | Value::NativeClass(_)),
                _ => false,
            }),
            Value::Class(c) => Ok(match v {
                Value::Instance(i) => i.class.is_subclass_of(c),
                _ => false,
            }),
            Value::NativeClass(n) => Ok(match v {
                Value::Native(d) => crate::gpiozero::native_isinstance(&d.dev.borrow(), n),
                _ => false,
            }),
            _ => err(
                "TypeError",
                "isinstance() arg 2 must be a type, a tuple of types, or a union",
            ),
        }
    }
}
