//! Runtime values: the `Value` enum, dictionaries, classes, environments and error types.
use crate::ast::{FuncDef, Name};
use crate::gpiozero::Dev;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

// ------------------------------------------------------------------ fast hasher

#[derive(Default, Clone, Copy)]
pub struct FastHasher(u64);

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut h = if self.0 == 0 {
            0xcbf29ce484222325
        } else {
            self.0
        };
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        self.0 = h;
    }
    fn write_u64(&mut self, i: u64) {
        self.0 = (self.0 ^ i)
            .wrapping_mul(0x9E3779B97F4A7C15)
            .rotate_left(23);
    }
    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64);
    }
    fn write_u8(&mut self, i: u8) {
        self.write_u64(i as u64);
    }
    fn write_i64(&mut self, i: i64) {
        self.write_u64(i as u64);
    }
}

pub type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;

// ------------------------------------------------------------------ errors

#[derive(Debug, Clone)]
pub struct PyErr {
    pub kind: Rc<str>,
    pub msg: String,
    pub line: u32,
    /// (line, function name), innermost first
    pub trace: Vec<(u32, Name)>,
    pub rec_depth: usize,
    pub value: Option<Value>,
    /// extra "Did you mean" hint appended to the traceback line only
    pub hint: Option<String>,
}

impl PyErr {
    pub fn new(kind: &str, msg: impl Into<String>) -> PyErr {
        PyErr {
            kind: Rc::from(kind),
            msg: msg.into(),
            line: 0,
            trace: Vec::new(),
            rec_depth: usize::MAX,
            value: None,
            hint: None,
        }
    }
}

#[derive(Debug)]
pub enum Exc {
    Raise(Box<PyErr>),
    /// The user pressed Stop (cannot be caught).
    Stop,
}

pub type R<T> = Result<T, Exc>;

pub fn err<T>(kind: &str, msg: impl Into<String>) -> R<T> {
    Err(Exc::Raise(Box::new(PyErr::new(kind, msg))))
}

pub fn mk_err(kind: &str, msg: impl Into<String>) -> Exc {
    Exc::Raise(Box::new(PyErr::new(kind, msg)))
}

// ------------------------------------------------------------------ values

#[derive(Clone)]
pub enum Value {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    Bytes(Rc<Vec<u8>>),
    List(Rc<RefCell<Vec<Value>>>),
    Tuple(Rc<Vec<Value>>),
    Dict(Rc<RefCell<Dict>>),
    Set(Rc<RefCell<Dict>>),
    Range(i64, i64, i64),
    Iter(Rc<RefCell<IterState>>),
    Func(Rc<Function>),
    /// Built-in function or type, by qualified name (`len`, `time.sleep`, `int`)
    Builtin(Rc<str>),
    /// Method of a built-in/native value bound to its receiver
    Bound(Rc<(Value, Name)>),
    /// User method bound to an instance
    BoundFn(Rc<(Value, Rc<Function>)>),
    Class(Rc<Class>),
    Instance(Rc<Instance>),
    Module(Rc<Module>),
    Native(Rc<Native>),
    NativeClass(Rc<str>),
    Super(Rc<(Rc<Class>, Value)>),
    Slice(Rc<(Value, Value, Value)>),
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", repr(self))
    }
}

pub struct Native {
    pub id: u32,
    pub dev: RefCell<Dev>,
}

pub struct Module {
    pub name: Name,
    pub attrs: RefCell<HashMap<Name, Value>>,
}

pub struct Class {
    pub name: Name,
    pub bases: Vec<Rc<Class>>,
    pub attrs: RefCell<HashMap<Name, Value>>,
    pub is_exc: bool,
}

impl Class {
    pub fn find_attr(&self, name: &str) -> Option<Value> {
        if let Some(v) = self.attrs.borrow().get(name) {
            return Some(v.clone());
        }
        for b in &self.bases {
            if let Some(v) = b.find_attr(name) {
                return Some(v);
            }
        }
        None
    }
    pub fn is_subclass_of(&self, other: &Class) -> bool {
        if std::ptr::eq(self, other) || self.name == other.name {
            return true;
        }
        self.bases.iter().any(|b| b.is_subclass_of(other))
    }
    pub fn is_subclass_named(&self, name: &str) -> bool {
        &*self.name == name || self.bases.iter().any(|b| b.is_subclass_named(name))
    }
}

pub struct Instance {
    pub class: Rc<Class>,
    pub attrs: RefCell<HashMap<Name, Value>>,
}

pub struct Function {
    pub def: Rc<FuncDef>,
    pub closure: Option<Rc<Env>>,
    pub defaults: Vec<Option<Value>>,
    pub class: RefCell<Option<Rc<Class>>>,
}

pub struct Env {
    pub vars: RefCell<FastMap<Name, Value>>,
    pub parent: Option<Rc<Env>>,
    pub def: Option<Rc<FuncDef>>,
    pub is_class: bool,
}

impl Env {
    pub fn new(parent: Option<Rc<Env>>, def: Option<Rc<FuncDef>>) -> Rc<Env> {
        Rc::new(Env {
            vars: RefCell::new(FastMap::default()),
            parent,
            def,
            is_class: false,
        })
    }
    pub fn new_class(parent: Option<Rc<Env>>) -> Rc<Env> {
        Rc::new(Env {
            vars: RefCell::new(FastMap::default()),
            parent,
            def: None,
            is_class: true,
        })
    }
}

pub enum IterState {
    Vec(Vec<Value>, usize),
    Range { cur: i64, stop: i64, step: i64 },
    List(Rc<RefCell<Vec<Value>>>, usize),
}

impl IterState {
    pub fn next_item(&mut self) -> Option<Value> {
        match self {
            IterState::Vec(v, i) => {
                let r = v.get(*i).cloned();
                if r.is_some() {
                    *i += 1;
                }
                r
            }
            IterState::Range { cur, stop, step } => {
                if (*step > 0 && *cur < *stop) || (*step < 0 && *cur > *stop) {
                    let r = *cur;
                    *cur = cur.saturating_add(*step);
                    Some(Value::Int(r))
                } else {
                    None
                }
            }
            IterState::List(l, i) => {
                let r = l.borrow().get(*i).cloned();
                if r.is_some() {
                    *i += 1;
                }
                r
            }
        }
    }
}

// ------------------------------------------------------------------ dict

#[derive(PartialEq, Eq, Hash, Clone, Debug)]
pub enum HKey {
    None,
    Int(i64),
    Float(u64),
    Str(Rc<str>),
    Bytes(Vec<u8>),
    Tuple(Vec<HKey>),
    Ptr(usize),
}

pub fn hkey(v: &Value) -> Result<HKey, String> {
    Ok(match v {
        Value::None => HKey::None,
        Value::Bool(b) => HKey::Int(*b as i64),
        Value::Int(i) => HKey::Int(*i),
        Value::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 9.0e18 {
                HKey::Int(*f as i64)
            } else {
                HKey::Float(f.to_bits())
            }
        }
        Value::Str(s) => HKey::Str(s.clone()),
        Value::Bytes(b) => HKey::Bytes((**b).clone()),
        Value::Tuple(t) => HKey::Tuple(t.iter().map(hkey).collect::<Result<Vec<_>, _>>()?),
        Value::List(_) => return Err("list".into()),
        Value::Dict(_) => return Err("dict".into()),
        Value::Set(_) => return Err("set".into()),
        Value::Func(f) => HKey::Ptr(Rc::as_ptr(f) as *const u8 as usize),
        Value::Class(c) => HKey::Ptr(Rc::as_ptr(c) as *const u8 as usize),
        Value::Instance(i) => HKey::Ptr(Rc::as_ptr(i) as *const u8 as usize),
        Value::Native(n) => HKey::Ptr(Rc::as_ptr(n) as *const u8 as usize),
        Value::Module(m) => HKey::Ptr(Rc::as_ptr(m) as *const u8 as usize),
        Value::Builtin(s) => HKey::Str(Rc::from(format!("<builtin {}>", s).as_str())),
        Value::Range(a, b, c) => HKey::Tuple(vec![HKey::Int(*a), HKey::Int(*b), HKey::Int(*c)]),
        other => HKey::Ptr(type_name(other).len()),
    })
}

/// Insertion-ordered hash map (also backs `set`).  Removal leaves a tombstone so `del d[k]` /
/// `set.remove` are O(1); the slots are compacted once tombstones outnumber the live entries.
#[derive(Default, Clone)]
pub struct Dict {
    slots: Vec<Option<(Value, Value)>>,
    /// slots before this index are all tombstones
    head: usize,
    live: usize,
    index: HashMap<HKey, usize, BuildHasherDefault<FastHasher>>,
}

impl Dict {
    pub fn new() -> Dict {
        Dict::default()
    }
    pub fn len(&self) -> usize {
        self.live
    }
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }
    /// The `(key, value)` pairs in insertion order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &(Value, Value)> + '_ {
        self.slots[self.head..].iter().flatten()
    }
    /// A copy of the `(key, value)` pairs in insertion order.
    pub fn entries_vec(&self) -> Vec<(Value, Value)> {
        self.iter().cloned().collect()
    }
    pub fn first(&self) -> Option<&(Value, Value)> {
        self.iter().next()
    }
    pub fn last(&self) -> Option<&(Value, Value)> {
        self.iter().next_back()
    }
    pub fn get_k(&self, k: &HKey) -> Option<&Value> {
        let i = *self.index.get(k)?;
        self.slots.get(i)?.as_ref().map(|e| &e.1)
    }
    pub fn contains_k(&self, k: &HKey) -> bool {
        self.index.contains_key(k)
    }
    pub fn insert_k(&mut self, hk: HKey, k: Value, v: Value) {
        if let Some(&i) = self.index.get(&hk) {
            if let Some(Some(e)) = self.slots.get_mut(i) {
                e.1 = v;
                return;
            }
        }
        self.index.insert(hk, self.slots.len());
        self.slots.push(Some((k, v)));
        self.live += 1;
    }
    pub fn remove_k(&mut self, hk: &HKey) -> Option<Value> {
        let i = self.index.remove(hk)?;
        let (_, v) = self.slots.get_mut(i)?.take()?;
        self.live -= 1;
        if i + 1 == self.slots.len() {
            // removing the newest entry (popitem): drop trailing tombstones
            while let Some(None) = self.slots.last() {
                self.slots.pop();
            }
            self.head = self.head.min(self.slots.len());
        } else if i == self.head {
            while self.head < self.slots.len() && self.slots[self.head].is_none() {
                self.head += 1;
            }
        }
        if self.slots.len() > 32 && self.slots.len() - self.live > self.live {
            self.compact();
        }
        Some(v)
    }
    fn compact(&mut self) {
        let mut remap = vec![usize::MAX; self.slots.len()];
        let mut n = 0;
        for (i, s) in self.slots.iter().enumerate() {
            if s.is_some() {
                remap[i] = n;
                n += 1;
            }
        }
        for idx in self.index.values_mut() {
            *idx = remap[*idx];
        }
        self.slots.retain(|s| s.is_some());
        self.head = 0;
    }
    /// Remove and return every `(key, value)` pair (used by `drop_deep`).
    pub fn take_all(&mut self) -> Vec<(Value, Value)> {
        let v = std::mem::take(&mut self.slots).into_iter().flatten().collect();
        self.clear();
        v
    }
    pub fn clear(&mut self) {
        self.slots.clear();
        self.index.clear();
        self.head = 0;
        self.live = 0;
    }
    /// Convenience for string keys (module-level helpers).
    pub fn insert_str(&mut self, k: &str, v: Value) {
        let key = Value::Str(Rc::from(k));
        if let Ok(h) = hkey(&key) {
            self.insert_k(h, key, v);
        }
    }
}

// ------------------------------------------------------------------ helpers

/// Drop a value without recursing on the Rust stack: a list nested millions deep (`l = [l]` in a loop)
/// would otherwise overflow the stack when its last reference goes away.
pub fn drop_deep(v: Value) {
    fn is_container(v: &Value) -> bool {
        matches!(v, Value::List(_) | Value::Tuple(_) | Value::Dict(_) | Value::Set(_) | Value::Instance(_))
    }
    if !is_container(&v) {
        return;
    }
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        let mut push = |x: Value| {
            if is_container(&x) {
                stack.push(x);
            }
        };
        match v {
            Value::List(l) => {
                if let Ok(cell) = Rc::try_unwrap(l) {
                    cell.into_inner().into_iter().for_each(&mut push);
                }
            }
            Value::Tuple(t) => {
                if let Ok(items) = Rc::try_unwrap(t) {
                    items.into_iter().for_each(&mut push);
                }
            }
            Value::Dict(d) | Value::Set(d) => {
                if let Ok(cell) = Rc::try_unwrap(d) {
                    for (k, x) in cell.into_inner().take_all() {
                        push(k);
                        push(x);
                    }
                }
            }
            Value::Instance(i) => {
                if let Ok(inst) = Rc::try_unwrap(i) {
                    inst.attrs.into_inner().into_values().for_each(&mut push);
                }
            }
            _ => {}
        }
    }
}

pub fn new_list(v: Vec<Value>) -> Value {
    Value::List(Rc::new(RefCell::new(v)))
}
pub fn new_tuple(v: Vec<Value>) -> Value {
    Value::Tuple(Rc::new(v))
}
pub fn new_str(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
pub fn new_string(s: String) -> Value {
    Value::Str(Rc::from(s.as_str()))
}

pub fn type_name(v: &Value) -> String {
    match v {
        Value::None => "NoneType".into(),
        Value::Bool(_) => "bool".into(),
        Value::Int(_) => "int".into(),
        Value::Float(_) => "float".into(),
        Value::Str(_) => "str".into(),
        Value::Bytes(_) => "bytes".into(),
        Value::List(_) => "list".into(),
        Value::Tuple(_) => "tuple".into(),
        Value::Dict(_) => "dict".into(),
        Value::Set(_) => "set".into(),
        Value::Range(..) => "range".into(),
        Value::Iter(_) => "iterator".into(),
        Value::Func(_) => "function".into(),
        Value::Builtin(_) => "builtin_function_or_method".into(),
        Value::Bound(_) | Value::BoundFn(_) => "method".into(),
        Value::Class(_) | Value::NativeClass(_) => "type".into(),
        Value::Instance(i) => i.class.name.to_string(),
        Value::Module(_) => "module".into(),
        Value::Native(n) => n.dev.borrow().kind.name().to_string(),
        Value::Super(_) => "super".into(),
        Value::Slice(_) => "slice".into(),
    }
}

pub fn truthy(v: &Value) -> bool {
    match v {
        Value::None => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::Bytes(b) => !b.is_empty(),
        Value::List(l) => !l.borrow().is_empty(),
        Value::Tuple(t) => !t.is_empty(),
        Value::Dict(d) | Value::Set(d) => !d.borrow().is_empty(),
        Value::Range(a, b, c) => range_len(*a, *b, *c) > 0,
        _ => true,
    }
}

pub fn range_len(start: i64, stop: i64, step: i64) -> i64 {
    let (start, stop, step) = (start as i128, stop as i128, step as i128);
    let n = if step > 0 && start < stop {
        (stop - start - 1) / step + 1
    } else if step < 0 && start > stop {
        (start - stop - 1) / (-step) + 1
    } else {
        0
    };
    n.min(i64::MAX as i128) as i64
}

pub fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(b) => Some(*b as i64 as f64),
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        _ => None,
    }
}

pub fn as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(*b as i64),
        Value::Int(i) => Some(*i),
        _ => None,
    }
}

pub fn values_eq(a: &Value, b: &Value) -> bool {
    values_eq_d(a, b, 0)
}

fn values_eq_d(a: &Value, b: &Value, depth: u32) -> bool {
    // two distinct self-referencing containers (`a.append(a)`) would otherwise recurse forever
    if depth > 10_000 {
        return false;
    }
    let values_eq = |p: &Value, q: &Value| values_eq_d(p, q, depth + 1);
    match (a, b) {
        (Value::None, Value::None) => true,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Bytes(x), Value::Bytes(y)) => x == y,
        (Value::Tuple(x), Value::Tuple(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| values_eq(p, q))
        }
        (Value::List(x), Value::List(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let (x, y) = (x.borrow(), y.borrow());
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| values_eq(p, q))
        }
        (Value::Dict(x), Value::Dict(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let (x, y) = (x.borrow(), y.borrow());
            x.len() == y.len()
                && x.iter().all(|(k, v)| {
                    match hkey(k).ok().and_then(|h| y.get_k(&h).cloned()) {
                        Some(v2) => values_eq(v, &v2),
                        None => false,
                    }
                })
        }
        (Value::Set(x), Value::Set(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            x.len() == y.len()
                && x
                    .iter()
                    .all(|(k, _)| hkey(k).map(|h| y.contains_k(&h)).unwrap_or(false))
        }
        (Value::Range(a1, b1, c1), Value::Range(a2, b2, c2)) => (a1, b1, c1) == (a2, b2, c2),
        (Value::Func(x), Value::Func(y)) => Rc::ptr_eq(x, y),
        (Value::Class(x), Value::Class(y)) => Rc::ptr_eq(x, y),
        (Value::Instance(x), Value::Instance(y)) => Rc::ptr_eq(x, y),
        (Value::Native(x), Value::Native(y)) => Rc::ptr_eq(x, y),
        (Value::Module(x), Value::Module(y)) => Rc::ptr_eq(x, y),
        (Value::Builtin(x), Value::Builtin(y)) => x == y,
        (Value::NativeClass(x), Value::NativeClass(y)) => x == y,
        (Value::Bound(x), Value::Bound(y)) => x.1 == y.1 && values_eq(&x.0, &y.0),
        (Value::BoundFn(x), Value::BoundFn(y)) => Rc::ptr_eq(&x.1, &y.1) && values_eq(&x.0, &y.0),
        _ => match (a, b) {
            // int vs float: exact (2**53 + 1 != float(2**53 + 1))
            (Value::Float(x), Value::Float(y)) => x == y,
            (Value::Float(f), o) | (o, Value::Float(f)) => match as_i64(o) {
                Some(i) => *f == i as f64 && (!f.is_finite() || *f as i128 == i as i128),
                None => false,
            },
            _ => match (as_i64(a), as_i64(b)) {
                (Some(x), Some(y)) => x == y,
                _ => false,
            },
        },
    }
}

// ------------------------------------------------------------------ repr / str

pub fn float_repr(f: f64) -> String {
    if f.is_nan() {
        return "nan".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if f == 0.0 {
        return if f.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    let s = format!("{:e}", f);
    let (mant, exp) = s.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let neg = mant.starts_with('-');
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if (-4..16).contains(&exp) {
        if exp >= 0 {
            let e = exp as usize;
            if digits.len() <= e + 1 {
                out.push_str(&digits);
                for _ in 0..(e + 1 - digits.len()) {
                    out.push('0');
                }
                out.push_str(".0");
            } else {
                out.push_str(&digits[..e + 1]);
                out.push('.');
                out.push_str(&digits[e + 1..]);
            }
        } else {
            out.push_str("0.");
            for _ in 0..(-exp - 1) {
                out.push('0');
            }
            out.push_str(&digits);
        }
    } else {
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        let _ = write!(out, "e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs());
    }
    out
}

pub fn str_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

thread_local! {
    /// Containers whose repr is currently being built (to print `[...]` for self-references).
    static REPR_ACTIVE: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// Guard for `repr` of a container: `None` if the container is already being printed further up (a cycle,
/// e.g. `l.append(l)`), or if the nesting is so deep that recursing further could overflow the stack.
pub struct ReprGuard(());

impl ReprGuard {
    pub fn enter(ptr: usize) -> Option<ReprGuard> {
        REPR_ACTIVE.with(|a| {
            let mut a = a.borrow_mut();
            if a.len() >= 20_000 || a.contains(&ptr) {
                None
            } else {
                a.push(ptr);
                Some(ReprGuard(()))
            }
        })
    }
}

impl Drop for ReprGuard {
    fn drop(&mut self) {
        REPR_ACTIVE.with(|a| {
            a.borrow_mut().pop();
        });
    }
}

/// Address identifying a list / dict / set for `ReprGuard`, if `v` is one.
pub fn container_ptr(v: &Value) -> Option<usize> {
    match v {
        Value::List(l) => Some(Rc::as_ptr(l) as *const u8 as usize),
        Value::Dict(d) | Value::Set(d) => Some(Rc::as_ptr(d) as *const u8 as usize),
        _ => None,
    }
}

pub fn repr(v: &Value) -> String {
    let _guard = match container_ptr(v) {
        Some(p) => match ReprGuard::enter(p) {
            Some(g) => Some(g),
            None => {
                return match v {
                    Value::List(_) => "[...]".into(),
                    _ => "{...}".into(),
                }
            }
        },
        None => None,
    };
    match v {
        Value::Str(s) => str_repr(s),
        Value::Bytes(b) => {
            let mut out = String::from("b'");
            for &c in b.iter() {
                match c {
                    b'\\' => out.push_str("\\\\"),
                    b'\'' => out.push_str("\\'"),
                    b'\n' => out.push_str("\\n"),
                    b'\r' => out.push_str("\\r"),
                    b'\t' => out.push_str("\\t"),
                    0x20..=0x7e => out.push(c as char),
                    _ => {
                        let _ = write!(out, "\\x{:02x}", c);
                    }
                }
            }
            out.push('\'');
            out
        }
        Value::List(l) => {
            let items: Vec<String> = l.borrow().iter().map(repr).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Tuple(t) => {
            if t.len() == 1 {
                format!("({},)", repr(&t[0]))
            } else {
                let items: Vec<String> = t.iter().map(repr).collect();
                format!("({})", items.join(", "))
            }
        }
        Value::Dict(d) => {
            let items: Vec<String> = d
                .borrow()
                .iter()
                .map(|(k, v)| format!("{}: {}", repr(k), repr(v)))
                .collect();
            format!("{{{}}}", items.join(", "))
        }
        Value::Set(d) => {
            let d = d.borrow();
            if d.is_empty() {
                "set()".into()
            } else {
                let items: Vec<String> = d.iter().map(|(k, _)| repr(k)).collect();
                format!("{{{}}}", items.join(", "))
            }
        }
        Value::Range(a, b, c) => {
            if *c == 1 {
                format!("range({}, {})", a, b)
            } else {
                format!("range({}, {}, {})", a, b, c)
            }
        }
        Value::Instance(i) => {
            if i.class.is_exc {
                let args = match i.attrs.borrow().get("args") {
                    Some(Value::Tuple(t)) => t.iter().map(repr).collect::<Vec<_>>().join(", "),
                    _ => String::new(),
                };
                format!("{}({})", i.class.name, args)
            } else {
                format!("<__main__.{} object>", i.class.name)
            }
        }
        Value::Native(n) => crate::gpiozero::dev_repr(&n.dev.borrow()),
        _ => str_of(v),
    }
}

pub fn is_type_name(s: &str) -> bool {
    matches!(
        s,
        "int"
            | "float"
            | "str"
            | "bool"
            | "list"
            | "tuple"
            | "dict"
            | "set"
            | "bytes"
            | "range"
            | "type"
            | "object"
            | "NoneType"
            | "function"
            | "builtin_function_or_method"
            | "method"
            | "module"
            | "iterator"
            | "slice"
            | "frozenset"
    )
}

/// `str(v)` without user-defined `__str__`.
pub fn str_of(v: &Value) -> String {
    match v {
        Value::None => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => float_repr(*f),
        Value::Str(s) => s.to_string(),
        Value::Iter(_) => "<iterator object>".into(),
        Value::Func(f) => format!("<function {}>", f.def.name),
        Value::Builtin(n) => {
            if is_type_name(n) {
                format!("<class '{}'>", n)
            } else {
                format!("<built-in function {}>", n)
            }
        }
        Value::Bound(b) => format!("<bound method {} of {}>", b.1, repr(&b.0)),
        Value::BoundFn(b) => format!("<bound method {} of {}>", b.1.def.name, repr(&b.0)),
        Value::Class(c) => format!("<class '__main__.{}'>", c.name),
        Value::NativeClass(n) => format!("<class '{}'>", n),
        Value::Module(m) => format!("<module '{}'>", m.name),
        Value::Super(_) => "<super object>".into(),
        Value::Slice(s) => format!("slice({}, {}, {})", repr(&s.0), repr(&s.1), repr(&s.2)),
        Value::Instance(i) if i.class.is_exc => {
            let args = i.attrs.borrow().get("args").cloned();
            match args {
                Some(Value::Tuple(t)) => match t.len() {
                    0 => String::new(),
                    1 => str_of(&t[0]),
                    _ => repr(&Value::Tuple(t)),
                },
                _ => String::new(),
            }
        }
        other => repr(other),
    }
}
