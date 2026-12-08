//! I²C bus 1 (GPIO2 = SDA, GPIO3 = SCL): byte-stream devices found by their wiring, as on a real Pi.
//! A device answers (ACK) when it is powered and its SDA/SCL pins are on the Pi's GPIO2/GPIO3 nets; otherwise the
//! program gets `OSError: [Errno 121] Remote I/O error`, exactly like real hardware.

use crate::catalog;
use crate::model::param_f;
use crate::parts::V;
use crate::sim::Sim;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct BusEntry {
    pub t: f64,
    pub addr: u8,
    pub write: Vec<u8>,
    pub read: Vec<u8>,
    pub dev: Option<String>,
    pub ok: bool,
}

/// HD44780 character LCD behind a PCF8574 backpack (4-bit mode).
#[derive(Clone, Debug)]
pub struct Lcd {
    pub ddram: Vec<u8>,
    addr: usize,
    pub(crate) four: bool,
    hi: Option<u8>,
    en: bool,
    pub backlight: bool,
    pub on: bool,
    inc: i32,
    pub cols: usize,
    pub rows: usize,
}

impl Lcd {
    pub fn new(cols: usize, rows: usize) -> Lcd {
        Lcd { ddram: vec![0x20; 0x80], addr: 0, four: false, hi: None, en: false, backlight: false, on: false, inc: 1, cols, rows }
    }

    pub fn write(&mut self, data: &[u8]) {
        for &b in data {
            let (rs, en, bl, nib) = (b & 1 != 0, (b >> 2) & 1 != 0, (b >> 3) & 1 != 0, (b >> 4) & 0xF);
            self.backlight = bl;
            if self.en && !en {
                // falling edge of E latches the nibble
                if !self.four {
                    if nib == 0x2 {
                        self.four = true;
                    }
                } else if let Some(hi) = self.hi.take() {
                    self.exec(rs, (hi << 4) | nib);
                } else {
                    self.hi = Some(nib);
                }
            }
            self.en = en;
        }
    }

    pub(crate) fn exec(&mut self, rs: bool, byte: u8) {
        if rs {
            self.ddram[self.addr % 0x80] = byte;
            self.addr = ((self.addr as i32 + self.inc).rem_euclid(0x80)) as usize;
        } else if byte == 0x01 {
            self.ddram = vec![0x20; 0x80];
            self.addr = 0;
        } else if byte == 0x02 {
            self.addr = 0;
        } else if (0x04..=0x07).contains(&byte) {
            self.inc = if byte & 2 != 0 { 1 } else { -1 };
        } else if (0x08..=0x0F).contains(&byte) {
            self.on = byte & 4 != 0;
        } else if byte >= 0x80 {
            self.addr = (byte & 0x7F) as usize;
        }
    }

    /// Text of display row `r` (rows of a 20x4 are interleaved in DDRAM: 0x00, 0x40, 0x14, 0x54).
    pub fn row_text(&self, r: usize) -> String {
        let start = match r {
            0 => 0x00,
            1 => 0x40,
            2 => 0x14,
            _ => 0x54,
        };
        (0..self.cols).map(|i| self.ddram[(start + i) % 0x80]).map(|c| if c == 0xDF { '°' } else if (32..127).contains(&c) { c as char } else { ' ' }).collect()
    }
}

fn bcd(v: u32) -> u8 {
    (((v / 10) << 4) | (v % 10)) as u8
}

/// (hours, minutes, seconds, weekday 1..7 (Mon=1), day, month, year-2000) from the wall clock + an offset.
fn rtc_now(offset_s: f64) -> [u32; 7] {
    let secs = crate::platform::time::SystemTime::now().duration_since(crate::platform::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) + offset_s;
    let days = (secs / 86400.0).floor() as i64;
    let rem = secs - days as f64 * 86400.0;
    let (h, m, s) = ((rem / 3600.0) as u32, ((rem % 3600.0) / 60.0) as u32, (rem % 60.0) as u32);
    // civil-from-days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if mo <= 2 { y + 1 } else { y };
    let wd = ((days + 3).rem_euclid(7) + 1) as u32; // 1970-01-01 was a Thursday
    [s, m, h, wd, d, mo, (y - 2000).max(0) as u32]
}

#[derive(Default)]
pub struct I2cState {
    pub log: Vec<BusEntry>,
    pub lcds: HashMap<String, Lcd>,
    ptr: HashMap<String, u8>,
    ctrl: HashMap<String, u8>,
    /// EEPROM contents and address pointers (kept between runs, like the real chips)
    mem: HashMap<String, Vec<u8>>,
    mptr: HashMap<String, usize>,
}

impl Sim {
    /// Find the powered device at `addr` whose SDA/SCL are wired to the Pi's GPIO2/GPIO3.
    fn find_i2c(&self, addr: u8) -> Option<String> {
        let ev = self.eval.as_ref()?;
        let pi = self.circuit.pi()?;
        let sda_net = ev.nets.net(pi, "GPIO2");
        let scl_net = ev.nets.net(pi, "GPIO3");
        for (cid, c) in &self.circuit.components {
            let Some(def) = catalog::part(&c.ty) else { continue };
            let Some(base) = def.i2c_addr else { continue };
            let a = if param_f(&c.params, "address") != 0.0 { param_f(&c.params, "address") as u32 } else { base };
            if a != addr as u32 {
                continue;
            }
            if !def.has_port("sda") || !def.has_port("scl") || ev.nets.net(cid, "sda") != sda_net || ev.nets.net(cid, "scl") != scl_net {
                continue;
            }
            let v = ev.sol.v(&ev.nets.net(cid, "vcc"));
            let g = ev.sol.v(&ev.nets.net(cid, "gnd"));
            if def.has_port("vcc") && !((2.5..=5.5).contains(&(v - g))) {
                continue;
            }
            return Some(cid.clone());
        }
        None
    }

    /// One bus transaction: write bytes (maybe none), then read `nread` bytes. `Err(())` = NACK.
    pub fn hw_i2c(&mut self, addr: u8, write: &[u8], nread: usize) -> Result<Vec<u8>, ()> {
        let t = self.clock.now();
        if self.first_setup_at.is_none() {
            self.first_setup_at = Some(t);
        }
        let Some(cid) = self.find_i2c(addr) else {
            self.i2c.log.push(BusEntry { t, addr, write: write.to_vec(), read: vec![], dev: None, ok: false });
            if self.i2c.log.len() > 500 {
                self.i2c.log.drain(..100); // a program scanning for a missing device must not grow the log forever
            }
            return Err(());
        };
        let comp = self.circuit.components[&cid].clone();
        let ty = comp.ty.clone();
        let mut out: Vec<u8> = vec![];
        let ev_v = |sim: &Sim, port: &str| sim.eval.as_ref().map(|e| e.sol.v(&e.nets.net(&cid, port))).unwrap_or(0.0);
        match ty.as_str() {
            "pcf8591" => {
                if let Some(b) = write.first() {
                    self.i2c.ctrl.insert(cid.clone(), *b);
                }
                let ch = self.i2c.ctrl.get(&cid).copied().unwrap_or(0) & 3;
                let reff = ev_v(self, "vcc").max(1.0);
                let val = ((ev_v(self, &format!("ain{ch}")) / reff).clamp(0.0, 1.0) * 255.0).round() as u8;
                self.comp_state.entry(cid.clone()).or_default().insert("last".into(), val as f64);
                self.comp_state.entry(cid.clone()).or_default().insert("ch".into(), ch as f64);
                out = vec![val; nread];
            }
            "ads7830" => {
                if let Some(b) = write.first() {
                    self.i2c.ctrl.insert(cid.clone(), *b);
                }
                let cmd = self.i2c.ctrl.get(&cid).copied().unwrap_or(0) & 0x70;
                let ch = match cmd { 0x00 => 0, 0x40 => 1, 0x10 => 2, 0x50 => 3, 0x20 => 4, 0x60 => 5, 0x30 => 6, _ => 7 };
                let reff = ev_v(self, "vcc").max(1.0);
                let val = ((ev_v(self, &format!("ch{ch}")) / reff).clamp(0.0, 1.0) * 255.0).round() as u8;
                self.comp_state.entry(cid.clone()).or_default().insert("last".into(), val as f64);
                self.comp_state.entry(cid.clone()).or_default().insert("ch".into(), ch as f64);
                out = vec![val; nread];
            }
            "mpu6050" => {
                if let Some(&p) = write.first() {
                    self.i2c.ptr.insert(cid.clone(), p);
                    if write.len() > 1 && p == 0x6B {
                        self.comp_state.entry(cid.clone()).or_default().insert("pwr".into(), write[1] as f64);
                    }
                }
                let pwr = self.comp_state.get(&cid).and_then(|s| s.get("pwr")).copied().unwrap_or(0x40 as f64) as u8;
                let ctl = |k: &str| self.comp_state.get(&cid).and_then(|s| s.get(k)).copied().unwrap_or(0.0);
                let (tx, ty_) = (ctl("tilt_x").to_radians(), ctl("tilt_y").to_radians());
                let (ax, ay, az) = (-ty_.sin(), tx.sin() * ty_.cos(), tx.cos() * ty_.cos());
                let asleep = pwr & 0x40 != 0;
                let mut regs: HashMap<u8, u8> = HashMap::new();
                for (i, v) in [ax, ay, az].iter().enumerate() {
                    let raw = if asleep { 0i32 } else { (v * 16384.0) as i32 } as u16;
                    regs.insert(0x3B + 2 * i as u8, (raw >> 8) as u8);
                    regs.insert(0x3C + 2 * i as u8, (raw & 0xFF) as u8);
                }
                regs.insert(0x75, 0x68);
                regs.insert(0x6B, pwr);
                let p = self.i2c.ptr.get(&cid).copied().unwrap_or(0);
                out = (0..nread).map(|i| regs.get(&p.wrapping_add(i as u8)).copied().unwrap_or(0)).collect();
                self.i2c.ptr.insert(cid.clone(), p.wrapping_add(nread as u8));
            }
            "ds3231" | "ds1307" => {
                if let Some(&p) = write.first() {
                    self.i2c.ptr.insert(cid.clone(), p);
                    if write.len() >= 8 {
                        // set time: sec, min, hour, dow, date, month, year (BCD)
                        let v: Vec<u32> = write[1..8].iter().map(|b| ((b >> 4) as u32) * 10 + (b & 15) as u32).collect();
                        let now = rtc_now(0.0);
                        let tgt_secs = days_from_civil(2000 + v[6] as i64, v[5], v[4]) as f64 * 86400.0 + v[2] as f64 * 3600.0 + v[1] as f64 * 60.0 + v[0] as f64;
                        let cur_secs = days_from_civil(2000 + now[6] as i64, now[5], now[4]) as f64 * 86400.0 + now[2] as f64 * 3600.0 + now[1] as f64 * 60.0 + now[0] as f64;
                        self.comp_state.entry(cid.clone()).or_default().insert("offset".into(), tgt_secs - cur_secs);
                    }
                }
                let off = self.comp_state.get(&cid).and_then(|s| s.get("offset")).copied().unwrap_or(0.0);
                let n = rtc_now(off);
                let regs = [n[0], n[1], n[2], n[3], n[4], n[5], n[6]];
                let p = self.i2c.ptr.get(&cid).copied().unwrap_or(0) as usize;
                out = (0..nread).map(|i| if p + i < 7 { bcd(regs[p + i]) } else { 0 }).collect();
                self.i2c.ptr.insert(cid.clone(), (p + nread) as u8);
                self.comp_state.entry(cid.clone()).or_default().insert("hms".into(), (n[2] * 10000 + n[1] * 100 + n[0]) as f64);
            }
            "bh1750_light" => {
                if let Some(&cmd) = write.first() {
                    if (0x10..=0x23).contains(&cmd) {
                        self.comp_state.entry(cid.clone()).or_default().insert("mode".into(), cmd as f64);
                    }
                }
                let st = self.comp_state.get(&cid);
                let lux = st.and_then(|s| s.get("lux")).copied().unwrap_or(300.0);
                let measuring = st.and_then(|s| s.get("mode")).copied().unwrap_or(0.0) != 0.0;
                let raw = if measuring { (lux * 1.2).round().clamp(0.0, 65535.0) as u16 } else { 0 };
                out = (0..nread).map(|i| if i == 0 { (raw >> 8) as u8 } else { raw as u8 }).collect();
            }
            "ads1115_adc" => {
                // registers: 0 conversion, 1 config (OS | MUX | PGA | MODE | rate ...)
                let mut cfg = self.comp_state.get(&cid).and_then(|s| s.get("cfg")).copied().unwrap_or(0x8583 as f64) as u16;
                if let Some(&p) = write.first() {
                    self.i2c.ptr.insert(cid.clone(), p & 3);
                    if p & 3 == 1 && write.len() >= 3 {
                        cfg = (write[1] as u16) << 8 | write[2] as u16;
                        self.comp_state.entry(cid.clone()).or_default().insert("cfg".into(), cfg as f64);
                    }
                }
                let reg = self.i2c.ptr.get(&cid).copied().unwrap_or(0);
                let word: u16 = if reg == 1 {
                    cfg | 0x8000
                } else if reg == 0 {
                    let mux = (cfg >> 12) & 7;
                    let fsr = [6.144, 4.096, 2.048, 1.024, 0.512, 0.256, 0.256, 0.256][((cfg >> 9) & 7) as usize];
                    let (pos, neg) = match mux {
                        0 => ("a0", Some("a1")),
                        1 => ("a0", Some("a3")),
                        2 => ("a1", Some("a3")),
                        3 => ("a2", Some("a3")),
                        m => (["a0", "a1", "a2", "a3"][(m - 4) as usize], None),
                    };
                    let v = ev_v(self, pos) - neg.map(|n| ev_v(self, n)).unwrap_or(0.0);
                    let raw = (v / fsr * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
                    self.comp_state.entry(cid.clone()).or_default().insert("last".into(), raw as f64);
                    raw as u16
                } else {
                    0
                };
                out = (0..nread).map(|i| if i % 2 == 0 { (word >> 8) as u8 } else { word as u8 }).collect();
            }
            "adxl345_accelerometer" => {
                if let Some(&p) = write.first() {
                    self.i2c.ptr.insert(cid.clone(), p);
                    if write.len() > 1 && p == 0x2D {
                        self.comp_state.entry(cid.clone()).or_default().insert("pwr".into(), write[1] as f64);
                    }
                }
                let st = self.comp_state.get(&cid);
                let g = |k: &str| st.and_then(|s| s.get(k)).copied().unwrap_or(0.0);
                let measuring = g("pwr") as u8 & 0x08 != 0;
                let (tx, ty_) = (g("tilt_x").to_radians(), g("tilt_y").to_radians());
                let axes = [-ty_.sin(), tx.sin() * ty_.cos(), tx.cos() * ty_.cos()];
                let pwr = g("pwr") as u8;
                let mut regs: HashMap<u8, u8> = HashMap::new();
                for (i, v) in axes.iter().enumerate() {
                    let raw = if measuring { (v * 256.0).round() as i16 } else { 0 } as u16;
                    regs.insert(0x32 + 2 * i as u8, (raw & 0xFF) as u8);
                    regs.insert(0x33 + 2 * i as u8, (raw >> 8) as u8);
                }
                regs.insert(0x00, 0xE5);
                regs.insert(0x2D, pwr);
                let p = self.i2c.ptr.get(&cid).copied().unwrap_or(0);
                out = (0..nread).map(|i| regs.get(&p.wrapping_add(i as u8)).copied().unwrap_or(0)).collect();
                self.i2c.ptr.insert(cid.clone(), p.wrapping_add(nread as u8));
            }
            "mcp4725_dac" => {
                if write.len() >= 2 {
                    // fast mode: [0000 D11..D8][D7..D0]; write-DAC mode: [010x xxxx][D11..D4][D3..D0 0000]
                    let code = if write[0] & 0xE0 == 0x40 && write.len() >= 3 { (write[1] as u16) << 4 | (write[2] as u16) >> 4 } else { ((write[0] & 0x0F) as u16) << 8 | write[1] as u16 };
                    self.comp_state.entry(cid.clone()).or_default().insert("dac".into(), code as f64);
                    self.resolve();
                }
                let code = self.comp_state.get(&cid).and_then(|s| s.get("dac")).copied().unwrap_or(0.0) as u16;
                // read: status byte, then the 12-bit DAC register
                let all = [0x80u8, (code >> 4) as u8, ((code & 0xF) << 4) as u8, 0, 0];
                out = (0..nread).map(|i| all[i % 5]).collect();
            }
            "pcf8574_expander" | "pcf8574a_expander" => {
                if let Some(&b) = write.last() {
                    // a 0 bit pulls the pin low hard; a 1 releases it to a weak pull-up (so it can be read as an input)
                    self.comp_state.entry(cid.clone()).or_default().insert("low".into(), (!b) as f64);
                    self.resolve();
                }
                let low = self.comp_state.get(&cid).and_then(|s| s.get("low")).copied().unwrap_or(0.0) as u8;
                let mut byte = 0u8;
                for i in 0..8 {
                    if low >> i & 1 == 0 && ev_v(self, &format!("p{i}")) > 2.0 {
                        byte |= 1 << i;
                    }
                }
                out = vec![byte; nread];
            }
            "at24c32_eeprom" | "at24c256_eeprom" => {
                let size = if ty == "at24c32_eeprom" { 4096 } else { 32768 };
                let page = if ty == "at24c32_eeprom" { 32 } else { 64 };
                let mem = self.i2c.mem.entry(cid.clone()).or_insert_with(|| vec![0xFF; size]);
                let mut ptr = self.i2c.mptr.get(&cid).copied().unwrap_or(0);
                if write.len() >= 2 {
                    ptr = (((write[0] as usize) << 8) | write[1] as usize) % size;
                    for &d in &write[2..] {
                        mem[ptr] = d;
                        // writes wrap inside the 32-byte page, a classic EEPROM gotcha
                        ptr = if (ptr + 1) % page == 0 { ptr + 1 - page } else { ptr + 1 };
                    }
                }
                out = (0..nread)
                    .map(|_| {
                        let v = mem[ptr % size];
                        ptr = (ptr + 1) % size;
                        v
                    })
                    .collect();
                self.i2c.mptr.insert(cid.clone(), ptr);
            }
            "lcd1602_i2c" | "lcd2004_i2c" => {
                let (cols, rows) = if ty == "lcd2004_i2c" { (20, 4) } else { (16, 2) };
                let lcd = self.i2c.lcds.entry(cid.clone()).or_insert_with(|| Lcd::new(cols, rows));
                lcd.write(write);
                let (on, l1, l2) = (lcd.on, lcd.row_text(0), lcd.row_text(1));
                let on = on && self.eval.as_ref().map(|e| e.sol.v(&e.nets.net(&cid, "vcc")) > 2.5).unwrap_or(false);
                let mut push = |k: &str, v: V| {
                    let e = self.seen.entry((ty.clone(), k.to_string())).or_default();
                    if !e.vals.contains(&v) {
                        e.vals.push(v);
                    }
                };
                push("on", V::B(on));
                if on {
                    push("line1", V::S(l1.clone()));
                    push("line2", V::S(l2.clone()));
                }
                out = vec![0; nread];
            }
            _ => {
                out = vec![0; nread];
            }
        }
        self.i2c.log.push(BusEntry { t, addr, write: write.to_vec(), read: out.clone(), dev: Some(comp.name.clone()), ok: true });
        if self.i2c.log.len() > 500 {
            self.i2c.log.drain(..100);
        }
        Ok(out)
    }
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

impl Sim {
    /// DS18B20 sensors on the 1-Wire bus (GPIO4) that are powered and have a 4.7k pull-up to 3.3 V: (id, temperature).
    pub fn w1_devices(&self) -> Vec<(String, f64)> {
        let (Some(ev), Some(pi)) = (self.eval.as_ref(), self.circuit.pi()) else { return vec![] };
        let bus = ev.nets.net(pi, "GPIO4");
        let mut out = vec![];
        for (cid, c) in &self.circuit.components {
            if c.ty != "ds18b20" || ev.nets.net(cid, "data") != bus {
                continue;
            }
            let (v, g) = (ev.sol.v(&ev.nets.net(cid, "vcc")), ev.sol.v(&ev.nets.net(cid, "gnd")));
            if v - g < 3.0 {
                continue;
            }
            // a resistor from DATA to a 3.3 V rail
            let pulled = ev.nets.members.get(&bus).into_iter().flatten().any(|ep| {
                let (oc, op) = crate::model::split_ep(ep);
                self.circuit.components.get(oc).map(|x| x.ty == "resistor").unwrap_or(false) && (ev.sol.v(&ev.nets.net(oc, if op == "a" { "b" } else { "a" })) - 3.3).abs() < 0.05
            });
            if pulled {
                let t = self.comp_state.get(cid).and_then(|s| s.get("temperature")).copied().unwrap_or(22.5);
                out.push((format!("28-{:012x}", out.len() + 1), t));
            }
        }
        out
    }
}
