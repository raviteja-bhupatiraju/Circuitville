//! Behaviour of the second batch of simulated parts: regulators, 555, counters, motor drivers, analog sensors.
use circuitville::model::Circuit;
use circuitville::sim::Sim;

struct B {
    s: Sim,
}

impl B {
    fn new() -> B {
        B { s: Sim::new() }
    }
    fn add(&mut self, ty: &str) -> String {
        let n = self.s.circuit.components.len() as f32;
        self.s.edit(|c: &mut Circuit| c.add_component(ty, n * 160.0, 0.0, None, None, None).unwrap())
    }
    fn param(&mut self, id: &str, k: &str, v: serde_json::Value) {
        self.s.edit(|c| {
            c.components.get_mut(id).unwrap().params.insert(k.into(), v);
        });
    }
    fn wire(&mut self, pairs: &[(&str, &str)]) {
        self.s.edit(|c| {
            for (a, b) in pairs {
                c.add_wire(a, b);
            }
        });
        self.s.resolve();
    }
    fn volts(&self, id: &str) -> f64 {
        self.s.eval.as_ref().unwrap().comps[id].f("volts").unwrap_or(f64::NAN)
    }
}

fn supply(b: &mut B, v: f64) -> String {
    let bat = b.add("battery");
    b.param(&bat, "volts", v.into());
    bat
}

#[test]
fn regulators_hold_their_voltage() {
    for (ty, vin, expect) in [("lm7805", 9.0, 5.0), ("ams1117_3v3", 5.0, 3.3), ("lm7805", 6.0, 4.0)] {
        let mut b = B::new();
        let bat = supply(&mut b, vin);
        let reg = b.add(ty);
        let vm = b.add("voltmeter");
        b.wire(&[(&format!("{reg}.in"), &format!("{bat}.plus")), (&format!("{reg}.gnd"), &format!("{bat}.minus")), (&format!("{vm}.plus"), &format!("{reg}.out")), (&format!("{vm}.minus"), &format!("{bat}.minus"))]);
        assert!((b.volts(&vm) - expect).abs() < 0.1, "{ty} on {vin} V gave {}", b.volts(&vm));
    }
}

#[test]
fn ne555_astable_oscillates() {
    let mut b = B::new();
    let bat = supply(&mut b, 9.0);
    let ic = b.add("ne555_timer");
    let r1 = b.add("resistor");
    let r2 = b.add("resistor");
    let cap = b.add("capacitor");
    b.param(&r1, "ohms", 10_000.into());
    b.param(&r2, "ohms", 47_000.into());
    b.param(&cap, "uf", 10.into());
    b.wire(&[
        (&format!("{ic}.vcc"), &format!("{bat}.plus")),
        (&format!("{ic}.gnd"), &format!("{bat}.minus")),
        (&format!("{ic}.reset"), &format!("{bat}.plus")),
        (&format!("{r1}.a"), &format!("{bat}.plus")),
        (&format!("{r1}.b"), &format!("{ic}.disch")),
        (&format!("{r2}.a"), &format!("{ic}.disch")),
        (&format!("{r2}.b"), &format!("{ic}.thresh")),
        (&format!("{ic}.trig"), &format!("{ic}.thresh")),
        (&format!("{cap}.a"), &format!("{ic}.thresh")),
        (&format!("{cap}.b"), &format!("{bat}.minus")),
    ]);
    let mut last = false;
    let mut edges = 0;
    for _ in 0..90 {
        std::thread::sleep(std::time::Duration::from_millis(40));
        s_tick(&mut b);
        let q = b.s.state_of(&ic, "q") != 0.0;
        if q != last {
            edges += 1;
            last = q;
        }
    }
    assert!(edges >= 4, "555 should toggle repeatedly, saw {edges} edges");
}

fn s_tick(b: &mut B) {
    b.s.tick();
}

#[test]
fn cd4017_counts_clock_edges() {
    let mut b = B::new();
    let bat = supply(&mut b, 5.0);
    let ic = b.add("ic_cd4017");
    let sw = b.add("button");
    let pd = b.add("resistor");
    b.param(&pd, "ohms", 10_000.into());
    b.wire(&[
        (&format!("{ic}.vcc"), &format!("{bat}.plus")),
        (&format!("{ic}.gnd"), &format!("{bat}.minus")),
        (&format!("{ic}.reset"), &format!("{bat}.minus")),
        (&format!("{ic}.cken"), &format!("{bat}.minus")),
        (&format!("{sw}.a"), &format!("{bat}.plus")),
        (&format!("{sw}.b"), &format!("{ic}.clk")),
        (&format!("{pd}.a"), &format!("{ic}.clk")),
        (&format!("{pd}.b"), &format!("{bat}.minus")),
    ]);
    assert_eq!(b.s.state_of(&ic, "n"), 0.0);
    for k in 0..3 {
        b.s.set_state(&sw, "pressed", 1.0);
        b.s.set_state(&sw, "pressed", 0.0);
        assert_eq!(b.s.state_of(&ic, "n"), (k + 1) as f64);
    }
}

#[test]
fn motor_driver_reverses_with_inputs() {
    let mut b = B::new();
    let bat = supply(&mut b, 9.0);
    let logic = supply(&mut b, 5.0);
    let drv = b.add("l293d");
    let vm = b.add("voltmeter");
    b.wire(&[
        (&format!("{drv}.vcc1"), &format!("{logic}.plus")),
        (&format!("{drv}.vcc2"), &format!("{bat}.plus")),
        (&format!("{drv}.gnd"), &format!("{bat}.minus")),
        (&format!("{logic}.minus"), &format!("{bat}.minus")),
        (&format!("{drv}.en12"), &format!("{logic}.plus")),
        (&format!("{drv}.in1"), &format!("{logic}.plus")),
        (&format!("{drv}.in2"), &format!("{logic}.minus")),
        (&format!("{vm}.plus"), &format!("{drv}.out1")),
        (&format!("{vm}.minus"), &format!("{drv}.out2")),
    ]);
    assert!(b.volts(&vm) > 6.0, "forward: {}", b.volts(&vm));
    b.s.edit(|c| {
        let w: Vec<String> = c.wires.values().filter(|w| w.a.ends_with(".in1") || w.b.ends_with(".in1") || w.a.ends_with(".in2") || w.b.ends_with(".in2")).map(|w| w.id.clone()).collect();
        for i in w {
            c.wires.remove(&i);
        }
        c.add_wire(&format!("{drv}.in1"), &format!("{logic}.minus"));
        c.add_wire(&format!("{drv}.in2"), &format!("{logic}.plus"));
    });
    b.s.resolve();
    assert!(b.volts(&vm) < -6.0, "reverse: {}", b.volts(&vm));
}

#[test]
fn analog_sensor_modules_output_what_they_measure() {
    let mut b = B::new();
    let bat = supply(&mut b, 5.0);
    let uv = b.add("uv_sensor_guva");
    let vmu = b.add("voltmeter");
    let vs = b.add("voltage_sensor_25v");
    let src = supply(&mut b, 20.0);
    let vms = b.add("voltmeter");
    b.wire(&[
        (&format!("{uv}.vcc"), &format!("{bat}.plus")),
        (&format!("{uv}.gnd"), &format!("{bat}.minus")),
        (&format!("{vmu}.plus"), &format!("{uv}.out")),
        (&format!("{vmu}.minus"), &format!("{bat}.minus")),
        (&format!("{vs}.vin_p"), &format!("{src}.plus")),
        (&format!("{vs}.vin_n"), &format!("{src}.minus")),
        (&format!("{src}.minus"), &format!("{bat}.minus")),
        (&format!("{vms}.plus"), &format!("{vs}.s")),
        (&format!("{vms}.minus"), &format!("{bat}.minus")),
    ]);
    b.s.set_state(&uv, "uv_index", 6.0);
    b.s.resolve();
    assert!((b.volts(&vmu) - 0.6).abs() < 0.05, "UV: {}", b.volts(&vmu));
    assert!((b.volts(&vms) - 4.0).abs() < 0.2, "20 V sensed through the 5:1 divider: {}", b.volts(&vms));
}

use circuitville::sim::{shared, Pull, RunState, SimHw};

fn pi_board() -> (B, String) {
    let mut b = B::new();
    let pi = b.add("rpi");
    (b, pi)
}

fn power_and_i2c(b: &mut B, pi: &str, dev: &str) {
    b.wire(&[
        (&format!("{dev}.sda"), &format!("{pi}.GPIO2")),
        (&format!("{dev}.scl"), &format!("{pi}.GPIO3")),
        (&format!("{dev}.vcc"), &format!("{pi}.3V3_1")),
        (&format!("{dev}.gnd"), &format!("{pi}.GND_9")),
    ]);
}

#[test]
fn eeprom_remembers_and_wraps_pages() {
    let (mut b, pi) = pi_board();
    let ee = b.add("at24c32_eeprom");
    power_and_i2c(&mut b, &pi, &ee);
    b.s.hw_i2c(0x50, &[0x00, 0x10, 0xAA, 0xBB], 0).unwrap();
    b.s.hw_i2c(0x50, &[0x00, 0x10], 0).unwrap();
    assert_eq!(b.s.hw_i2c(0x50, &[], 2).unwrap(), vec![0xAA, 0xBB]);
    // a 32-byte page: writing 3 bytes starting at offset 30 wraps the third byte to offset 0 of the page
    b.s.hw_i2c(0x50, &[0x00, 0x1E, 1, 2, 3], 0).unwrap();
    b.s.hw_i2c(0x50, &[0x00, 0x00], 0).unwrap();
    assert_eq!(b.s.hw_i2c(0x50, &[], 1).unwrap(), vec![3]);
}

#[test]
fn dac_and_expander_drive_and_read_pins() {
    let (mut b, pi) = pi_board();
    let dac = b.add("mcp4725_dac");
    let vm = b.add("voltmeter");
    power_and_i2c(&mut b, &pi, &dac);
    b.wire(&[(&format!("{vm}.plus"), &format!("{dac}.vout")), (&format!("{vm}.minus"), &format!("{pi}.GND_9"))]);
    b.s.hw_i2c(0x62, &[0x0F, 0xFF], 0).unwrap();
    assert!((b.volts(&vm) - 3.3).abs() < 0.1, "full scale: {}", b.volts(&vm));
    b.s.hw_i2c(0x62, &[0x08, 0x00], 0).unwrap();
    assert!((b.volts(&vm) - 1.65).abs() < 0.1, "half scale: {}", b.volts(&vm));
    let ex = b.add("pcf8574_expander");
    power_and_i2c(&mut b, &pi, &ex);
    b.wire(&[(&format!("{ex}.p3"), &format!("{pi}.GND_9"))]);
    b.s.hw_i2c(0x20, &[0xFF], 0).unwrap();
    let r = b.s.hw_i2c(0x20, &[], 1).unwrap()[0];
    assert_eq!(r, 0xFF & !(1 << 3), "p3 is held low from outside, the rest float high");
}

#[test]
fn adxl345_reports_gravity() {
    let (mut b, pi) = pi_board();
    let ad = b.add("adxl345_accelerometer");
    power_and_i2c(&mut b, &pi, &ad);
    assert_eq!(b.s.hw_i2c(0x53, &[0x00], 1).unwrap(), vec![0xE5]);
    b.s.hw_i2c(0x53, &[0x2D, 0x08], 0).unwrap();
    let d = b.s.hw_i2c(0x53, &[0x32], 6).unwrap();
    let z = i16::from_le_bytes([d[4], d[5]]);
    assert!((z - 256).abs() < 4, "flat = +1 g on Z, got {z}");
}

fn run_py(arc: &std::sync::Arc<std::sync::Mutex<circuitville::sim::Sim>>, code: &str) -> String {
    arc.lock().unwrap().begin_run();
    let mut hw = SimHw(arc.clone());
    let out = minipy::run_program_with(code, "main.py", &mut hw, &[]);
    assert!(!matches!(out, minipy::RunOutcome::Error(_)), "{out:?}");
    let mut s = arc.lock().unwrap();
    s.end_run(RunState::Idle);
    s.console.iter().map(|l| l.text.clone()).collect::<String>()
}

#[test]
fn dht_libraries_read_the_sensor() {
    let arc = shared();
    {
        let mut s = arc.lock().unwrap();
        let pi = s.edit(|c| c.add_component("rpi", 0.0, 0.0, None, None, None).unwrap());
        let d = s.edit(|c| c.add_component("dht22", 300.0, 0.0, None, None, None).unwrap());
        s.edit(|c| {
            c.add_wire(&format!("{d}.vcc"), &format!("{pi}.3V3_1"));
            c.add_wire(&format!("{d}.gnd"), &format!("{pi}.GND_9"));
            c.add_wire(&format!("{d}.data"), &format!("{pi}.GPIO4"));
        });
        s.set_state(&d, "temperature", 27.5);
        s.set_state(&d, "humidity", 61.0);
    }
    let out = run_py(&arc, "import board, adafruit_dht\nd = adafruit_dht.DHT22(board.D4)\nprint(d.temperature, d.humidity)\nimport Adafruit_DHT\nprint(Adafruit_DHT.read_retry(Adafruit_DHT.DHT22, 4))\n");
    assert!(out.contains("27.5 61.0"), "{out}");
    assert!(out.contains("(61.0, 27.5)"), "{out}");
    // nothing wired to GPIO17 -> the standard error
    arc.lock().unwrap().begin_run();
    let mut hw = SimHw(arc.clone());
    let r = minipy::run_program_with("import board, adafruit_dht\nadafruit_dht.DHT22(board.D17).temperature\n", "main.py", &mut hw, &[]);
    assert!(matches!(r, minipy::RunOutcome::Error(_)));
}

#[test]
fn parallel_lcd_shows_what_gpio_code_writes() {
    let (mut b, pi) = pi_board();
    let lcd = b.add("lcd1602_parallel");
    b.wire(&[
        (&format!("{lcd}.vdd"), &format!("{pi}.5V_2")),
        (&format!("{lcd}.vss"), &format!("{pi}.GND_9")),
        (&format!("{lcd}.rs"), &format!("{pi}.GPIO7")),
        (&format!("{lcd}.e"), &format!("{pi}.GPIO8")),
        (&format!("{lcd}.d4"), &format!("{pi}.GPIO25")),
        (&format!("{lcd}.d5"), &format!("{pi}.GPIO24")),
        (&format!("{lcd}.d6"), &format!("{pi}.GPIO23")),
        (&format!("{lcd}.d7"), &format!("{pi}.GPIO18")),
    ]);
    let s = &mut b.s;
    for p in [7u8, 8, 25, 24, 23, 18] {
        s.hw_setup(p, true, Pull::None, Some(false)).unwrap();
    }
    let send_nib = |s: &mut circuitville::sim::Sim, nib: u8, rs: bool| {
        s.hw_write(7, rs);
        for (i, p) in [25u8, 24, 23, 18].iter().enumerate() {
            s.hw_write(*p, nib >> i & 1 == 1);
        }
        s.hw_write(8, true);
        s.hw_write(8, false);
    };
    for n in [3u8, 3, 3, 2] {
        send_nib(s, n, false);
    }
    let send = |s: &mut circuitville::sim::Sim, byte: u8, rs: bool| {
        send_nib(s, byte >> 4, rs);
        send_nib(s, byte & 15, rs);
    };
    send(s, 0x28, false);
    send(s, 0x0C, false);
    send(s, 0x01, false);
    for ch in "Hi!".bytes() {
        send(s, ch, true);
    }
    let l = &s.i2c.lcds[&lcd];
    assert!(l.on);
    assert_eq!(l.row_text(0).trim_end(), "Hi!");
}
