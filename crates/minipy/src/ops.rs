//! Operators, comparison, subscripting, slicing and iteration helpers.
use crate::ast::{BinOp, CmpOp, Name, UnOp};
use crate::format::percent_format;
use crate::interp::Interp;
use crate::value::*;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

fn opsym(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::FloorDiv => "//",
        BinOp::Mod => "%",
        BinOp::Pow => "** or pow()",
        BinOp::LShift => "<<",
        BinOp::RShift => ">>",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::MatMul => "@",
    }
}

fn dunder(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "__add__",
        BinOp::Sub => "__sub__",
        BinOp::Mul => "__mul__",
        BinOp::Div => "__truediv__",
        BinOp::FloorDiv => "__floordiv__",
        BinOp::Mod => "__mod__",
        BinOp::Pow => "__pow__",
        BinOp::LShift => "__lshift__",
        BinOp::RShift => "__rshift__",
        BinOp::BitAnd => "__and__",
        BinOp::BitOr => "__or__",
        BinOp::BitXor => "__xor__",
        BinOp::MatMul => "__matmul__",
    }
}

const MAX_ALLOC: u128 = 64 * 1024 * 1024;
/// Most elements a single list / tuple operation may create (a `Value` is 32 bytes: 16M of them is 512 MB).
pub const MAX_ITEMS: u128 = 16 * 1024 * 1024;

/// `MemoryError` if a string / bytes result of `n` bytes would be unreasonably large (a doubling loop such
/// as `s = s + s` must not exhaust the host's memory).
pub fn check_str_len(n: usize) -> R<()> {
    if n as u128 > MAX_ALLOC {
        return too_big();
    }
    Ok(())
}

/// `MemoryError` if a list / tuple / dict would hold more than `MAX_ITEMS` elements.
pub fn check_items(n: usize) -> R<()> {
    if n as u128 > MAX_ITEMS {
        return too_big();
    }
    Ok(())
}

fn too_big<T>() -> R<T> {
    err(
        "MemoryError",
        "the result would be too large for the simulator",
    )
}

fn overflow<T>() -> R<T> {
    err(
        "OverflowError",
        "integer too large for the simulator (64-bit integers only)",
    )
}

pub fn int_floordiv(a: i64, b: i64) -> R<i64> {
    if b == 0 {
        return err("ZeroDivisionError", "integer division or modulo by zero");
    }
    let q = a
        .checked_div(b)
        .ok_or_else(|| mk_err("OverflowError", "integer overflow"))?;
    Ok(if a % b != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    })
}

pub fn int_mod(a: i64, b: i64) -> R<i64> {
    if b == 0 {
        return err("ZeroDivisionError", "integer modulo by zero");
    }
    if b == -1 {
        return Ok(0);
    }
    let r = a % b;
    Ok(if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
    })
}

/// `a // b` for floats with CPython's semantics (`1 // 0.1 == 9.0`, consistent with `%`).
pub fn float_floordiv(a: f64, b: f64) -> f64 {
    let m = a % b;
    let mut div = (a - m) / b;
    if m != 0.0 && ((b < 0.0) != (m < 0.0)) {
        div -= 1.0;
    }
    if div == 0.0 {
        return 0.0f64.copysign(a / b);
    }
    let f = div.floor();
    if div - f > 0.5 {
        f + 1.0
    } else {
        f
    }
}

pub fn float_mod(a: f64, b: f64) -> R<f64> {
    if b == 0.0 {
        return err("ZeroDivisionError", "float modulo");
    }
    let r = a % b;
    Ok(if r != 0.0 && ((r < 0.0) != (b < 0.0)) {
        r + b
    } else {
        r
    })
}

fn float_pow(a: f64, b: f64) -> R<Value> {
    if a == 0.0 && b < 0.0 {
        return err(
            "ZeroDivisionError",
            "0.0 cannot be raised to a negative power",
        );
    }
    if a < 0.0 && b.fract() != 0.0 {
        return err(
            "ValueError",
            "math domain error (complex results are not supported)",
        );
    }
    let r = a.powf(b);
    if r.is_infinite() && a.is_finite() && b.is_finite() {
        return err("OverflowError", "(34, 'Numerical result out of range')");
    }
    Ok(Value::Float(r))
}

pub fn slice_indices(len: usize, start: &Value, stop: &Value, step: &Value) -> R<(i64, i64, i64)> {
    let len = len as i64;
    let step_v = match step {
        Value::None => 1,
        v => as_i64(v)
            .ok_or_else(|| mk_err("TypeError", "slice indices must be integers or None"))?,
    };
    if step_v == 0 {
        return err("ValueError", "slice step cannot be zero");
    }
    let (lo, hi) = if step_v > 0 { (0, len) } else { (-1, len - 1) };
    let conv = |v: &Value, default: i64| -> R<i64> {
        match v {
            Value::None => Ok(default),
            v => {
                let mut i = as_i64(v)
                    .ok_or_else(|| mk_err("TypeError", "slice indices must be integers or None"))?;
                if i < 0 {
                    i += len;
                }
                Ok(i.clamp(lo, hi))
            }
        }
    };
    let s = conv(start, if step_v > 0 { lo } else { hi })?;
    let e = conv(stop, if step_v > 0 { hi } else { lo })?;
    Ok((s, e, step_v))
}

pub fn slice_positions(len: usize, start: &Value, stop: &Value, step: &Value) -> R<Vec<usize>> {
    let (s, e, st) = slice_indices(len, start, stop, step)?;
    let mut out = Vec::new();
    let mut i = s;
    if st > 0 {
        while i < e {
            out.push(i as usize);
            match i.checked_add(st) {
                Some(n) => i = n,
                None => break,
            }
        }
    } else {
        while i > e {
            out.push(i as usize);
            match i.checked_add(st) {
                Some(n) => i = n,
                None => break,
            }
        }
    }
    Ok(out)
}

impl<'h> Interp<'h> {
    // ------------------------------------------------------------ unary / binary

    pub fn unary(&mut self, op: UnOp, v: Value) -> R<Value> {
        match (op, &v) {
            (UnOp::Not, _) => Ok(Value::Bool(!self.truthy_v(&v)?)),
            (UnOp::Neg, Value::Int(i)) => i
                .checked_neg()
                .map(Value::Int)
                .ok_or_else(|| mk_err("OverflowError", "integer overflow")),
            (UnOp::Neg, Value::Bool(b)) => Ok(Value::Int(-(*b as i64))),
            (UnOp::Neg, Value::Float(f)) => Ok(Value::Float(-f)),
            (UnOp::Pos, Value::Int(_)) | (UnOp::Pos, Value::Float(_)) => Ok(v),
            (UnOp::Pos, Value::Bool(b)) => Ok(Value::Int(*b as i64)),
            (UnOp::Invert, Value::Int(i)) => Ok(Value::Int(!i)),
            (UnOp::Invert, Value::Bool(b)) => Ok(Value::Int(!(*b as i64))),
            (_, Value::Instance(_)) => {
                let name = match op {
                    UnOp::Neg => "__neg__",
                    UnOp::Pos => "__pos__",
                    _ => "__invert__",
                };
                self.call_attr(&v, &Rc::from(name), vec![], vec![])
            }
            _ => {
                let sym = match op {
                    UnOp::Neg => "-",
                    UnOp::Pos => "+",
                    _ => "~",
                };
                err(
                    "TypeError",
                    format!("bad operand type for unary {}: '{}'", sym, type_name(&v)),
                )
            }
        }
    }

    pub fn binop(&mut self, op: BinOp, a: Value, b: Value) -> R<Value> {
        // fast paths
        match (&a, &b) {
            (Value::Int(x), Value::Int(y)) => return self.int_op(op, *x, *y),
            (Value::Float(x), Value::Float(y)) => return self.float_op(op, *x, *y),
            (Value::Int(x), Value::Float(y)) => return self.float_op(op, *x as f64, *y),
            (Value::Float(x), Value::Int(y)) => return self.float_op(op, *x, *y as f64),
            _ => {}
        }
        match (&a, &b) {
            (Value::Bool(x), Value::Bool(y))
                if matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor) =>
            {
                return Ok(Value::Bool(match op {
                    BinOp::BitAnd => *x & *y,
                    BinOp::BitOr => *x | *y,
                    _ => *x ^ *y,
                }))
            }
            (Value::Bool(_) | Value::Int(_), Value::Bool(_) | Value::Int(_)) => {
                return self.int_op(op, as_i64(&a).unwrap(), as_i64(&b).unwrap())
            }
            (Value::Bool(_), Value::Float(y)) => return self.float_op(op, as_f64(&a).unwrap(), *y),
            (Value::Float(x), Value::Bool(_)) => return self.float_op(op, *x, as_f64(&b).unwrap()),
            (Value::Str(x), Value::Str(y)) if op == BinOp::Add => {
                check_str_len(x.len() + y.len())?;
                let mut s = String::with_capacity(x.len() + y.len());
                s.push_str(x);
                s.push_str(y);
                return Ok(new_string(s));
            }
            (Value::Str(f), _) if op == BinOp::Mod => {
                let f = f.clone();
                let r = percent_format(&f, &b, &mut |v, is_repr| {
                    let r = if is_repr {
                        self.to_repr(v)
                    } else {
                        self.to_str(v)
                    };
                    r.map_err(|e| match e {
                        Exc::Raise(pe) => ("RuntimeError", pe.msg),
                        _ => ("RuntimeError", "stopped".to_string()),
                    })
                });
                let r = r.map_err(|(k, m)| mk_err(k, m))?;
                check_str_len(r.len())?;
                return Ok(new_string(r));
            }
            (Value::Str(s), Value::Int(_) | Value::Bool(_))
            | (Value::Int(_) | Value::Bool(_), Value::Str(s))
                if op == BinOp::Mul =>
            {
                let n = as_i64(if matches!(a, Value::Str(_)) { &b } else { &a }).unwrap();
                if n > 0 && (n as u128) * (s.len() as u128) > MAX_ALLOC {
                    return too_big();
                }
                return Ok(new_string(s.repeat(n.max(0) as usize)));
            }
            (Value::Bytes(x), Value::Bytes(y)) if op == BinOp::Add => {
                check_str_len(x.len() + y.len())?;
                let mut v = Vec::with_capacity(x.len() + y.len());
                v.extend_from_slice(x);
                v.extend_from_slice(y);
                return Ok(Value::Bytes(Rc::new(v)));
            }
            (Value::Bytes(x), Value::Int(_) | Value::Bool(_))
            | (Value::Int(_) | Value::Bool(_), Value::Bytes(x))
                if op == BinOp::Mul =>
            {
                let n = as_i64(if matches!(a, Value::Bytes(_)) { &b } else { &a })
                    .unwrap_or(0)
                    .max(0) as usize;
                if (n as u128) * (x.len() as u128) > MAX_ALLOC {
                    return too_big();
                }
                return Ok(Value::Bytes(Rc::new(x.repeat(n))));
            }
            (Value::List(x), Value::List(y)) if op == BinOp::Add => {
                check_items(x.borrow().len() + y.borrow().len())?;
                let mut v = x.borrow().clone();
                v.extend(y.borrow().iter().cloned());
                return Ok(new_list(v));
            }
            (Value::Tuple(x), Value::Tuple(y)) if op == BinOp::Add => {
                check_items(x.len() + y.len())?;
                let mut v = x.to_vec();
                v.extend(y.iter().cloned());
                return Ok(new_tuple(v));
            }
            (Value::List(l), Value::Int(_) | Value::Bool(_))
            | (Value::Int(_) | Value::Bool(_), Value::List(l))
                if op == BinOp::Mul =>
            {
                let n = as_i64(if matches!(a, Value::List(_)) { &b } else { &a })
                    .unwrap()
                    .max(0) as usize;
                if (n as u128) * (l.borrow().len() as u128) > MAX_ITEMS {
                    return too_big();
                }
                let src = l.borrow();
                let mut v = Vec::with_capacity(src.len() * n);
                for _ in 0..n {
                    v.extend(src.iter().cloned());
                }
                return Ok(new_list(v));
            }
            (Value::Tuple(t), Value::Int(_) | Value::Bool(_))
            | (Value::Int(_) | Value::Bool(_), Value::Tuple(t))
                if op == BinOp::Mul =>
            {
                let n = as_i64(if matches!(a, Value::Tuple(_)) { &b } else { &a })
                    .unwrap()
                    .max(0) as usize;
                if (n as u128) * (t.len() as u128) > MAX_ITEMS {
                    return too_big();
                }
                let mut v = Vec::with_capacity(t.len() * n);
                for _ in 0..n {
                    v.extend(t.iter().cloned());
                }
                return Ok(new_tuple(v));
            }
            (Value::Set(x), Value::Set(y))
                if matches!(
                    op,
                    BinOp::BitOr | BinOp::BitAnd | BinOp::Sub | BinOp::BitXor
                ) =>
            {
                let (x, y) = (x.borrow(), y.borrow());
                let mut out = Dict::new();
                match op {
                    BinOp::BitOr => {
                        for (k, _) in x.iter().chain(y.iter()) {
                            out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                        }
                    }
                    BinOp::BitAnd => {
                        for (k, _) in x.iter() {
                            if y.contains_k(&hkey(k).unwrap()) {
                                out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                            }
                        }
                    }
                    BinOp::Sub => {
                        for (k, _) in x.iter() {
                            if !y.contains_k(&hkey(k).unwrap()) {
                                out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                            }
                        }
                    }
                    _ => {
                        for (k, _) in x.iter() {
                            if !y.contains_k(&hkey(k).unwrap()) {
                                out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                            }
                        }
                        for (k, _) in y.iter() {
                            if !x.contains_k(&hkey(k).unwrap()) {
                                out.insert_k(hkey(k).unwrap(), k.clone(), Value::None);
                            }
                        }
                    }
                }
                return Ok(Value::Set(Rc::new(RefCell::new(out))));
            }
            (Value::Dict(x), Value::Dict(y)) if op == BinOp::BitOr => {
                let mut out = x.borrow().clone();
                for (k, v) in y.borrow().iter() {
                    out.insert_k(hkey(k).unwrap(), k.clone(), v.clone());
                }
                return Ok(Value::Dict(Rc::new(RefCell::new(out))));
            }
            (Value::Instance(i), _) => {
                if let Some(Value::Func(_)) = i.class.find_attr(dunder(op)) {
                    return self.call_attr(&a, &Rc::from(dunder(op)), vec![b], vec![]);
                }
            }
            (_, Value::Instance(i)) => {
                let r = format!("__r{}", &dunder(op)[2..]);
                if let Some(Value::Func(_)) = i.class.find_attr(&r) {
                    return self.call_attr(&b, &Rc::from(r.as_str()), vec![a], vec![]);
                }
            }
            _ => {}
        }
        // error messages
        let (ta, tb) = (type_name(&a), type_name(&b));
        match (&a, op) {
            (Value::Str(_), BinOp::Add) => err(
                "TypeError",
                format!("can only concatenate str (not \"{}\") to str", tb),
            ),
            (Value::List(_), BinOp::Add) => err(
                "TypeError",
                format!("can only concatenate list (not \"{}\") to list", tb),
            ),
            (Value::Tuple(_), BinOp::Add) => err(
                "TypeError",
                format!("can only concatenate tuple (not \"{}\") to tuple", tb),
            ),
            (Value::Str(_) | Value::List(_) | Value::Tuple(_), BinOp::Mul) => err(
                "TypeError",
                format!("can't multiply sequence by non-int of type '{}'", tb),
            ),
            _ => {
                if op == BinOp::Mul && matches!(b, Value::Str(_) | Value::List(_) | Value::Tuple(_))
                {
                    return err(
                        "TypeError",
                        format!("can't multiply sequence by non-int of type '{}'", ta),
                    );
                }
                err(
                    "TypeError",
                    format!(
                        "unsupported operand type(s) for {}: '{}' and '{}'",
                        opsym(op),
                        ta,
                        tb
                    ),
                )
            }
        }
    }

    fn int_op(&mut self, op: BinOp, x: i64, y: i64) -> R<Value> {
        Ok(match op {
            BinOp::Add => match x.checked_add(y) {
                Some(v) => Value::Int(v),
                None => return overflow(),
            },
            BinOp::Sub => match x.checked_sub(y) {
                Some(v) => Value::Int(v),
                None => return overflow(),
            },
            BinOp::Mul => match x.checked_mul(y) {
                Some(v) => Value::Int(v),
                None => return overflow(),
            },
            BinOp::Div => {
                if y == 0 {
                    return err("ZeroDivisionError", "division by zero");
                }
                Value::Float(x as f64 / y as f64)
            }
            BinOp::FloorDiv => Value::Int(int_floordiv(x, y)?),
            BinOp::Mod => Value::Int(int_mod(x, y)?),
            BinOp::Pow => {
                if y >= 0 {
                    // 0, 1 and -1 to a huge power do not overflow
                    let y = if (-1..=1).contains(&x) && y > 2 { 2 + (y & 1) } else { y };
                    match u32::try_from(y).ok().and_then(|e| x.checked_pow(e)) {
                        Some(v) => Value::Int(v),
                        None => return overflow(),
                    }
                } else {
                    if x == 0 {
                        return err(
                            "ZeroDivisionError",
                            "0.0 cannot be raised to a negative power",
                        );
                    }
                    Value::Float((x as f64).powf(y as f64))
                }
            }
            BinOp::LShift => {
                if y < 0 {
                    return err("ValueError", "negative shift count");
                }
                if x == 0 {
                    Value::Int(0)
                } else if y >= 64 || (x << y) >> y != x {
                    return overflow();
                } else {
                    Value::Int(x << y)
                }
            }
            BinOp::RShift => {
                if y < 0 {
                    return err("ValueError", "negative shift count");
                }
                Value::Int(if y >= 64 {
                    if x < 0 {
                        -1
                    } else {
                        0
                    }
                } else {
                    x >> y
                })
            }
            BinOp::BitAnd => Value::Int(x & y),
            BinOp::BitOr => Value::Int(x | y),
            BinOp::BitXor => Value::Int(x ^ y),
            BinOp::MatMul => {
                return err(
                    "TypeError",
                    "unsupported operand type(s) for @: 'int' and 'int'",
                )
            }
        })
    }

    fn float_op(&mut self, op: BinOp, x: f64, y: f64) -> R<Value> {
        Ok(Value::Float(match op {
            BinOp::Add => x + y,
            BinOp::Sub => x - y,
            BinOp::Mul => x * y,
            BinOp::Div => {
                if y == 0.0 {
                    return err("ZeroDivisionError", "float division by zero");
                }
                x / y
            }
            BinOp::FloorDiv => {
                if y == 0.0 {
                    return err("ZeroDivisionError", "float floor division by zero");
                }
                float_floordiv(x, y)
            }
            BinOp::Mod => float_mod(x, y)?,
            BinOp::Pow => return float_pow(x, y),
            _ => {
                return err(
                    "TypeError",
                    format!(
                        "unsupported operand type(s) for {}: 'float' and 'float'",
                        opsym(op)
                    ),
                )
            }
        }))
    }

    // ------------------------------------------------------------ comparison

    pub fn eq_v(&mut self, a: &Value, b: &Value) -> R<bool> {
        if let Value::Instance(i) = a {
            if let Some(Value::Func(_)) = i.class.find_attr("__eq__") {
                let r = self.call_attr(a, &Rc::from("__eq__"), vec![b.clone()], vec![])?;
                return Ok(truthy(&r));
            }
        }
        if let (Value::List(x), Value::List(y)) = (a, b) {
            if x.borrow().iter().any(|v| matches!(v, Value::Instance(_))) {
                let (xs, ys) = (x.borrow().clone(), y.borrow().clone());
                if xs.len() != ys.len() {
                    return Ok(false);
                }
                for (p, q) in xs.iter().zip(ys.iter()) {
                    if !self.eq_v(p, q)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
        }
        Ok(values_eq(a, b))
    }

    pub fn compare_op(&mut self, op: CmpOp, a: &Value, b: &Value) -> R<bool> {
        match op {
            CmpOp::Eq => self.eq_v(a, b),
            CmpOp::Ne => Ok(!self.eq_v(a, b)?),
            CmpOp::Is => Ok(identical(a, b)),
            CmpOp::IsNot => Ok(!identical(a, b)),
            CmpOp::In => self.contains(b, a),
            CmpOp::NotIn => Ok(!self.contains(b, a)?),
            _ => {
                if let Value::Instance(i) = a {
                    let name = match op {
                        CmpOp::Lt => "__lt__",
                        CmpOp::Le => "__le__",
                        CmpOp::Gt => "__gt__",
                        _ => "__ge__",
                    };
                    if let Some(Value::Func(_)) = i.class.find_attr(name) {
                        let r = self.call_attr(a, &Rc::from(name), vec![b.clone()], vec![])?;
                        return Ok(truthy(&r));
                    }
                }
                if let (Value::Int(x), Value::Int(y)) = (a, b) {
                    return Ok(match op {
                        CmpOp::Lt => x < y,
                        CmpOp::Le => x <= y,
                        CmpOp::Gt => x > y,
                        _ => x >= y,
                    });
                }
                let sym = match op {
                    CmpOp::Lt => "<",
                    CmpOp::Le => "<=",
                    CmpOp::Gt => ">",
                    _ => ">=",
                };
                let ord = self.cmp_values(a, b, sym)?;
                Ok(match ord {
                    None => false,
                    Some(o) => match op {
                        CmpOp::Lt => o == Ordering::Less,
                        CmpOp::Le => o != Ordering::Greater,
                        CmpOp::Gt => o == Ordering::Greater,
                        _ => o != Ordering::Less,
                    },
                })
            }
        }
    }

    pub fn cmp_values(&mut self, a: &Value, b: &Value, sym: &str) -> R<Option<Ordering>> {
        match (a, b) {
            (Value::Str(x), Value::Str(y)) => return Ok(Some(x.as_ref().cmp(y.as_ref()))),
            (Value::Int(x), Value::Int(y)) => return Ok(Some(x.cmp(y))),
            (Value::List(x), Value::List(y)) => {
                let (x, y) = (x.borrow().clone(), y.borrow().clone());
                return self.cmp_seq(&x, &y, sym);
            }
            (Value::Tuple(x), Value::Tuple(y)) => return self.cmp_seq(x, y, sym),
            (Value::Instance(i), _) => {
                if let Some(Value::Func(_)) = i.class.find_attr("__lt__") {
                    let r = self.call_attr(a, &Rc::from("__lt__"), vec![b.clone()], vec![])?;
                    return Ok(Some(if truthy(&r) {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    }));
                }
            }
            _ => {}
        }
        if let (Some(x), Some(y)) = (as_f64(a), as_f64(b)) {
            return Ok(x.partial_cmp(&y));
        }
        err(
            "TypeError",
            format!(
                "'{}' not supported between instances of '{}' and '{}'",
                sym,
                type_name(a),
                type_name(b)
            ),
        )
    }

    fn cmp_seq(&mut self, x: &[Value], y: &[Value], sym: &str) -> R<Option<Ordering>> {
        for (p, q) in x.iter().zip(y.iter()) {
            if values_eq(p, q) {
                continue;
            }
            return self.cmp_values(p, q, sym);
        }
        Ok(Some(x.len().cmp(&y.len())))
    }

    pub fn contains(&mut self, container: &Value, item: &Value) -> R<bool> {
        match container {
            Value::List(l) => {
                let items = l.borrow().clone();
                for x in &items {
                    if self.eq_v(x, item)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Value::Tuple(t) => Ok(t.iter().any(|x| values_eq(x, item))),
            Value::Str(s) => match item {
                Value::Str(sub) => Ok(s.contains(&**sub)),
                other => err(
                    "TypeError",
                    format!(
                        "'in <string>' requires string as left operand, not {}",
                        type_name(other)
                    ),
                ),
            },
            Value::Dict(d) | Value::Set(d) => {
                let hk = self.hk(item)?;
                Ok(d.borrow().contains_k(&hk))
            }
            Value::Range(a, b, c) => {
                let i: i128 = match item {
                    Value::Int(i) => *i as i128,
                    Value::Bool(x) => *x as i128,
                    Value::Float(f) => {
                        if f.fract() != 0.0 || !f.is_finite() {
                            return Ok(false);
                        }
                        *f as i128
                    }
                    _ => return Ok(false),
                };
                let (a, b, c) = (*a as i128, *b as i128, *c as i128);
                Ok(if c > 0 {
                    i >= a && i < b && (i - a) % c == 0
                } else {
                    i <= a && i > b && (a - i) % (-c) == 0
                })
            }
            Value::Bytes(b) => match item {
                Value::Int(i) => {
                    if !(0..256).contains(i) {
                        return err("ValueError", "byte must be in range(0, 256)");
                    }
                    Ok(b.contains(&(*i as u8)))
                }
                Value::Bytes(sub) => Ok(sub.is_empty() || b.windows(sub.len()).any(|w| w == &sub[..])),
                _ => Ok(false),
            },
            Value::Instance(i) => {
                if let Some(Value::Func(_)) = i.class.find_attr("__contains__") {
                    let r = self.call_attr(
                        container,
                        &Rc::from("__contains__"),
                        vec![item.clone()],
                        vec![],
                    )?;
                    return Ok(truthy(&r));
                }
                let items = self.to_vec(container)?;
                Ok(items.iter().any(|x| values_eq(x, item)))
            }
            Value::Native(_) | Value::Iter(_) => {
                let items = self.to_vec(container)?;
                Ok(items.iter().any(|x| values_eq(x, item)))
            }
            other => err(
                "TypeError",
                format!("argument of type '{}' is not iterable", type_name(other)),
            ),
        }
    }

    // ------------------------------------------------------------ iteration

    pub fn get_iter(&mut self, v: &Value) -> R<Rc<RefCell<IterState>>> {
        let st = match v {
            Value::Iter(it) => return Ok(it.clone()),
            Value::List(l) => IterState::List(l.clone(), 0),
            Value::Range(a, b, c) => IterState::Range {
                cur: *a,
                stop: *b,
                step: *c,
            },
            other => IterState::Vec(self.to_vec(other)?, 0),
        };
        Ok(Rc::new(RefCell::new(st)))
    }

    pub fn to_vec(&mut self, v: &Value) -> R<Vec<Value>> {
        Ok(match v {
            Value::List(l) => l.borrow().clone(),
            Value::Tuple(t) => t.to_vec(),
            Value::Str(s) => s.chars().map(|c| new_string(c.to_string())).collect(),
            Value::Dict(d) => d.borrow().iter().map(|(k, _)| k.clone()).collect(),
            Value::Set(d) => d.borrow().iter().map(|(k, _)| k.clone()).collect(),
            Value::Bytes(b) => b.iter().map(|x| Value::Int(*x as i64)).collect(),
            Value::Range(a, b, c) => {
                let n = range_len(*a, *b, *c);
                if n as u128 > MAX_ITEMS {
                    return err("MemoryError", "range too large to materialise");
                }
                (0..n).map(|i| Value::Int(a + i * c)).collect()
            }
            Value::Iter(it) => {
                let mut out = Vec::new();
                loop {
                    let x = it.borrow_mut().next_item();
                    match x {
                        Some(x) => out.push(x),
                        None => break,
                    }
                    self.tick()?;
                }
                out
            }
            Value::Native(n) => match self.native_iter(n) {
                Some(items) => items,
                None => {
                    return err(
                        "TypeError",
                        format!("'{}' object is not iterable", type_name(v)),
                    )
                }
            },
            Value::Instance(i) => {
                if let Some(Value::Func(_)) = i.class.find_attr("__iter__") {
                    let it = self.call_attr(v, &Rc::from("__iter__"), vec![], vec![])?;
                    if let Value::Instance(_) = it {
                        // iterator protocol via __next__
                        let mut out = Vec::new();
                        loop {
                            match self.call_attr(&it, &Rc::from("__next__"), vec![], vec![]) {
                                Ok(x) => out.push(x),
                                Err(Exc::Raise(e)) if &*e.kind == "StopIteration" => break,
                                Err(e) => return Err(e),
                            }
                            self.tick()?;
                        }
                        return Ok(out);
                    }
                    return self.to_vec(&it);
                }
                return err(
                    "TypeError",
                    format!("'{}' object is not iterable", i.class.name),
                );
            }
            other => {
                return err(
                    "TypeError",
                    format!("'{}' object is not iterable", type_name(other)),
                )
            }
        })
    }

    // ------------------------------------------------------------ subscripts

    fn index_of(&mut self, idx: &Value, what: &str) -> R<i64> {
        match idx {
            Value::Int(i) => Ok(*i),
            Value::Bool(b) => Ok(*b as i64),
            other => err(
                "TypeError",
                format!(
                    "{} indices must be integers or slices, not {}",
                    what,
                    type_name(other)
                ),
            ),
        }
    }

    pub fn get_item(&mut self, obj: &Value, idx: &Value) -> R<Value> {
        match obj {
            Value::List(l) => {
                if let Value::Slice(s) = idx {
                    let l = l.borrow();
                    let pos = slice_positions(l.len(), &s.0, &s.1, &s.2)?;
                    return Ok(new_list(pos.into_iter().map(|i| l[i].clone()).collect()));
                }
                let i = self.index_of(idx, "list")?;
                let l = l.borrow();
                let j = if i < 0 { i + l.len() as i64 } else { i };
                if j < 0 || j as usize >= l.len() {
                    return err("IndexError", "list index out of range");
                }
                Ok(l[j as usize].clone())
            }
            Value::Tuple(t) => {
                if let Value::Slice(s) = idx {
                    let pos = slice_positions(t.len(), &s.0, &s.1, &s.2)?;
                    return Ok(new_tuple(pos.into_iter().map(|i| t[i].clone()).collect()));
                }
                let i = self.index_of(idx, "tuple")?;
                let j = if i < 0 { i + t.len() as i64 } else { i };
                if j < 0 || j as usize >= t.len() {
                    return err("IndexError", "tuple index out of range");
                }
                Ok(t[j as usize].clone())
            }
            Value::Str(s) => {
                if let Value::Slice(sl) = idx {
                    let cs: Vec<char> = s.chars().collect();
                    let pos = slice_positions(cs.len(), &sl.0, &sl.1, &sl.2)?;
                    return Ok(new_string(pos.into_iter().map(|i| cs[i]).collect()));
                }
                let i = self.index_of(idx, "string")?;
                let n = if s.is_ascii() {
                    s.len()
                } else {
                    s.chars().count()
                };
                let j = if i < 0 { i + n as i64 } else { i };
                if j < 0 || j as usize >= n {
                    return err("IndexError", "string index out of range");
                }
                let c = if s.is_ascii() {
                    s.as_bytes()[j as usize] as char
                } else {
                    s.chars().nth(j as usize).unwrap()
                };
                Ok(new_string(c.to_string()))
            }
            Value::Dict(d) => {
                let hk = self.hk(idx)?;
                let r = d.borrow().get_k(&hk).cloned();
                match r {
                    Some(v) => Ok(v),
                    None => {
                        if let Value::Instance(_) = idx {
                            return err("KeyError", repr(idx));
                        }
                        err("KeyError", self.to_repr(idx)?)
                    }
                }
            }
            Value::Range(a, b, c) => {
                let n = range_len(*a, *b, *c);
                if let Value::Slice(s) = idx {
                    // like CPython, slicing a range gives a range (never materialised)
                    let (st, en, sp) = slice_indices(n as usize, &s.0, &s.1, &s.2)?;
                    let cnt = range_len(st, en, sp) as i128;
                    let (a, c) = (*a as i128, *c as i128);
                    let start = a + st as i128 * c;
                    let step = c * sp as i128;
                    let stop = start + cnt * step;
                    return match (i64::try_from(start), i64::try_from(stop), i64::try_from(step)) {
                        (Ok(x), Ok(y), Ok(z)) => Ok(Value::Range(x, y, z)),
                        _ => err("OverflowError", "range slice too large for the simulator"),
                    };
                }
                let i = self.index_of(idx, "range object")?;
                let j = if i < 0 { i + n } else { i };
                if j < 0 || j >= n {
                    return err("IndexError", "range object index out of range");
                }
                Ok(Value::Int(a + j * c))
            }
            Value::Bytes(b) => {
                if let Value::Slice(s) = idx {
                    let pos = slice_positions(b.len(), &s.0, &s.1, &s.2)?;
                    return Ok(Value::Bytes(Rc::new(
                        pos.into_iter().map(|i| b[i]).collect(),
                    )));
                }
                let i = self.index_of(idx, "byte")?;
                let j = if i < 0 { i + b.len() as i64 } else { i };
                if j < 0 || j as usize >= b.len() {
                    return err("IndexError", "index out of range");
                }
                Ok(Value::Int(b[j as usize] as i64))
            }
            Value::Native(n) => match self.native_get_item(n, idx)? {
                Some(v) => Ok(v),
                None => err(
                    "TypeError",
                    format!("'{}' object is not subscriptable", type_name(obj)),
                ),
            },
            Value::Instance(i) => {
                if let Some(Value::Func(_)) = i.class.find_attr("__getitem__") {
                    return self.call_attr(
                        obj,
                        &Rc::from("__getitem__"),
                        vec![idx.clone()],
                        vec![],
                    );
                }
                err(
                    "TypeError",
                    format!("'{}' object is not subscriptable", i.class.name),
                )
            }
            other => err(
                "TypeError",
                format!("'{}' object is not subscriptable", type_name(other)),
            ),
        }
    }

    pub fn set_item(&mut self, obj: &Value, idx: Value, v: Value) -> R<()> {
        match obj {
            Value::List(l) => {
                if let Value::Slice(s) = &idx {
                    let items = self.to_vec(&v)?;
                    let len = l.borrow().len();
                    let (st, en, step) = slice_indices(len, &s.0, &s.1, &s.2)?;
                    if step == 1 {
                        let st = st as usize;
                        let en = (en as usize).max(st);
                        l.borrow_mut().splice(st..en, items);
                        return Ok(());
                    }
                    let pos = slice_positions(len, &s.0, &s.1, &s.2)?;
                    if pos.len() != items.len() {
                        return err(
                            "ValueError",
                            format!("attempt to assign sequence of size {} to extended slice of size {}", items.len(), pos.len()),
                        );
                    }
                    let mut lm = l.borrow_mut();
                    for (p, it) in pos.into_iter().zip(items) {
                        lm[p] = it;
                    }
                    return Ok(());
                }
                let i = self.index_of(&idx, "list")?;
                let mut lm = l.borrow_mut();
                let j = if i < 0 { i + lm.len() as i64 } else { i };
                if j < 0 || j as usize >= lm.len() {
                    return err("IndexError", "list assignment index out of range");
                }
                lm[j as usize] = v;
                Ok(())
            }
            Value::Dict(d) => {
                let hk = self.hk(&idx)?;
                // a dict entry costs ~4x a list slot (key, value and the hash index)
                check_items(4 * (d.borrow().len() + 1))?;
                d.borrow_mut().insert_k(hk, idx, v);
                Ok(())
            }
            Value::Instance(i) => {
                if let Some(Value::Func(_)) = i.class.find_attr("__setitem__") {
                    self.call_attr(obj, &Rc::from("__setitem__"), vec![idx, v], vec![])?;
                    return Ok(());
                }
                err(
                    "TypeError",
                    format!("'{}' object does not support item assignment", i.class.name),
                )
            }
            other => err(
                "TypeError",
                format!(
                    "'{}' object does not support item assignment",
                    type_name(other)
                ),
            ),
        }
    }

    pub fn del_item(&mut self, obj: &Value, idx: &Value) -> R<()> {
        match obj {
            Value::List(l) => {
                if let Value::Slice(s) = idx {
                    let len = l.borrow().len();
                    let mut pos = slice_positions(len, &s.0, &s.1, &s.2)?;
                    pos.sort_unstable();
                    let mut lm = l.borrow_mut();
                    for p in pos.into_iter().rev() {
                        lm.remove(p);
                    }
                    return Ok(());
                }
                let i = self.index_of(idx, "list")?;
                let mut lm = l.borrow_mut();
                let j = if i < 0 { i + lm.len() as i64 } else { i };
                if j < 0 || j as usize >= lm.len() {
                    return err("IndexError", "list assignment index out of range");
                }
                lm.remove(j as usize);
                Ok(())
            }
            Value::Dict(d) => {
                let hk = self.hk(idx)?;
                if d.borrow_mut().remove_k(&hk).is_none() {
                    return err("KeyError", repr(idx));
                }
                Ok(())
            }
            other => err(
                "TypeError",
                format!(
                    "'{}' object doesn't support item deletion",
                    type_name(other)
                ),
            ),
        }
    }

    // ------------------------------------------------------------ sorting

    /// Stable merge sort with a fallible comparator.
    pub fn sort_values(
        &mut self,
        items: Vec<Value>,
        key: Option<Value>,
        reverse: bool,
    ) -> R<Vec<Value>> {
        let keys: Vec<Value> = match &key {
            Some(k) if !matches!(k, Value::None) => {
                let mut ks = Vec::with_capacity(items.len());
                for it in &items {
                    ks.push(self.call_value(k, vec![it.clone()], vec![])?);
                }
                ks
            }
            _ => items.clone(),
        };
        let mut idx: Vec<usize> = (0..items.len()).collect();
        let mut buf = idx.clone();
        self.merge_sort(&mut idx, &mut buf, &keys, reverse)?;
        Ok(idx.into_iter().map(|i| items[i].clone()).collect())
    }

    fn merge_sort(
        &mut self,
        a: &mut [usize],
        buf: &mut [usize],
        keys: &[Value],
        reverse: bool,
    ) -> R<()> {
        let n = a.len();
        if n <= 1 {
            return Ok(());
        }
        let mid = n / 2;
        {
            let (l, r) = a.split_at_mut(mid);
            let (bl, br) = buf.split_at_mut(mid);
            self.merge_sort(l, bl, keys, reverse)?;
            self.merge_sort(r, br, keys, reverse)?;
        }
        let (mut i, mut j, mut k) = (0, mid, 0);
        while i < mid && j < n {
            // take from right only if strictly "less" (keeps stability); with reverse: strictly "greater"
            let take_right = if reverse {
                self.cmp_values(&keys[a[i]], &keys[a[j]], "<")? == Some(Ordering::Less)
            } else {
                self.cmp_values(&keys[a[j]], &keys[a[i]], "<")? == Some(Ordering::Less)
            };
            if take_right {
                buf[k] = a[j];
                j += 1;
            } else {
                buf[k] = a[i];
                i += 1;
            }
            k += 1;
        }
        while i < mid {
            buf[k] = a[i];
            i += 1;
            k += 1;
        }
        while j < n {
            buf[k] = a[j];
            j += 1;
            k += 1;
        }
        a.copy_from_slice(&buf[..n]);
        Ok(())
    }
}

pub fn identical(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::None, Value::None) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x.to_bits() == y.to_bits(),
        (Value::Str(x), Value::Str(y)) => Rc::ptr_eq(x, y) || x == y,
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y),
        (Value::Tuple(x), Value::Tuple(y)) => Rc::ptr_eq(x, y),
        (Value::Dict(x), Value::Dict(y)) | (Value::Set(x), Value::Set(y)) => Rc::ptr_eq(x, y),
        (Value::Instance(x), Value::Instance(y)) => Rc::ptr_eq(x, y),
        (Value::Native(x), Value::Native(y)) => Rc::ptr_eq(x, y),
        (Value::Func(x), Value::Func(y)) => Rc::ptr_eq(x, y),
        (Value::Class(x), Value::Class(y)) => Rc::ptr_eq(x, y),
        (Value::Module(x), Value::Module(y)) => Rc::ptr_eq(x, y),
        (Value::Builtin(x), Value::Builtin(y)) => x == y,
        (Value::NativeClass(x), Value::NativeClass(y)) => x == y,
        _ => false,
    }
}

#[allow(dead_code)]
pub fn name_of(n: &Name) -> &str {
    n
}
