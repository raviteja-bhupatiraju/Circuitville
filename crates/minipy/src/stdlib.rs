//! Standard-library modules: time, math, random, signal, colorsys, sys, datetime, and the module
//! tables for gpiozero / RPi.GPIO.
use crate::ast::Name;
use crate::builtins::{arg_f64, arg_int, kwget};
use crate::gpiozero::{Dev, Kind};
use crate::interp::Interp;
use crate::rpigpio as rg;
use crate::value::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

fn mk_module(name: &str, fns: &[&str], consts: Vec<(&str, Value)>) -> Rc<Module> {
    let mut attrs: HashMap<Name, Value> = HashMap::new();
    for f in fns {
        attrs.insert(
            Rc::from(*f),
            Value::Builtin(Rc::from(format!("{}.{}", name, f).as_str())),
        );
    }
    for (k, v) in consts {
        attrs.insert(Rc::from(k), v);
    }
    Rc::new(Module {
        name: Rc::from(name),
        attrs: RefCell::new(attrs),
    })
}

const GZ_CLASSES: &[&str] = &[
    "LED",
    "PWMLED",
    "RGBLED",
    "Buzzer",
    "TonalBuzzer",
    "OutputDevice",
    "DigitalOutputDevice",
    "PWMOutputDevice",
    "Servo",
    "AngularServo",
    "Motor",
    "Robot",
    "LEDBoard",
    "LEDBarGraph",
    "TrafficLights",
    "Button",
    "DigitalInputDevice",
    "InputDevice",
    "MotionSensor",
    "LineSensor",
    "LightSensor",
    "DistanceSensor",
    "RotaryEncoder",
    "Device",
    "GPIODevice",
];

const GZ_EXC: &[&str] = &[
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

pub fn build_module(it: &mut Interp, name: &str) -> Option<Rc<Module>> {
    let f = Value::Float;
    Some(match name {
        "time" => mk_module(
            "time",
            &[
                "sleep",
                "time",
                "monotonic",
                "perf_counter",
                "time_ns",
                "monotonic_ns",
                "perf_counter_ns",
                "process_time",
                "strftime",
                "localtime",
                "gmtime",
                "ctime",
            ],
            vec![],
        ),
        "math" => mk_module(
            "math",
            &[
                "sqrt",
                "sin",
                "cos",
                "tan",
                "asin",
                "acos",
                "atan",
                "atan2",
                "sinh",
                "cosh",
                "tanh",
                "exp",
                "log",
                "log10",
                "log2",
                "pow",
                "floor",
                "ceil",
                "fabs",
                "trunc",
                "degrees",
                "radians",
                "isnan",
                "isinf",
                "isfinite",
                "hypot",
                "fmod",
                "copysign",
                "factorial",
                "gcd",
                "isclose",
                "fsum",
                "prod",
                "asinh",
                "acosh",
                "atanh",
                "expm1",
                "log1p",
            ],
            vec![
                ("pi", f(std::f64::consts::PI)),
                ("e", f(std::f64::consts::E)),
                ("tau", f(std::f64::consts::TAU)),
                ("inf", f(f64::INFINITY)),
                ("nan", f(f64::NAN)),
            ],
        ),
        "random" => mk_module(
            "random",
            &[
                "random",
                "randint",
                "choice",
                "uniform",
                "shuffle",
                "seed",
                "randrange",
                "sample",
                "choices",
                "gauss",
                "normalvariate",
                "triangular",
                "getrandbits",
            ],
            vec![],
        ),
        "signal" => mk_module(
            "signal",
            &["pause", "signal", "alarm", "getsignal"],
            vec![
                ("SIGINT", Value::Int(2)),
                ("SIGTERM", Value::Int(15)),
                ("SIGHUP", Value::Int(1)),
                ("SIGALRM", Value::Int(14)),
                ("SIGUSR1", Value::Int(10)),
                ("SIGUSR2", Value::Int(12)),
                ("SIG_DFL", Value::Int(0)),
                ("SIG_IGN", Value::Int(1)),
            ],
        ),
        "colorsys" => mk_module(
            "colorsys",
            &[
                "hsv_to_rgb",
                "rgb_to_hsv",
                "hls_to_rgb",
                "rgb_to_hls",
                "rgb_to_yiq",
                "yiq_to_rgb",
            ],
            vec![],
        ),
        "sys" => {
            let stdout = mk_module("sys.stdout", &["write", "flush"], vec![]);
            let stderr = mk_module("sys.stderr", &["write", "flush"], vec![]);
            let argv = new_list(vec![new_str(&it.filename.clone())]);
            mk_module(
                "sys",
                &["exit"],
                vec![
                    ("argv", argv),
                    ("platform", new_str("linux")),
                    ("version", new_str("3.11.2 (minipy)")),
                    ("maxsize", Value::Int(i64::MAX)),
                    ("stdout", Value::Module(stdout)),
                    ("stderr", Value::Module(stderr)),
                ],
            )
        }
        "circuitville_hw" => mk_module("circuitville_hw", &["pixels", "dht"], vec![]),
        "smbus2" | "smbus" => mk_module(
            name,
            &[],
            vec![("SMBus", Value::NativeClass(Rc::from("smbus2.SMBus")))],
        ),
        "w1thermsensor.errors" => {
            let mut consts: Vec<(&str, Value)> = Vec::new();
            for e in [
                "W1ThermSensorError",
                "NoSensorFoundError",
                "SensorNotReadyError",
            ] {
                if let Some(c) = it.exc_classes.get(e) {
                    consts.push((e, Value::Class(c.clone())));
                }
            }
            mk_module("w1thermsensor.errors", &[], consts)
        }
        "w1thermsensor" => {
            let unit = mk_module(
                "w1thermsensor.Unit",
                &[],
                vec![
                    ("DEGREES_C", new_str("celsius")),
                    ("DEGREES_F", new_str("fahrenheit")),
                    ("KELVIN", new_str("kelvin")),
                ],
            );
            let errs = it.get_module("w1thermsensor.errors").ok()?;
            let consts: Vec<(&str, Value)> = vec![
                (
                    "W1ThermSensor",
                    Value::NativeClass(Rc::from("w1thermsensor.W1ThermSensor")),
                ),
                ("Unit", Value::Module(unit)),
                ("errors", Value::Module(errs.clone())),
            ];
            let m = mk_module("w1thermsensor", &["get_available_sensors"], consts);
            for (k, v) in errs.attrs.borrow().iter() {
                m.attrs.borrow_mut().insert(k.clone(), v.clone());
            }
            m
        }
        "csv" => mk_module(
            "csv",
            &["writer", "reader"],
            vec![
                ("QUOTE_MINIMAL", Value::Int(0)),
                ("QUOTE_ALL", Value::Int(1)),
                ("QUOTE_NONNUMERIC", Value::Int(2)),
                ("QUOTE_NONE", Value::Int(3)),
            ],
        ),
        "struct" => mk_module("struct", &["pack", "unpack", "calcsize"], vec![]),
        "datetime" => mk_module(
            "datetime",
            &[],
            vec![(
                "datetime",
                Value::NativeClass(Rc::from("datetime.datetime")),
            )],
        ),
        "gpiozero.tones" => mk_module(
            "gpiozero.tones",
            &[],
            vec![("Tone", Value::NativeClass(Rc::from("gpiozero.tones.Tone")))],
        ),
        "gpiozero" => {
            let tones = it.get_module("gpiozero.tones").ok()?;
            let mut consts: Vec<(&str, Value)> = Vec::new();
            for c in GZ_CLASSES {
                consts.push((
                    c,
                    Value::NativeClass(Rc::from(format!("gpiozero.{}", c).as_str())),
                ));
            }
            consts.push(("Tone", Value::NativeClass(Rc::from("gpiozero.tones.Tone"))));
            consts.push(("tones", Value::Module(tones)));
            consts.push(("pause", Value::Builtin(Rc::from("signal.pause"))));
            for e in GZ_EXC {
                if let Some(c) = it.exc_classes.get(*e) {
                    consts.push((e, Value::Class(c.clone())));
                }
            }
            mk_module("gpiozero", &[], consts)
        }
        "RPi" => {
            let gpio = it.get_module("RPi.GPIO").ok()?;
            mk_module("RPi", &[], vec![("GPIO", Value::Module(gpio))])
        }
        "RPi.GPIO" => mk_module(
            "RPi.GPIO",
            &[
                "setmode",
                "getmode",
                "setwarnings",
                "setup",
                "output",
                "input",
                "cleanup",
                "add_event_detect",
                "remove_event_detect",
                "event_detected",
                "add_event_callback",
                "wait_for_edge",
                "gpio_function",
            ],
            vec![
                ("BCM", Value::Int(rg::BCM)),
                ("BOARD", Value::Int(rg::BOARD)),
                ("IN", Value::Int(rg::IN)),
                ("OUT", Value::Int(rg::OUT)),
                ("HIGH", Value::Int(1)),
                ("LOW", Value::Int(0)),
                ("PUD_OFF", Value::Int(rg::PUD_OFF)),
                ("PUD_UP", Value::Int(rg::PUD_UP)),
                ("PUD_DOWN", Value::Int(rg::PUD_DOWN)),
                ("RISING", Value::Int(rg::RISING)),
                ("FALLING", Value::Int(rg::FALLING)),
                ("BOTH", Value::Int(rg::BOTH)),
                ("SERIAL", Value::Int(40)),
                ("SPI", Value::Int(41)),
                ("I2C", Value::Int(42)),
                ("HARD_PWM", Value::Int(43)),
                ("UNKNOWN", Value::Int(-1)),
                ("VERSION", new_str("0.7.1")),
                ("PWM", Value::NativeClass(Rc::from("RPi.GPIO.PWM"))),
            ],
        ),
        _ => return None,
    })
}

/// Modules written in Python itself (they run inside the interpreter and call native `circuitville_hw` for the hardware).
pub fn builtin_py_module(name: &str) -> Option<&'static str> {
    match name {
        "board" => Some(include_str!("py/board.py")),
        "neopixel" => Some(include_str!("py/neopixel.py")),
        "rpi_ws281x" => Some(include_str!("py/rpi_ws281x.py")),
        "adafruit_dht" => Some(include_str!("py/adafruit_dht.py")),
        "Adafruit_DHT" => Some(include_str!("py/Adafruit_DHT_legacy.py")),
        _ => None,
    }
}

/// Error for a module we do not simulate.
pub fn unavailable_module(name: &str) -> Exc {
    let top = name.split('.').next().unwrap_or(name);
    let hint: Option<&str> = match top {
        "smbus2" | "smbus" | "busio" | "Adafruit_GPIO" => Some("I2C devices are not available"),
        "w1thermsensor" => Some("1-Wire sensors such as the DS18B20 are not available"),
        "picamera2" | "picamera" | "cv2" | "libcamera" => Some("the camera is not available"),
        "rpi_ws281x" | "board" | "neopixel" | "digitalio" | "analogio" | "adafruit_dht"
        | "adafruit_blinka" => {
            Some("NeoPixel / WS281x LED strips and CircuitPython boards are not available")
        }
        "spidev" => Some("SPI devices are not available"),
        "serial" => Some("serial ports are not available"),
        "Adafruit_DHT" => Some("the DHT temperature sensor is not available"),
        "pigpio" | "lgpio" => Some("only gpiozero and RPi.GPIO are simulated"),
        "RPLCD" => Some("I2C LCD displays are not available"),
        "csv" | "struct" | "os" | "json" | "pickle" | "subprocess" | "socket" | "requests"
        | "sqlite3" | "pathlib" | "shutil" | "glob" | "io" | "tempfile" | "urllib" | "http" => {
            Some("file, network and binary-data modules are not available yet")
        }
        "threading" | "multiprocessing" | "asyncio" | "queue" | "concurrent" => {
            Some("threads and async are not simulated yet")
        }
        "numpy" | "pandas" | "matplotlib" | "PIL" | "scipy" | "pygame" | "tkinter" => {
            Some("third-party packages are not available")
        }
        "collections" | "itertools" | "functools" | "re" | "string" | "statistics" | "enum"
        | "dataclasses" | "typing" | "logging" | "copy" | "operator" | "heapq" | "bisect"
        | "textwrap" | "argparse" | "atexit" | "decimal" | "fractions" | "uuid" | "hashlib"
        | "base64" | "abc" | "contextlib" | "traceback" | "warnings" | "inspect" | "gc"
        | "platform" => Some("this standard-library module is not available yet"),
        "lcd" => Some("importing your own .py files is not supported in the simulator yet"),
        "gpiozero" => Some("only the main gpiozero devices and gpiozero.tones are simulated"),
        "RPi" => Some("only RPi.GPIO is simulated"),
        _ => None,
    };
    match hint {
        Some(h) => mk_err(
            "NotSupported",
            format!(
                "The '{}' module is not simulated in this Rust build yet ({})",
                name, h
            ),
        ),
        None => mk_err("ModuleNotFoundError", format!("No module named '{}'", name)),
    }
}

// ---------------------------------------------------------------- time helpers

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

struct Tm {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    min: i64,
    sec: i64,
    micro: i64,
    wday: i64, // Monday = 0
    yday: i64, // 1-based
}

fn tm_from_epoch(t: f64) -> Tm {
    let secs = t.floor() as i64;
    let micro = ((t - t.floor()) * 1e6) as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    let jan1 = {
        // days from civil for jan 1 of `year`
        let y = year - 1;
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let doy = (153 * (10 + 2) + 2) / 5; // March-based: Jan is month 13 of previous year
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    };
    Tm {
        year,
        month,
        day,
        hour: rem / 3600,
        min: (rem % 3600) / 60,
        sec: rem % 60,
        micro,
        wday: (days + 3).rem_euclid(7),
        yday: days - jan1 + 1,
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn strftime(fmt: &str, t: f64) -> String {
    let tm = tm_from_epoch(t);
    let mut out = String::new();
    let cs: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] != '%' || i + 1 >= cs.len() {
            out.push(cs[i]);
            i += 1;
            continue;
        }
        i += 1;
        match cs[i] {
            'Y' => out.push_str(&format!("{:04}", tm.year)),
            'y' => out.push_str(&format!("{:02}", tm.year % 100)),
            'm' => out.push_str(&format!("{:02}", tm.month)),
            'd' => out.push_str(&format!("{:02}", tm.day)),
            'H' => out.push_str(&format!("{:02}", tm.hour)),
            'M' => out.push_str(&format!("{:02}", tm.min)),
            'S' => out.push_str(&format!("{:02}", tm.sec)),
            'f' => out.push_str(&format!("{:06}", tm.micro)),
            'I' => out.push_str(&format!(
                "{:02}",
                if tm.hour % 12 == 0 { 12 } else { tm.hour % 12 }
            )),
            'p' => out.push_str(if tm.hour < 12 { "AM" } else { "PM" }),
            'B' => out.push_str(MONTHS[(tm.month - 1) as usize]),
            'b' => out.push_str(&MONTHS[(tm.month - 1) as usize][..3]),
            'A' => out.push_str(DAYS[tm.wday as usize]),
            'a' => out.push_str(&DAYS[tm.wday as usize][..3]),
            'j' => out.push_str(&format!("{:03}", tm.yday)),
            'w' => out.push_str(&((tm.wday + 1) % 7).to_string()),
            'Z' => out.push_str("UTC"),
            'z' => out.push_str("+0000"),
            'F' => out.push_str(&format!("{:04}-{:02}-{:02}", tm.year, tm.month, tm.day)),
            'T' => out.push_str(&format!("{:02}:{:02}:{:02}", tm.hour, tm.min, tm.sec)),
            'D' => out.push_str(&format!(
                "{:02}/{:02}/{:02}",
                tm.month,
                tm.day,
                tm.year % 100
            )),
            'c' => out.push_str(&format!(
                "{} {} {:2} {:02}:{:02}:{:02} {}",
                &DAYS[tm.wday as usize][..3],
                &MONTHS[(tm.month - 1) as usize][..3],
                tm.day,
                tm.hour,
                tm.min,
                tm.sec,
                tm.year
            )),
            'x' => out.push_str(&format!(
                "{:02}/{:02}/{:02}",
                tm.month,
                tm.day,
                tm.year % 100
            )),
            'X' => out.push_str(&format!("{:02}:{:02}:{:02}", tm.hour, tm.min, tm.sec)),
            '%' => out.push('%'),
            c => {
                out.push('%');
                out.push(c);
            }
        }
        i += 1;
    }
    out
}

impl<'h> Interp<'h> {
    pub fn wall_time(&self) -> f64 {
        self.epoch0 + self.hw.now()
    }

    fn next_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }

    fn rand_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn rand_below(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        self.next_u64() % n
    }

    pub fn datetime_attr(&mut self, rc: &Rc<Native>, n: &str) -> Option<Value> {
        let t = tm_from_epoch(rc.dev.borrow().vals[0]);
        Some(Value::Int(match n {
            "year" | "tm_year" => t.year,
            "month" | "tm_mon" => t.month,
            "day" | "tm_mday" => t.day,
            "hour" | "tm_hour" => t.hour,
            "minute" | "tm_min" => t.min,
            "second" | "tm_sec" => t.sec,
            "microsecond" => t.micro,
            "tm_wday" => t.wday,
            "tm_yday" => t.yday,
            _ => return None,
        }))
    }

    pub fn datetime_method(&mut self, rc: &Rc<Native>, n: &str, args: Vec<Value>) -> R<Value> {
        let t = rc.dev.borrow().vals[0];
        match n {
            "strftime" => {
                let f = match args.first() {
                    Some(Value::Str(s)) => s.clone(),
                    _ => return err("TypeError", "strftime() argument must be str"),
                };
                Ok(new_string(strftime(&f, t)))
            }
            "isoformat" => Ok(new_string(strftime("%Y-%m-%dT%H:%M:%S", t))),
            "weekday" => Ok(Value::Int(tm_from_epoch(t).wday)),
            "timestamp" => Ok(Value::Float(t)),
            _ => err(
                "AttributeError",
                format!("'datetime' object has no attribute '{}'", n),
            ),
        }
    }

    fn make_datetime(&mut self, t: f64) -> Value {
        let mut d = Dev {
            kind: Kind::DateTime,
            ..Default::default()
        };
        d.vals[0] = t;
        self.make_native(d)
    }

    pub fn call_module_fn(
        &mut self,
        name: &str,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        if name.starts_with("gpiozero.") {
            return self.gz_module_fn(name, args);
        }
        let (module, func) = name.rsplit_once('.').unwrap_or(("", name));
        match module {
            "time" => self.time_fn(func, args),
            "math" => self.math_fn(func, args, kw),
            "random" => self.random_fn(func, args, kw),
            "colorsys" => self.colorsys_fn(func, args),
            "signal" => match func {
                "pause" => {
                    self.pause_forever()?;
                    Ok(Value::None)
                }
                "signal" => {
                    let sig = args.first().and_then(as_i64).unwrap_or(-1);
                    let handler = args.get(1).cloned().unwrap_or(Value::None);
                    if sig == 2 {
                        self.sigint_handler = match handler {
                            Value::Func(_)
                            | Value::BoundFn(_)
                            | Value::Builtin(_)
                            | Value::Bound(_) => Some(handler),
                            _ => None,
                        };
                    }
                    Ok(Value::None)
                }
                "getsignal" => Ok(Value::Int(0)),
                _ => Ok(Value::Int(0)),
            },
            "sys" => match func {
                "exit" => {
                    let mut e = PyErr::new("SystemExit", "");
                    if let Some(c) = args.first() {
                        if !matches!(c, Value::None | Value::Int(0)) {
                            e.msg = str_of(c);
                        }
                    }
                    Err(Exc::Raise(Box::new(e)))
                }
                _ => err(
                    "AttributeError",
                    format!("module 'sys' has no attribute '{}'", func),
                ),
            },
            "sys.stdout" | "sys.stderr" => match func {
                "write" => {
                    let s = match args.first() {
                        Some(v) => self.to_str(v)?,
                        None => String::new(),
                    };
                    self.hw.console(&s, module == "sys.stderr");
                    Ok(Value::Int(s.chars().count() as i64))
                }
                _ => Ok(Value::None),
            },
            "datetime" => match func {
                "now" | "today" | "utcnow" => {
                    let t = self.wall_time();
                    Ok(self.make_datetime(t))
                }
                _ => err(
                    "AttributeError",
                    format!("datetime has no attribute '{}'", func),
                ),
            },
            "csv" => self.csv_fn(func, args, kw),
            "struct" => self.struct_fn(func, args),
            "circuitville_hw" => {
                if func == "dht" {
                    let pin = args.first().map(|v| arg_int(v)).transpose()?.unwrap_or(0).clamp(0, 255) as u8;
                    let kind = args.get(1).map(|v| arg_int(v)).transpose()?.unwrap_or(22) as u8;
                    return Ok(match self.hw.dht(pin, kind) {
                        Some((t, h)) => new_list(vec![Value::Float(t), Value::Float(h)]),
                        None => Value::None,
                    });
                }
                if func == "pixels" {
                    let pin = args.first().map(|v| arg_int(v)).transpose()?.unwrap_or(0).clamp(0, 255) as u8;
                    let mut out: Vec<[u8; 3]> = vec![];
                    if let Some(l) = args.get(1) {
                        for px in self.to_vec(l)? {
                            let c = self.to_vec(&px)?;
                            let g = |i: usize| c.get(i).map(|v| arg_int(v)).transpose().map(|o| o.unwrap_or(0).clamp(0, 255) as u8);
                            out.push([g(0)?, g(1)?, g(2)?]);
                        }
                    }
                    self.hw.pixels(pin, &out);
                }
                Ok(Value::None)
            }
            "w1thermsensor" => match func {
                "get_available_sensors" => Ok(self.w1_available()),
                _ => err(
                    "AttributeError",
                    format!("module 'w1thermsensor' has no attribute '{}'", func),
                ),
            },
            "gpiozero" | "gpiozero.tones" => self.gz_module_fn(name, args),
            "RPi.GPIO" => self.rpi_fn(func, args, kw),
            _ => err("NameError", format!("name '{}' is not defined", name)),
        }
    }

    fn time_fn(&mut self, func: &str, args: Vec<Value>) -> R<Value> {
        match func {
            "sleep" => {
                let v = args.first().ok_or_else(|| {
                    mk_err("TypeError", "sleep() takes exactly one argument (0 given)")
                })?;
                let secs = match as_f64(v) {
                    Some(f) => f,
                    None => {
                        return err(
                            "TypeError",
                            format!(
                                "'{}' object cannot be interpreted as an integer",
                                type_name(v)
                            ),
                        )
                    }
                };
                if secs < 0.0 || secs.is_nan() {
                    return err("ValueError", "sleep length must be non-negative");
                }
                self.sleep_secs(secs)?;
                Ok(Value::None)
            }
            "time" => Ok(Value::Float(self.wall_time())),
            "monotonic" | "perf_counter" | "process_time" => Ok(Value::Float(self.hw.now())),
            "time_ns" => Ok(Value::Int((self.wall_time() * 1e9) as i64)),
            "monotonic_ns" | "perf_counter_ns" => Ok(Value::Int((self.hw.now() * 1e9) as i64)),
            "localtime" | "gmtime" => {
                let t = match args.first() {
                    Some(v) if !matches!(v, Value::None) => arg_f64(v)?,
                    _ => self.wall_time(),
                };
                Ok(self.make_datetime(t))
            }
            "strftime" => {
                let f = match args.first() {
                    Some(Value::Str(s)) => s.clone(),
                    _ => return err("TypeError", "strftime() argument 1 must be str"),
                };
                let t = match args.get(1) {
                    Some(Value::Native(n)) => n.dev.borrow().vals[0],
                    _ => self.wall_time(),
                };
                Ok(new_string(strftime(&f, t)))
            }
            "ctime" => {
                let t = match args.first() {
                    Some(v) if !matches!(v, Value::None) => arg_f64(v)?,
                    _ => self.wall_time(),
                };
                Ok(new_string(strftime("%c", t)))
            }
            _ => err(
                "AttributeError",
                format!("module 'time' has no attribute '{}'", func),
            ),
        }
    }

    fn math_fn(&mut self, func: &str, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let dom = || mk_err("ValueError", "math domain error");
        let a: Vec<f64> = if matches!(func, "fsum" | "prod" | "gcd" | "factorial" | "isclose") {
            vec![]
        } else {
            let mut v = Vec::new();
            for x in &args {
                v.push(match as_f64(x) {
                    Some(f) => f,
                    None => {
                        return err(
                            "TypeError",
                            format!("must be real number, not {}", type_name(x)),
                        )
                    }
                });
            }
            v
        };
        let need = |n: usize| -> R<()> {
            if a.len() != n {
                return err(
                    "TypeError",
                    format!(
                        "{}() takes exactly {} argument{} ({} given)",
                        func,
                        n,
                        if n == 1 { "" } else { "s" },
                        a.len()
                    ),
                );
            }
            Ok(())
        };
        let f1 = |g: fn(f64) -> f64| -> R<Value> {
            need(1)?;
            Ok(Value::Float(g(a[0])))
        };
        match func {
            "sqrt" => {
                need(1)?;
                if a[0] < 0.0 {
                    return Err(dom());
                }
                Ok(Value::Float(a[0].sqrt()))
            }
            "sin" => f1(f64::sin),
            "cos" => f1(f64::cos),
            "tan" => f1(f64::tan),
            "atan" => f1(f64::atan),
            "sinh" => f1(f64::sinh),
            "cosh" => f1(f64::cosh),
            "tanh" => f1(f64::tanh),
            "asinh" => f1(f64::asinh),
            "exp" => f1(f64::exp),
            "expm1" => f1(f64::exp_m1),
            "fabs" => f1(f64::abs),
            "degrees" => f1(f64::to_degrees),
            "radians" => f1(f64::to_radians),
            "asin" | "acos" => {
                need(1)?;
                if !(-1.0..=1.0).contains(&a[0]) {
                    return Err(dom());
                }
                Ok(Value::Float(if func == "asin" {
                    a[0].asin()
                } else {
                    a[0].acos()
                }))
            }
            "acosh" => {
                need(1)?;
                if a[0] < 1.0 {
                    return Err(dom());
                }
                Ok(Value::Float(a[0].acosh()))
            }
            "atanh" => {
                need(1)?;
                if a[0].abs() >= 1.0 {
                    return Err(dom());
                }
                Ok(Value::Float(a[0].atanh()))
            }
            "log1p" => {
                need(1)?;
                if a[0] <= -1.0 {
                    return Err(dom());
                }
                Ok(Value::Float(a[0].ln_1p()))
            }
            "atan2" => {
                need(2)?;
                Ok(Value::Float(a[0].atan2(a[1])))
            }
            "pow" => {
                need(2)?;
                if a[0] == 0.0 && a[1] < 0.0 {
                    return Err(dom());
                }
                Ok(Value::Float(a[0].powf(a[1])))
            }
            "hypot" => Ok(Value::Float(a.iter().map(|x| x * x).sum::<f64>().sqrt())),
            "fmod" => {
                need(2)?;
                if a[1] == 0.0 {
                    return Err(dom());
                }
                Ok(Value::Float(a[0] % a[1]))
            }
            "copysign" => {
                need(2)?;
                Ok(Value::Float(a[0].copysign(a[1])))
            }
            "log" | "log10" | "log2" => {
                if a.is_empty() || a.len() > 2 {
                    return err("TypeError", "log expected 1 or 2 arguments");
                }
                if a[0] <= 0.0 {
                    return Err(dom());
                }
                let r = match func {
                    "log10" => a[0].log10(),
                    "log2" => a[0].log2(),
                    _ => match a.get(1) {
                        Some(b) => {
                            if *b <= 0.0 || *b == 1.0 {
                                return Err(dom());
                            }
                            a[0].ln() / b.ln()
                        }
                        None => a[0].ln(),
                    },
                };
                Ok(Value::Float(r))
            }
            "floor" | "ceil" | "trunc" => {
                need(1)?;
                if let Value::Int(i) = &args[0] {
                    return Ok(Value::Int(*i));
                }
                let f = a[0];
                if f.is_nan() {
                    return err("ValueError", "cannot convert float NaN to integer");
                }
                if f.is_infinite() {
                    return err("OverflowError", "cannot convert float infinity to integer");
                }
                let r = match func {
                    "floor" => f.floor(),
                    "ceil" => f.ceil(),
                    _ => f.trunc(),
                };
                if !(-9.223372036854775808e18..9.223372036854775808e18).contains(&r) {
                    return err("OverflowError", "integer too large for the simulator (64-bit integers only)");
                }
                Ok(Value::Int(r as i64))
            }
            "isnan" => {
                need(1)?;
                Ok(Value::Bool(a[0].is_nan()))
            }
            "isinf" => {
                need(1)?;
                Ok(Value::Bool(a[0].is_infinite()))
            }
            "isfinite" => {
                need(1)?;
                Ok(Value::Bool(a[0].is_finite()))
            }
            "factorial" => {
                let n = arg_int(args.first().ok_or_else(|| {
                    mk_err(
                        "TypeError",
                        "factorial() takes exactly one argument (0 given)",
                    )
                })?)?;
                if n < 0 {
                    return err("ValueError", "factorial() not defined for negative values");
                }
                let mut r: i64 = 1;
                for i in 2..=n {
                    r = r.checked_mul(i).ok_or_else(|| {
                        mk_err(
                            "OverflowError",
                            "integer too large for the simulator (64-bit integers only)",
                        )
                    })?;
                }
                Ok(Value::Int(r))
            }
            "gcd" => {
                let mut g = 0i64;
                for x in &args {
                    let mut b = arg_int(x)?.abs();
                    let mut a2 = g;
                    while b != 0 {
                        (a2, b) = (b, a2 % b);
                    }
                    g = a2;
                }
                Ok(Value::Int(g))
            }
            "isclose" => {
                let x = arg_f64(
                    args.first()
                        .ok_or_else(|| mk_err("TypeError", "isclose() missing argument"))?,
                )?;
                let y = arg_f64(
                    args.get(1)
                        .ok_or_else(|| mk_err("TypeError", "isclose() missing argument"))?,
                )?;
                let rel = kwget(&kw, "rel_tol")
                    .map(|v| arg_f64(&v))
                    .transpose()?
                    .unwrap_or(1e-9);
                let abs = kwget(&kw, "abs_tol")
                    .map(|v| arg_f64(&v))
                    .transpose()?
                    .unwrap_or(0.0);
                Ok(Value::Bool(
                    x == y || (x - y).abs() <= (rel * x.abs().max(y.abs())).max(abs),
                ))
            }
            "fsum" | "prod" => {
                let items = self.to_vec(
                    args.first()
                        .ok_or_else(|| mk_err("TypeError", "missing argument"))?,
                )?;
                if func == "fsum" {
                    let mut s = 0.0;
                    for x in &items {
                        s += arg_f64(x)?;
                    }
                    Ok(Value::Float(s))
                } else {
                    let mut acc = Value::Int(1);
                    for x in items {
                        acc = self.binop(crate::ast::BinOp::Mul, acc, x)?;
                    }
                    Ok(acc)
                }
            }
            _ => err(
                "AttributeError",
                format!("module 'math' has no attribute '{}'", func),
            ),
        }
    }

    fn random_fn(&mut self, func: &str, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        match func {
            "random" => Ok(Value::Float(self.rand_f64())),
            "seed" => {
                let seed = match args.first() {
                    Some(Value::None) | None => (self.wall_time() * 1e6) as u64,
                    Some(Value::Int(i)) => *i as u64,
                    Some(Value::Float(f)) => f.to_bits(),
                    Some(v) => {
                        let s = str_of(v);
                        s.bytes().fold(1469598103934665603u64, |h, b| {
                            (h ^ b as u64).wrapping_mul(1099511628211)
                        })
                    }
                };
                self.rng = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
                for _ in 0..4 {
                    self.next_u64();
                }
                Ok(Value::None)
            }
            "randint" => {
                let (a, b) = match (args.first(), args.get(1)) {
                    (Some(a), Some(b)) => (arg_int(a)?, arg_int(b)?),
                    _ => return err("TypeError", "randint() takes exactly 2 arguments"),
                };
                if b < a {
                    return err(
                        "ValueError",
                        format!("empty range in randrange({}, {})", a, b + 1),
                    );
                }
                let span = (b as i128 - a as i128 + 1) as u64;
                Ok(Value::Int(
                    (a as i128 + self.rand_below(span) as i128) as i64,
                ))
            }
            "randrange" => {
                let ints: Vec<i64> = args.iter().map(arg_int).collect::<R<Vec<_>>>()?;
                let (start, stop, step) = match ints.len() {
                    1 => (0, ints[0], 1),
                    2 => (ints[0], ints[1], 1),
                    3 => (ints[0], ints[1], ints[2]),
                    _ => return err("TypeError", "randrange expected 1 to 3 arguments"),
                };
                if step == 0 {
                    return err("ValueError", "zero step for randrange()");
                }
                let n = range_len(start, stop, step);
                if n <= 0 {
                    return err("ValueError", "empty range for randrange()");
                }
                Ok(Value::Int(start + self.rand_below(n as u64) as i64 * step))
            }
            "uniform" => {
                let (a, b) = match (args.first(), args.get(1)) {
                    (Some(a), Some(b)) => (arg_f64(a)?, arg_f64(b)?),
                    _ => return err("TypeError", "uniform() takes exactly 2 arguments"),
                };
                Ok(Value::Float(a + (b - a) * self.rand_f64()))
            }
            "triangular" => {
                let lo = args.first().map(arg_f64).transpose()?.unwrap_or(0.0);
                let hi = args.get(1).map(arg_f64).transpose()?.unwrap_or(1.0);
                let mode = args
                    .get(2)
                    .map(arg_f64)
                    .transpose()?
                    .unwrap_or((lo + hi) / 2.0);
                let u = self.rand_f64();
                let c = if hi == lo {
                    0.5
                } else {
                    (mode - lo) / (hi - lo)
                };
                Ok(Value::Float(if u > c {
                    hi - ((1.0 - u) * (hi - lo) * (hi - mode)).sqrt()
                } else {
                    lo + (u * (hi - lo) * (mode - lo)).sqrt()
                }))
            }
            "gauss" | "normalvariate" => {
                let mu = args.first().map(arg_f64).transpose()?.unwrap_or(0.0);
                let sigma = args.get(1).map(arg_f64).transpose()?.unwrap_or(1.0);
                let (u1, u2) = (self.rand_f64().max(1e-12), self.rand_f64());
                let z = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
                Ok(Value::Float(mu + sigma * z))
            }
            "getrandbits" => {
                let k = args
                    .first()
                    .map(arg_int)
                    .transpose()?
                    .unwrap_or(1)
                    .clamp(0, 62);
                Ok(Value::Int(
                    (self.next_u64() >> (64 - k.max(1))) as i64 & ((1i64 << k) - 1),
                ))
            }
            "choice" => {
                let items = self.to_vec(
                    args.first()
                        .ok_or_else(|| mk_err("TypeError", "choice() missing argument"))?,
                )?;
                if items.is_empty() {
                    return err("IndexError", "Cannot choose from an empty sequence");
                }
                let i = self.rand_below(items.len() as u64) as usize;
                Ok(items[i].clone())
            }
            "choices" => {
                let items = self.to_vec(
                    args.first()
                        .ok_or_else(|| mk_err("TypeError", "choices() missing argument"))?,
                )?;
                if items.is_empty() {
                    return err("IndexError", "Cannot choose from an empty sequence");
                }
                let k = match args.get(1).cloned().or_else(|| kwget(&kw, "k")) {
                    Some(v) => arg_int(&v)?.max(0),
                    None => 1,
                };
                let out: Vec<Value> = (0..k)
                    .map(|_| items[self.rand_below(items.len() as u64) as usize].clone())
                    .collect();
                Ok(new_list(out))
            }
            "shuffle" => match args.first() {
                Some(Value::List(l)) => {
                    let n = l.borrow().len();
                    for i in (1..n).rev() {
                        let j = self.rand_below(i as u64 + 1) as usize;
                        l.borrow_mut().swap(i, j);
                    }
                    Ok(Value::None)
                }
                _ => err("TypeError", "shuffle() argument must be a list"),
            },
            "sample" => {
                let mut items = self.to_vec(
                    args.first()
                        .ok_or_else(|| mk_err("TypeError", "sample() missing argument"))?,
                )?;
                let k = arg_int(
                    args.get(1)
                        .ok_or_else(|| mk_err("TypeError", "sample() missing argument 'k'"))?,
                )?;
                if k < 0 || k as usize > items.len() {
                    return err("ValueError", "Sample larger than population or is negative");
                }
                let n = items.len();
                for i in 0..k as usize {
                    let j = i + self.rand_below((n - i) as u64) as usize;
                    items.swap(i, j);
                }
                items.truncate(k as usize);
                Ok(new_list(items))
            }
            _ => err(
                "AttributeError",
                format!("module 'random' has no attribute '{}'", func),
            ),
        }
    }

    fn colorsys_fn(&mut self, func: &str, args: Vec<Value>) -> R<Value> {
        let mut a = [0.0f64; 3];
        if args.len() != 3 {
            return err(
                "TypeError",
                format!(
                    "{}() takes exactly 3 arguments ({} given)",
                    func,
                    args.len()
                ),
            );
        }
        for (i, x) in args.iter().enumerate() {
            a[i] = arg_f64(x)?;
        }
        let t = |x: f64, y: f64, z: f64| {
            new_tuple(vec![Value::Float(x), Value::Float(y), Value::Float(z)])
        };
        Ok(match func {
            "hsv_to_rgb" => {
                let (h, s, v) = (a[0], a[1], a[2]);
                if s == 0.0 {
                    return Ok(t(v, v, v));
                }
                let i = (h * 6.0).floor();
                let f = h * 6.0 - i;
                let (p, q, tt) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
                match (i as i64).rem_euclid(6) {
                    0 => t(v, tt, p),
                    1 => t(q, v, p),
                    2 => t(p, v, tt),
                    3 => t(p, q, v),
                    4 => t(tt, p, v),
                    _ => t(v, p, q),
                }
            }
            "rgb_to_hsv" => {
                let (r, g, b) = (a[0], a[1], a[2]);
                let maxc = r.max(g).max(b);
                let minc = r.min(g).min(b);
                let v = maxc;
                if minc == maxc {
                    return Ok(t(0.0, 0.0, v));
                }
                let s = (maxc - minc) / maxc;
                let (rc, gc, bc) = (
                    (maxc - r) / (maxc - minc),
                    (maxc - g) / (maxc - minc),
                    (maxc - b) / (maxc - minc),
                );
                let h = if r == maxc {
                    bc - gc
                } else if g == maxc {
                    2.0 + rc - bc
                } else {
                    4.0 + gc - rc
                };
                t((h / 6.0).rem_euclid(1.0), s, v)
            }
            "hls_to_rgb" => {
                let (h, l, s) = (a[0], a[1], a[2]);
                if s == 0.0 {
                    return Ok(t(l, l, l));
                }
                let m2 = if l <= 0.5 {
                    l * (1.0 + s)
                } else {
                    l + s - l * s
                };
                let m1 = 2.0 * l - m2;
                let v = |hue: f64| {
                    let hue = hue.rem_euclid(1.0);
                    if hue < 1.0 / 6.0 {
                        m1 + (m2 - m1) * hue * 6.0
                    } else if hue < 0.5 {
                        m2
                    } else if hue < 2.0 / 3.0 {
                        m1 + (m2 - m1) * (2.0 / 3.0 - hue) * 6.0
                    } else {
                        m1
                    }
                };
                t(v(h + 1.0 / 3.0), v(h), v(h - 1.0 / 3.0))
            }
            "rgb_to_hls" => {
                let (r, g, b) = (a[0], a[1], a[2]);
                let maxc = r.max(g).max(b);
                let minc = r.min(g).min(b);
                let l = (minc + maxc) / 2.0;
                if minc == maxc {
                    return Ok(t(0.0, l, 0.0));
                }
                let s = if l <= 0.5 {
                    (maxc - minc) / (maxc + minc)
                } else {
                    (maxc - minc) / (2.0 - maxc - minc)
                };
                let (rc, gc, bc) = (
                    (maxc - r) / (maxc - minc),
                    (maxc - g) / (maxc - minc),
                    (maxc - b) / (maxc - minc),
                );
                let h = if r == maxc {
                    bc - gc
                } else if g == maxc {
                    2.0 + rc - bc
                } else {
                    4.0 + gc - rc
                };
                t((h / 6.0).rem_euclid(1.0), l, s)
            }
            "rgb_to_yiq" => {
                let (r, g, b) = (a[0], a[1], a[2]);
                t(
                    0.30 * r + 0.59 * g + 0.11 * b,
                    0.74 * (r - (0.30 * r + 0.59 * g + 0.11 * b))
                        - 0.27 * (b - (0.30 * r + 0.59 * g + 0.11 * b)),
                    0.48 * (r - (0.30 * r + 0.59 * g + 0.11 * b))
                        + 0.41 * (b - (0.30 * r + 0.59 * g + 0.11 * b)),
                )
            }
            "yiq_to_rgb" => {
                let (y, i, q) = (a[0], a[1], a[2]);
                t(
                    (y + 0.9468822170900693 * i + 0.6235565819861433 * q).clamp(0.0, 1.0),
                    (y - 0.27478764629897834 * i - 0.6356910791873801 * q).clamp(0.0, 1.0),
                    (y - 1.1085450346420322 * i + 1.7090069284064666 * q).clamp(0.0, 1.0),
                )
            }
            _ => {
                return err(
                    "AttributeError",
                    format!("module 'colorsys' has no attribute '{}'", func),
                )
            }
        })
    }
}
