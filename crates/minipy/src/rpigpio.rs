//! RPi.GPIO shim.
use crate::ast::Name;
use crate::builtins::{arg_int, kwget};
use crate::gpiozero::{board_to_bcm, Dev, Kind};
use crate::hardware::Pull;
use crate::interp::Interp;
use crate::value::*;
use std::collections::HashMap;
use std::rc::Rc;

pub const BCM: i64 = 11;
pub const BOARD: i64 = 10;
pub const OUT: i64 = 0;
pub const IN: i64 = 1;
pub const PUD_OFF: i64 = 20;
pub const PUD_DOWN: i64 = 21;
pub const PUD_UP: i64 = 22;
pub const RISING: i64 = 31;
pub const FALLING: i64 = 32;
pub const BOTH: i64 = 33;

pub struct Chan {
    pub output: bool,
}

pub struct EvDet {
    pub edge: i64,
    pub cbs: Vec<Value>,
    pub last: bool,
    pub flag: bool,
    pub orig: i64,
}

#[derive(Default)]
pub struct RpiState {
    pub mode: i64,
    pub warnings_off: bool,
    pub chans: HashMap<u8, Chan>,
    pub events: HashMap<u8, EvDet>,
    pub pwms: Vec<Rc<Native>>,
}

impl<'h> Interp<'h> {
    fn rpi_need_mode(&self) -> R<()> {
        if self.rpi.mode == 0 {
            return err("RuntimeError", "Please set pin numbering mode using GPIO.setmode(GPIO.BOARD) or GPIO.setmode(GPIO.BCM)");
        }
        Ok(())
    }

    fn rpi_one_chan(&self, v: &Value) -> R<u8> {
        let n = match v {
            Value::Int(i) => *i,
            Value::Bool(b) => *b as i64,
            _ => {
                return err(
                    "ValueError",
                    "Channel must be an integer or list/tuple of integers",
                )
            }
        };
        if self.rpi.mode == BOARD {
            board_to_bcm(n).ok_or_else(|| {
                mk_err(
                    "ValueError",
                    "The channel sent is invalid on a Raspberry Pi",
                )
            })
        } else if (0..=27).contains(&n) {
            Ok(n as u8)
        } else {
            err(
                "ValueError",
                "The channel sent is invalid on a Raspberry Pi",
            )
        }
    }

    /// (bcm, number as the program wrote it)
    fn rpi_chans(&mut self, v: &Value) -> R<Vec<(u8, i64)>> {
        self.rpi_need_mode()?;
        let items = match v {
            Value::List(_) | Value::Tuple(_) => self.to_vec(v)?,
            other => vec![other.clone()],
        };
        let mut out = Vec::new();
        for it in items {
            let bcm = self.rpi_one_chan(&it)?;
            out.push((bcm, as_i64(&it).unwrap_or(0)));
        }
        Ok(out)
    }

    fn rpi_warn(&mut self, msg: &str) {
        let src = self
            .source_lines
            .get((self.cur_line as usize).wrapping_sub(1))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let text = format!(
            "{}:{}: RuntimeWarning: {}\n  {}\n",
            self.filename, self.cur_line, msg, src
        );
        self.hw.console(&text, true);
    }

    pub fn rpi_fn(&mut self, name: &str, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let get =
            |i: usize, k: &str| -> Option<Value> { args.get(i).cloned().or_else(|| kwget(&kw, k)) };
        match name {
            "setmode" => {
                let m = arg_int(&get(0, "mode").ok_or_else(|| {
                    mk_err("TypeError", "setmode() takes exactly 1 argument (0 given)")
                })?)?;
                if m != BCM && m != BOARD {
                    return err("ValueError", "An invalid mode was passed to setmode()");
                }
                if self.rpi.mode != 0 && self.rpi.mode != m {
                    return err("ValueError", "A different mode has already been set!");
                }
                self.rpi.mode = m;
                Ok(Value::None)
            }
            "getmode" => Ok(if self.rpi.mode == 0 {
                Value::None
            } else {
                Value::Int(self.rpi.mode)
            }),
            "setwarnings" => {
                self.rpi.warnings_off = !get(0, "state").map(|v| truthy(&v)).unwrap_or(true);
                Ok(Value::None)
            }
            "setup" => {
                let ch = get(0, "channel").ok_or_else(|| {
                    mk_err("TypeError", "setup() missing required argument 'channel'")
                })?;
                let dir = arg_int(&get(1, "direction").ok_or_else(|| {
                    mk_err("TypeError", "setup() missing required argument 'direction'")
                })?)?;
                if dir != IN && dir != OUT {
                    return err("ValueError", "An invalid direction was passed to setup()");
                }
                let pud = match get(2, "pull_up_down") {
                    Some(v) => arg_int(&v)?,
                    None => PUD_OFF,
                };
                if ![PUD_OFF, PUD_UP, PUD_DOWN].contains(&pud) {
                    return err("ValueError", "Invalid value for pull_up_down - should be either PUD_OFF, PUD_UP or PUD_DOWN");
                }
                let initial = get(3, "initial");
                let chans = self.rpi_chans(&ch)?;
                let init_vals: Vec<Option<bool>> = match &initial {
                    Some(Value::List(_)) | Some(Value::Tuple(_)) => self
                        .to_vec(initial.as_ref().unwrap())?
                        .iter()
                        .map(|v| Some(truthy(v)))
                        .collect(),
                    Some(Value::None) | None => vec![None; chans.len()],
                    Some(v) => vec![Some(truthy(v)); chans.len()],
                };
                for (i, (bcm, _)) in chans.iter().enumerate() {
                    if self.rpi.chans.contains_key(bcm) && !self.rpi.warnings_off {
                        self.rpi_warn("This channel is already in use, continuing anyway.  Use GPIO.setwarnings(False) to disable warnings.");
                    }
                    if let Some(owner) = self.gz.claimed.get(bcm) {
                        let d = crate::gpiozero::dev_repr(&owner.dev.borrow());
                        return err(
                            "RuntimeError",
                            format!("This channel is already in use by {}", d),
                        );
                    }
                    let pull = match pud {
                        PUD_UP => Pull::Up,
                        PUD_DOWN => Pull::Down,
                        _ => Pull::None,
                    };
                    let init = if dir == OUT {
                        Some(init_vals.get(i).copied().flatten().unwrap_or(false))
                    } else {
                        None
                    };
                    self.hw
                        .setup(
                            *bcm,
                            dir == OUT,
                            if dir == OUT { Pull::None } else { pull },
                            init,
                        )
                        .map_err(|m| mk_err("RuntimeError", m))?;
                    self.rpi.chans.insert(*bcm, Chan { output: dir == OUT });
                    self.rpi.events.remove(bcm);
                }
                Ok(Value::None)
            }
            "output" => {
                let ch = get(0, "channel").ok_or_else(|| {
                    mk_err("TypeError", "output() missing required argument 'channel'")
                })?;
                let val = get(1, "value").ok_or_else(|| {
                    mk_err("TypeError", "output() missing required argument 'value'")
                })?;
                let chans = self.rpi_chans(&ch)?;
                let vals: Vec<bool> = match &val {
                    Value::List(_) | Value::Tuple(_) => {
                        self.to_vec(&val)?.iter().map(truthy).collect()
                    }
                    v => vec![truthy(v); chans.len()],
                };
                if vals.len() != chans.len() {
                    return err("RuntimeError", "Number of channel != number of value");
                }
                for (bcm, _) in &chans {
                    if !self.rpi.chans.get(bcm).map(|c| c.output).unwrap_or(false) {
                        return err(
                            "RuntimeError",
                            "The GPIO channel has not been set up as an OUTPUT",
                        );
                    }
                }
                for ((bcm, _), v) in chans.iter().zip(vals) {
                    self.hw.write(*bcm, v);
                }
                Ok(Value::None)
            }
            "input" => {
                let ch = get(0, "channel").ok_or_else(|| {
                    mk_err("TypeError", "input() missing required argument 'channel'")
                })?;
                let chans = self.rpi_chans(&ch)?;
                if chans.len() != 1 {
                    return err("ValueError", "Channel must be an integer");
                }
                let bcm = chans[0].0;
                if !self.rpi.chans.contains_key(&bcm) {
                    return err("RuntimeError", "You must setup() the GPIO channel first");
                }
                Ok(Value::Int(self.hw.read(bcm) as i64))
            }
            "cleanup" => {
                match get(0, "channel") {
                    None | Some(Value::None) => {
                        let pins: Vec<u8> = self.rpi.chans.keys().copied().collect();
                        let mut pins = pins;
                        pins.sort_unstable();
                        for p in pins {
                            self.hw.close(p);
                        }
                        self.rpi.chans.clear();
                        self.rpi.events.clear();
                        self.rpi.pwms.clear();
                        self.rpi.mode = 0;
                    }
                    Some(ch) => {
                        for (bcm, _) in self.rpi_chans(&ch)? {
                            if self.rpi.chans.remove(&bcm).is_some() {
                                self.hw.close(bcm);
                            }
                            self.rpi.events.remove(&bcm);
                            self.rpi.pwms.retain(|p| p.dev.borrow().pins[0] != bcm);
                        }
                    }
                }
                Ok(Value::None)
            }
            "gpio_function" => {
                let ch = get(0, "channel").ok_or_else(|| {
                    mk_err("TypeError", "gpio_function() missing required argument")
                })?;
                let chans = self.rpi_chans(&ch)?;
                Ok(Value::Int(match self.rpi.chans.get(&chans[0].0) {
                    Some(c) if c.output => OUT,
                    Some(_) => IN,
                    None => IN,
                }))
            }
            "add_event_detect" => {
                let ch = get(0, "channel").ok_or_else(|| {
                    mk_err(
                        "TypeError",
                        "add_event_detect() missing required argument 'channel'",
                    )
                })?;
                let edge = arg_int(&get(1, "edge").ok_or_else(|| {
                    mk_err(
                        "TypeError",
                        "add_event_detect() missing required argument 'edge'",
                    )
                })?)?;
                let chans = self.rpi_chans(&ch)?;
                let (bcm, orig) = chans[0];
                match self.rpi.chans.get(&bcm) {
                    Some(c) if !c.output => {}
                    _ => {
                        return err(
                            "RuntimeError",
                            "You must setup() the GPIO channel as an input first",
                        )
                    }
                }
                if ![RISING, FALLING, BOTH].contains(&edge) {
                    return err(
                        "ValueError",
                        "The edge must be set to RISING, FALLING or BOTH",
                    );
                }
                if self.rpi.events.contains_key(&bcm) {
                    return err(
                        "RuntimeError",
                        "Conflicting edge detection already enabled for this GPIO channel",
                    );
                }
                let cbs = match get(2, "callback") {
                    None | Some(Value::None) => vec![],
                    Some(cb) => {
                        if !matches!(
                            cb,
                            Value::Func(_)
                                | Value::BoundFn(_)
                                | Value::Builtin(_)
                                | Value::Bound(_)
                        ) {
                            return err("TypeError", "Parameter must be callable");
                        }
                        vec![cb]
                    }
                };
                let last = self.hw.read(bcm);
                self.rpi.events.insert(
                    bcm,
                    EvDet {
                        edge,
                        cbs,
                        last,
                        flag: false,
                        orig,
                    },
                );
                Ok(Value::None)
            }
            "remove_event_detect" => {
                let ch = get(0, "channel").ok_or_else(|| mk_err("TypeError", "missing channel"))?;
                for (bcm, _) in self.rpi_chans(&ch)? {
                    self.rpi.events.remove(&bcm);
                }
                Ok(Value::None)
            }
            "event_detected" => {
                let ch = get(0, "channel").ok_or_else(|| mk_err("TypeError", "missing channel"))?;
                let chans = self.rpi_chans(&ch)?;
                self.poll_rpi();
                match self.rpi.events.get_mut(&chans[0].0) {
                    Some(e) => {
                        let f = e.flag;
                        e.flag = false;
                        Ok(Value::Bool(f))
                    }
                    None => Ok(Value::Bool(false)),
                }
            }
            "add_event_callback" => {
                let ch = get(0, "channel").ok_or_else(|| mk_err("TypeError", "missing channel"))?;
                let cb =
                    get(1, "callback").ok_or_else(|| mk_err("TypeError", "missing callback"))?;
                let chans = self.rpi_chans(&ch)?;
                match self.rpi.events.get_mut(&chans[0].0) {
                    Some(e) => {
                        e.cbs.push(cb);
                        Ok(Value::None)
                    }
                    None => err(
                        "RuntimeError",
                        "Add event detection using add_event_detect first before adding a callback",
                    ),
                }
            }
            "wait_for_edge" => {
                let ch = get(0, "channel").ok_or_else(|| {
                    mk_err(
                        "TypeError",
                        "wait_for_edge() missing required argument 'channel'",
                    )
                })?;
                let edge = arg_int(&get(1, "edge").ok_or_else(|| {
                    mk_err(
                        "TypeError",
                        "wait_for_edge() missing required argument 'edge'",
                    )
                })?)?;
                let timeout = match get(3, "timeout") {
                    Some(v) if !matches!(v, Value::None) => {
                        let t = as_f64(&v).unwrap_or(-1.0);
                        if t < 0.0 {
                            None
                        } else {
                            Some(t / 1000.0)
                        }
                    }
                    _ => None,
                };
                let chans = self.rpi_chans(&ch)?;
                let (bcm, orig) = chans[0];
                if !self.rpi.chans.get(&bcm).map(|c| !c.output).unwrap_or(false) {
                    return err(
                        "RuntimeError",
                        "You must setup() the GPIO channel as an input first",
                    );
                }
                if ![RISING, FALLING, BOTH].contains(&edge) {
                    return err(
                        "ValueError",
                        "The edge must be set to RISING, FALLING or BOTH",
                    );
                }
                let mut last = self.hw.read(bcm);
                let deadline = timeout.map(|t| self.hw.now() + t);
                let met = self.wait_loop(deadline, true, &mut |it| {
                    let lvl = it.hw.read(bcm);
                    if lvl != last {
                        let rising = lvl;
                        last = lvl;
                        return Ok(edge == BOTH
                            || (edge == RISING && rising)
                            || (edge == FALLING && !rising));
                    }
                    Ok(false)
                })?;
                Ok(if met { Value::Int(orig) } else { Value::None })
            }
            _ => err(
                "AttributeError",
                format!("module 'RPi.GPIO' has no attribute '{}'", name),
            ),
        }
    }

    pub fn poll_rpi(&mut self) {
        if self.rpi.events.is_empty() {
            return;
        }
        let pins: Vec<u8> = self.rpi.events.keys().copied().collect();
        for p in pins {
            let lvl = self.hw.read(p);
            let mut to_queue: Vec<(Value, i64)> = Vec::new();
            if let Some(e) = self.rpi.events.get_mut(&p) {
                if lvl != e.last {
                    e.last = lvl;
                    let hit =
                        e.edge == BOTH || (e.edge == RISING && lvl) || (e.edge == FALLING && !lvl);
                    if hit {
                        e.flag = true;
                        for cb in &e.cbs {
                            to_queue.push((cb.clone(), e.orig));
                        }
                    }
                }
            }
            for (cb, orig) in to_queue {
                self.sched.events.push_back((cb, vec![Value::Int(orig)]));
            }
        }
    }

    pub fn rpi_has_callbacks(&self) -> bool {
        self.rpi.events.values().any(|e| !e.cbs.is_empty())
    }

    pub fn rpi_needs_poll(&self) -> bool {
        !self.rpi.events.is_empty()
    }

    pub fn rpi_cleanup_all(&mut self) {
        let pins: Vec<u8> = self.rpi.chans.keys().copied().collect();
        let mut pins = pins;
        pins.sort_unstable();
        for p in pins {
            self.hw.close(p);
        }
        self.rpi.chans.clear();
        self.rpi.events.clear();
        self.rpi.pwms.clear();
    }

    // ------------------------------------------------------------ PWM objects

    pub fn rpi_pwm_new(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let ch = args
            .first()
            .cloned()
            .or_else(|| kwget(&kw, "channel"))
            .ok_or_else(|| mk_err("TypeError", "PWM() missing required argument 'channel'"))?;
        let freq = args
            .get(1)
            .cloned()
            .or_else(|| kwget(&kw, "frequency"))
            .ok_or_else(|| mk_err("TypeError", "PWM() missing required argument 'frequency'"))?;
        let freq = as_f64(&freq).ok_or_else(|| mk_err("TypeError", "a float is required"))?;
        let chans = self.rpi_chans(&ch)?;
        let bcm = chans[0].0;
        if !self.rpi.chans.get(&bcm).map(|c| c.output).unwrap_or(false) {
            return err(
                "RuntimeError",
                "You must setup() the GPIO channel as an output first",
            );
        }
        if !(freq > 0.0 && freq.is_finite()) {
            return err("ValueError", "frequency must be greater than 0.0");
        }
        if self.rpi.pwms.iter().any(|p| p.dev.borrow().pins[0] == bcm) {
            return err(
                "RuntimeError",
                "A PWM object already exists for this GPIO channel",
            );
        }
        let dev = Dev {
            kind: Kind::RpiPwm,
            pins: vec![bcm],
            freq,
            ..Default::default()
        };
        let v = self.make_native(dev);
        if let Value::Native(rc) = &v {
            self.rpi.pwms.push(rc.clone());
        }
        Ok(v)
    }

    pub fn rpi_pwm_method(&mut self, rc: &Rc<Native>, name: &str, args: Vec<Value>) -> R<Value> {
        let (pin, freq, duty, running) = {
            let d = rc.dev.borrow();
            (d.pins[0], d.freq, d.vals[0], d.active)
        };
        let dc_arg = |args: &Vec<Value>| -> R<f64> {
            let v = args
                .first()
                .ok_or_else(|| mk_err("TypeError", "a duty cycle is required"))?;
            let f = as_f64(v).ok_or_else(|| mk_err("TypeError", "a float is required"))?;
            if !(0.0..=100.0).contains(&f) {
                return err(
                    "ValueError",
                    "dutycycle must have a value from 0.0 to 100.0",
                );
            }
            Ok(f)
        };
        match name {
            "start" => {
                let dc = dc_arg(&args)?;
                self.hw.pwm(pin, dc / 100.0, freq, false);
                let mut d = rc.dev.borrow_mut();
                d.vals[0] = dc;
                d.active = true;
                Ok(Value::None)
            }
            "ChangeDutyCycle" => {
                let dc = dc_arg(&args)?;
                rc.dev.borrow_mut().vals[0] = dc;
                if running {
                    self.hw.pwm(pin, dc / 100.0, freq, false);
                }
                Ok(Value::None)
            }
            "ChangeFrequency" => {
                let f = args
                    .first()
                    .and_then(as_f64)
                    .ok_or_else(|| mk_err("TypeError", "a float is required"))?;
                if !(f > 0.0 && f.is_finite()) {
                    return err("ValueError", "frequency must be greater than 0.0");
                }
                rc.dev.borrow_mut().freq = f;
                if running {
                    self.hw.pwm(pin, duty / 100.0, f, false);
                }
                Ok(Value::None)
            }
            "stop" => {
                if running {
                    self.hw.write(pin, false);
                }
                rc.dev.borrow_mut().active = false;
                Ok(Value::None)
            }
            _ => err(
                "AttributeError",
                format!("'PWM' object has no attribute '{}'", name),
            ),
        }
    }
}
