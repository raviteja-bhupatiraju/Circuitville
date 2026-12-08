//! gpiozero shim: device classes implemented natively over the `Hardware` trait.
//!
//! Every device is a `Value::Native` holding a `Dev`.  Output devices write straight through to the
//! hardware; background behaviour (blink / pulse / beep) is a scheduler `Task`; input callbacks are
//! detected by polling in `poll_devices` and queued as events for the scheduler to run.
use crate::ast::Name;
use crate::hardware::Pull;
use crate::interp::Interp;
use crate::sched::Step;
use crate::value::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub const UNSUPPORTED_NAMES: &[&str] = &[
    "CPUTemperature",
    "LoadAverage",
    "DiskUsage",
    "PingServer",
    "TimeOfDay",
    "Camera",
    "StatusZero",
    "StatusBoard",
    "TrafficLightsBuzzer",
    "PiHutXmasTree",
    "PiTraffic",
    "Pibrella",
    "SnowPi",
    "PhaseEnableMotor",
    "PhaseEnableRobot",
    "CompositeDevice",
    "SmoothedInputDevice",
    "SPIDevice",
    "MCP3008",
    "MCP3004",
    "MCP3208",
    "MCP3204",
    "MCP3001",
    "ButtonBoard",
    "LEDCharDisplay",
    "LEDMultiCharDisplay",
    "RyanteckRobot",
    "CamJamKitRobot",
    "PololuDRV8835Robot",
    "Energenie",
    "PWMOutputDevice_",
    "GPIODevice",
    "InternalDevice",
    "ValuesMixin",
    "SourceMixin",
    "Factory",
];

const GPIO_EXC: &[&str] = &[
    "GPIOZeroError",
    "GPIODeviceError",
    "GPIODeviceClosed",
    "GPIOPinInUse",
    "PinError",
    "PinInvalidPin",
    "PinInvalidFunction",
    "PinSetInput",
    "BadEventHandler",
    "OutputDeviceBadValue",
    "InputDeviceError",
];

pub fn qualified_exc_name(kind: &str) -> String {
    if GPIO_EXC.contains(&kind) {
        format!("gpiozero.exc.{}", kind)
    } else {
        kind.to_string()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Led,
    PwmLed,
    RgbLed,
    Buzzer,
    TonalBuzzer,
    OutputDevice,
    DigitalOutputDevice,
    PwmOutputDevice,
    Servo,
    AngularServo,
    Motor,
    Robot,
    LedBoard,
    LedBarGraph,
    Button,
    DigitalInputDevice,
    InputDevice,
    MotionSensor,
    LineSensor,
    LightSensor,
    DistanceSensor,
    RotaryEncoder,
    Tone,
    RpiPwm,
    DateTime,
    SmBus,
    W1,
    File,
    CsvWriter,
}

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Led => "LED",
            Kind::PwmLed => "PWMLED",
            Kind::RgbLed => "RGBLED",
            Kind::Buzzer => "Buzzer",
            Kind::TonalBuzzer => "TonalBuzzer",
            Kind::OutputDevice => "OutputDevice",
            Kind::DigitalOutputDevice => "DigitalOutputDevice",
            Kind::PwmOutputDevice => "PWMOutputDevice",
            Kind::Servo => "Servo",
            Kind::AngularServo => "AngularServo",
            Kind::Motor => "Motor",
            Kind::Robot => "Robot",
            Kind::LedBoard => "LEDBoard",
            Kind::LedBarGraph => "LEDBarGraph",
            Kind::Button => "Button",
            Kind::DigitalInputDevice => "DigitalInputDevice",
            Kind::InputDevice => "InputDevice",
            Kind::MotionSensor => "MotionSensor",
            Kind::LineSensor => "LineSensor",
            Kind::LightSensor => "LightSensor",
            Kind::DistanceSensor => "DistanceSensor",
            Kind::RotaryEncoder => "RotaryEncoder",
            Kind::Tone => "Tone",
            Kind::RpiPwm => "PWM",
            Kind::DateTime => "datetime",
            Kind::SmBus => "SMBus",
            Kind::W1 => "W1ThermSensor",
            Kind::File => "TextIOWrapper",
            Kind::CsvWriter => "writer",
        }
    }
    fn is_input(&self) -> bool {
        matches!(
            self,
            Kind::Button
                | Kind::DigitalInputDevice
                | Kind::InputDevice
                | Kind::MotionSensor
                | Kind::LineSensor
                | Kind::LightSensor
                | Kind::DistanceSensor
                | Kind::RotaryEncoder
        )
    }
    fn is_digital_out(&self) -> bool {
        matches!(
            self,
            Kind::Led | Kind::Buzzer | Kind::OutputDevice | Kind::DigitalOutputDevice
        )
    }
    fn is_pwm_out(&self) -> bool {
        matches!(self, Kind::PwmLed | Kind::PwmOutputDevice)
    }
}

#[derive(Default)]
pub struct Dev {
    pub kind: Kind,
    pub pins: Vec<u8>,
    pub closed: bool,
    pub active_high: bool,
    pub pwm: bool,
    pub freq: f64,
    pub vals: [f64; 3],
    pub children: Vec<Value>,
    pub child_names: Vec<String>,
    pub pull_up: Option<bool>,
    pub active_level: bool,
    pub active: bool,
    pub hold_time: f64,
    pub hold_repeat: bool,
    pub held_deadline: Option<f64>,
    pub cbs: Vec<(&'static str, Value)>,
    /// generic numeric parameters (see accessors in the constructors)
    pub p: [f64; 6],
    pub steps: i64,
    pub max_steps: i64,
    pub wrap: bool,
    pub enc_state: u8,
    /// servo detached / tonal buzzer stopped
    pub idle: bool,
    pub next_poll: f64,
    pub extra: HashMap<Name, Value>,
}

#[derive(Default)]
pub struct GzState {
    pub claimed: HashMap<u8, Rc<Native>>,
    pub next_id: u32,
}

pub fn dev_repr(d: &Dev) -> String {
    match d.kind {
        Kind::Tone => {
            let f = d.vals[0];
            format!(
                "<Tone note={} midi={} frequency={:.2}Hz>",
                str_repr(&freq_to_note(f)),
                freq_to_midi(f).round() as i64,
                f
            )
        }
        Kind::RpiPwm => "<RPi.GPIO.PWM object>".to_string(),
        Kind::DateTime => "<datetime.datetime object>".to_string(),
        k => {
            let pins: Vec<String> = d.pins.iter().map(|p| format!("GPIO{}", p)).collect();
            let active = if k.is_input() {
                d.active
            } else {
                d.vals[0] != 0.0
            };
            let state = if d.closed {
                "closed".to_string()
            } else {
                format!("is_active={}", if active { "True" } else { "False" })
            };
            if pins.len() == 1 {
                format!(
                    "<gpiozero.{} object on pin {}, {}>",
                    k.name(),
                    pins[0],
                    state
                )
            } else if pins.is_empty() {
                format!("<gpiozero.{} object, {}>", k.name(), state)
            } else {
                format!(
                    "<gpiozero.{} object on pins {}, {}>",
                    k.name(),
                    pins.join(", "),
                    state
                )
            }
        }
    }
}

pub fn native_isinstance(d: &Dev, cls: &str) -> bool {
    let c = cls.rsplit('.').next().unwrap_or(cls);
    let k = d.kind;
    if c == k.name() || c == "Device" || c == "GPIODevice" {
        return true;
    }
    match c {
        "OutputDevice" => matches!(
            k,
            Kind::Led
                | Kind::Buzzer
                | Kind::PwmLed
                | Kind::DigitalOutputDevice
                | Kind::PwmOutputDevice
                | Kind::OutputDevice
        ),
        "DigitalOutputDevice" => matches!(k, Kind::Led | Kind::Buzzer | Kind::DigitalOutputDevice),
        "PWMOutputDevice" => matches!(k, Kind::PwmLed | Kind::PwmOutputDevice),
        "DigitalInputDevice" => matches!(
            k,
            Kind::Button
                | Kind::MotionSensor
                | Kind::LineSensor
                | Kind::LightSensor
                | Kind::DigitalInputDevice
        ),
        "InputDevice" => k.is_input() && k != Kind::RotaryEncoder,
        _ => false,
    }
}

// ---------------------------------------------------------------- note helpers

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub fn freq_to_midi(f: f64) -> f64 {
    69.0 + 12.0 * (f / 440.0).log2()
}

pub fn midi_to_freq(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

pub fn freq_to_note(f: f64) -> String {
    let m = freq_to_midi(f).round() as i64;
    let octave = m.div_euclid(12) - 1;
    format!("{}{}", NOTE_NAMES[m.rem_euclid(12) as usize], octave)
}

pub fn note_to_midi(s: &str) -> Option<i64> {
    let cs: Vec<char> = s.trim().chars().collect();
    if cs.is_empty() {
        return None;
    }
    let base = match cs[0].to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut i = 1;
    let mut semi = 0;
    while i < cs.len() {
        match cs[i] {
            '#' | '\u{266f}' => semi += 1,
            'b' | '\u{266d}' => semi -= 1,
            _ => break,
        }
        i += 1;
    }
    let oct: String = cs[i..].iter().collect();
    let octave: i64 = oct.parse().ok()?;
    Some(12 * (octave + 1) + base + semi)
}

// ---------------------------------------------------------------- arg binding

fn bind_args(
    cls: &str,
    sig: &[&str],
    required: usize,
    args: Vec<Value>,
    kw: Vec<(Name, Value)>,
) -> R<Vec<Option<Value>>> {
    let mut slots: Vec<Option<Value>> = vec![None; sig.len()];
    if args.len() > sig.len() {
        return err(
            "TypeError",
            format!(
                "{}() takes at most {} arguments ({} given)",
                cls,
                sig.len(),
                args.len()
            ),
        );
    }
    for (i, a) in args.into_iter().enumerate() {
        slots[i] = Some(a);
    }
    for (k, v) in kw {
        match sig.iter().position(|s| *s == &*k) {
            Some(i) => {
                if slots[i].is_some() {
                    return err(
                        "TypeError",
                        format!("{}() got multiple values for argument '{}'", cls, k),
                    );
                }
                slots[i] = Some(v);
            }
            None => {
                return err(
                    "TypeError",
                    format!("{}() got an unexpected keyword argument '{}'", cls, k),
                )
            }
        }
    }
    for (i, s) in slots.iter().enumerate().take(required) {
        if s.is_none() {
            return err(
                "TypeError",
                format!("{}() missing required argument: '{}'", cls, sig[i]),
            );
        }
    }
    Ok(slots)
}

fn num(v: &Value) -> R<f64> {
    as_f64(v).ok_or_else(|| {
        mk_err(
            "TypeError",
            format!("a number is required, not {}", type_name(v)),
        )
    })
}

fn opt_num(v: &Option<Value>, default: f64) -> R<f64> {
    match v {
        None | Some(Value::None) => Ok(default),
        Some(v) => num(v),
    }
}

fn opt_bool(v: &Option<Value>, default: bool) -> bool {
    match v {
        None => default,
        Some(v) => truthy(v),
    }
}

pub fn board_to_bcm(p: i64) -> Option<u8> {
    Some(match p {
        3 => 2,
        5 => 3,
        7 => 4,
        8 => 14,
        10 => 15,
        11 => 17,
        12 => 18,
        13 => 27,
        15 => 22,
        16 => 23,
        18 => 24,
        19 => 10,
        21 => 9,
        22 => 25,
        23 => 11,
        24 => 8,
        26 => 7,
        27 => 0,
        28 => 1,
        29 => 5,
        31 => 6,
        32 => 12,
        33 => 13,
        35 => 19,
        36 => 16,
        37 => 26,
        38 => 20,
        40 => 21,
        _ => return None,
    })
}

pub fn parse_pin(v: &Value) -> R<u8> {
    let bad = |s: String| mk_err("PinInvalidPin", format!("{} is not a valid pin name", s));
    match v {
        Value::Int(i) => {
            if (0..=27).contains(i) {
                Ok(*i as u8)
            } else {
                Err(bad(i.to_string()))
            }
        }
        Value::Bool(b) => Ok(*b as u8),
        Value::Str(s) => {
            let t = s.trim();
            let up = t.to_ascii_uppercase();
            let parsed = if let Some(r) = up.strip_prefix("GPIO").or_else(|| up.strip_prefix("BCM"))
            {
                r.parse::<i64>().ok()
            } else if let Some(r) = up.strip_prefix("BOARD").or_else(|| up.strip_prefix("J8:")) {
                r.parse::<i64>()
                    .ok()
                    .and_then(board_to_bcm)
                    .map(|x| x as i64)
            } else {
                up.parse::<i64>().ok()
            };
            match parsed {
                Some(p) if (0..=27).contains(&p) => Ok(p as u8),
                _ => Err(bad(t.to_string())),
            }
        }
        other => Err(mk_err(
            "PinInvalidPin",
            format!("{} is not a valid pin name", repr(other)),
        )),
    }
}

fn zero_arg_cb_count(cb: &Value) -> usize {
    match cb {
        Value::Func(f) => f.def.params.iter().filter(|p| p.default.is_none()).count(),
        Value::BoundFn(b) => {
            b.1.def
                .params
                .iter()
                .filter(|p| p.default.is_none())
                .count()
                .saturating_sub(1)
        }
        _ => 0,
    }
}

fn event_for_attr(name: &str) -> Option<&'static str> {
    Some(match name {
        "when_pressed" | "when_activated" | "when_motion" | "when_line" | "when_light"
        | "when_in_range" => "act",
        "when_released" | "when_deactivated" | "when_no_motion" | "when_no_line" | "when_dark"
        | "when_out_of_range" => "deact",
        "when_held" => "held",
        "when_rotated" => "rot",
        "when_rotated_clockwise" => "cw",
        "when_rotated_counter_clockwise" => "ccw",
        _ => return None,
    })
}

fn method_names(k: Kind) -> &'static [&'static str] {
    match k {
        Kind::Led | Kind::Buzzer | Kind::OutputDevice | Kind::DigitalOutputDevice => {
            &["on", "off", "toggle", "blink", "beep", "close"]
        }
        Kind::PwmLed | Kind::PwmOutputDevice => &["on", "off", "toggle", "blink", "pulse", "close"],
        Kind::RgbLed => &["on", "off", "toggle", "blink", "pulse", "close"],
        Kind::TonalBuzzer => &["play", "stop", "close"],
        Kind::Servo | Kind::AngularServo => &["min", "mid", "max", "detach", "close"],
        Kind::Motor => &["forward", "backward", "reverse", "stop", "close"],
        Kind::Robot => &[
            "forward", "backward", "left", "right", "reverse", "stop", "close",
        ],
        Kind::LedBoard | Kind::LedBarGraph => &["on", "off", "toggle", "blink", "pulse", "close"],
        Kind::Button => &[
            "wait_for_press",
            "wait_for_release",
            "wait_for_active",
            "wait_for_inactive",
            "close",
        ],
        Kind::MotionSensor => &[
            "wait_for_motion",
            "wait_for_no_motion",
            "wait_for_active",
            "wait_for_inactive",
            "close",
        ],
        Kind::LineSensor => &[
            "wait_for_line",
            "wait_for_no_line",
            "wait_for_active",
            "wait_for_inactive",
            "close",
        ],
        Kind::LightSensor => &[
            "wait_for_light",
            "wait_for_dark",
            "wait_for_active",
            "wait_for_inactive",
            "close",
        ],
        Kind::DistanceSensor => &["wait_for_in_range", "wait_for_out_of_range", "close"],
        Kind::DigitalInputDevice | Kind::InputDevice => {
            &["wait_for_active", "wait_for_inactive", "close"]
        }
        Kind::RotaryEncoder => &["wait_for_rotate", "wait_for_active", "close"],
        Kind::Tone => &["up", "down"],
        Kind::RpiPwm => &["start", "stop", "ChangeDutyCycle", "ChangeFrequency"],
        Kind::SmBus => &[
            "read_byte",
            "write_byte",
            "read_byte_data",
            "write_byte_data",
            "read_word_data",
            "write_word_data",
            "read_i2c_block_data",
            "write_i2c_block_data",
            "write_quick",
            "close",
        ],
        Kind::W1 => &["get_temperature", "get_temperatures"],
        Kind::File => &[
            "write",
            "writelines",
            "read",
            "readline",
            "readlines",
            "close",
            "flush",
            "seek",
            "tell",
            "readable",
            "writable",
        ],
        Kind::CsvWriter => &["writerow", "writerows"],
        Kind::DateTime => &["strftime", "isoformat", "weekday", "timestamp"],
    }
}

fn wait_polarity(name: &str) -> Option<bool> {
    match name {
        "wait_for_press" | "wait_for_active" | "wait_for_motion" | "wait_for_line"
        | "wait_for_light" | "wait_for_in_range" => Some(true),
        "wait_for_release"
        | "wait_for_inactive"
        | "wait_for_no_motion"
        | "wait_for_no_line"
        | "wait_for_dark"
        | "wait_for_out_of_range" => Some(false),
        _ => None,
    }
}

impl<'h> Interp<'h> {
    fn new_native(&mut self, dev: Dev) -> Rc<Native> {
        let id = self.gz.next_id;
        self.gz.next_id += 1;
        Rc::new(Native {
            id,
            dev: RefCell::new(dev),
        })
    }

    pub fn make_native(&mut self, dev: Dev) -> Value {
        Value::Native(self.new_native(dev))
    }

    /// Claim a pin for a device and configure it in the hardware.
    fn setup_pin(
        &mut self,
        owner: &Rc<Native>,
        bcm: u8,
        output: bool,
        pull: Pull,
        initial: Option<bool>,
    ) -> R<()> {
        if let Some(other) = self.gz.claimed.get(&bcm) {
            let desc = dev_repr(&other.dev.borrow());
            return err(
                "GPIOPinInUse",
                format!("pin GPIO{} is already in use by {}", bcm, desc),
            );
        }
        self.hw
            .setup(bcm, output, pull, initial)
            .map_err(|m| mk_err("GPIOZeroError", m))?;
        self.gz.claimed.insert(bcm, owner.clone());
        Ok(())
    }

    fn release_owned(&mut self, owner: &Rc<Native>) {
        let pins: Vec<u8> = self
            .gz
            .claimed
            .iter()
            .filter(|(_, o)| Rc::ptr_eq(o, owner))
            .map(|(p, _)| *p)
            .collect();
        for p in pins {
            self.hw.close(p);
            self.gz.claimed.remove(&p);
        }
    }

    fn register(&mut self, rc: &Rc<Native>) {
        self.sched.devices.push(rc.clone());
    }

    pub fn gz_cleanup_all(&mut self) {
        self.sched.tasks.clear();
        let pins: Vec<u8> = self.gz.claimed.keys().copied().collect();
        let mut pins = pins;
        pins.sort_unstable();
        for p in pins {
            self.hw.close(p);
        }
        self.gz.claimed.clear();
        self.sched.devices.clear();
    }

    // ------------------------------------------------------------ construction

    pub fn construct_native(
        &mut self,
        qname: &str,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        if qname == "RPi.GPIO.PWM" {
            return self.rpi_pwm_new(args, kw);
        }
        if qname == "datetime.datetime" {
            return err(
                "TypeError",
                "datetime() construction is not supported; use datetime.now()",
            );
        }
        let cls = qname.rsplit('.').next().unwrap_or(qname);
        match cls {
            "LED" => self.new_output(Kind::Led, cls, args, kw),
            "Buzzer" => self.new_output(Kind::Buzzer, cls, args, kw),
            "OutputDevice" => self.new_output(Kind::OutputDevice, cls, args, kw),
            "DigitalOutputDevice" => self.new_output(Kind::DigitalOutputDevice, cls, args, kw),
            "PWMLED" => self.new_output(Kind::PwmLed, cls, args, kw),
            "PWMOutputDevice" => self.new_output(Kind::PwmOutputDevice, cls, args, kw),
            "RGBLED" => self.new_rgb(args, kw),
            "TonalBuzzer" => self.new_tonal(args, kw),
            "Servo" => self.new_servo(false, args, kw),
            "AngularServo" => self.new_servo(true, args, kw),
            "Motor" => self.new_motor(args, kw),
            "Robot" => self.new_robot(args, kw),
            "LEDBoard" => self.new_board(Kind::LedBoard, &[], args, kw),
            "TrafficLights" => self.new_board(Kind::LedBoard, &["red", "amber", "green"], args, kw),
            "LEDBarGraph" => self.new_board(Kind::LedBarGraph, &[], args, kw),
            "Button" => self.new_input(Kind::Button, cls, args, kw),
            "DigitalInputDevice" => self.new_input(Kind::DigitalInputDevice, cls, args, kw),
            "InputDevice" => self.new_input(Kind::InputDevice, cls, args, kw),
            "MotionSensor" => self.new_input(Kind::MotionSensor, cls, args, kw),
            "LineSensor" => self.new_input(Kind::LineSensor, cls, args, kw),
            "LightSensor" => self.new_input(Kind::LightSensor, cls, args, kw),
            "DistanceSensor" => self.new_distance(args, kw),
            "RotaryEncoder" => self.new_encoder(args, kw),
            "Tone" => self.new_tone(args, kw),
            "SMBus" => Ok(self.smbus_new()),
            "W1ThermSensor" => self.w1_new(args, kw),
            _ => Err(mk_err(
                "NotSupported",
                format!("gpiozero.{} is not simulated in this Rust build yet", cls),
            )),
        }
    }

    fn new_output(
        &mut self,
        kind: Kind,
        cls: &str,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let pwm = kind.is_pwm_out();
        let sig: &[&str] = if pwm {
            &["pin", "active_high", "initial_value", "frequency"]
        } else {
            &["pin", "active_high", "initial_value"]
        };
        let s = bind_args(cls, sig, 1, args, kw)?;
        let pin = parse_pin(s[0].as_ref().unwrap())?;
        let active_high = opt_bool(&s[1], true);
        let initial: Option<f64> = match &s[2] {
            None => Some(0.0),
            Some(Value::None) => None,
            Some(v) => Some(num(v)?),
        };
        let freq = if pwm {
            opt_num(s.get(3).unwrap_or(&None), 100.0)?
        } else {
            100.0
        };
        if !(freq > 0.0 && freq.is_finite()) {
            return err("ValueError", "frequency must be greater than 0");
        }
        let dev = Dev {
            kind,
            pins: vec![pin],
            active_high,
            pwm,
            freq,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        let init_level = initial.map(|v| (v != 0.0) == active_high);
        self.setup_pin(
            &rc,
            pin,
            true,
            Pull::None,
            if pwm { Some(!active_high) } else { init_level },
        )?;
        if let Some(v) = initial {
            if pwm {
                self.check_pwm_value(v)?;
                self.gz_apply(&rc, [v, 0.0, 0.0]);
            } else {
                rc.dev.borrow_mut().vals[0] = (v != 0.0) as i32 as f64;
            }
        }
        self.register(&rc);
        Ok(Value::Native(rc))
    }

    fn new_rgb(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let s = bind_args(
            "RGBLED",
            &[
                "red",
                "green",
                "blue",
                "active_high",
                "initial_value",
                "pwm",
            ],
            3,
            args,
            kw,
        )?;
        let pins = [
            parse_pin(s[0].as_ref().unwrap())?,
            parse_pin(s[1].as_ref().unwrap())?,
            parse_pin(s[2].as_ref().unwrap())?,
        ];
        let active_high = opt_bool(&s[3], true);
        let pwm = opt_bool(&s[5], true);
        let init = match &s[4] {
            Some(v) if !matches!(v, Value::None) => self.rgb_of(v)?,
            _ => [0.0; 3],
        };
        let dev = Dev {
            kind: Kind::RgbLed,
            pins: pins.to_vec(),
            active_high,
            pwm,
            freq: 100.0,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        for p in pins {
            if let Err(e) = self.setup_pin(&rc, p, true, Pull::None, Some(!active_high)) {
                self.release_owned(&rc);
                return Err(e);
            }
        }
        if pwm || init.iter().any(|v| *v != 0.0) {
            self.gz_apply(&rc, init);
        } else {
            rc.dev.borrow_mut().vals = [
                (init[0] != 0.0) as i32 as f64,
                (init[1] != 0.0) as i32 as f64,
                (init[2] != 0.0) as i32 as f64,
            ];
        }
        self.register(&rc);
        Ok(Value::Native(rc))
    }

    fn new_tonal(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let s = bind_args(
            "TonalBuzzer",
            &["pin", "initial_value", "mid_tone", "octaves"],
            1,
            args,
            kw,
        )?;
        let pin = parse_pin(s[0].as_ref().unwrap())?;
        let mid = match &s[2] {
            Some(v) if !matches!(v, Value::None) => self.tone_freq(v)?,
            _ => 440.0,
        };
        let octaves = opt_num(&s[3], 1.0)?;
        let mut p = [0.0; 6];
        p[0] = mid;
        p[1] = octaves;
        let dev = Dev {
            kind: Kind::TonalBuzzer,
            pins: vec![pin],
            active_high: true,
            pwm: true,
            freq: mid,
            idle: true,
            p,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        self.setup_pin(&rc, pin, true, Pull::None, Some(false))?;
        if let Some(v) = &s[1] {
            if !matches!(v, Value::None) {
                let val = num(v)?;
                self.tonal_set_value(&rc, val)?;
            }
        }
        self.register(&rc);
        Ok(Value::Native(rc))
    }

    fn new_servo(&mut self, angular: bool, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let (cls, sig): (&str, &[&str]) = if angular {
            (
                "AngularServo",
                &[
                    "pin",
                    "initial_angle",
                    "min_angle",
                    "max_angle",
                    "min_pulse_width",
                    "max_pulse_width",
                    "frame_width",
                ],
            )
        } else {
            (
                "Servo",
                &[
                    "pin",
                    "initial_value",
                    "min_pulse_width",
                    "max_pulse_width",
                    "frame_width",
                ],
            )
        };
        let s = bind_args(cls, sig, 1, args, kw)?;
        let pin = parse_pin(s[0].as_ref().unwrap())?;
        let off = if angular { 1 } else { 0 };
        let min_pw = opt_num(&s[2 + off], 0.001)?;
        let max_pw = opt_num(&s[3 + off], 0.002)?;
        let frame = opt_num(&s[4 + off], 0.020)?;
        let mut p = [0.0; 6];
        p[0] = min_pw;
        p[1] = max_pw;
        p[2] = frame;
        let (min_a, max_a) = if angular {
            (opt_num(&s[2], -90.0)?, opt_num(&s[3], 90.0)?)
        } else {
            (-90.0, 90.0)
        };
        p[3] = min_a;
        p[4] = max_a;
        let kind = if angular {
            Kind::AngularServo
        } else {
            Kind::Servo
        };
        let dev = Dev {
            kind,
            pins: vec![pin],
            active_high: true,
            pwm: true,
            freq: 1.0 / frame,
            idle: true,
            p,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        self.setup_pin(&rc, pin, true, Pull::None, Some(false))?;
        let initial: Option<f64> = match &s[1] {
            None => Some(0.0),
            Some(Value::None) => None,
            Some(v) => Some(num(v)?),
        };
        if let Some(x) = initial {
            if angular {
                self.servo_set_angle(&rc, x)?;
            } else {
                self.servo_set_value(&rc, Some(x))?;
            }
        }
        self.register(&rc);
        Ok(Value::Native(rc))
    }

    fn new_motor(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let s = bind_args(
            "Motor",
            &["forward", "backward", "enable", "pwm"],
            2,
            args,
            kw,
        )?;
        self.motor_from(
            parse_pin(s[0].as_ref().unwrap())?,
            parse_pin(s[1].as_ref().unwrap())?,
            opt_bool(&s[3], true),
        )
    }

    fn motor_from(&mut self, f: u8, b: u8, pwm: bool) -> R<Value> {
        let dev = Dev {
            kind: Kind::Motor,
            pins: vec![f, b],
            active_high: true,
            pwm,
            freq: 100.0,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        for p in [f, b] {
            if let Err(e) = self.setup_pin(&rc, p, true, Pull::None, Some(false)) {
                self.release_owned(&rc);
                return Err(e);
            }
        }
        self.register(&rc);
        Ok(Value::Native(rc))
    }

    fn new_robot(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let s = bind_args("Robot", &["left", "right", "pwm"], 2, args, kw)?;
        let pwm = opt_bool(&s[2], true);
        let mut kids = Vec::new();
        for side in s.iter().take(2) {
            let pair = self.to_vec(side.as_ref().unwrap())?;
            if pair.len() != 2 {
                return err(
                    "ValueError",
                    "Robot motors need a (forward, backward) pair of pins",
                );
            }
            let m = self.motor_from(parse_pin(&pair[0])?, parse_pin(&pair[1])?, pwm)?;
            kids.push(m);
        }
        let dev = Dev {
            kind: Kind::Robot,
            children: kids,
            child_names: vec!["left_motor".into(), "right_motor".into()],
            active_high: true,
            pwm,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        Ok(Value::Native(rc))
    }

    fn new_board(
        &mut self,
        kind: Kind,
        names: &[&str],
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let mut pwm = false;
        let mut active_high = true;
        let mut initial: Option<Value> = None;
        let mut named: Vec<(String, Value)> = Vec::new();
        for (k, v) in kw {
            match &*k {
                "pwm" => pwm = truthy(&v),
                "active_high" => active_high = truthy(&v),
                "initial_value" => initial = Some(v),
                _ => named.push((k.to_string(), v)),
            }
        }
        let mut child_names: Vec<String> = Vec::new();
        let mut pins: Vec<Value> = Vec::new();
        if !names.is_empty() && !args.is_empty() {
            for (i, a) in args.into_iter().enumerate() {
                pins.push(a);
                child_names.push(names.get(i).map(|s| s.to_string()).unwrap_or_default());
            }
        } else {
            for a in args {
                pins.push(a);
                child_names.push(String::new());
            }
        }
        for (n, v) in named {
            pins.push(v);
            child_names.push(n);
        }
        if pins.is_empty() {
            return err("GPIOZeroError", "No pins given");
        }
        let cls = if pwm { "PWMLED" } else { "LED" };
        let mut kids = Vec::new();
        for p in pins {
            let mut kwargs: Vec<(Name, Value)> =
                vec![(Rc::from("active_high"), Value::Bool(active_high))];
            if let Some(i) = &initial {
                kwargs.push((Rc::from("initial_value"), i.clone()));
            }
            match self.construct_native(cls, vec![p], kwargs) {
                Ok(k) => kids.push(k),
                Err(e) => {
                    for k in &kids {
                        if let Value::Native(rc) = k {
                            let rc = rc.clone();
                            self.gz_close(&rc);
                        }
                    }
                    return Err(e);
                }
            }
        }
        let dev = Dev {
            kind,
            children: kids,
            child_names,
            pwm,
            active_high,
            ..Default::default()
        };
        Ok(self.make_native(dev))
    }

    fn new_input(
        &mut self,
        kind: Kind,
        cls: &str,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let sig: &[&str] = match kind {
            Kind::Button => &[
                "pin",
                "pull_up",
                "active_state",
                "bounce_time",
                "hold_time",
                "hold_repeat",
            ],
            Kind::MotionSensor | Kind::LineSensor => &[
                "pin",
                "queue_len",
                "sample_rate",
                "threshold",
                "partial",
                "pull_up",
            ],
            Kind::LightSensor => &[
                "pin",
                "queue_len",
                "charge_time_limit",
                "threshold",
                "partial",
            ],
            Kind::InputDevice => &["pin", "pull_up", "active_state"],
            _ => &["pin", "pull_up", "active_state", "bounce_time"],
        };
        let s = bind_args(cls, sig, 1, args, kw)?;
        let pin = parse_pin(s[0].as_ref().unwrap())?;
        let (pull_up, active_state): (Option<bool>, Option<bool>) = match kind {
            Kind::MotionSensor | Kind::LineSensor => (
                match s.get(5).cloned().flatten() {
                    None => Some(false),
                    Some(Value::None) => None,
                    Some(v) => Some(truthy(&v)),
                },
                None,
            ),
            Kind::LightSensor => (Some(false), None),
            _ => (
                match &s[1] {
                    None => Some(kind == Kind::Button),
                    Some(Value::None) => None,
                    Some(v) => Some(truthy(v)),
                },
                match &s[2] {
                    None | Some(Value::None) => None,
                    Some(v) => Some(truthy(v)),
                },
            ),
        };
        let active_level = match (pull_up, active_state) {
            (_, Some(a)) => a,
            (Some(pu), None) => !pu,
            (None, None) => {
                return err(
                    "InputDeviceError",
                    "pull_up=None requires active_state to be set explicitly",
                );
            }
        };
        let pull = match pull_up {
            Some(true) => Pull::Up,
            Some(false) => Pull::Down,
            None => Pull::None,
        };
        let hold_time = if kind == Kind::Button {
            opt_num(&s[4], 1.0)?
        } else {
            1.0
        };
        let hold_repeat = kind == Kind::Button && opt_bool(&s[5], false);
        let dev = Dev {
            kind,
            pins: vec![pin],
            pull_up,
            active_level,
            hold_time,
            hold_repeat,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        self.setup_pin(&rc, pin, false, pull, None)?;
        let level = self.hw.read(pin);
        rc.dev.borrow_mut().active = level == active_level;
        self.register(&rc);
        Ok(Value::Native(rc))
    }

    fn new_distance(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let s = bind_args(
            "DistanceSensor",
            &[
                "echo",
                "trigger",
                "queue_len",
                "max_distance",
                "threshold_distance",
                "partial",
            ],
            2,
            args,
            kw,
        )?;
        let echo = parse_pin(s[0].as_ref().unwrap())?;
        let trig = parse_pin(s[1].as_ref().unwrap())?;
        let mut p = [0.0; 6];
        p[0] = opt_num(&s[3], 1.0)?;
        p[1] = opt_num(&s[4], 0.3)?;
        let dev = Dev {
            kind: Kind::DistanceSensor,
            pins: vec![echo, trig],
            p,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        if let Err(e) = self
            .setup_pin(&rc, trig, true, Pull::None, Some(false))
            .and_then(|_| self.setup_pin(&rc, echo, false, Pull::None, None))
        {
            self.release_owned(&rc);
            return Err(e);
        }
        self.register(&rc);
        let d = self.gz_distance(&rc);
        rc.dev.borrow_mut().active = d < p[1];
        Ok(Value::Native(rc))
    }

    fn new_encoder(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let s = bind_args(
            "RotaryEncoder",
            &[
                "a",
                "b",
                "bounce_time",
                "max_steps",
                "threshold_steps",
                "wrap",
            ],
            2,
            args,
            kw,
        )?;
        let a = parse_pin(s[0].as_ref().unwrap())?;
        let b = parse_pin(s[1].as_ref().unwrap())?;
        let max_steps = match &s[3] {
            None => 16,
            Some(v) => crate::builtins::arg_int(v)?,
        };
        let dev = Dev {
            kind: Kind::RotaryEncoder,
            pins: vec![a, b],
            max_steps,
            wrap: opt_bool(&s[5], false),
            pull_up: Some(true),
            active_level: false,
            ..Default::default()
        };
        let rc = self.new_native(dev);
        for p in [a, b] {
            if let Err(e) = self.setup_pin(&rc, p, false, Pull::Up, None) {
                self.release_owned(&rc);
                return Err(e);
            }
        }
        self.register(&rc);
        Ok(Value::Native(rc))
    }

    fn new_tone(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let s = bind_args("Tone", &["value", "frequency", "midi", "note"], 0, args, kw)?;
        let f = if let Some(v) = &s[0] {
            self.tone_freq(v)?
        } else if let Some(v) = &s[1] {
            num(v)?
        } else if let Some(v) = &s[2] {
            midi_to_freq(num(v)?)
        } else if let Some(v) = &s[3] {
            self.tone_freq(v)?
        } else {
            return err(
                "TypeError",
                "Tone() requires one of value, frequency, midi or note",
            );
        };
        if f <= 0.0 {
            return err("ValueError", "Tone frequency must be positive");
        }
        let mut dev = Dev {
            kind: Kind::Tone,
            ..Default::default()
        };
        dev.vals[0] = f;
        Ok(self.make_native(dev))
    }

    /// Frequency of a Tone / note name / midi number / frequency.
    fn tone_freq(&mut self, v: &Value) -> R<f64> {
        match v {
            Value::Native(n) if n.dev.borrow().kind == Kind::Tone => Ok(n.dev.borrow().vals[0]),
            Value::Str(s) => match note_to_midi(s) {
                Some(m) => Ok(midi_to_freq(m as f64)),
                None => err(
                    "ValueError",
                    format!("Invalid note specification: {}", repr(v)),
                ),
            },
            Value::Int(i) => Ok(midi_to_freq(*i as f64)),
            Value::Float(f) => Ok(*f),
            other => err(
                "TypeError",
                format!(
                    "expected a Tone, note name or number, not {}",
                    type_name(other)
                ),
            ),
        }
    }

    // ------------------------------------------------------------ value helpers

    fn check_pwm_value(&self, v: f64) -> R<()> {
        if !(0.0..=1.0).contains(&v) {
            return err("OutputDeviceBadValue", "PWM value must be between 0 and 1");
        }
        Ok(())
    }

    fn rgb_of(&mut self, v: &Value) -> R<[f64; 3]> {
        let items = self.to_vec(v)?;
        if items.len() != 3 {
            return err(
                "ValueError",
                "color must be a sequence of three values (red, green, blue)",
            );
        }
        let mut out = [0.0; 3];
        for (i, x) in items.iter().enumerate() {
            let f = num(x)?;
            if !(0.0..=1.0).contains(&f) {
                return err(
                    "OutputDeviceBadValue",
                    "color components must be between 0 and 1",
                );
            }
            out[i] = f;
        }
        Ok(out)
    }

    /// Push values to the physical pins according to the device kind.
    pub fn gz_apply(&mut self, rc: &Rc<Native>, vals: [f64; 3]) {
        let (kind, pins, ah, pwm, freq) = {
            let d = rc.dev.borrow();
            (d.kind, d.pins.clone(), d.active_high, d.pwm, d.freq)
        };
        match kind {
            k if k.is_digital_out() => {
                let on = vals[0] != 0.0;
                self.hw.write(pins[0], on == ah);
                rc.dev.borrow_mut().vals[0] = on as i32 as f64;
            }
            k if k.is_pwm_out() => {
                let v = vals[0].clamp(0.0, 1.0);
                self.hw
                    .pwm(pins[0], if ah { v } else { 1.0 - v }, freq, false);
                rc.dev.borrow_mut().vals[0] = v;
            }
            Kind::RgbLed => {
                for i in 0..3 {
                    let v = vals[i].clamp(0.0, 1.0);
                    if pwm {
                        self.hw
                            .pwm(pins[i], if ah { v } else { 1.0 - v }, freq, false);
                    } else {
                        self.hw.write(pins[i], (v != 0.0) == ah);
                    }
                }
                let mut d = rc.dev.borrow_mut();
                d.vals = if pwm {
                    vals
                } else {
                    [
                        (vals[0] != 0.0) as i32 as f64,
                        (vals[1] != 0.0) as i32 as f64,
                        (vals[2] != 0.0) as i32 as f64,
                    ]
                };
            }
            _ => {}
        }
    }

    fn servo_set_value(&mut self, rc: &Rc<Native>, v: Option<f64>) -> R<()> {
        let (pin, p) = {
            let d = rc.dev.borrow();
            (d.pins[0], d.p)
        };
        match v {
            None => {
                self.hw.write(pin, false);
                rc.dev.borrow_mut().idle = true;
            }
            Some(x) => {
                if !(-1.0..=1.0).contains(&x) {
                    return err(
                        "OutputDeviceBadValue",
                        "Servo value must be between -1 and 1, or None",
                    );
                }
                let pulse = p[0] + (p[1] - p[0]) * (x + 1.0) / 2.0;
                let duty = (pulse / p[2]).clamp(0.0, 1.0);
                self.hw.pwm(pin, duty, 1.0 / p[2], false);
                let mut d = rc.dev.borrow_mut();
                d.idle = false;
                d.vals[0] = x;
            }
        }
        Ok(())
    }

    fn servo_set_angle(&mut self, rc: &Rc<Native>, angle: f64) -> R<()> {
        let (lo, hi) = {
            let d = rc.dev.borrow();
            (d.p[3], d.p[4])
        };
        let (a, b) = if lo < hi { (lo, hi) } else { (hi, lo) };
        if angle < a || angle > b {
            return err(
                "OutputDeviceBadValue",
                format!(
                    "angle must be between {} and {}, or None",
                    float_repr(lo),
                    float_repr(hi)
                ),
            );
        }
        let v = 2.0 * (angle - lo) / (hi - lo) - 1.0;
        self.servo_set_value(rc, Some(v))
    }

    fn tonal_set_value(&mut self, rc: &Rc<Native>, v: f64) -> R<()> {
        if !(-1.0..=1.0).contains(&v) {
            return err(
                "OutputDeviceBadValue",
                "TonalBuzzer value must be between -1 and 1, or None",
            );
        }
        let (mid, oct) = {
            let d = rc.dev.borrow();
            (d.p[0], d.p[1])
        };
        self.tonal_play_freq(rc, mid * 2f64.powf(v * oct))
    }

    fn tonal_play_freq(&mut self, rc: &Rc<Native>, f: f64) -> R<()> {
        let (pin, mid, oct) = {
            let d = rc.dev.borrow();
            (d.pins[0], d.p[0], d.p[1])
        };
        let (lo, hi) = (mid / 2f64.powf(oct), mid * 2f64.powf(oct));
        if !(f >= lo * 0.9999 && f <= hi * 1.0001) {
            return err("ValueError", "tone is out of the valid range");
        }
        self.hw.pwm(pin, 0.5, f, false);
        let mut d = rc.dev.borrow_mut();
        d.idle = false;
        d.freq = f;
        d.vals[0] = f;
        Ok(())
    }

    fn motor_apply(&mut self, rc: &Rc<Native>, v: f64) {
        let (pins, pwm) = {
            let d = rc.dev.borrow();
            (d.pins.clone(), d.pwm)
        };
        let (f, b) = (v.max(0.0), (-v).max(0.0));
        if pwm {
            self.hw.pwm(pins[0], f, 100.0, false);
            self.hw.pwm(pins[1], b, 100.0, false);
        } else {
            self.hw.write(pins[0], f != 0.0);
            self.hw.write(pins[1], b != 0.0);
        }
        rc.dev.borrow_mut().vals[0] = v;
    }

    fn gz_distance(&mut self, rc: &Rc<Native>) -> f64 {
        let (echo, trig, max) = {
            let d = rc.dev.borrow();
            (d.pins[0], d.pins[1], d.p[0])
        };
        match self.hw.distance(trig, echo) {
            Some(x) => x.min(max).max(0.0),
            None => max,
        }
    }

    /// Is a (digital/analogue) input device currently "active"?
    pub fn gz_is_active(&mut self, rc: &Rc<Native>) -> bool {
        let (kind, pin, level) = {
            let d = rc.dev.borrow();
            (d.kind, d.pins.first().copied().unwrap_or(0), d.active_level)
        };
        match kind {
            Kind::DistanceSensor => {
                let thr = rc.dev.borrow().p[1];
                self.gz_distance(rc) < thr
            }
            k if k.is_input() => self.hw.read(pin) == level,
            _ => rc.dev.borrow().vals[0] != 0.0,
        }
    }

    pub fn gz_close(&mut self, rc: &Rc<Native>) {
        if rc.dev.borrow().closed {
            return;
        }
        self.cancel_tasks(rc.id);
        let kids = rc.dev.borrow().children.clone();
        for k in kids {
            if let Value::Native(c) = k {
                self.gz_close(&c);
            }
        }
        self.release_owned(rc);
        rc.dev.borrow_mut().closed = true;
        self.sched.devices.retain(|d| !Rc::ptr_eq(d, rc));
    }

    // ------------------------------------------------------------ polling

    fn queue_callback(&mut self, cb: Value, dev: &Rc<Native>) {
        let args = if zero_arg_cb_count(&cb) >= 1 {
            vec![Value::Native(dev.clone())]
        } else {
            vec![]
        };
        self.sched.events.push_back((cb, args));
    }

    fn fire(&mut self, rc: &Rc<Native>, ev: &str) {
        let cb = rc
            .dev
            .borrow()
            .cbs
            .iter()
            .find(|(e, _)| *e == ev)
            .map(|(_, c)| c.clone());
        if let Some(cb) = cb {
            self.queue_callback(cb, rc);
        }
    }

    pub fn poll_devices(&mut self) {
        let now = self.hw.now();
        let n = self.sched.devices.len();
        for i in 0..n {
            let rc = match self.sched.devices.get(i) {
                Some(r) => r.clone(),
                None => break,
            };
            let (kind, closed, has_cb, pins, level_active) = {
                let d = rc.dev.borrow();
                (
                    d.kind,
                    d.closed,
                    !d.cbs.is_empty(),
                    d.pins.clone(),
                    d.active_level,
                )
            };
            if closed || !kind.is_input() {
                continue;
            }
            match kind {
                Kind::RotaryEncoder => {
                    let a = self.hw.read(pins[0]);
                    let b = self.hw.read(pins[1]);
                    self.encoder_step(&rc, b, a);
                }
                Kind::DistanceSensor => {
                    if !has_cb || now < rc.dev.borrow().next_poll {
                        continue;
                    }
                    rc.dev.borrow_mut().next_poll = now + 0.05;
                    let act = self.gz_is_active(&rc);
                    self.edge(&rc, act, now);
                }
                _ => {
                    if !has_cb {
                        continue;
                    }
                    let act = self.hw.read(pins[0]) == level_active;
                    self.edge(&rc, act, now);
                }
            }
            // held
            let due = {
                let d = rc.dev.borrow();
                d.held_deadline.map(|t| now >= t - 1e-9).unwrap_or(false)
            };
            if due {
                self.fire(&rc, "held");
                let mut d = rc.dev.borrow_mut();
                d.held_deadline = if d.hold_repeat {
                    d.held_deadline.map(|t| t + d.hold_time)
                } else {
                    None
                };
            }
        }
    }

    fn edge(&mut self, rc: &Rc<Native>, act: bool, now: f64) {
        let prev = rc.dev.borrow().active;
        if act == prev {
            return;
        }
        {
            let mut d = rc.dev.borrow_mut();
            d.active = act;
            d.held_deadline = if act && d.cbs.iter().any(|(e, _)| *e == "held") {
                Some(now + d.hold_time)
            } else {
                None
            };
        }
        self.fire(rc, if act { "act" } else { "deact" });
    }

    fn encoder_step(&mut self, rc: &Rc<Native>, a: bool, b: bool) {
        // Full-step quadrature decoder (state table).
        const START: u8 = 0;
        const CW_FINAL: u8 = 1;
        const CW_BEGIN: u8 = 2;
        const CW_NEXT: u8 = 3;
        const CCW_BEGIN: u8 = 4;
        const CCW_FINAL: u8 = 5;
        const CCW_NEXT: u8 = 6;
        const DIR_CW: u8 = 0x10;
        const DIR_CCW: u8 = 0x20;
        const T: [[u8; 4]; 7] = [
            [START, CW_BEGIN, CCW_BEGIN, START],
            [CW_NEXT, START, CW_FINAL, START | DIR_CW],
            [CW_NEXT, CW_BEGIN, START, START],
            [CW_NEXT, CW_BEGIN, CW_FINAL, START],
            [CCW_NEXT, START, CCW_BEGIN, START],
            [CCW_NEXT, CCW_FINAL, START, START | DIR_CCW],
            [CCW_NEXT, CCW_FINAL, CCW_BEGIN, START],
        ];
        let pin_state = ((b as usize) << 1) | (a as usize);
        let (st, max, wrap) = {
            let d = rc.dev.borrow();
            (d.enc_state, d.max_steps, d.wrap)
        };
        let ns = T[(st & 0x0f) as usize][pin_state];
        let dir = ns & 0x30;
        {
            rc.dev.borrow_mut().enc_state = ns & 0x0f;
        }
        if dir == 0 {
            return;
        }
        let cw = dir == DIR_CW;
        {
            let mut d = rc.dev.borrow_mut();
            let mut s = d.steps + if cw { 1 } else { -1 };
            if s > max {
                s = if wrap { -max } else { max };
            } else if s < -max {
                s = if wrap { max } else { -max };
            }
            d.steps = s;
        }
        self.fire(rc, "rot");
        self.fire(rc, if cw { "cw" } else { "ccw" });
    }

    pub fn gz_has_callbacks(&self) -> bool {
        self.sched.devices.iter().any(|d| {
            let d = d.dev.borrow();
            !d.closed && !d.cbs.is_empty()
        })
    }

    pub fn gz_needs_poll(&self) -> bool {
        self.sched.devices.iter().any(|d| {
            let d = d.dev.borrow();
            !d.closed && (!d.cbs.is_empty() || d.kind == Kind::RotaryEncoder)
        })
    }

    pub fn gz_needs_fast_poll(&self) -> bool {
        self.sched
            .devices
            .iter()
            .any(|d| d.dev.borrow().kind == Kind::RotaryEncoder)
    }

    pub fn gz_next_deadline(&self) -> f64 {
        let mut t = f64::INFINITY;
        for d in &self.sched.devices {
            let d = d.dev.borrow();
            if let Some(h) = d.held_deadline {
                t = t.min(h);
            }
            if d.kind == Kind::DistanceSensor && !d.cbs.is_empty() {
                t = t.min(d.next_poll);
            }
        }
        t
    }

    // ------------------------------------------------------------ attributes

    pub fn native_iter(&mut self, rc: &Rc<Native>) -> Option<Vec<Value>> {
        if rc.dev.borrow().kind == Kind::File {
            return Some(self.file_lines(rc));
        }
        let d = rc.dev.borrow();
        if matches!(d.kind, Kind::LedBoard | Kind::LedBarGraph) {
            Some(d.children.clone())
        } else {
            None
        }
    }

    pub fn native_get_item(&mut self, rc: &Rc<Native>, idx: &Value) -> R<Option<Value>> {
        let kids = {
            let d = rc.dev.borrow();
            if !matches!(d.kind, Kind::LedBoard | Kind::LedBarGraph) {
                return Ok(None);
            }
            d.children.clone()
        };
        if let Value::Slice(s) = idx {
            let pos = crate::ops::slice_positions(kids.len(), &s.0, &s.1, &s.2)?;
            return Ok(Some(new_tuple(
                pos.into_iter().map(|i| kids[i].clone()).collect(),
            )));
        }
        let i = crate::builtins::arg_int(idx)?;
        let j = if i < 0 { i + kids.len() as i64 } else { i };
        if j < 0 || j as usize >= kids.len() {
            return err("IndexError", "list index out of range");
        }
        Ok(Some(kids[j as usize].clone()))
    }

    fn value_of(&mut self, rc: &Rc<Native>) -> Value {
        let d = rc.dev.borrow();
        match d.kind {
            k if k.is_digital_out() => Value::Int(d.vals[0] as i64),
            k if k.is_pwm_out() => Value::Float(d.vals[0]),
            Kind::RgbLed => {
                if d.pwm {
                    new_tuple(d.vals.iter().map(|v| Value::Float(*v)).collect())
                } else {
                    new_tuple(d.vals.iter().map(|v| Value::Int(*v as i64)).collect())
                }
            }
            Kind::Servo | Kind::AngularServo => {
                if d.idle {
                    Value::None
                } else {
                    Value::Float(d.vals[0])
                }
            }
            Kind::TonalBuzzer => {
                if d.idle {
                    Value::None
                } else {
                    Value::Float((d.vals[0] / d.p[0]).log2() / d.p[1])
                }
            }
            Kind::Motor => Value::Float(d.vals[0]),
            Kind::Robot | Kind::LedBoard => {
                let kids = d.children.clone();
                drop(d);
                let mut out = Vec::new();
                for k in kids {
                    if let Value::Native(c) = k {
                        out.push(self.value_of(&c));
                    }
                }
                new_tuple(out)
            }
            Kind::LedBarGraph => Value::Float(d.vals[0]),
            Kind::DistanceSensor => {
                let max = d.p[0];
                drop(d);
                Value::Float(self.gz_distance(rc) / max)
            }
            Kind::RotaryEncoder => Value::Float(d.steps as f64 / d.max_steps as f64),
            k if k.is_input() => {
                drop(d);
                Value::Int(self.gz_is_active(rc) as i64)
            }
            _ => Value::None,
        }
    }

    pub fn native_get_attr(&mut self, obj: &Value, rc: &Rc<Native>, name: &Name) -> R<Value> {
        let n: &str = name;
        let kind = rc.dev.borrow().kind;
        if kind == Kind::Tone {
            let f = rc.dev.borrow().vals[0];
            match n {
                "frequency" => return Ok(Value::Float(f)),
                "midi" => return Ok(Value::Int(freq_to_midi(f).round() as i64)),
                "note" => return Ok(new_string(freq_to_note(f))),
                _ => {}
            }
        }
        if kind == Kind::DateTime {
            if let Some(v) = self.datetime_attr(rc, n) {
                return Ok(v);
            }
        }
        if let Some(ev) = event_for_attr(n) {
            return Ok(rc
                .dev
                .borrow()
                .cbs
                .iter()
                .find(|(e, _)| *e == ev)
                .map(|(_, c)| c.clone())
                .unwrap_or(Value::None));
        }
        let closed = rc.dev.borrow().closed;
        match n {
            "closed" => return Ok(Value::Bool(closed)),
            "pin" => {
                let d = rc.dev.borrow();
                if let Some(p) = d.pins.first() {
                    return Ok(new_string(format!("GPIO{}", p)));
                }
            }
            "pins" => {
                let d = rc.dev.borrow();
                return Ok(new_tuple(
                    d.pins
                        .iter()
                        .map(|p| new_string(format!("GPIO{}", p)))
                        .collect(),
                ));
            }
            "active_high" if kind != Kind::Tone => {
                return Ok(Value::Bool(rc.dev.borrow().active_high))
            }
            "pull_up" if kind.is_input() => {
                return Ok(rc
                    .dev
                    .borrow()
                    .pull_up
                    .map(Value::Bool)
                    .unwrap_or(Value::None))
            }
            "frequency" if matches!(kind, Kind::PwmLed | Kind::PwmOutputDevice | Kind::RgbLed) => {
                return Ok(Value::Float(rc.dev.borrow().freq))
            }
            _ => {}
        }
        if closed && matches!(n, "value" | "is_active" | "is_lit" | "is_pressed") {
            return err(
                "GPIODeviceClosed",
                format!("{} is closed or uninitialized", kind.name()),
            );
        }
        match n {
            "value" => return Ok(self.value_of(rc)),
            "is_active" | "is_lit" | "is_pressed" | "motion_detected" | "light_detected"
            | "line_detected" | "in_range" | "is_held" => {
                if kind.is_input() {
                    if n == "is_held" {
                        return Ok(Value::Bool(
                            rc.dev.borrow().held_deadline.is_some() && self.gz_is_active(rc),
                        ));
                    }
                    return Ok(Value::Bool(self.gz_is_active(rc)));
                }
                let d = rc.dev.borrow();
                match kind {
                    Kind::Servo | Kind::AngularServo | Kind::TonalBuzzer => {
                        return Ok(Value::Bool(!d.idle))
                    }
                    Kind::LedBoard | Kind::LedBarGraph | Kind::Robot => {
                        let kids = d.children.clone();
                        drop(d);
                        for k in kids {
                            if let Value::Native(c) = k {
                                if c.dev.borrow().vals[0] != 0.0 {
                                    return Ok(Value::Bool(true));
                                }
                            }
                        }
                        return Ok(Value::Bool(false));
                    }
                    Kind::RgbLed => return Ok(Value::Bool(d.vals.iter().any(|v| *v != 0.0))),
                    _ => return Ok(Value::Bool(d.vals[0] != 0.0)),
                }
            }
            "color" if kind == Kind::RgbLed => return Ok(self.value_of(rc)),
            "red" | "green" | "blue" if kind == Kind::RgbLed => {
                let i = match n {
                    "red" => 0,
                    "green" => 1,
                    _ => 2,
                };
                return Ok(Value::Float(rc.dev.borrow().vals[i]));
            }
            "angle" if kind == Kind::AngularServo => {
                let d = rc.dev.borrow();
                if d.idle {
                    return Ok(Value::None);
                }
                let (lo, hi) = (d.p[3], d.p[4]);
                return Ok(Value::Float(lo + (d.vals[0] + 1.0) / 2.0 * (hi - lo)));
            }
            "min_angle" if kind == Kind::AngularServo => {
                return Ok(Value::Float(rc.dev.borrow().p[3]))
            }
            "max_angle" if kind == Kind::AngularServo => {
                return Ok(Value::Float(rc.dev.borrow().p[4]))
            }
            "min_pulse_width" if matches!(kind, Kind::Servo | Kind::AngularServo) => {
                return Ok(Value::Float(rc.dev.borrow().p[0]))
            }
            "max_pulse_width" if matches!(kind, Kind::Servo | Kind::AngularServo) => {
                return Ok(Value::Float(rc.dev.borrow().p[1]))
            }
            "frame_width" if matches!(kind, Kind::Servo | Kind::AngularServo) => {
                return Ok(Value::Float(rc.dev.borrow().p[2]))
            }
            "distance" if kind == Kind::DistanceSensor => {
                return Ok(Value::Float(self.gz_distance(rc)))
            }
            "max_distance" if kind == Kind::DistanceSensor => {
                return Ok(Value::Float(rc.dev.borrow().p[0]))
            }
            "threshold_distance" if kind == Kind::DistanceSensor => {
                return Ok(Value::Float(rc.dev.borrow().p[1]))
            }
            "steps" if kind == Kind::RotaryEncoder => {
                self.poll_encoder_now(rc);
                return Ok(Value::Int(rc.dev.borrow().steps));
            }
            "max_steps" if kind == Kind::RotaryEncoder => {
                return Ok(Value::Int(rc.dev.borrow().max_steps))
            }
            "hold_time" if kind == Kind::Button => {
                return Ok(Value::Float(rc.dev.borrow().hold_time))
            }
            "hold_repeat" if kind == Kind::Button => {
                return Ok(Value::Bool(rc.dev.borrow().hold_repeat))
            }
            "leds" if matches!(kind, Kind::LedBoard | Kind::LedBarGraph) => {
                return Ok(new_tuple(rc.dev.borrow().children.clone()))
            }
            "left_motor" | "right_motor" if kind == Kind::Robot => {
                let d = rc.dev.borrow();
                return Ok(d.children[if n == "left_motor" { 0 } else { 1 }].clone());
            }
            "mid_tone" | "min_tone" | "max_tone" | "tone" if kind == Kind::TonalBuzzer => {
                let (mid, oct, idle, f) = {
                    let d = rc.dev.borrow();
                    (d.p[0], d.p[1], d.idle, d.vals[0])
                };
                let freq = match n {
                    "mid_tone" => mid,
                    "min_tone" => mid / 2f64.powf(oct),
                    "max_tone" => mid * 2f64.powf(oct),
                    _ => {
                        if idle {
                            return Ok(Value::None);
                        }
                        f
                    }
                };
                let mut t = Dev {
                    kind: Kind::Tone,
                    ..Default::default()
                };
                t.vals[0] = freq;
                return Ok(self.make_native(t));
            }
            "octaves" if kind == Kind::TonalBuzzer => {
                return Ok(Value::Float(rc.dev.borrow().p[1]))
            }
            _ => {}
        }
        // named children of boards
        if matches!(kind, Kind::LedBoard) {
            let d = rc.dev.borrow();
            if let Some(i) = d.child_names.iter().position(|c| c == n) {
                return Ok(d.children[i].clone());
            }
        }
        if method_names(kind).contains(&n) {
            return Ok(Value::Bound(Rc::new((obj.clone(), name.clone()))));
        }
        if let Some(v) = rc.dev.borrow().extra.get(name) {
            return Ok(v.clone());
        }
        let mut e = PyErr::new(
            "AttributeError",
            format!("'{}' object has no attribute '{}'", kind.name(), n),
        );
        let mut cands: Vec<String> = method_names(kind).iter().map(|s| s.to_string()).collect();
        cands.extend(
            ["value", "is_active", "pin", "closed"]
                .iter()
                .map(|s| s.to_string()),
        );
        e.hint = crate::suggest::suggest(n, &cands);
        Err(Exc::Raise(Box::new(e)))
    }

    fn poll_encoder_now(&mut self, rc: &Rc<Native>) {
        let pins = rc.dev.borrow().pins.clone();
        if pins.len() == 2 {
            let a = self.hw.read(pins[0]);
            let b = self.hw.read(pins[1]);
            self.encoder_step(rc, b, a);
        }
    }

    fn stop_blink(&mut self, rc: &Rc<Native>) {
        self.cancel_tasks(rc.id);
    }

    /// Set the logical value of an output-like device from a Python value.
    fn set_value(&mut self, rc: &Rc<Native>, v: &Value) -> R<()> {
        let kind = rc.dev.borrow().kind;
        if rc.dev.borrow().closed {
            return err(
                "GPIODeviceClosed",
                format!("{} is closed or uninitialized", kind.name()),
            );
        }
        match kind {
            k if k.is_digital_out() => {
                let on = match v {
                    Value::None => false,
                    v => truthy(v),
                };
                self.stop_blink(rc);
                self.gz_apply(rc, [on as i32 as f64, 0.0, 0.0]);
            }
            k if k.is_pwm_out() => {
                let f = num(v)?;
                self.check_pwm_value(f)?;
                self.stop_blink(rc);
                self.gz_apply(rc, [f, 0.0, 0.0]);
            }
            Kind::RgbLed => {
                let c = self.rgb_of(v)?;
                self.stop_blink(rc);
                self.gz_apply(rc, c);
            }
            Kind::Servo => {
                self.stop_blink(rc);
                match v {
                    Value::None => self.servo_set_value(rc, None)?,
                    v => self.servo_set_value(rc, Some(num(v)?))?,
                }
            }
            Kind::AngularServo => match v {
                Value::None => self.servo_set_value(rc, None)?,
                v => {
                    let x = num(v)?;
                    if !(-1.0..=1.0).contains(&x) {
                        return err(
                            "OutputDeviceBadValue",
                            "AngularServo value must be between -1 and 1, or None",
                        );
                    }
                    self.servo_set_value(rc, Some(x))?
                }
            },
            Kind::TonalBuzzer => match v {
                Value::None => self.tonal_stop(rc),
                v => self.tonal_set_value(rc, num(v)?)?,
            },
            Kind::Motor => {
                let f = num(v)?;
                if !(-1.0..=1.0).contains(&f) {
                    return err(
                        "OutputDeviceBadValue",
                        "Motor value must be between -1 and 1",
                    );
                }
                self.motor_apply(rc, f);
            }
            Kind::Robot => {
                let items = self.to_vec(v)?;
                let kids = rc.dev.borrow().children.clone();
                if items.len() != 2 {
                    return err("ValueError", "Robot value must be a (left, right) pair");
                }
                for (k, x) in kids.iter().zip(items.iter()) {
                    if let Value::Native(m) = k {
                        let f = num(x)?;
                        self.motor_apply(m, f.clamp(-1.0, 1.0));
                    }
                }
            }
            Kind::LedBoard => {
                let items = self.to_vec(v)?;
                let kids = rc.dev.borrow().children.clone();
                if items.len() != kids.len() {
                    return err(
                        "ValueError",
                        format!("value must be a sequence of {} items", kids.len()),
                    );
                }
                self.stop_blink(rc);
                for (k, x) in kids.iter().zip(items.iter()) {
                    if let Value::Native(c) = k {
                        let c = c.clone();
                        self.set_value(&c, x)?;
                    }
                }
            }
            Kind::LedBarGraph => {
                let f = num(v)?;
                if !(-1.0..=1.0).contains(&f) {
                    return err(
                        "OutputDeviceBadValue",
                        "LEDBarGraph value must be between -1 and 1",
                    );
                }
                self.bar_set(rc, f)?;
            }
            _ => {
                return err(
                    "AttributeError",
                    format!("can't set attribute 'value' on '{}'", kind.name()),
                )
            }
        }
        Ok(())
    }

    fn bar_set(&mut self, rc: &Rc<Native>, f: f64) -> R<()> {
        let (kids, pwm) = {
            let d = rc.dev.borrow();
            (d.children.clone(), d.pwm)
        };
        let n = kids.len();
        let lit = f.abs() * n as f64;
        for (i, k) in kids.iter().enumerate() {
            let pos = if f >= 0.0 { i } else { n - 1 - i };
            let v = (lit - pos as f64).clamp(0.0, 1.0);
            if let Value::Native(c) = k {
                let c = c.clone();
                self.cancel_tasks(c.id);
                self.gz_apply(
                    &c,
                    [if pwm { v } else { (v >= 1.0) as i32 as f64 }, 0.0, 0.0],
                );
            }
        }
        rc.dev.borrow_mut().vals[0] = f;
        Ok(())
    }

    fn tonal_stop(&mut self, rc: &Rc<Native>) {
        let pin = rc.dev.borrow().pins[0];
        self.hw.write(pin, false);
        rc.dev.borrow_mut().idle = true;
    }

    pub fn native_set_attr(
        &mut self,
        _obj: &Value,
        rc: &Rc<Native>,
        name: &Name,
        v: Value,
    ) -> R<()> {
        let n: &str = name;
        let kind = rc.dev.borrow().kind;
        if let Some(ev) = event_for_attr(n) {
            let cb = match &v {
                Value::None => None,
                Value::Func(_)
                | Value::BoundFn(_)
                | Value::Builtin(_)
                | Value::Bound(_)
                | Value::Instance(_) => Some(v.clone()),
                _ => return err("BadEventHandler", "value must be None or a callable"),
            };
            let act = if kind.is_input() {
                Some(self.gz_is_active(rc))
            } else {
                None
            };
            let mut d = rc.dev.borrow_mut();
            d.cbs.retain(|(e, _)| *e != ev);
            if let Some(cb) = cb {
                d.cbs.push((ev, cb));
            }
            if let Some(a) = act {
                d.active = a;
            }
            return Ok(());
        }
        match n {
            "value" | "color" => return self.set_value(rc, &v),
            "angle" if kind == Kind::AngularServo => {
                return match v {
                    Value::None => self.servo_set_value(rc, None),
                    v => {
                        let a = num(&v)?;
                        self.servo_set_angle(rc, a)
                    }
                };
            }
            "red" | "green" | "blue" if kind == Kind::RgbLed => {
                let i = match n {
                    "red" => 0,
                    "green" => 1,
                    _ => 2,
                };
                let f = num(&v)?;
                if !(0.0..=1.0).contains(&f) {
                    return err(
                        "OutputDeviceBadValue",
                        "color components must be between 0 and 1",
                    );
                }
                let mut vals = rc.dev.borrow().vals;
                vals[i] = f;
                self.stop_blink(rc);
                self.gz_apply(rc, vals);
                return Ok(());
            }
            "steps" if kind == Kind::RotaryEncoder => {
                rc.dev.borrow_mut().steps = crate::builtins::arg_int(&v)?;
                return Ok(());
            }
            "hold_time" if kind == Kind::Button => {
                rc.dev.borrow_mut().hold_time = num(&v)?;
                return Ok(());
            }
            "hold_repeat" if kind == Kind::Button => {
                rc.dev.borrow_mut().hold_repeat = truthy(&v);
                return Ok(());
            }
            "threshold_distance" if kind == Kind::DistanceSensor => {
                rc.dev.borrow_mut().p[1] = num(&v)?;
                return Ok(());
            }
            "max_distance" if kind == Kind::DistanceSensor => {
                rc.dev.borrow_mut().p[0] = num(&v)?;
                return Ok(());
            }
            "frequency" if matches!(kind, Kind::PwmLed | Kind::PwmOutputDevice) => {
                let f = num(&v)?;
                if !(f > 0.0 && f.is_finite()) {
                    return err("ValueError", "frequency must be greater than 0");
                }
                rc.dev.borrow_mut().freq = f;
                let cur = rc.dev.borrow().vals;
                self.gz_apply(rc, cur);
                return Ok(());
            }
            "pin" | "closed" | "pins" | "is_active" | "is_lit" | "is_pressed" => {
                return err("AttributeError", format!("can't set attribute '{}'", n));
            }
            _ => {}
        }
        rc.dev.borrow_mut().extra.insert(name.clone(), v);
        Ok(())
    }

    pub fn native_class_attr(&mut self, cls: &Rc<str>, name: &Name) -> R<Value> {
        let c = cls.rsplit('.').next().unwrap_or(cls);
        match (c, &**name) {
            ("W1ThermSensor", "get_available_sensors") => Ok(Value::Builtin(Rc::from(
                "w1thermsensor.get_available_sensors",
            ))),
            ("Tone", "from_frequency") => {
                Ok(Value::Builtin(Rc::from("gpiozero.Tone.from_frequency")))
            }
            ("Tone", "from_midi") => Ok(Value::Builtin(Rc::from("gpiozero.Tone.from_midi"))),
            ("Tone", "from_note") => Ok(Value::Builtin(Rc::from("gpiozero.Tone.from_note"))),
            ("datetime", "now") | ("datetime", "today") | ("datetime", "utcnow") => {
                Ok(Value::Builtin(Rc::from("datetime.now")))
            }
            (_, "__name__") => Ok(Value::Str(Rc::from(c))),
            _ => err(
                "AttributeError",
                format!("type object '{}' has no attribute '{}'", c, name),
            ),
        }
    }

    // ------------------------------------------------------------ methods

    pub fn native_call_method(
        &mut self,
        obj: &Value,
        rc: &Rc<Native>,
        name: &Name,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let n: &str = name;
        let kind = rc.dev.borrow().kind;
        match kind {
            Kind::SmBus => return self.smbus_method(rc, n, args),
            Kind::W1 => return self.w1_method(rc, n, args, kw),
            Kind::File => return self.file_method(rc, n, args),
            Kind::CsvWriter => return self.csv_method(rc, n, args),
            _ => {}
        }
        if kind == Kind::RpiPwm {
            return self.rpi_pwm_method(rc, n, args);
        }
        if kind == Kind::DateTime {
            return self.datetime_method(rc, n, args);
        }
        if kind == Kind::Tone {
            return match n {
                "up" | "down" => {
                    let k = args.first().map(num).transpose()?.unwrap_or(1.0);
                    let f = rc.dev.borrow().vals[0];
                    let nf = midi_to_freq(freq_to_midi(f) + if n == "up" { k } else { -k });
                    let mut t = Dev {
                        kind: Kind::Tone,
                        ..Default::default()
                    };
                    t.vals[0] = nf;
                    Ok(self.make_native(t))
                }
                _ => err(
                    "AttributeError",
                    format!("'Tone' object has no attribute '{}'", n),
                ),
            };
        }
        if n == "close" {
            self.gz_close(rc);
            return Ok(Value::None);
        }
        if !method_names(kind).contains(&n) {
            return self
                .native_get_attr(obj, rc, name)
                .and_then(|v| self.call_value(&v, args, kw));
        }
        if rc.dev.borrow().closed {
            return err(
                "GPIODeviceClosed",
                format!("{} is closed or uninitialized", kind.name()),
            );
        }
        if let Some(pol) = wait_polarity(n) {
            let timeout = match args
                .first()
                .cloned()
                .or_else(|| crate::builtins::kwget(&kw, "timeout"))
            {
                None | Some(Value::None) => None,
                Some(v) => Some(num(&v)?),
            };
            let deadline = timeout.map(|t| self.hw.now() + t);
            let r = rc.clone();
            let met = self.wait_loop(deadline, true, &mut |it| Ok(it.gz_is_active(&r) == pol))?;
            return Ok(Value::Bool(met));
        }
        match (kind, n) {
            (Kind::RotaryEncoder, "wait_for_rotate") => {
                let start = rc.dev.borrow().steps;
                let timeout = match args.first() {
                    None | Some(Value::None) => None,
                    Some(v) => Some(num(v)?),
                };
                let deadline = timeout.map(|t| self.hw.now() + t);
                let r = rc.clone();
                let met =
                    self.wait_loop(deadline, true, &mut |_| Ok(r.dev.borrow().steps != start))?;
                Ok(Value::Bool(met))
            }
            (_, "on") => {
                match kind {
                    Kind::RgbLed => self.set_value(rc, &new_tuple(vec![Value::Float(1.0); 3]))?,
                    Kind::LedBoard | Kind::LedBarGraph => {
                        if kind == Kind::LedBarGraph {
                            self.bar_set(rc, 1.0)?;
                        } else {
                            self.board_each(rc, "on", &args)?;
                        }
                    }
                    _ => self.set_value(rc, &Value::Float(1.0))?,
                }
                Ok(Value::None)
            }
            (_, "off") => {
                match kind {
                    Kind::RgbLed => self.set_value(rc, &new_tuple(vec![Value::Float(0.0); 3]))?,
                    Kind::LedBarGraph => self.bar_set(rc, 0.0)?,
                    Kind::LedBoard => self.board_each(rc, "off", &args)?,
                    _ => self.set_value(rc, &Value::Float(0.0))?,
                }
                Ok(Value::None)
            }
            (_, "toggle") => {
                match kind {
                    Kind::RgbLed => {
                        let v = rc.dev.borrow().vals;
                        self.set_value(
                            rc,
                            &new_tuple(v.iter().map(|x| Value::Float(1.0 - x)).collect()),
                        )?;
                    }
                    Kind::LedBoard => self.board_each(rc, "toggle", &args)?,
                    Kind::LedBarGraph => {
                        let v = rc.dev.borrow().vals[0];
                        self.bar_set(rc, 1.0 - v)?;
                    }
                    k if k.is_pwm_out() => {
                        let v = rc.dev.borrow().vals[0];
                        self.set_value(rc, &Value::Float(1.0 - v))?;
                    }
                    _ => {
                        let v = rc.dev.borrow().vals[0];
                        self.set_value(rc, &Value::Float(if v != 0.0 { 0.0 } else { 1.0 }))?;
                    }
                }
                Ok(Value::None)
            }
            (_, "blink") | (_, "beep") | (_, "pulse") => self.start_blink(rc, kind, n, args, kw),
            (Kind::Servo | Kind::AngularServo, "min") => {
                self.stop_blink(rc);
                self.servo_set_value(rc, Some(-1.0))?;
                Ok(Value::None)
            }
            (Kind::Servo | Kind::AngularServo, "mid") => {
                self.servo_set_value(rc, Some(0.0))?;
                Ok(Value::None)
            }
            (Kind::Servo | Kind::AngularServo, "max") => {
                self.servo_set_value(rc, Some(1.0))?;
                Ok(Value::None)
            }
            (Kind::Servo | Kind::AngularServo, "detach") => {
                self.servo_set_value(rc, None)?;
                Ok(Value::None)
            }
            (Kind::TonalBuzzer, "play") => {
                let t = args
                    .first()
                    .cloned()
                    .or_else(|| crate::builtins::kwget(&kw, "tone"))
                    .ok_or_else(|| {
                        mk_err(
                            "TypeError",
                            "play() missing 1 required positional argument: 'tone'",
                        )
                    })?;
                if matches!(t, Value::None) {
                    self.tonal_stop(rc);
                } else {
                    let f = self.tone_freq(&t)?;
                    self.tonal_play_freq(rc, f)?;
                }
                Ok(Value::None)
            }
            (Kind::TonalBuzzer, "stop") => {
                self.tonal_stop(rc);
                Ok(Value::None)
            }
            (Kind::Motor, "forward") | (Kind::Motor, "backward") => {
                let sp = match args
                    .first()
                    .cloned()
                    .or_else(|| crate::builtins::kwget(&kw, "speed"))
                {
                    Some(v) => num(&v)?,
                    None => 1.0,
                };
                if !(0.0..=1.0).contains(&sp) {
                    return err("OutputDeviceBadValue", "speed must be between 0 and 1");
                }
                self.motor_apply(rc, if n == "forward" { sp } else { -sp });
                Ok(Value::None)
            }
            (Kind::Motor, "reverse") => {
                let v = rc.dev.borrow().vals[0];
                self.motor_apply(rc, -v);
                Ok(Value::None)
            }
            (Kind::Motor, "stop") => {
                self.motor_apply(rc, 0.0);
                Ok(Value::None)
            }
            (Kind::Robot, _) => self.robot_method(rc, n, args, kw),
            _ => err(
                "AttributeError",
                format!("'{}' object has no attribute '{}'", kind.name(), n),
            ),
        }
    }

    fn board_each(&mut self, rc: &Rc<Native>, op: &str, args: &[Value]) -> R<()> {
        let kids = rc.dev.borrow().children.clone();
        self.stop_blink(rc);
        let targets: Vec<usize> = if args.is_empty() {
            (0..kids.len()).collect()
        } else {
            let mut t = Vec::new();
            for a in args {
                let i = crate::builtins::arg_int(a)?;
                let j = if i < 0 { i + kids.len() as i64 } else { i };
                if j < 0 || j as usize >= kids.len() {
                    return err("IndexError", "list index out of range");
                }
                t.push(j as usize);
            }
            t
        };
        for i in targets {
            if let Value::Native(c) = &kids[i] {
                let c = c.clone();
                self.native_call_method(&kids[i], &c, &Rc::from(op), vec![], vec![])?;
            }
        }
        Ok(())
    }

    fn robot_method(
        &mut self,
        rc: &Rc<Native>,
        n: &str,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        let kids = rc.dev.borrow().children.clone();
        let (l, r) = match (&kids[0], &kids[1]) {
            (Value::Native(l), Value::Native(r)) => (l.clone(), r.clone()),
            _ => return Ok(Value::None),
        };
        let speed = match args
            .first()
            .cloned()
            .or_else(|| crate::builtins::kwget(&kw, "speed"))
        {
            Some(v) => num(&v)?,
            None => 1.0,
        };
        if !(0.0..=1.0).contains(&speed) {
            return err("OutputDeviceBadValue", "speed must be between 0 and 1");
        }
        let curve_l = crate::builtins::kwget(&kw, "curve_left")
            .map(|v| num(&v))
            .transpose()?
            .unwrap_or(0.0);
        let curve_r = crate::builtins::kwget(&kw, "curve_right")
            .map(|v| num(&v))
            .transpose()?
            .unwrap_or(0.0);
        match n {
            "forward" => {
                self.motor_apply(&l, speed * (1.0 - curve_l));
                self.motor_apply(&r, speed * (1.0 - curve_r));
            }
            "backward" => {
                self.motor_apply(&l, -speed * (1.0 - curve_l));
                self.motor_apply(&r, -speed * (1.0 - curve_r));
            }
            "left" => {
                self.motor_apply(&l, -speed);
                self.motor_apply(&r, speed);
            }
            "right" => {
                self.motor_apply(&l, speed);
                self.motor_apply(&r, -speed);
            }
            "reverse" => {
                for m in [&l, &r] {
                    let v = m.dev.borrow().vals[0];
                    self.motor_apply(m, -v);
                }
            }
            _ => {
                self.motor_apply(&l, 0.0);
                self.motor_apply(&r, 0.0);
            }
        }
        Ok(Value::None)
    }

    fn start_blink(
        &mut self,
        rc: &Rc<Native>,
        kind: Kind,
        n: &str,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        if n == "beep"
            && kind != Kind::Buzzer
            && kind != Kind::DigitalOutputDevice
            && kind != Kind::OutputDevice
        {
            return err(
                "AttributeError",
                format!("'{}' object has no attribute 'beep'", kind.name()),
            );
        }
        if n == "pulse" && !(kind.is_pwm_out() || kind == Kind::RgbLed || kind == Kind::LedBoard) {
            return err(
                "AttributeError",
                format!("'{}' object has no attribute 'pulse'", kind.name()),
            );
        }
        let fading = kind.is_pwm_out()
            || kind == Kind::RgbLed
            || (kind == Kind::LedBoard && rc.dev.borrow().pwm);
        let sig: &[&str] = match (n, kind) {
            ("pulse", Kind::RgbLed) => &[
                "fade_in_time",
                "fade_out_time",
                "on_color",
                "off_color",
                "n",
                "background",
            ],
            ("pulse", _) => &["fade_in_time", "fade_out_time", "n", "background"],
            (_, Kind::RgbLed) => &[
                "on_time",
                "off_time",
                "fade_in_time",
                "fade_out_time",
                "on_color",
                "off_color",
                "n",
                "background",
            ],
            (_, k) if fading || k == Kind::LedBoard => &[
                "on_time",
                "off_time",
                "fade_in_time",
                "fade_out_time",
                "n",
                "background",
            ],
            _ => &["on_time", "off_time", "n", "background"],
        };
        let s = bind_args(n, sig, 0, args, kw)?;
        let get = |name: &str| {
            sig.iter()
                .position(|x| *x == name)
                .and_then(|i| s[i].clone())
        };
        let pulse = n == "pulse";
        let on_time = if pulse {
            0.0
        } else {
            opt_num(&get("on_time"), 1.0)?
        };
        let off_time = if pulse {
            0.0
        } else {
            opt_num(&get("off_time"), 1.0)?
        };
        let fade_in = opt_num(&get("fade_in_time"), if pulse { 1.0 } else { 0.0 })?;
        let fade_out = opt_num(&get("fade_out_time"), if pulse { 1.0 } else { 0.0 })?;
        if !fading && (fade_in != 0.0 || fade_out != 0.0) {
            return err(
                "ValueError",
                "fade_in_time / fade_out_time need a PWM device",
            );
        }
        let cycles = match get("n") {
            None | Some(Value::None) => None,
            Some(v) => Some(crate::builtins::arg_int(&v)?.max(0) as u64),
        };
        let background = opt_bool(&get("background"), true);
        let on_c = match get("on_color") {
            Some(v) if !matches!(v, Value::None) => self.rgb_of(&v)?,
            _ => [1.0, 1.0, 1.0],
        };
        let off_c = match get("off_color") {
            Some(v) if !matches!(v, Value::None) => self.rgb_of(&v)?,
            _ => [0.0, 0.0, 0.0],
        };
        let (on_v, off_v) = if kind == Kind::RgbLed {
            (on_c, off_c)
        } else {
            ([1.0, 0.0, 0.0], [0.0, 0.0, 0.0])
        };
        let lerp = |f: f64| -> [f64; 3] {
            [
                off_v[0] + (on_v[0] - off_v[0]) * f,
                off_v[1] + (on_v[1] - off_v[1]) * f,
                off_v[2] + (on_v[2] - off_v[2]) * f,
            ]
        };
        let mut seq: Vec<Step> = Vec::new();
        let fps = 25.0;
        if fade_in > 0.0 {
            let steps = (fps * fade_in) as usize;
            for i in 0..steps {
                seq.push(Step {
                    vals: lerp(i as f64 * (1.0 / fps) / fade_in),
                    dur: 1.0 / fps,
                });
            }
        }
        seq.push(Step {
            vals: on_v,
            dur: on_time,
        });
        if fade_out > 0.0 {
            let steps = (fps * fade_out) as usize;
            for i in 0..steps {
                seq.push(Step {
                    vals: lerp(1.0 - i as f64 * (1.0 / fps) / fade_out),
                    dur: 1.0 / fps,
                });
            }
        }
        seq.push(Step {
            vals: off_v,
            dur: off_time,
        });
        if cycles == Some(0) {
            return Ok(Value::None);
        }
        let targets: Vec<Rc<Native>> = if kind == Kind::LedBoard {
            rc.dev
                .borrow()
                .children
                .iter()
                .filter_map(|k| {
                    if let Value::Native(c) = k {
                        Some(c.clone())
                    } else {
                        None
                    }
                })
                .collect()
        } else {
            vec![rc.clone()]
        };
        let mut last_id = 0;
        for t in &targets {
            last_id = self.start_task(t, seq.clone(), cycles);
        }
        if !background {
            let ids: Vec<u32> = (0..targets.len() as u32)
                .map(|i| last_id - (targets.len() as u32 - 1) + i)
                .collect();
            self.wait_loop(None, false, &mut |it| {
                Ok(!ids.iter().any(|id| it.task_active(*id)))
            })?;
        }
        Ok(Value::None)
    }

    // ------------------------------------------------------------ module functions

    pub fn gz_module_fn(&mut self, name: &str, args: Vec<Value>) -> R<Value> {
        match name {
            "gpiozero.Tone.from_frequency"
            | "gpiozero.Tone.from_midi"
            | "gpiozero.Tone.from_note" => {
                let a = args
                    .first()
                    .cloned()
                    .ok_or_else(|| mk_err("TypeError", "missing argument"))?;
                let kw: Vec<(Name, Value)> = vec![(
                    Rc::from(match name {
                        "gpiozero.Tone.from_frequency" => "frequency",
                        "gpiozero.Tone.from_midi" => "midi",
                        _ => "note",
                    }),
                    a,
                )];
                self.new_tone(vec![], kw)
            }
            _ => err("NameError", format!("unknown function {}", name)),
        }
    }
}
