//! The tree-walking evaluator: statements, expressions, calls, classes, exceptions, imports.
use crate::ast::*;
use crate::format::{format_value, FmtErr};
use crate::gpiozero::GzState;
use crate::hardware::Hardware;
use crate::rpigpio::RpiState;
use crate::sched::Sched;
use crate::value::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type CallArgs = (Vec<Value>, Vec<(Name, Value)>);

pub const FOREIGN_BASE: u32 = 1_000_000;

fn root_of(env: &Rc<Env>) -> Rc<Env> {
    let mut e = env.clone();
    while let Some(p) = e.parent.clone() {
        e = p;
    }
    e
}

pub const MAX_DEPTH: usize = 1000;

pub enum Flow {
    Normal,
    Break,
    Continue,
    Return(Value),
}

/// Built-in exception hierarchy: (name, bases)
const EXC_TABLE: &[(&str, &[&str])] = &[
    ("BaseException", &[]),
    ("Exception", &["BaseException"]),
    ("SystemExit", &["BaseException"]),
    ("KeyboardInterrupt", &["BaseException"]),
    ("GeneratorExit", &["BaseException"]),
    ("ArithmeticError", &["Exception"]),
    ("ZeroDivisionError", &["ArithmeticError"]),
    ("OverflowError", &["ArithmeticError"]),
    ("FloatingPointError", &["ArithmeticError"]),
    ("AssertionError", &["Exception"]),
    ("AttributeError", &["Exception"]),
    ("EOFError", &["Exception"]),
    ("ImportError", &["Exception"]),
    ("ModuleNotFoundError", &["ImportError"]),
    ("NotSupported", &["ImportError"]),
    ("LookupError", &["Exception"]),
    ("IndexError", &["LookupError"]),
    ("KeyError", &["LookupError"]),
    ("NameError", &["Exception"]),
    ("UnboundLocalError", &["NameError"]),
    ("OSError", &["Exception"]),
    ("FileNotFoundError", &["OSError"]),
    ("PermissionError", &["OSError"]),
    ("TimeoutError", &["OSError"]),
    ("RuntimeError", &["Exception"]),
    ("NotImplementedError", &["RuntimeError"]),
    ("RecursionError", &["RuntimeError"]),
    ("StopIteration", &["Exception"]),
    ("SyntaxError", &["Exception"]),
    ("IndentationError", &["SyntaxError"]),
    ("TypeError", &["Exception"]),
    ("ValueError", &["Exception"]),
    ("UnicodeError", &["ValueError"]),
    ("MemoryError", &["Exception"]),
    ("W1ThermSensorError", &["Exception"]),
    ("NoSensorFoundError", &["W1ThermSensorError"]),
    ("SensorNotReadyError", &["W1ThermSensorError"]),
    ("Warning", &["Exception"]),
    ("UserWarning", &["Warning"]),
    ("GPIOZeroError", &["Exception"]),
    ("GPIODeviceError", &["GPIOZeroError"]),
    ("GPIODeviceClosed", &["GPIODeviceError"]),
    ("GPIOPinInUse", &["GPIODeviceError"]),
    ("PinError", &["GPIOZeroError"]),
    ("PinInvalidPin", &["PinError", "ValueError"]),
    ("PinInvalidFunction", &["PinError", "ValueError"]),
    ("PinSetInput", &["PinError", "AttributeError"]),
    ("BadEventHandler", &["GPIOZeroError", "ValueError"]),
    ("OutputDeviceBadValue", &["GPIODeviceError", "ValueError"]),
    ("InputDeviceError", &["GPIODeviceError"]),
];

const BUILTIN_NAMES: &[&str] = &[
    "print",
    "len",
    "range",
    "int",
    "float",
    "str",
    "bool",
    "list",
    "tuple",
    "dict",
    "set",
    "frozenset",
    "abs",
    "min",
    "max",
    "sum",
    "round",
    "pow",
    "divmod",
    "sorted",
    "reversed",
    "enumerate",
    "zip",
    "map",
    "filter",
    "any",
    "all",
    "isinstance",
    "issubclass",
    "type",
    "repr",
    "chr",
    "ord",
    "hex",
    "bin",
    "oct",
    "format",
    "input",
    "open",
    "id",
    "hash",
    "getattr",
    "hasattr",
    "setattr",
    "callable",
    "iter",
    "next",
    "bytes",
    "object",
    "exit",
    "quit",
    "super",
    "vars",
    "dir",
    "globals",
    "locals",
    "bytearray",
    "slice",
    "complex",
    "memoryview",
    "property",
    "staticmethod",
    "classmethod",
];

pub struct Interp<'h> {
    pub hw: &'h mut dyn Hardware,
    pub globals: Rc<Env>,
    pub builtins: FastMap<Name, Value>,
    pub exc_classes: HashMap<String, Rc<Class>>,
    pub modules: HashMap<String, Rc<Module>>,
    pub filename: String,
    pub source_lines: Vec<String>,
    pub cur_line: u32,
    pub depth: usize,
    pub frames: Vec<Name>,
    pub ticks: u32,
    pub stop_raised: bool,
    pub sigint_handler: Option<Value>,
    pub sched: Sched,
    pub gz: GzState,
    pub rpi: RpiState,
    pub rng: u64,
    pub epoch0: f64,
    pub exc_stack: Vec<PyErr>,
    /// other .py files of the project: (module name, source), in line-offset order
    pub project_modules: Vec<(String, String)>,
    /// in-memory files (nothing touches the real disk)
    pub vfs: HashMap<String, String>,
}

thread_local! {
    /// `__class__`, inserted into every method call's locals (kept to avoid an allocation per call)
    static CLASS_NAME: Name = Rc::from("__class__");
}

fn intern(s: &str) -> Name {
    Rc::from(s)
}

impl<'h> Interp<'h> {
    pub fn new(hw: &'h mut dyn Hardware, source: &str, filename: &str) -> Interp<'h> {
        let globals = Env::new(None, None);
        let mut exc_classes: HashMap<String, Rc<Class>> = HashMap::new();
        for (name, bases) in EXC_TABLE {
            let bs: Vec<Rc<Class>> = bases.iter().map(|b| exc_classes[*b].clone()).collect();
            let c = Rc::new(Class {
                name: intern(name),
                bases: bs,
                attrs: RefCell::new(HashMap::new()),
                is_exc: true,
            });
            exc_classes.insert(name.to_string(), c);
        }
        let mut builtins: FastMap<Name, Value> = FastMap::default();
        for n in BUILTIN_NAMES {
            builtins.insert(intern(n), Value::Builtin(intern(n)));
        }
        for (n, c) in &exc_classes {
            builtins.insert(intern(n), Value::Class(c.clone()));
        }
        for alias in ["IOError", "EnvironmentError"] {
            builtins.insert(intern(alias), Value::Class(exc_classes["OSError"].clone()));
        }
        builtins.insert(intern("__name__"), Value::Str(intern("__main__")));
        builtins.insert(intern("Ellipsis"), Value::None);
        builtins.insert(intern("NotImplemented"), Value::None);
        #[cfg(not(target_arch = "wasm32"))]
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(1.7e9);
        #[cfg(target_arch = "wasm32")]
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(1.7e9);
        let seed = (now * 1e6) as u64 ^ 0x9E37_79B9_7F4A_7C15;
        globals
            .vars
            .borrow_mut()
            .insert(intern("__name__"), Value::Str(intern("__main__")));
        Interp {
            hw,
            globals,
            builtins,
            exc_classes,
            modules: HashMap::new(),
            filename: filename.to_string(),
            source_lines: crate::lexer::source_lines(source),
            cur_line: 0,
            depth: 0,
            frames: vec![intern("<module>")],
            ticks: 0,
            stop_raised: false,
            sigint_handler: None,
            sched: Sched::default(),
            gz: GzState::default(),
            rpi: RpiState::default(),
            rng: seed | 1,
            epoch0: now,
            exc_stack: Vec::new(),
            project_modules: Vec::new(),
            vfs: HashMap::new(),
        }
    }

    // ------------------------------------------------------------ stop / time

    /// `hw.advance`, then (cooperative build only) a direct call that lets the embedder suspend the program.
    /// It must be a direct call: the embedder's suspend mechanism cannot follow calls through `dyn Hardware`.
    #[inline]
    pub(crate) fn pause(&mut self, dt: f64) -> bool {
        let go = self.hw.advance(dt);
        #[cfg(feature = "cooperative")]
        // SAFETY: defined by the embedding crate whenever the `cooperative` feature is on; takes no arguments.
        unsafe { minipy_yield() };
        go
    }

    pub fn check_stop(&mut self) -> R<()> {
        if self.hw.stopped() {
            return self.raise_stop();
        }
        Ok(())
    }

    pub fn raise_stop(&mut self) -> R<()> {
        if self.stop_raised {
            return Err(Exc::Stop);
        }
        self.stop_raised = true;
        if let Some(h) = self.sigint_handler.clone() {
            self.call_value(&h, vec![Value::Int(2), Value::None], vec![])?;
            return Err(Exc::Stop);
        }
        err("KeyboardInterrupt", "")
    }

    /// Called at loop back-edges.
    #[inline]
    pub fn tick(&mut self) -> R<()> {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks & 0xff == 0 {
            self.check_stop()?;
            if self.ticks & 0xfff == 0 {
                // a busy loop with no sleep: let simulated time pass so the world keeps moving
                self.service()?;
                if !self.pause(0.001) {
                    return self.raise_stop();
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ names

    fn lookup(&mut self, env: &Rc<Env>, name: &Name) -> R<Value> {
        let mut e: &Rc<Env> = env;
        let mut first = true;
        let walked_to_root = loop {
            if let Some(v) = e.vars.borrow().get(name) {
                return Ok(v.clone());
            }
            if let Some(def) = &e.def {
                if !def.globals.is_empty() && def.globals.contains(name) {
                    break false;
                }
                if first && def.locals.contains(name) {
                    return err(
                        "UnboundLocalError",
                        format!("cannot access local variable '{}' where it is not associated with a value", name),
                    );
                }
            }
            first = false;
            match &e.parent {
                Some(p) => e = p,
                None => break true,
            }
        };
        // (the root was already searched if the walk reached it)
        if !walked_to_root {
            if let Some(v) = root_of(env).vars.borrow().get(name) {
                return Ok(v.clone());
            }
        }
        if let Some(v) = self.builtins.get(name) {
            return Ok(v.clone());
        }
        let mut e = PyErr::new("NameError", format!("name '{}' is not defined", name));
        let cands = self.name_candidates(env);
        e.hint = crate::suggest::suggest(name, &cands);
        Err(Exc::Raise(Box::new(e)))
    }

    fn name_candidates(&self, env: &Rc<Env>) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        let mut e = Some(env);
        while let Some(en) = e {
            v.extend(en.vars.borrow().keys().map(|k| k.to_string()));
            e = en.parent.as_ref();
        }
        v.extend(self.globals.vars.borrow().keys().map(|k| k.to_string()));
        v.extend(self.builtins.keys().map(|k| k.to_string()));
        v
    }

    pub fn assign_name(&mut self, env: &Rc<Env>, name: &Name, value: Value) {
        if let Some(def) = &env.def {
            if !def.globals.is_empty() && def.globals.contains(name) {
                root_of(env).vars.borrow_mut().insert(name.clone(), value);
                return;
            }
            if !def.nonlocals.is_empty() && def.nonlocals.contains(name) {
                let mut e = env.parent.as_ref();
                while let Some(en) = e {
                    if en.vars.borrow().contains_key(name) {
                        en.vars.borrow_mut().insert(name.clone(), value);
                        return;
                    }
                    e = en.parent.as_ref();
                }
            }
        }
        let mut vars = env.vars.borrow_mut();
        match vars.get_mut(name) {
            Some(slot) => {
                let old = std::mem::replace(slot, value);
                drop(vars);
                drop_deep(old);
            }
            None => {
                vars.insert(name.clone(), value);
            }
        }
    }

    // ------------------------------------------------------------ errors

    /// Convert a raised error to a Python exception object for `except ... as e`.
    pub fn exc_value(&mut self, e: &PyErr) -> Value {
        if let Some(v) = &e.value {
            return v.clone();
        }
        let class = self
            .exc_classes
            .get(&*e.kind)
            .cloned()
            .unwrap_or_else(|| self.exc_classes["Exception"].clone());
        let mut attrs = HashMap::new();
        let args = if e.msg.is_empty() {
            vec![]
        } else {
            vec![new_str(&e.msg)]
        };
        attrs.insert(intern("args"), new_tuple(args));
        attrs.insert(intern("__cause__"), Value::None);
        Value::Instance(Rc::new(Instance {
            class,
            attrs: RefCell::new(attrs),
        }))
    }

    fn exc_class_of(&self, e: &PyErr) -> Rc<Class> {
        if let Some(Value::Instance(i)) = &e.value {
            return i.class.clone();
        }
        self.exc_classes
            .get(&*e.kind)
            .cloned()
            .unwrap_or_else(|| self.exc_classes["Exception"].clone())
    }

    fn exc_matches(&mut self, e: &PyErr, ty: &Value) -> R<bool> {
        match ty {
            Value::Class(c) => Ok(self.exc_class_of(e).is_subclass_of(c)),
            Value::Tuple(t) => {
                for x in t.iter() {
                    if self.exc_matches(e, x)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => err(
                "TypeError",
                "catching classes that do not inherit from BaseException is not allowed",
            ),
        }
    }

    fn do_raise(&mut self, v: Value) -> Exc {
        let inst = match &v {
            Value::Class(c) if c.is_subclass_named("BaseException") => {
                match self.instantiate(c, vec![], vec![]) {
                    Ok(i) => i,
                    Err(e) => return e,
                }
            }
            Value::Instance(i) if i.class.is_subclass_named("BaseException") => v.clone(),
            _ => return mk_err("TypeError", "exceptions must derive from BaseException"),
        };
        let (kind, msg) = match &inst {
            Value::Instance(i) => (i.class.name.clone(), self.to_str(&inst).unwrap_or_default()),
            _ => unreachable!(),
        };
        let mut pe = PyErr::new(&kind, msg);
        pe.value = Some(inst);
        Exc::Raise(Box::new(pe))
    }

    // ------------------------------------------------------------ statements

    pub fn exec_block(&mut self, body: &[Stmt], env: &Rc<Env>) -> R<Flow> {
        for s in body {
            match self.exec_stmt(s, env)? {
                Flow::Normal => {}
                f => return Ok(f),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_stmt(&mut self, s: &Stmt, env: &Rc<Env>) -> R<Flow> {
        self.cur_line = s.line;
        if s.line < FOREIGN_BASE {
            self.hw.trace_line(s.line);
        }
        match self.exec_kind(s, env) {
            Err(Exc::Raise(mut e)) => {
                if e.rec_depth != self.depth {
                    e.rec_depth = self.depth;
                    if e.line == 0 {
                        e.line = s.line;
                    }
                    let fname = self
                        .frames
                        .last()
                        .cloned()
                        .unwrap_or_else(|| intern("<module>"));
                    e.trace.push((s.line, fname));
                }
                Err(Exc::Raise(e))
            }
            r => r,
        }
    }

    fn exec_kind(&mut self, s: &Stmt, env: &Rc<Env>) -> R<Flow> {
        match &s.kind {
            StmtKind::Expr(e) => {
                self.eval(e, env)?;
            }
            StmtKind::Assign(targets, value) => {
                let v = self.eval(value, env)?;
                if targets.len() == 1 {
                    self.assign_target(&targets[0], v, env)?;
                } else {
                    for t in targets {
                        self.assign_target(t, v.clone(), env)?;
                    }
                }
            }
            StmtKind::AugAssign(target, op, value) => {
                self.exec_augassign(target, *op, value, env)?
            }
            StmtKind::If(branches, orelse) => {
                for (cond, body) in branches {
                    let c = self.eval(cond, env)?;
                    if self.truthy_v(&c)? {
                        return self.exec_block(body, env);
                    }
                }
                return self.exec_block(orelse, env);
            }
            StmtKind::While(cond, body, orelse) => {
                let mut broke = false;
                loop {
                    self.tick()?;
                    let c = self.eval(cond, env)?;
                    if !self.truthy_v(&c)? {
                        break;
                    }
                    match self.exec_block(body, env)? {
                        Flow::Break => {
                            broke = true;
                            break;
                        }
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
                if !broke {
                    return self.exec_block(orelse, env);
                }
            }
            StmtKind::For(target, iter, body, orelse) => {
                let itv = self.eval(iter, env)?;
                let it = self.get_iter(&itv)?;
                let mut broke = false;
                loop {
                    let item = it.borrow_mut().next_item();
                    let item = match item {
                        Some(v) => v,
                        None => break,
                    };
                    self.tick()?;
                    self.assign_target(target, item, env)?;
                    match self.exec_block(body, env)? {
                        Flow::Break => {
                            broke = true;
                            break;
                        }
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
                if !broke {
                    return self.exec_block(orelse, env);
                }
            }
            StmtKind::FuncDef(def) => {
                let f = self.make_function(def, env)?;
                self.assign_name(env, &def.name, f);
            }
            StmtKind::ClassDef(name, bases, body) => self.exec_classdef(name, bases, body, env)?,
            StmtKind::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(e, env)?,
                    None => Value::None,
                };
                return Ok(Flow::Return(v));
            }
            StmtKind::Break => return Ok(Flow::Break),
            StmtKind::Continue => return Ok(Flow::Continue),
            StmtKind::Pass => {}
            StmtKind::Global(_) | StmtKind::Nonlocal(_) => {}
            StmtKind::Import(items) => {
                for (dotted, alias) in items {
                    let m = self.get_module(dotted)?;
                    match alias {
                        Some(a) => self.assign_name(env, a, Value::Module(m)),
                        None => {
                            let top = dotted.split('.').next().unwrap_or(dotted);
                            let tm = if top == dotted {
                                m
                            } else {
                                self.get_module(top)?
                            };
                            self.assign_name(env, &intern(top), Value::Module(tm));
                        }
                    }
                }
            }
            StmtKind::FromImport(module, names) => self.exec_from_import(module, names, env)?,
            StmtKind::Try(body, handlers, orelse, finalbody) => {
                return self.exec_try(body, handlers, orelse, finalbody, env)
            }
            StmtKind::With(items, body) => return self.exec_with(items, body, env),
            StmtKind::Raise(e, cause) => match e {
                Some(e) => {
                    let v = self.eval(e, env)?;
                    let cause = match cause {
                        Some(c) => Some(self.eval(c, env)?),
                        None => None,
                    };
                    let exc = self.do_raise(v);
                    if let (Some(c), Exc::Raise(pe)) = (cause, &exc) {
                        if let Some(Value::Instance(i)) = &pe.value {
                            let c = match &c {
                                Value::Class(cc) if cc.is_exc => self.instantiate(cc, vec![], vec![])?,
                                _ => c,
                            };
                            i.attrs.borrow_mut().insert(intern("__cause__"), c);
                        }
                    }
                    return Err(exc);
                }
                None => match self.exc_stack.last().cloned() {
                    Some(mut pe) => {
                        pe.rec_depth = usize::MAX;
                        return Err(Exc::Raise(Box::new(pe)));
                    }
                    None => return err("RuntimeError", "No active exception to reraise"),
                },
            },
            StmtKind::Assert(cond, msg) => {
                let c = self.eval(cond, env)?;
                if !self.truthy_v(&c)? {
                    let m = match msg {
                        Some(m) => {
                            let v = self.eval(m, env)?;
                            self.to_str(&v)?
                        }
                        None => String::new(),
                    };
                    return err("AssertionError", m);
                }
            }
            StmtKind::Del(targets) => {
                for t in targets {
                    self.exec_del(t, env)?;
                }
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_del(&mut self, t: &Expr, env: &Rc<Env>) -> R<()> {
        match t {
            Expr::Name(n) => {
                let removed = env.vars.borrow_mut().remove(n).is_some()
                    || self.globals.vars.borrow_mut().remove(n).is_some();
                if !removed {
                    return err("NameError", format!("name '{}' is not defined", n));
                }
                Ok(())
            }
            Expr::Subscript(o, i) => {
                let ov = self.eval(o, env)?;
                let iv = self.eval(i, env)?;
                self.del_item(&ov, &iv)
            }
            Expr::Attr(o, n) => {
                let ov = self.eval(o, env)?;
                if let Value::Instance(inst) = &ov {
                    if inst.attrs.borrow_mut().remove(n).is_some() {
                        return Ok(());
                    }
                }
                err(
                    "AttributeError",
                    format!("'{}' object has no attribute '{}'", type_name(&ov), n),
                )
            }
            Expr::Tuple(items) | Expr::List(items) => {
                for i in items {
                    self.exec_del(i, env)?;
                }
                Ok(())
            }
            _ => err("SyntaxError", "cannot delete expression"),
        }
    }

    fn exec_augassign(&mut self, target: &Expr, op: BinOp, value: &Expr, env: &Rc<Env>) -> R<()> {
        match target {
            Expr::Name(n) => {
                let cur = self.lookup(env, n)?;
                let rhs = self.eval(value, env)?;
                let new = self.aug_op(op, cur, rhs)?;
                self.assign_name(env, n, new);
            }
            Expr::Attr(o, n) => {
                let ov = self.eval(o, env)?;
                let cur = self.get_attr(&ov, n)?;
                let rhs = self.eval(value, env)?;
                let new = self.aug_op(op, cur, rhs)?;
                self.set_attr(&ov, n, new)?;
            }
            Expr::Subscript(o, i) => {
                let ov = self.eval(o, env)?;
                let iv = self.eval(i, env)?;
                let cur = self.get_item(&ov, &iv)?;
                let rhs = self.eval(value, env)?;
                let new = self.aug_op(op, cur, rhs)?;
                self.set_item(&ov, iv, new)?;
            }
            _ => return err("SyntaxError", "illegal expression for augmented assignment"),
        }
        Ok(())
    }

    fn aug_op(&mut self, op: BinOp, cur: Value, rhs: Value) -> R<Value> {
        if op == BinOp::Add {
            if let Value::List(l) = &cur {
                let items = self.to_vec(&rhs)?;
                crate::ops::check_items(l.borrow().len() + items.len())?;
                l.borrow_mut().extend(items);
                return Ok(cur);
            }
        }
        self.binop(op, cur, rhs)
    }

    pub fn assign_target(&mut self, t: &Expr, v: Value, env: &Rc<Env>) -> R<()> {
        match t {
            Expr::Name(n) => {
                self.assign_name(env, n, v);
                Ok(())
            }
            Expr::Attr(o, n) => {
                let ov = self.eval(o, env)?;
                self.set_attr(&ov, n, v)
            }
            Expr::Subscript(o, i) => {
                let ov = self.eval(o, env)?;
                let iv = self.eval(i, env)?;
                self.set_item(&ov, iv, v)
            }
            Expr::Tuple(items) | Expr::List(items) => {
                let vals = match &v {
                    Value::Tuple(t) => t.to_vec(),
                    Value::List(l) => l.borrow().clone(),
                    other => self.to_vec(other).map_err(|e| match e {
                        Exc::Raise(pe) if &*pe.kind == "TypeError" => mk_err(
                            "TypeError",
                            format!("cannot unpack non-iterable {} object", type_name(other)),
                        ),
                        e => e,
                    })?,
                };
                let star = items.iter().position(|i| matches!(i, Expr::Starred(_)));
                match star {
                    None => {
                        if vals.len() != items.len() {
                            return err(
                                "ValueError",
                                if vals.len() > items.len() {
                                    format!("too many values to unpack (expected {})", items.len())
                                } else {
                                    format!(
                                        "not enough values to unpack (expected {}, got {})",
                                        items.len(),
                                        vals.len()
                                    )
                                },
                            );
                        }
                        for (it, val) in items.iter().zip(vals) {
                            self.assign_target(it, val, env)?;
                        }
                    }
                    Some(si) => {
                        let after = items.len() - si - 1;
                        if vals.len() < si + after {
                            return err(
                                "ValueError",
                                format!(
                                    "not enough values to unpack (expected at least {}, got {})",
                                    si + after,
                                    vals.len()
                                ),
                            );
                        }
                        let mid_end = vals.len() - after;
                        for (k, it) in items.iter().enumerate() {
                            if k < si {
                                self.assign_target(it, vals[k].clone(), env)?;
                            } else if k == si {
                                if let Expr::Starred(inner) = it {
                                    self.assign_target(
                                        inner,
                                        new_list(vals[si..mid_end].to_vec()),
                                        env,
                                    )?;
                                }
                            } else {
                                self.assign_target(it, vals[mid_end + (k - si - 1)].clone(), env)?;
                            }
                        }
                    }
                }
                Ok(())
            }
            Expr::Starred(_) => err(
                "SyntaxError",
                "starred assignment target must be in a list or tuple",
            ),
            _ => err("SyntaxError", "cannot assign to expression"),
        }
    }

    fn exec_try(
        &mut self,
        body: &[Stmt],
        handlers: &[Handler],
        orelse: &[Stmt],
        finalbody: &[Stmt],
        env: &Rc<Env>,
    ) -> R<Flow> {
        let depth = self.depth;
        let nframes = self.frames.len();
        let mut result = self.exec_block(body, env);
        match result {
            Err(Exc::Raise(e)) => {
                self.depth = depth;
                self.frames.truncate(nframes);
                let mut chosen: Option<&Handler> = None;
                for h in handlers {
                    let m = match &h.ty {
                        None => true,
                        Some(te) => {
                            let tv = self.eval(te, env)?;
                            self.exc_matches(&e, &tv)?
                        }
                    };
                    if m {
                        chosen = Some(h);
                        break;
                    }
                }
                match chosen {
                    Some(h) => {
                        if let Some(n) = &h.name {
                            let ev = self.exc_value(&e);
                            self.assign_name(env, n, ev);
                        }
                        let mut stored = (*e).clone();
                        stored.rec_depth = usize::MAX;
                        self.exc_stack.push(stored);
                        result = self.exec_block(&h.body, env);
                        self.exc_stack.pop();
                    }
                    None => result = Err(Exc::Raise(e)),
                }
            }
            Ok(Flow::Normal) if !orelse.is_empty() => {
                result = self.exec_block(orelse, env);
            }
            other => result = other,
        }
        if !finalbody.is_empty() && !matches!(result, Err(Exc::Stop)) {
            self.depth = depth;
            let saved = self.cur_line;
            let fr = self.exec_block(finalbody, env)?;
            self.cur_line = saved;
            if !matches!(fr, Flow::Normal) {
                return Ok(fr);
            }
        }
        result
    }

    fn exec_with(
        &mut self,
        items: &[(Expr, Option<Expr>)],
        body: &[Stmt],
        env: &Rc<Env>,
    ) -> R<Flow> {
        if items.is_empty() {
            return self.exec_block(body, env);
        }
        let (ctx_e, target) = &items[0];
        let ctx = self.eval(ctx_e, env)?;
        let entered = match &ctx {
            Value::Instance(_) => self.call_attr(&ctx, &intern("__enter__"), vec![], vec![])?,
            Value::Native(_) => ctx.clone(),
            _ => {
                return err(
                    "AttributeError",
                    format!(
                        "'{}' object does not support the context manager protocol",
                        type_name(&ctx)
                    ),
                )
            }
        };
        if let Some(t) = target {
            self.assign_target(t, entered, env)?;
        }
        let r = self.exec_with(&items[1..], body, env);
        match (&ctx, r) {
            (Value::Instance(_), Ok(f)) => {
                self.call_attr(
                    &ctx,
                    &intern("__exit__"),
                    vec![Value::None, Value::None, Value::None],
                    vec![],
                )?;
                Ok(f)
            }
            (Value::Instance(_), Err(Exc::Raise(e))) => {
                let ev = self.exc_value(&e);
                let cls = match &ev {
                    Value::Instance(i) => Value::Class(i.class.clone()),
                    _ => Value::None,
                };
                let swallow = self.call_attr(
                    &ctx,
                    &intern("__exit__"),
                    vec![cls, ev, Value::None],
                    vec![],
                )?;
                if truthy(&swallow) {
                    Ok(Flow::Normal)
                } else {
                    Err(Exc::Raise(e))
                }
            }
            (Value::Native(_), r) => {
                if !matches!(r, Err(Exc::Stop)) {
                    self.call_attr(&ctx, &intern("close"), vec![], vec![])?;
                }
                r
            }
            (_, r) => r,
        }
    }

    pub fn make_function(&mut self, def: &Rc<FuncDef>, env: &Rc<Env>) -> R<Value> {
        let mut defaults = Vec::with_capacity(def.params.len() + def.kwonly.len());
        for p in def.params.iter().chain(def.kwonly.iter()) {
            defaults.push(match &p.default {
                Some(e) => Some(self.eval(e, env)?),
                None => None,
            });
        }
        let closure = if env.is_class {
            env.parent.clone()
        } else {
            Some(env.clone())
        };
        Ok(Value::Func(Rc::new(Function {
            def: def.clone(),
            closure,
            defaults,
            class: RefCell::new(None),
        })))
    }

    fn exec_classdef(
        &mut self,
        name: &Name,
        bases: &[Expr],
        body: &[Stmt],
        env: &Rc<Env>,
    ) -> R<()> {
        let mut bs = Vec::new();
        for b in bases {
            match self.eval(b, env)? {
                Value::Class(c) => bs.push(c),
                Value::Builtin(n) if &*n == "object" => {}
                Value::NativeClass(n) => {
                    return Err(mk_err(
                        "NotSupported",
                        format!("Subclassing '{}' is not supported in this simulator yet", n),
                    ))
                }
                _ => return err("TypeError", "bases must be types"),
            }
        }
        let is_exc = bs.iter().any(|b| b.is_exc);
        let cenv = Env::new_class(Some(env.clone()));
        self.frames.push(name.clone());
        let r = self.exec_block(body, &cenv);
        self.frames.pop();
        r?;
        let attrs: HashMap<Name, Value> = cenv
            .vars
            .borrow()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let class = Rc::new(Class {
            name: name.clone(),
            bases: bs,
            attrs: RefCell::new(attrs),
            is_exc,
        });
        for v in class.attrs.borrow().values() {
            if let Value::Func(f) = v {
                *f.class.borrow_mut() = Some(class.clone());
            }
        }
        self.assign_name(env, name, Value::Class(class));
        Ok(())
    }

    fn exec_from_import(
        &mut self,
        module: &str,
        names: &[(Name, Option<Name>)],
        env: &Rc<Env>,
    ) -> R<()> {
        let m = self.get_module(module)?;
        for (n, alias) in names {
            if &**n == "*" {
                let items: Vec<(Name, Value)> = m
                    .attrs
                    .borrow()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                for (k, v) in items {
                    if !k.starts_with('_') {
                        self.assign_name(env, &k, v);
                    }
                }
                continue;
            }
            let v = m.attrs.borrow().get(n).cloned();
            let v = match v {
                Some(v) => v,
                None => {
                    // maybe a submodule
                    match self.get_module(&format!("{}.{}", module, n)) {
                        Ok(sm) => Value::Module(sm),
                        Err(_) => return Err(self.import_name_error(module, n)),
                    }
                }
            };
            self.assign_name(env, alias.as_ref().unwrap_or(n), v);
        }
        Ok(())
    }

    fn import_name_error(&self, module: &str, n: &str) -> Exc {
        if module == "gpiozero" && crate::gpiozero::UNSUPPORTED_NAMES.contains(&n) {
            return mk_err(
                "NotSupported",
                format!(
                    "'{}' from gpiozero is not simulated in this Rust build yet",
                    n
                ),
            );
        }
        mk_err(
            "ImportError",
            format!("cannot import name '{}' from '{}'", n, module),
        )
    }

    // ------------------------------------------------------------ expressions

    pub fn truthy_v(&mut self, v: &Value) -> R<bool> {
        if let Value::Instance(i) = v {
            if let Some(Value::Func(_)) = i.class.find_attr("__bool__") {
                let r = self.call_attr(v, &intern("__bool__"), vec![], vec![])?;
                return Ok(truthy(&r));
            }
            if let Some(Value::Func(_)) = i.class.find_attr("__len__") {
                let r = self.call_attr(v, &intern("__len__"), vec![], vec![])?;
                return Ok(truthy(&r));
            }
        }
        Ok(truthy(v))
    }

    pub fn eval(&mut self, e: &Expr, env: &Rc<Env>) -> R<Value> {
        match e {
            Expr::Const(v) => Ok(v.clone()),
            Expr::Name(n) => self.lookup(env, n),
            Expr::Bin(op, l, r) => {
                let a = self.eval(l, env)?;
                let b = self.eval(r, env)?;
                self.binop(*op, a, b)
            }
            Expr::Compare(first, rest) => {
                let mut left = self.eval(first, env)?;
                for (i, (op, re)) in rest.iter().enumerate() {
                    let right = self.eval(re, env)?;
                    let ok = self.compare_op(*op, &left, &right)?;
                    if !ok {
                        return Ok(Value::Bool(false));
                    }
                    if i + 1 < rest.len() {
                        left = right;
                    }
                }
                Ok(Value::Bool(true))
            }
            Expr::And(l, r) => {
                let a = self.eval(l, env)?;
                if !self.truthy_v(&a)? {
                    return Ok(a);
                }
                self.eval(r, env)
            }
            Expr::Or(l, r) => {
                let a = self.eval(l, env)?;
                if self.truthy_v(&a)? {
                    return Ok(a);
                }
                self.eval(r, env)
            }
            Expr::Unary(op, x) => {
                let v = self.eval(x, env)?;
                self.unary(*op, v)
            }
            Expr::Call(f, args) => self.eval_call(f, args, env),
            Expr::Attr(o, n) => {
                let ov = self.eval(o, env)?;
                self.get_attr(&ov, n)
            }
            Expr::Subscript(o, i) => {
                let ov = self.eval(o, env)?;
                let iv = self.eval(i, env)?;
                self.get_item(&ov, &iv)
            }
            Expr::IfExp(c, a, b) => {
                let cv = self.eval(c, env)?;
                if self.truthy_v(&cv)? {
                    self.eval(a, env)
                } else {
                    self.eval(b, env)
                }
            }
            Expr::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items {
                    if let Expr::Starred(inner) = i {
                        let v = self.eval(inner, env)?;
                        out.extend(self.to_vec(&v)?);
                    } else {
                        out.push(self.eval(i, env)?);
                    }
                }
                Ok(new_list(out))
            }
            Expr::Tuple(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items {
                    if let Expr::Starred(inner) = i {
                        let v = self.eval(inner, env)?;
                        out.extend(self.to_vec(&v)?);
                    } else {
                        out.push(self.eval(i, env)?);
                    }
                }
                Ok(new_tuple(out))
            }
            Expr::Set(items) => {
                let mut d = Dict::new();
                for i in items {
                    let v = self.eval(i, env)?;
                    let hk = self.hk(&v)?;
                    d.insert_k(hk, v, Value::None);
                }
                Ok(Value::Set(Rc::new(RefCell::new(d))))
            }
            Expr::Dict(items) => {
                let mut d = Dict::new();
                for (k, v) in items {
                    match k {
                        Some(k) => {
                            let kv = self.eval(k, env)?;
                            let vv = self.eval(v, env)?;
                            let hk = self.hk(&kv)?;
                            d.insert_k(hk, kv, vv);
                        }
                        None => {
                            let m = self.eval(v, env)?;
                            match &m {
                                Value::Dict(src) => {
                                    for (k, v) in src.borrow().iter() {
                                        let hk = self.hk(k)?;
                                        d.insert_k(hk, k.clone(), v.clone());
                                    }
                                }
                                other => {
                                    return err(
                                        "TypeError",
                                        format!("'{}' object is not a mapping", type_name(other)),
                                    )
                                }
                            }
                        }
                    }
                }
                Ok(Value::Dict(Rc::new(RefCell::new(d))))
            }
            Expr::FString(parts) => {
                let s = self.eval_fparts(parts, env)?;
                crate::ops::check_str_len(s.len())?;
                Ok(new_string(s))
            }
            Expr::Lambda(def) => self.make_function(def, env),
            Expr::Comp(c) => self.eval_comp(c, env),
            Expr::Slice(a, b, c) => {
                let mut ev = |x: &Option<Box<Expr>>| -> R<Value> {
                    match x {
                        Some(e) => self.eval(e, env),
                        None => Ok(Value::None),
                    }
                };
                let (a, b, c) = (ev(a)?, ev(b)?, ev(c)?);
                Ok(Value::Slice(Rc::new((a, b, c))))
            }
            Expr::Starred(_) => err("SyntaxError", "can't use starred expression here"),
        }
    }

    pub fn hk(&mut self, v: &Value) -> R<HKey> {
        hkey(v).map_err(|t| mk_err("TypeError", format!("unhashable type: '{}'", t)))
    }

    fn eval_fparts(&mut self, parts: &[FPart], env: &Rc<Env>) -> R<String> {
        let mut out = String::new();
        for p in parts {
            match p {
                FPart::Lit(s) => out.push_str(s),
                FPart::Expr(e, conv, spec) => {
                    let v = self.eval(e, env)?;
                    let v = match conv {
                        Some('r') | Some('a') => new_string(self.to_repr(&v)?),
                        Some('s') => new_string(self.to_str(&v)?),
                        _ => v,
                    };
                    let spec_s = if spec.is_empty() {
                        String::new()
                    } else {
                        self.eval_fparts(spec, env)?
                    };
                    let s = self.format_val(&v, &spec_s)?;
                    out.push_str(&s);
                }
            }
        }
        Ok(out)
    }

    pub fn format_val(&mut self, v: &Value, spec: &str) -> R<String> {
        if let Value::Instance(_) = v {
            if let Some(Value::Func(_)) = match v {
                Value::Instance(i) => i.class.find_attr("__format__"),
                _ => None,
            } {
                let r = self.call_attr(v, &intern("__format__"), vec![new_str(spec)], vec![])?;
                return self.to_str(&r);
            }
        }
        let pre = if spec.is_empty() || !matches!(v, Value::Instance(_) | Value::Native(_)) {
            None
        } else {
            Some(self.to_str(v)?)
        };
        let mut strf = |x: &Value| -> Result<String, FmtErr> {
            match &pre {
                Some(s) => Ok(s.clone()),
                None => Ok(str_of(x)),
            }
        };
        let r = if spec.is_empty() {
            Ok(self.to_str(v)?)
        } else {
            format_value(v, spec, &mut strf)
        };
        r.map_err(|(k, m)| mk_err(k, m))
    }

    pub fn to_str(&mut self, v: &Value) -> R<String> {
        match v {
            Value::Str(s) => Ok(s.to_string()),
            Value::Instance(i) => {
                if let Some(Value::Func(_)) = i.class.find_attr("__str__") {
                    let r = self.call_attr(v, &intern("__str__"), vec![], vec![])?;
                    return match r {
                        Value::Str(s) => Ok(s.to_string()),
                        _ => err("TypeError", "__str__ returned non-string"),
                    };
                }
                if let Some(Value::Func(_)) = i.class.find_attr("__repr__") {
                    return self.to_repr(v);
                }
                Ok(str_of(v))
            }
            Value::List(_) | Value::Tuple(_) | Value::Dict(_) | Value::Set(_) => self.to_repr(v),
            _ => Ok(str_of(v)),
        }
    }

    pub fn to_repr(&mut self, v: &Value) -> R<String> {
        match v {
            Value::Instance(i) => {
                if let Some(Value::Func(_)) = i.class.find_attr("__repr__") {
                    let r = self.call_attr(v, &intern("__repr__"), vec![], vec![])?;
                    return match r {
                        Value::Str(s) => Ok(s.to_string()),
                        _ => err("TypeError", "__repr__ returned non-string"),
                    };
                }
                Ok(repr(v))
            }
            Value::List(_) | Value::Dict(_) | Value::Set(_) => {
                let p = container_ptr(v).unwrap_or(0);
                let Some(_guard) = ReprGuard::enter(p) else {
                    return Ok(if matches!(v, Value::List(_)) { "[...]".into() } else { "{...}".into() });
                };
                self.to_repr_container(v)
            }
            Value::Tuple(t) => {
                let mut parts = Vec::with_capacity(t.len());
                for x in t.iter() {
                    parts.push(self.to_repr(x)?);
                }
                if parts.len() == 1 {
                    Ok(format!("({},)", parts[0]))
                } else {
                    Ok(format!("({})", parts.join(", ")))
                }
            }
            _ => Ok(repr(v)),
        }
    }

    fn to_repr_container(&mut self, v: &Value) -> R<String> {
        match v {
            Value::List(l) => {
                let items = l.borrow().clone();
                let mut parts = Vec::with_capacity(items.len());
                for x in &items {
                    parts.push(self.to_repr(x)?);
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            Value::Dict(d) => {
                let items = d.borrow().entries_vec();
                let mut parts = Vec::with_capacity(items.len());
                for (k, x) in &items {
                    parts.push(format!("{}: {}", self.to_repr(k)?, self.to_repr(x)?));
                }
                Ok(format!("{{{}}}", parts.join(", ")))
            }
            Value::Set(d) => {
                let items: Vec<Value> = d.borrow().iter().map(|(k, _)| k.clone()).collect();
                if items.is_empty() {
                    return Ok("set()".into());
                }
                let mut parts = Vec::with_capacity(items.len());
                for k in &items {
                    parts.push(self.to_repr(k)?);
                }
                Ok(format!("{{{}}}", parts.join(", ")))
            }
            _ => Ok(String::new()),
        }
    }

    fn eval_comp(&mut self, c: &Comp, env: &Rc<Env>) -> R<Value> {
        let cenv = Env::new(Some(env.clone()), None);
        let mut out = match c.kind {
            CompKind::List | CompKind::Gen => CompOut::List(Vec::new()),
            CompKind::Dict => CompOut::Dict(Dict::new()),
            CompKind::Set => CompOut::Set(Dict::new()),
        };
        // the outermost iterable is evaluated in the enclosing scope
        let first = self.eval(&c.gens[0].iter, env)?;
        self.comp_rec(c, 0, Some(first), &cenv, &mut out)?;
        Ok(match out {
            CompOut::List(v) => {
                if c.kind == CompKind::Gen {
                    Value::Iter(Rc::new(RefCell::new(IterState::Vec(v, 0))))
                } else {
                    new_list(v)
                }
            }
            CompOut::Dict(d) => Value::Dict(Rc::new(RefCell::new(d))),
            CompOut::Set(d) => Value::Set(Rc::new(RefCell::new(d))),
        })
    }

    fn comp_rec(
        &mut self,
        c: &Comp,
        idx: usize,
        pre: Option<Value>,
        cenv: &Rc<Env>,
        out: &mut CompOut,
    ) -> R<()> {
        let g = &c.gens[idx];
        let itv = match pre {
            Some(v) => v,
            None => self.eval(&g.iter, cenv)?,
        };
        let it = self.get_iter(&itv)?;
        loop {
            let item = it.borrow_mut().next_item();
            let item = match item {
                Some(v) => v,
                None => break,
            };
            self.tick()?;
            self.assign_target(&g.target, item, cenv)?;
            let mut ok = true;
            for cond in &g.conds {
                let cv = self.eval(cond, cenv)?;
                if !self.truthy_v(&cv)? {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            if idx + 1 < c.gens.len() {
                self.comp_rec(c, idx + 1, None, cenv, out)?;
            } else {
                match out {
                    CompOut::List(v) => v.push(self.eval(&c.elt, cenv)?),
                    CompOut::Set(d) => {
                        let v = self.eval(&c.elt, cenv)?;
                        let hk = hkey(&v).map_err(|t| {
                            mk_err("TypeError", format!("unhashable type: '{}'", t))
                        })?;
                        d.insert_k(hk, v, Value::None);
                    }
                    CompOut::Dict(d) => {
                        let k = self.eval(&c.elt, cenv)?;
                        let v = self.eval(c.val.as_ref().unwrap(), cenv)?;
                        let hk = hkey(&k).map_err(|t| {
                            mk_err("TypeError", format!("unhashable type: '{}'", t))
                        })?;
                        d.insert_k(hk, k, v);
                    }
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ calls

    fn eval_args(&mut self, args: &[Arg], env: &Rc<Env>) -> R<CallArgs> {
        let mut pos = Vec::with_capacity(args.len());
        let mut kw: Vec<(Name, Value)> = Vec::new();
        for a in args {
            match &a.kind {
                ArgKind::Pos => pos.push(self.eval(&a.value, env)?),
                ArgKind::Star => {
                    let v = self.eval(&a.value, env)?;
                    pos.extend(self.to_vec(&v)?);
                }
                ArgKind::Kw(n) => {
                    let v = self.eval(&a.value, env)?;
                    kw.push((n.clone(), v));
                }
                ArgKind::DoubleStar => {
                    let v = self.eval(&a.value, env)?;
                    match &v {
                        Value::Dict(d) => {
                            for (k, v) in d.borrow().iter() {
                                match k {
                                    Value::Str(s) => kw.push((s.clone(), v.clone())),
                                    _ => return err("TypeError", "keywords must be strings"),
                                }
                            }
                        }
                        other => {
                            return err(
                                "TypeError",
                                format!(
                                    "argument after ** must be a mapping, not {}",
                                    type_name(other)
                                ),
                            )
                        }
                    }
                }
            }
        }
        Ok((pos, kw))
    }

    fn eval_call(&mut self, f: &Expr, args: &[Arg], env: &Rc<Env>) -> R<Value> {
        if let Expr::Name(n) = f {
            if &**n == "super" && args.is_empty() {
                return self.make_super(env);
            }
        }
        if let Expr::Attr(oe, name) = f {
            let recv = self.eval(oe, env)?;
            let (pos, kw) = self.eval_args(args, env)?;
            return self.call_attr(&recv, name, pos, kw);
        }
        let fv = self.eval(f, env)?;
        let (pos, kw) = self.eval_args(args, env)?;
        self.call_value(&fv, pos, kw)
    }

    fn make_super(&mut self, env: &Rc<Env>) -> R<Value> {
        let mut e = Some(env);
        while let Some(en) = e {
            if let Some(def) = &en.def {
                let cls = en.vars.borrow().get("__class__").cloned();
                if let (Some(Value::Class(c)), Some(p0)) = (cls, def.params.first()) {
                    let me = en
                        .vars
                        .borrow()
                        .get(&p0.name)
                        .cloned()
                        .unwrap_or(Value::None);
                    return Ok(Value::Super(Rc::new((c, me))));
                }
            }
            e = en.parent.as_ref();
        }
        err("RuntimeError", "super(): no arguments")
    }

    /// Call `recv.name(args)`.
    pub fn call_attr(
        &mut self,
        recv: &Value,
        name: &Name,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        match recv {
            Value::Instance(inst) => {
                let own = inst.attrs.borrow().get(name).cloned();
                if let Some(v) = own {
                    return self.call_value(&v, args, kw);
                }
                match inst.class.find_attr(name) {
                    Some(Value::Func(f)) => {
                        let mut a = Vec::with_capacity(args.len() + 1);
                        a.push(recv.clone());
                        a.extend(args);
                        self.call_function(&f, a, kw)
                    }
                    Some(v) => self.call_value(&v, args, kw),
                    None => {
                        if &**name == "__init__" {
                            if inst.class.is_exc {
                                inst.attrs
                                    .borrow_mut()
                                    .insert(intern("args"), new_tuple(args));
                            }
                            return Ok(Value::None);
                        }
                        let v = self.get_attr(recv, name)?;
                        self.call_value(&v, args, kw)
                    }
                }
            }
            Value::Super(sup) if &**name == "__init__" && sup.0.bases.iter().all(|b| b.find_attr(name).is_none()) => {
                // `super().__init__(...)` reaching `object` / a built-in exception class
                if let Value::Instance(inst) = &sup.1 {
                    if inst.class.is_exc {
                        inst.attrs.borrow_mut().insert(intern("args"), new_tuple(args));
                    }
                }
                Ok(Value::None)
            }
            Value::Module(_) | Value::Class(_) | Value::Super(_) | Value::NativeClass(_) => {
                let v = self.get_attr(recv, name)?;
                self.call_value(&v, args, kw)
            }
            _ => self.call_method(recv, name, args, kw),
        }
    }

    pub fn call_value(&mut self, f: &Value, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        match f {
            Value::Func(func) => self.call_function(func, args, kw),
            Value::BoundFn(b) => {
                let mut a = Vec::with_capacity(args.len() + 1);
                a.push(b.0.clone());
                a.extend(args);
                self.call_function(&b.1, a, kw)
            }
            Value::Builtin(name) => self.call_builtin(name, args, kw),
            Value::Bound(b) => self.call_method(&b.0, &b.1, args, kw),
            Value::Class(c) => self.instantiate(c, args, kw),
            Value::NativeClass(n) => self.construct_native(n, args, kw),
            Value::Instance(i) => {
                if let Some(Value::Func(m)) = i.class.find_attr("__call__") {
                    let mut a = vec![f.clone()];
                    a.extend(args);
                    return self.call_function(&m, a, kw);
                }
                err(
                    "TypeError",
                    format!("'{}' object is not callable", i.class.name),
                )
            }
            other => err(
                "TypeError",
                format!("'{}' object is not callable", type_name(other)),
            ),
        }
    }

    pub fn instantiate(
        &mut self,
        cls: &Rc<Class>,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let inst = Rc::new(Instance {
            class: cls.clone(),
            attrs: RefCell::new(HashMap::new()),
        });
        let v = Value::Instance(inst.clone());
        if cls.is_exc {
            let mut a = inst.attrs.borrow_mut();
            a.insert(intern("args"), new_tuple(args.clone()));
            a.insert(intern("__cause__"), Value::None);
        }
        match cls.find_attr("__init__") {
            Some(Value::Func(f)) => {
                let mut a = Vec::with_capacity(args.len() + 1);
                a.push(v.clone());
                a.extend(args);
                let r = self.call_function(&f, a, kw)?;
                if !matches!(r, Value::None) {
                    return err("TypeError", "__init__() should return None");
                }
            }
            _ => {
                if !cls.is_exc && (!args.is_empty() || !kw.is_empty()) {
                    return err("TypeError", format!("{}() takes no arguments", cls.name));
                }
            }
        }
        Ok(v)
    }

    pub fn call_function(
        &mut self,
        func: &Rc<Function>,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        if self.depth >= MAX_DEPTH {
            return err("RecursionError", "maximum recursion depth exceeded");
        }
        let def = &func.def;
        let env = Env::new(func.closure.clone(), Some(def.clone()));
        {
            let mut vars = env.vars.borrow_mut();
            let np = def.params.len();
            let mut extras: Vec<Value> = Vec::new();
            let nargs = args.len();
            for (i, a) in args.into_iter().enumerate() {
                if i < np {
                    vars.insert(def.params[i].name.clone(), a);
                } else {
                    extras.push(a);
                }
            }
            if !extras.is_empty() && def.vararg.is_none() {
                let required = def.params.iter().filter(|p| p.default.is_none()).count();
                let fname = &def.name;
                let msg = if required == np {
                    format!(
                        "{}() takes {} positional argument{} but {} {} given",
                        fname,
                        np,
                        if np == 1 { "" } else { "s" },
                        nargs,
                        if nargs == 1 { "was" } else { "were" }
                    )
                } else {
                    format!(
                        "{}() takes from {} to {} positional arguments but {} {} given",
                        fname,
                        required,
                        np,
                        nargs,
                        if nargs == 1 { "was" } else { "were" }
                    )
                };
                return err("TypeError", msg);
            }
            if let Some(va) = &def.vararg {
                vars.insert(va.clone(), new_tuple(extras));
            }
            let mut kwargs_dict = Dict::new();
            for (k, v) in kw {
                let pi = def.params.iter().position(|p| p.name == k);
                let ki = def.kwonly.iter().position(|p| p.name == k);
                if let Some(i) = pi {
                    if i < nargs.min(np) {
                        return err(
                            "TypeError",
                            format!("{}() got multiple values for argument '{}'", def.name, k),
                        );
                    }
                    if vars.contains_key(&k) {
                        return err(
                            "TypeError",
                            format!("{}() got multiple values for argument '{}'", def.name, k),
                        );
                    }
                    vars.insert(k, v);
                } else if ki.is_some() {
                    vars.insert(k, v);
                } else if def.kwarg.is_some() {
                    kwargs_dict.insert_str(&k, v);
                } else {
                    return err(
                        "TypeError",
                        format!("{}() got an unexpected keyword argument '{}'", def.name, k),
                    );
                }
            }
            if let Some(kn) = &def.kwarg {
                vars.insert(kn.clone(), Value::Dict(Rc::new(RefCell::new(kwargs_dict))));
            }
            let mut missing: Vec<&str> = Vec::new();
            for (i, p) in def.params.iter().enumerate() {
                if !vars.contains_key(&p.name) {
                    match &func.defaults[i] {
                        Some(d) => {
                            vars.insert(p.name.clone(), d.clone());
                        }
                        None => missing.push(&p.name),
                    }
                }
            }
            if !missing.is_empty() {
                return err("TypeError", missing_msg(&def.name, &missing, "positional"));
            }
            let mut missing_kw: Vec<&str> = Vec::new();
            for (i, p) in def.kwonly.iter().enumerate() {
                if !vars.contains_key(&p.name) {
                    match &func.defaults[np + i] {
                        Some(d) => {
                            vars.insert(p.name.clone(), d.clone());
                        }
                        None => missing_kw.push(&p.name),
                    }
                }
            }
            if !missing_kw.is_empty() {
                return err(
                    "TypeError",
                    missing_msg(&def.name, &missing_kw, "keyword-only"),
                );
            }
            if let Some(c) = &*func.class.borrow() {
                let key = CLASS_NAME.with(|n| n.clone());
                vars.insert(key, Value::Class(c.clone()));
            }
        }
        let saved_line = self.cur_line;
        self.depth += 1;
        self.frames.push(def.name.clone());
        let r = self.exec_block(&def.body, &env);
        self.frames.pop();
        self.depth -= 1;
        self.cur_line = saved_line;
        match r? {
            Flow::Return(v) => Ok(v),
            _ => Ok(Value::None),
        }
    }

    // ------------------------------------------------------------ attributes

    pub fn get_attr(&mut self, obj: &Value, name: &Name) -> R<Value> {
        match obj {
            Value::Instance(i) => {
                if let Some(v) = i.attrs.borrow().get(name) {
                    return Ok(v.clone());
                }
                match i.class.find_attr(name) {
                    Some(Value::Func(f)) => Ok(Value::BoundFn(Rc::new((obj.clone(), f)))),
                    Some(v) => Ok(v),
                    None => match &**name {
                        "__class__" => Ok(Value::Class(i.class.clone())),
                        "__dict__" => {
                            let mut d = Dict::new();
                            for (k, v) in i.attrs.borrow().iter() {
                                d.insert_str(k, v.clone());
                            }
                            Ok(Value::Dict(Rc::new(RefCell::new(d))))
                        }
                        "__init__" => Ok(Value::Bound(Rc::new((obj.clone(), name.clone())))),
                        _ if matches!(i.class.find_attr("__getattr__"), Some(Value::Func(_))) => {
                            self.call_attr(obj, &intern("__getattr__"), vec![Value::Str(name.clone())], vec![])
                        }
                        _ => {
                            let mut e = PyErr::new(
                                "AttributeError",
                                format!("'{}' object has no attribute '{}'", i.class.name, name),
                            );
                            let mut cands: Vec<String> =
                                i.attrs.borrow().keys().map(|k| k.to_string()).collect();
                            let mut c = Some(i.class.clone());
                            while let Some(cl) = c {
                                cands.extend(cl.attrs.borrow().keys().map(|k| k.to_string()));
                                c = cl.bases.first().cloned();
                            }
                            e.hint = crate::suggest::suggest(name, &cands);
                            Err(Exc::Raise(Box::new(e)))
                        }
                    },
                }
            }
            Value::Class(c) => match c.find_attr(name) {
                Some(v) => Ok(v),
                None => match &**name {
                    "__name__" => Ok(Value::Str(c.name.clone())),
                    _ => err(
                        "AttributeError",
                        format!("type object '{}' has no attribute '{}'", c.name, name),
                    ),
                },
            },
            Value::Module(m) => {
                let v = m.attrs.borrow().get(name).cloned();
                match v {
                    Some(v) => Ok(v),
                    None => {
                        let mut e = PyErr::new(
                            "AttributeError",
                            format!("module '{}' has no attribute '{}'", m.name, name),
                        );
                        let cands: Vec<String> =
                            m.attrs.borrow().keys().map(|k| k.to_string()).collect();
                        e.hint = crate::suggest::suggest(name, &cands);
                        Err(Exc::Raise(Box::new(e)))
                    }
                }
            }
            Value::Native(n) => self.native_get_attr(obj, n, name),
            Value::NativeClass(c) => self.native_class_attr(c, name),
            Value::Super(s) => {
                for b in &s.0.bases {
                    if let Some(v) = b.find_attr(name) {
                        return Ok(match v {
                            Value::Func(f) => Value::BoundFn(Rc::new((s.1.clone(), f))),
                            v => v,
                        });
                    }
                }
                if &**name == "__init__" {
                    return Ok(Value::Bound(Rc::new((s.1.clone(), name.clone()))));
                }
                err(
                    "AttributeError",
                    format!("'super' object has no attribute '{}'", name),
                )
            }
            Value::Func(f) => match &**name {
                "__name__" => Ok(Value::Str(f.def.name.clone())),
                _ => err(
                    "AttributeError",
                    format!("'function' object has no attribute '{}'", name),
                ),
            },
            Value::Float(f) => match &**name {
                "real" => Ok(Value::Float(*f)),
                "imag" => Ok(Value::Float(0.0)),
                _ => self.builtin_attr(obj, name),
            },
            Value::Int(i) => match &**name {
                "real" | "numerator" => Ok(Value::Int(*i)),
                "imag" => Ok(Value::Int(0)),
                _ => self.builtin_attr(obj, name),
            },
            _ => self.builtin_attr(obj, name),
        }
    }

    pub fn set_attr(&mut self, obj: &Value, name: &Name, v: Value) -> R<()> {
        match obj {
            Value::Instance(i) => {
                i.attrs.borrow_mut().insert(name.clone(), v);
                Ok(())
            }
            Value::Class(c) => {
                c.attrs.borrow_mut().insert(name.clone(), v);
                Ok(())
            }
            Value::Native(n) => self.native_set_attr(obj, n, name, v),
            Value::Module(m) => {
                m.attrs.borrow_mut().insert(name.clone(), v);
                Ok(())
            }
            other => err(
                "AttributeError",
                format!("'{}' object has no attribute '{}'", type_name(other), name),
            ),
        }
    }

    // ------------------------------------------------------------ imports

    pub fn get_module(&mut self, name: &str) -> R<Rc<Module>> {
        if let Some(m) = self.modules.get(name) {
            return Ok(m.clone());
        }
        if let Some(i) = self.project_modules.iter().position(|(n, _)| n == name) {
            return self.load_project_module(i);
        }
        if let Some(src) = crate::stdlib::builtin_py_module(name) {
            self.project_modules.push((name.to_string(), src.to_string()));
            let i = self.project_modules.len() - 1;
            return self.load_project_module(i);
        }
        let m = match crate::stdlib::build_module(self, name) {
            Some(m) => m,
            None => return Err(crate::stdlib::unavailable_module(name)),
        };
        self.modules.insert(name.to_string(), m.clone());
        Ok(m)
    }

    fn load_project_module(&mut self, idx: usize) -> R<Rc<Module>> {
        let (name, src) = self.project_modules[idx].clone();
        let offset = (idx as u32 + 1) * FOREIGN_BASE;
        crate::lexer::LINE_OFFSET.with(|o| o.set(offset));
        let parsed = crate::parser::parse_program(&src);
        crate::lexer::LINE_OFFSET.with(|o| o.set(0));
        let prog = parsed.map_err(|e| {
            mk_err(
                e.kind,
                format!(
                    "{} (in {}.py, line {})",
                    e.msg,
                    name,
                    e.line.saturating_sub(offset)
                ),
            )
        })?;
        let module = Rc::new(Module {
            name: intern(&name),
            attrs: RefCell::new(HashMap::new()),
        });
        self.modules.insert(name.clone(), module.clone());
        let env = Env::new(None, None);
        env.vars
            .borrow_mut()
            .insert(intern("__name__"), Value::Str(intern(&name)));
        let saved = self.cur_line;
        self.frames.push(intern("<module>"));
        let r = self.exec_block(&prog, &env);
        self.frames.pop();
        self.cur_line = saved;
        if let Err(e) = r {
            self.modules.remove(&name);
            return Err(e);
        }
        for (k, v) in env.vars.borrow().iter() {
            module.attrs.borrow_mut().insert(k.clone(), v.clone());
        }
        Ok(module)
    }

    // ------------------------------------------------------------ top level

    /// Build the traceback text for an error.
    pub fn format_traceback(&self, e: &PyErr) -> String {
        let mut s = String::from("Traceback (most recent call last):\n");
        for (line, fname) in e.trace.iter().rev() {
            let (file, l, lines): (String, u32, Option<Vec<String>>) = if *line >= FOREIGN_BASE {
                match self
                    .project_modules
                    .get((*line / FOREIGN_BASE) as usize - 1)
                {
                    Some((n, src)) => (
                        format!("{}.py", n),
                        *line % FOREIGN_BASE,
                        Some(crate::lexer::source_lines(src)),
                    ),
                    None => (self.filename.clone(), *line, None),
                }
            } else {
                (self.filename.clone(), *line, None)
            };
            s.push_str(&format!("  File \"{}\", line {}, in {}\n", file, l, fname));
            let src_line = match &lines {
                Some(v) => v.get((l as usize).wrapping_sub(1)).map(|x| x.as_str()),
                None => self
                    .source_lines
                    .get((l as usize).wrapping_sub(1))
                    .map(|x| x.as_str()),
            };
            if let Some(src) = src_line {
                let t = src.trim();
                if !t.is_empty() {
                    s.push_str(&format!("    {}\n", t));
                }
            }
        }
        s.push_str(&error_line(e));
        s.push('\n');
        s
    }
}

pub fn error_line(e: &PyErr) -> String {
    let name = crate::gpiozero::qualified_exc_name(&e.kind);
    let mut s = if e.msg.is_empty() {
        name
    } else {
        format!("{}: {}", name, e.msg)
    };
    if let Some(h) = &e.hint {
        s.push_str(&format!(". Did you mean: '{}'?", h));
    }
    s
}

enum CompOut {
    List(Vec<Value>),
    Dict(Dict),
    Set(Dict),
}

fn missing_msg(fname: &str, missing: &[&str], what: &str) -> String {
    let names: Vec<String> = missing.iter().map(|n| format!("'{}'", n)).collect();
    let list = match names.len() {
        1 => names[0].clone(),
        2 => format!("{} and {}", names[0], names[1]),
        n => format!("{}, and {}", names[..n - 1].join(", "), names[n - 1]),
    };
    format!(
        "{}() missing {} required {} argument{}: {}",
        fname,
        missing.len(),
        what,
        if missing.len() == 1 { "" } else { "s" },
        list
    )
}

#[cfg(feature = "cooperative")]
extern "Rust" {
    fn minipy_yield();
}
