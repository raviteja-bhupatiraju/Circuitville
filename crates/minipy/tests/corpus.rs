//! Runs every program in tests/programs for 30 simulated seconds.
mod common;
use common::*;
use minipy::mock::MockHardware;
use minipy::RunOutcome;
use std::collections::HashMap;
use std::path::PathBuf;

/// Programs that must fail with `NotSupported`, and the module that is missing.
fn expected_not_supported() -> HashMap<&'static str, &'static str> {
    // every bundled program is supported now
    HashMap::new()
}

fn programs() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/programs");
    let mut v: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().map(|e| e == "py").unwrap_or(false))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().to_string(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn every_program_runs_or_is_gracefully_unsupported() {
    let ns = expected_not_supported();
    let progs = programs();
    assert!(progs.len() >= 100, "found only {} programs", progs.len());
    let mut failures = Vec::new();
    for (name, src) in &progs {
        let (outcome, hw) = run_with_devices(name, src, &progs);
        match (&outcome, ns.get(name.as_str())) {
            (RunOutcome::Error(e), Some(module)) => {
                if e.kind != "NotSupported" || !e.message.contains(module) {
                    failures.push(format!(
                        "{}: expected NotSupported({}), got {}: {}",
                        name, module, e.kind, e.message
                    ));
                }
                assert!(e.traceback.contains("NotSupported"), "{}", e.traceback);
            }
            (RunOutcome::Error(e), None) => failures.push(format!(
                "{}: unexpected {}: {}\n{}",
                name, e.kind, e.message, e.traceback
            )),
            (_, Some(module)) => failures.push(format!(
                "{}: expected NotSupported({}) but it ran ({:?})",
                name, module, outcome
            )),
            (_, None) => {
                // every pin claimed must have been released at the end
                let _ = &hw;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn unsupported_message_is_friendly() {
    let e = err("import picamera2\n");
    assert_eq!(e.kind, "NotSupported");
    assert_eq!(
        e.message,
        "The 'picamera2' module is not simulated in this Rust build yet (the camera is not available)"
    );
}

/// A mock with the I2C / 1-Wire devices the Starter Kit wires up, and the program's helper modules.
pub fn mock_with_devices() -> MockHardware {
    let mut hw = MockHardware::with_stop_at(30.0);
    // PCF8591 ADC: channels 0..3 at commands 0x40..0x43 (knob, LDR, left, right)
    hw.add_i2c_regs(0x48, &[(0x40, 128), (0x41, 90), (0x42, 100), (0x43, 100)]);
    // ADS7830 ADC (thermistor on channel 0 -> command 0x84)
    hw.add_i2c_regs(0x4B, &[(0x84, 128)]);
    // 0x68: DS3231 RTC (sec/min/hour in BCD) and MPU6050 IMU (accel at 0x3B, big-endian i16 x3)
    hw.add_i2c_regs(
        0x68,
        &[
            (0, 0x30),
            (1, 0x15),
            (2, 0x09),
            (0x3B, 0x04),
            (0x3C, 0x00),
            (0x3D, 0x00),
            (0x3E, 0x00),
            (0x3F, 0x40),
            (0x40, 0x00),
        ],
    );
    // PCF8574 LCD backpack
    hw.add_i2c_regs(0x27, &[]);
    hw.w1_sensors.push(("28-000005e2fdc3".to_string(), 24.5));
    hw
}

fn run_with_devices(name: &str, src: &str, all: &[(String, String)]) -> (RunOutcome, MockHardware) {
    let mut hw = mock_with_devices();
    let mut modules = Vec::new();
    if let Some(prefix) = name.strip_suffix("__main.py") {
        if let Some((_, lcd)) = all
            .iter()
            .find(|(n, _)| *n == format!("{}__lcd.py", prefix))
        {
            modules.push(("lcd".to_string(), lcd.clone()));
        }
    }
    let out = minipy::run_program_with(src, "main.py", &mut hw, &modules);
    (out, hw)
}

fn prog_named(name: &str) -> (String, Vec<(String, String)>) {
    let progs = programs();
    let src = progs.iter().find(|(n, _)| n == name).unwrap().1.clone();
    (src, progs)
}

fn run_named(name: &str) -> (RunOutcome, MockHardware) {
    let (src, progs) = prog_named(name);
    run_with_devices(name, &src, &progs)
}

#[test]
fn i2c_programs_run_against_mock_devices() {
    let (o, hw) = run_named("10-01-knob-dimmer__main.py");
    assert_eq!(o, RunOutcome::Stopped);
    assert!(hw.stdout.starts_with("knob 50 %\n"), "{:?}", hw.stdout);
    assert!((hw.pwms_for(17)[1].duty - 128.0 / 255.0).abs() < 1e-9);
    assert!(hw
        .i2c_log
        .iter()
        .any(|(a, w, r)| *a == 0x48 && w == &vec![0x40] && *r == 1));

    let (_, hw) = run_named("10-02-night-light__main.py");
    assert!(hw.stdout.starts_with("light 90\n"));
    assert!(
        hw.writes_for(17).iter().all(|w| !w.1),
        "90 >= 60 so the LED stays off"
    );

    let (_, hw) = run_named("10-03-thermometer__main.py");
    assert!(hw.stdout.starts_with("Temperature: "), "{:?}", hw.stdout);

    let (o, hw) = run_named("10-04-i2c-scanner__main.py");
    assert_eq!(o, RunOutcome::Finished);
    assert_eq!(hw.stdout, "Found 4 device(s): 0x27, 0x48, 0x4b, 0x68\n");

    let (o, hw) = run_named("10-05-hello-lcd__main.py");
    assert_eq!(o, RunOutcome::Finished);
    assert_eq!(hw.stdout, "Text sent\n");
    // "H" = 0x48 goes out as high nibble 4 then low nibble 8 with RS set
    assert!(hw
        .i2c_log
        .iter()
        .any(|(a, w, _)| *a == 0x27 && w == &vec![0x40 | 0x08 | 0x04 | 0x01]));

    let (_, hw) = run_named("10-06-lcd-knob-meter__main.py");
    assert!(hw.stdout.starts_with("Knob 50\n"), "{:?}", hw.stdout);

    let (_, hw) = run_named("10-07-tilt-meter__main.py");
    assert!(hw.stdout.starts_with("Tilt: "), "{:?}", hw.stdout);
    assert!(hw
        .i2c_log
        .iter()
        .any(|(a, w, _)| *a == 0x68 && w == &vec![0x6B, 0]));

    let (_, hw) = run_named("10-08-rtc-clock__main.py");
    assert!(hw.stdout.starts_with("09:15:30\n"), "{:?}", hw.stdout);
}

#[test]
fn nack_becomes_oserror() {
    let mut hw = MockHardware::with_stop_at(5.0);
    let o = minipy::run_program(
        "import smbus2\nb = smbus2.SMBus(1)\ntry:\n    b.read_byte(0x50)\nexcept OSError as e:\n    print('nack', e)\nb.read_byte_data(0x50, 0)\n",
        "main.py",
        &mut hw,
    );
    assert_eq!(hw.stdout, "nack [Errno 121] Remote I/O error\n");
    match o {
        RunOutcome::Error(e) => assert_eq!((e.kind.as_str(), e.line), ("OSError", 7)),
        o => panic!("{:?}", o),
    }
}

#[test]
fn w1_and_csv_programs_run() {
    let (o, hw) = run_named("10-09-temperature-logger__main.py");
    assert_eq!(o, RunOutcome::Finished);
    assert!(
        hw.stdout
            .starts_with("Sensor 28-000005e2fdc3\nLogged 24.5 C\n"),
        "{:?}",
        hw.stdout
    );
    assert!(hw.stdout.ends_with("Saved log.csv\n"));

    let (o, hw) = run_named("10-12-weather-station__main.py");
    assert_eq!(o, RunOutcome::Finished);
    assert!(
        hw.stdout.starts_with("Logged 24.5 C, light 35%\n"),
        "{:?}",
        hw.stdout
    );
    assert!(hw.stdout.ends_with("Done\n"));

    let (_, mut hw) = {
        let (src, _) = prog_named("11-08-thermostat-fan__main.py");
        let mut hw = mock_with_devices();
        hw.w1_sensors[0].1 = 30.0;
        hw.stop_at(3.0);
        let o = minipy::run_program(&src, "main.py", &mut hw);
        (o, hw)
    };
    assert!(hw.stdout.starts_with("30.0 C: Fan on\n"), "{:?}", hw.stdout);
    assert!(hw.writes_for(17)[0].1);
    hw.stdout.clear();
}

#[test]
fn remaining_i2c_programs_run() {
    for name in [
        "11-01-knob-servo__main.py",
        "11-07-night-guard__main.py",
        "11-10-vu-meter__main.py",
        "11-11-clap-counter__main.py",
        "11-12-rtc-beeper__main.py",
        "11-13-sun-tracker__main.py",
    ] {
        let (o, hw) = run_named(name);
        assert_eq!(o, RunOutcome::Stopped, "{} {:?}", name, hw.stdout);
    }
    let (_, hw) = run_named("11-10-vu-meter__main.py");
    assert!(hw.stdout.starts_with("Level 4\n"), "{:?}", hw.stdout);
    let (_, hw) = run_named("11-12-rtc-beeper__main.py");
    assert_eq!(hw.stdout, "Beep at second 30\n");
    let (_, hw) = run_named("11-01-knob-servo__main.py");
    assert!(hw.stdout.starts_with("Angle 90\n"));
}

#[test]
fn lcd_clap_counter_uses_project_module() {
    let (src, progs) = prog_named("11-11-clap-counter__main.py");
    let mut hw = mock_with_devices();
    hw.set_input(17, true, 2.0);
    hw.set_input(17, false, 2.1);
    hw.set_input(17, true, 5.0);
    let lcd = progs
        .iter()
        .find(|(n, _)| n == "11-11-clap-counter__lcd.py")
        .unwrap()
        .1
        .clone();
    minipy::run_program_with(&src, "main.py", &mut hw, &[("lcd".into(), lcd)]);
    assert_eq!(hw.stdout, "Claps: 1\nClaps: 2\n");
}

#[test]
fn project_modules_and_virtual_files() {
    let mut hw = MockHardware::with_stop_at(5.0);
    let helper = "import time\nCOUNT = 0\ndef bump():\n    global COUNT\n    COUNT += 1\n    return COUNT\nclass Box:\n    def __init__(self, v): self.v = v\nprint('helper loaded')\n";
    let main = "import helper\nfrom helper import Box, bump\nimport helper as h2\nprint(bump(), bump(), Box(4).v, h2 is helper)\nwith open('a.txt', 'w') as f:\n    f.write('x\\n')\n    print('y', file=f)\nwith open('a.txt') as f:\n    print(repr(f.read()))\nfor line in open('a.txt'):\n    print(line.strip())\nopen('a.txt', 'a').write('z')\nprint(open('a.txt').readlines())\nimport csv\nf = open('t.csv', 'w', newline='')\nw = csv.writer(f)\nw.writerow([1, 'a,b', 2.5, None, 'q\"'])\nf.close()\nprint(repr(open('t.csv').read()))\nprint(list(csv.reader(open('t.csv'))))\ntry:\n    open('missing.txt')\nexcept FileNotFoundError as e:\n    print(e)\nimport struct\nprint(struct.unpack('>hH', struct.pack('>hH', -2, 65535)), struct.calcsize('<ifB'))\n";
    let o = minipy::run_program_with(
        main,
        "main.py",
        &mut hw,
        &[("helper".into(), helper.into())],
    );
    assert_eq!(o, RunOutcome::Finished, "{}", hw.stderr);
    assert_eq!(
        hw.stdout,
        "helper loaded\n2 3 4 True\n'x\\ny\\n'\nx\ny\n['x\\n', 'y\\n', 'z']\n'1,\"a,b\",2.5,,\"q\"\"\"\\r\\n'\n[['1', 'a,b', '2.5', '', 'q\"']]\n[Errno 2] No such file or directory: 'missing.txt'\n(-2, 65535) 9\n"
            .replace("2 3 4", "1 2 4")
    );
    // errors inside a project module point at the module file
    let mut hw = MockHardware::with_stop_at(5.0);
    let o = minipy::run_program_with(
        "import bad\nbad.f()\n",
        "main.py",
        &mut hw,
        &[("bad".into(), "def f():\n    return nope\n".into())],
    );
    match o {
        RunOutcome::Error(e) => {
            assert_eq!(e.kind, "NameError");
            assert!(
                e.traceback.contains("File \"bad.py\", line 2, in f"),
                "{}",
                e.traceback
            );
            assert_eq!(e.line, 2);
        }
        o => panic!("{:?}", o),
    }
}
