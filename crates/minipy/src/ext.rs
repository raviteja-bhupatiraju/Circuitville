//! Extra simulated modules: smbus2 (I2C), w1thermsensor (1-Wire), an in-memory file system behind `open()`,
//! `csv` and `struct`.  Nothing here touches the real disk.
use crate::ast::Name;
use crate::builtins::{arg_f64, arg_int, kwget};
use crate::gpiozero::{Dev, Kind};
use crate::interp::Interp;
use crate::value::*;
use std::rc::Rc;

fn byte(v: &Value) -> R<u8> {
    let i = arg_int(v)?;
    u8::try_from(i).map_err(|_| mk_err("OverflowError", "Byte value must be in range 0-255"))
}

fn extra_str(rc: &Rc<Native>, key: &str) -> String {
    match rc.dev.borrow().extra.get(key) {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    }
}

impl<'h> Interp<'h> {
    // ------------------------------------------------------------ smbus2

    pub fn smbus_new(&mut self) -> Value {
        let d = Dev {
            kind: Kind::SmBus,
            ..Default::default()
        };
        self.make_native(d)
    }

    fn i2c_call(&mut self, addr: &Value, write: Vec<u8>, read: usize) -> R<Vec<u8>> {
        let a = arg_int(addr)?;
        if !(0..=127).contains(&a) {
            return err("OSError", "[Errno 121] Remote I/O error");
        }
        self.hw
            .i2c(a as u8, &write, read)
            .map_err(|_| mk_err("OSError", "[Errno 121] Remote I/O error"))
    }

    pub fn smbus_method(&mut self, rc: &Rc<Native>, name: &str, args: Vec<Value>) -> R<Value> {
        let a = |i: usize| -> R<&Value> {
            args.get(i)
                .ok_or_else(|| mk_err("TypeError", format!("{}() missing required argument", name)))
        };
        if rc.dev.borrow().closed && name != "close" {
            return err("ValueError", "I/O operation on closed file.");
        }
        match name {
            "close" => {
                rc.dev.borrow_mut().closed = true;
                Ok(Value::None)
            }
            "read_byte" => {
                let r = self.i2c_call(a(0)?, vec![], 1)?;
                Ok(Value::Int(*r.first().unwrap_or(&0) as i64))
            }
            "write_byte" => {
                let v = byte(a(1)?)?;
                self.i2c_call(a(0)?, vec![v], 0)?;
                Ok(Value::None)
            }
            "read_byte_data" => {
                let reg = byte(a(1)?)?;
                let r = self.i2c_call(a(0)?, vec![reg], 1)?;
                Ok(Value::Int(*r.first().unwrap_or(&0) as i64))
            }
            "write_byte_data" => {
                let (reg, v) = (byte(a(1)?)?, byte(a(2)?)?);
                self.i2c_call(a(0)?, vec![reg, v], 0)?;
                Ok(Value::None)
            }
            "read_word_data" => {
                let reg = byte(a(1)?)?;
                let r = self.i2c_call(a(0)?, vec![reg], 2)?;
                let (lo, hi) = (
                    *r.first().unwrap_or(&0) as i64,
                    *r.get(1).unwrap_or(&0) as i64,
                );
                Ok(Value::Int(lo | (hi << 8)))
            }
            "write_word_data" => {
                let reg = byte(a(1)?)?;
                let w = arg_int(a(2)?)?;
                if !(0..=0xffff).contains(&w) {
                    return err("OverflowError", "Word value must be in range 0-65535");
                }
                self.i2c_call(a(0)?, vec![reg, (w & 0xff) as u8, (w >> 8) as u8], 0)?;
                Ok(Value::None)
            }
            "read_i2c_block_data" => {
                let reg = byte(a(1)?)?;
                let n = arg_int(a(2)?)?.clamp(0, 32) as usize;
                let r = self.i2c_call(a(0)?, vec![reg], n)?;
                Ok(new_list(
                    r.into_iter().map(|b| Value::Int(b as i64)).collect(),
                ))
            }
            "write_i2c_block_data" => {
                let reg = byte(a(1)?)?;
                let data = self.to_vec(a(2)?)?;
                let mut w = vec![reg];
                for d in &data {
                    w.push(byte(d)?);
                }
                self.i2c_call(a(0)?, w, 0)?;
                Ok(Value::None)
            }
            "write_quick" => {
                self.i2c_call(a(0)?, vec![], 0)?;
                Ok(Value::None)
            }
            _ => err(
                "AttributeError",
                format!("'SMBus' object has no attribute '{}'", name),
            ),
        }
    }

    // ------------------------------------------------------------ 1-Wire

    fn w1_make(&mut self, id: String) -> Value {
        let mut d = Dev {
            kind: Kind::W1,
            ..Default::default()
        };
        d.extra.insert(Rc::from("id"), new_string(id));
        self.make_native(d)
    }

    pub fn w1_new(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let want = args.get(1).cloned().or_else(|| kwget(&kw, "sensor_id"));
        let ids = self.hw.w1_list();
        let id = match want {
            Some(Value::Str(s)) => {
                if !ids.iter().any(|i| **i == *s) {
                    return err(
                        "NoSensorFoundError",
                        format!("No W1 sensor with id {} was found", s),
                    );
                }
                s.to_string()
            }
            _ => match ids.first() {
                Some(i) => i.clone(),
                None => {
                    return err(
                        "NoSensorFoundError",
                        "No W1 sensor found (is the DS18B20 wired to GPIO4?)",
                    )
                }
            },
        };
        Ok(self.w1_make(id))
    }

    pub fn w1_available(&mut self) -> Value {
        let ids = self.hw.w1_list();
        new_list(ids.into_iter().map(|i| self.w1_make(i)).collect())
    }

    pub fn w1_method(
        &mut self,
        rc: &Rc<Native>,
        name: &str,
        args: Vec<Value>,
        kw: Vec<(Name, Value)>,
    ) -> R<Value> {
        match name {
            "get_temperature" => {
                let id = extra_str(rc, "id");
                let t = match self.hw.w1_temp(&id) {
                    Some(t) => t,
                    None => {
                        return err(
                            "SensorNotReadyError",
                            format!("Sensor {} is not ready yet", id),
                        )
                    }
                };
                let unit = args.first().cloned().or_else(|| kwget(&kw, "unit"));
                Ok(Value::Float(match unit {
                    Some(Value::Str(u)) if &*u == "fahrenheit" => t * 9.0 / 5.0 + 32.0,
                    Some(Value::Str(u)) if &*u == "kelvin" => t + 273.15,
                    _ => t,
                }))
            }
            "get_temperatures" => {
                let t = self.w1_method(rc, "get_temperature", vec![], vec![])?;
                Ok(new_list(vec![t]))
            }
            _ => err(
                "AttributeError",
                format!("'W1ThermSensor' object has no attribute '{}'", name),
            ),
        }
    }

    // ------------------------------------------------------------ files

    pub fn open_file(&mut self, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let fname = match args.first().or(kwget(&kw, "file").as_ref()) {
            Some(Value::Str(s)) => s.to_string(),
            Some(other) => {
                return err(
                    "TypeError",
                    format!(
                        "expected str, bytes or os.PathLike object, not {}",
                        type_name(other)
                    ),
                )
            }
            None => {
                return err(
                    "TypeError",
                    "open() missing required argument 'file' (pos 1)",
                )
            }
        };
        let mode = match args.get(1).cloned().or_else(|| kwget(&kw, "mode")) {
            Some(Value::Str(s)) => s.to_string(),
            _ => "r".to_string(),
        };
        let base = mode.chars().find(|c| matches!(c, 'r' | 'w' | 'a' | 'x'));
        let base = match base {
            Some(b) => b,
            None => return err("ValueError", format!("invalid mode: {}", str_repr(&mode))),
        };
        match base {
            'r' => {
                if !self.vfs.contains_key(&fname) {
                    return err(
                        "FileNotFoundError",
                        format!("[Errno 2] No such file or directory: {}", str_repr(&fname)),
                    );
                }
            }
            'w' => {
                self.vfs.insert(fname.clone(), String::new());
            }
            'x' => {
                if self.vfs.contains_key(&fname) {
                    return err(
                        "OSError",
                        format!("[Errno 17] File exists: {}", str_repr(&fname)),
                    );
                }
                self.vfs.insert(fname.clone(), String::new());
            }
            _ => {
                self.vfs.entry(fname.clone()).or_default();
            }
        }
        let plus = mode.contains('+');
        let mut d = Dev {
            kind: Kind::File,
            ..Default::default()
        };
        d.extra.insert(Rc::from("name"), new_string(fname));
        d.extra.insert(Rc::from("mode"), new_string(mode));
        d.extra
            .insert(Rc::from("readable"), Value::Bool(base == 'r' || plus));
        d.extra
            .insert(Rc::from("writable"), Value::Bool(base != 'r' || plus));
        Ok(self.make_native(d))
    }

    pub fn file_write(&mut self, rc: &Rc<Native>, s: &str) -> R<()> {
        if rc.dev.borrow().closed {
            return err("ValueError", "I/O operation on closed file.");
        }
        if !matches!(
            rc.dev.borrow().extra.get("writable"),
            Some(Value::Bool(true))
        ) {
            return err("OSError", "not writable");
        }
        let name = extra_str(rc, "name");
        self.vfs.entry(name).or_default().push_str(s);
        Ok(())
    }

    pub fn file_lines(&mut self, rc: &Rc<Native>) -> Vec<Value> {
        let name = extra_str(rc, "name");
        let content = self.vfs.get(&name).cloned().unwrap_or_default();
        let pos = rc.dev.borrow().steps as usize;
        let rest = content.get(pos..).unwrap_or("");
        rc.dev.borrow_mut().steps = content.len() as i64;
        rest.split_inclusive('\n').map(new_str).collect()
    }

    pub fn file_method(&mut self, rc: &Rc<Native>, name: &str, args: Vec<Value>) -> R<Value> {
        if name == "close" {
            rc.dev.borrow_mut().closed = true;
            return Ok(Value::None);
        }
        if rc.dev.borrow().closed {
            return err("ValueError", "I/O operation on closed file.");
        }
        let fname = extra_str(rc, "name");
        let readable = matches!(
            rc.dev.borrow().extra.get("readable"),
            Some(Value::Bool(true))
        );
        let need_read = || -> R<()> {
            if readable {
                Ok(())
            } else {
                err("OSError", "not readable")
            }
        };
        match name {
            "write" => match args.first() {
                Some(Value::Str(s)) => {
                    self.file_write(rc, s)?;
                    Ok(Value::Int(s.chars().count() as i64))
                }
                Some(other) => err(
                    "TypeError",
                    format!("write() argument must be str, not {}", type_name(other)),
                ),
                None => err("TypeError", "write() takes exactly one argument (0 given)"),
            },
            "writelines" => {
                let items = self.to_vec(args.first().ok_or_else(|| {
                    mk_err("TypeError", "writelines() takes exactly one argument")
                })?)?;
                for it in items {
                    match it {
                        Value::Str(s) => self.file_write(rc, &s)?,
                        other => {
                            return err(
                                "TypeError",
                                format!("write() argument must be str, not {}", type_name(&other)),
                            )
                        }
                    }
                }
                Ok(Value::None)
            }
            "flush" => Ok(Value::None),
            "read" | "readline" | "readlines" => {
                need_read()?;
                let content = self.vfs.get(&fname).cloned().unwrap_or_default();
                let pos = (rc.dev.borrow().steps as usize).min(content.len());
                let rest = &content[pos..];
                let limit = match args.first() {
                    Some(Value::Int(n)) if *n >= 0 => Some(*n as usize),
                    _ => None,
                };
                let take: String = match name {
                    "readlines" => {
                        rc.dev.borrow_mut().steps = content.len() as i64;
                        return Ok(new_list(rest.split_inclusive('\n').map(new_str).collect()));
                    }
                    "readline" => {
                        let l = rest.split_inclusive('\n').next().unwrap_or("");
                        match limit {
                            Some(n) => l.chars().take(n).collect(),
                            None => l.to_string(),
                        }
                    }
                    _ => match limit {
                        Some(n) => rest.chars().take(n).collect(),
                        None => rest.to_string(),
                    },
                };
                rc.dev.borrow_mut().steps = (pos + take.len()) as i64;
                Ok(new_string(take))
            }
            "seek" => {
                let p = arg_int(
                    args.first()
                        .ok_or_else(|| mk_err("TypeError", "seek() missing argument"))?,
                )?;
                rc.dev.borrow_mut().steps = p.max(0);
                Ok(Value::Int(p))
            }
            "tell" => Ok(Value::Int(rc.dev.borrow().steps)),
            "readable" => Ok(Value::Bool(readable)),
            "writable" => Ok(Value::Bool(
                !readable
                    || matches!(
                        rc.dev.borrow().extra.get("writable"),
                        Some(Value::Bool(true))
                    ),
            )),
            _ => err(
                "AttributeError",
                format!("'_io.TextIOWrapper' object has no attribute '{}'", name),
            ),
        }
    }

    // ------------------------------------------------------------ csv

    pub fn csv_fn(&mut self, func: &str, args: Vec<Value>, kw: Vec<(Name, Value)>) -> R<Value> {
        let delim = match kwget(&kw, "delimiter") {
            Some(Value::Str(s)) => s.to_string(),
            _ => ",".to_string(),
        };
        let first = args.first().cloned().ok_or_else(|| {
            mk_err(
                "TypeError",
                format!("{}() expected at least 1 argument, got 0", func),
            )
        })?;
        match func {
            "writer" => {
                let mut d = Dev {
                    kind: Kind::CsvWriter,
                    ..Default::default()
                };
                d.extra.insert(Rc::from("file"), first);
                d.extra.insert(Rc::from("delim"), new_string(delim));
                Ok(self.make_native(d))
            }
            "reader" => {
                let lines = self.to_vec(&first)?;
                let d = delim.chars().next().unwrap_or(',');
                let mut rows = Vec::new();
                for l in lines {
                    let l = match l {
                        Value::Str(s) => s,
                        other => {
                            return err(
                                "TypeError",
                                format!(
                                    "iterator should return strings, not {}",
                                    type_name(&other)
                                ),
                            )
                        }
                    };
                    let l = l.trim_end_matches(['\r', '\n']);
                    rows.push(new_list(if l.is_empty() {
                        vec![]
                    } else {
                        csv_parse(l, d).into_iter().map(new_string).collect()
                    }));
                }
                Ok(Value::Iter(Rc::new(std::cell::RefCell::new(
                    IterState::Vec(rows, 0),
                ))))
            }
            _ => err(
                "AttributeError",
                format!("module 'csv' has no attribute '{}'", func),
            ),
        }
    }

    pub fn csv_method(&mut self, rc: &Rc<Native>, name: &str, args: Vec<Value>) -> R<Value> {
        let file = rc
            .dev
            .borrow()
            .extra
            .get("file")
            .cloned()
            .unwrap_or(Value::None);
        let delim = extra_str(rc, "delim");
        let rows: Vec<Value> = match name {
            "writerow" => vec![args.first().cloned().ok_or_else(|| {
                mk_err(
                    "TypeError",
                    "writerow() takes exactly one argument (0 given)",
                )
            })?],
            "writerows" => self.to_vec(args.first().ok_or_else(|| {
                mk_err(
                    "TypeError",
                    "writerows() takes exactly one argument (0 given)",
                )
            })?)?,
            _ => {
                return err(
                    "AttributeError",
                    format!("'_csv.writer' object has no attribute '{}'", name),
                )
            }
        };
        for row in rows {
            let fields = match &row {
                Value::Str(_) => return err("Error", "iterable expected, not str"),
                r => self.to_vec(r)?,
            };
            let mut cells = Vec::new();
            for f in &fields {
                let s = match f {
                    Value::None => String::new(),
                    other => self.to_str(other)?,
                };
                cells.push(
                    if s.contains(&delim) || s.contains('"') || s.contains('\n') || s.contains('\r')
                    {
                        format!("\"{}\"", s.replace('"', "\"\""))
                    } else {
                        s
                    },
                );
            }
            let line = format!("{}\r\n", cells.join(&delim));
            self.call_attr(&file, &Rc::from("write"), vec![new_string(line)], vec![])?;
        }
        Ok(Value::None)
    }

    // ------------------------------------------------------------ struct

    pub fn struct_fn(&mut self, func: &str, args: Vec<Value>) -> R<Value> {
        let fmt = match args.first() {
            Some(Value::Str(s)) => s.to_string(),
            _ => return err("TypeError", "Struct() argument 1 must be a str"),
        };
        let (big, items) = struct_parse(&fmt)?;
        let size: usize = items
            .iter()
            .map(|(n, c)| if *c == 's' { *n } else { n * struct_size(*c) })
            .sum();
        match func {
            "calcsize" => Ok(Value::Int(size as i64)),
            "pack" => {
                let mut vals = args[1..].iter();
                let mut out: Vec<u8> = Vec::new();
                let nvals: usize = items
                    .iter()
                    .map(|(n, c)| if *c == 'x' || *c == 's' { 0 } else { *n })
                    .sum::<usize>()
                    + items.iter().filter(|(_, c)| *c == 's').count();
                if args.len() - 1 != nvals {
                    return err(
                        "ValueError",
                        format!(
                            "pack expected {} items for packing (got {})",
                            nvals,
                            args.len() - 1
                        ),
                    );
                }
                for (n, c) in &items {
                    if *c == 'x' {
                        out.extend(std::iter::repeat_n(0u8, *n));
                        continue;
                    }
                    if *c == 's' {
                        let b = match vals.next() {
                            Some(Value::Bytes(b)) => b.to_vec(),
                            _ => {
                                return err("ValueError", "argument for 's' must be a bytes object")
                            }
                        };
                        let mut b = b;
                        b.resize(*n, 0);
                        out.extend(b);
                        continue;
                    }
                    for _ in 0..*n {
                        let v = vals.next().unwrap();
                        let sz = struct_size(*c);
                        let bytes: Vec<u8> = match c {
                            'f' => (arg_f64(v)? as f32).to_le_bytes().to_vec(),
                            'd' => arg_f64(v)?.to_le_bytes().to_vec(),
                            '?' => vec![truthy(v) as u8],
                            _ => {
                                let i = arg_int(v)?;
                                let signed = c.is_ascii_lowercase();
                                let bits = sz * 8;
                                let (lo, hi): (i128, i128) = if signed {
                                    (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                                } else {
                                    (0, (1i128 << bits) - 1)
                                };
                                if (i as i128) < lo || (i as i128) > hi {
                                    return err(
                                        "ValueError",
                                        format!(
                                            "'{}' format requires {} <= number <= {}",
                                            c, lo, hi
                                        ),
                                    );
                                }
                                (i as i128 as u128 as u64).to_le_bytes()[..sz].to_vec()
                            }
                        };
                        let mut b = bytes;
                        if big {
                            b.reverse();
                        }
                        out.extend(b);
                    }
                }
                Ok(Value::Bytes(Rc::new(out)))
            }
            "unpack" => {
                let buf: Vec<u8> = match args.get(1) {
                    Some(Value::Bytes(b)) => b.to_vec(),
                    _ => return err("TypeError", "a bytes-like object is required"),
                };
                if buf.len() != size {
                    return err(
                        "ValueError",
                        format!("unpack requires a buffer of {} bytes", size),
                    );
                }
                let mut pos = 0;
                let mut out = Vec::new();
                for (n, c) in &items {
                    if *c == 'x' {
                        pos += n;
                        continue;
                    }
                    if *c == 's' {
                        out.push(Value::Bytes(Rc::new(buf[pos..pos + n].to_vec())));
                        pos += n;
                        continue;
                    }
                    let sz = struct_size(*c);
                    for _ in 0..*n {
                        let mut b = buf[pos..pos + sz].to_vec();
                        pos += sz;
                        if big {
                            b.reverse();
                        }
                        let v = match c {
                            'f' => {
                                Value::Float(f32::from_le_bytes(b[..4].try_into().unwrap()) as f64)
                            }
                            'd' => Value::Float(f64::from_le_bytes(b[..8].try_into().unwrap())),
                            '?' => Value::Bool(b[0] != 0),
                            _ => {
                                let mut raw = [0u8; 8];
                                raw[..sz].copy_from_slice(&b);
                                let u = u64::from_le_bytes(raw);
                                if c.is_ascii_lowercase() {
                                    let shift = 64 - sz * 8;
                                    Value::Int(((u << shift) as i64) >> shift)
                                } else {
                                    Value::Int(u as i64)
                                }
                            }
                        };
                        out.push(v);
                    }
                }
                Ok(new_tuple(out))
            }
            _ => err(
                "AttributeError",
                format!("module 'struct' has no attribute '{}'", func),
            ),
        }
    }
}

fn struct_size(c: char) -> usize {
    match c {
        'b' | 'B' | '?' | 'x' | 'c' | 's' => 1,
        'h' | 'H' => 2,
        'i' | 'I' | 'l' | 'L' | 'f' => 4,
        _ => 8,
    }
}

#[allow(clippy::type_complexity)]
fn struct_parse(fmt: &str) -> R<(bool, Vec<(usize, char)>)> {
    let mut cs = fmt.chars().peekable();
    let mut big = false;
    if let Some(&p) = cs.peek() {
        if matches!(p, '@' | '=' | '<' | '>' | '!') {
            big = p == '>' || p == '!';
            cs.next();
        }
    }
    let mut items = Vec::new();
    let mut count = String::new();
    for c in cs {
        if c.is_ascii_digit() {
            count.push(c);
            continue;
        }
        if c.is_whitespace() {
            continue;
        }
        if !"xcbB?hHiIlLqQfds".contains(c) {
            return err("ValueError", "bad char in struct format");
        }
        let n: usize = if count.is_empty() {
            1
        } else {
            match count.parse() {
                Ok(n) if n <= 65536 => n,
                _ => return err("ValueError", "repeat count too large in struct format"),
            }
        };
        count.clear();
        items.push((n, c));
    }
    Ok((big, items))
}

fn csv_parse(line: &str, d: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut inq = false;
    let cs: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if inq {
            if c == '"' {
                if i + 1 < cs.len() && cs[i + 1] == '"' {
                    cur.push('"');
                    i += 1;
                } else {
                    inq = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            inq = true;
        } else if c == d {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
        i += 1;
    }
    out.push(cur);
    out
}
