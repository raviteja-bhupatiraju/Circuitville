mod common;
use common::*;
use minipy::mock::MockHardware;
use minipy::{run_program, RunOutcome};

fn prog(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/programs/{}",
        env!("CARGO_MANIFEST_DIR"),
        name
    ))
    .unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.02
}

#[test]
fn blink_toggles_once_per_second() {
    let (o, hw) = run_for(&prog("01-01-blink__main.py"), 10.5);
    assert_eq!(o, RunOutcome::Stopped);
    let w = hw.writes_for(17);
    assert!(w.len() >= 10, "{:?}", w);
    for (i, (t, level)) in w.iter().enumerate() {
        assert!(close(*t, i as f64), "write {} at {}", i, t);
        assert_eq!(*level, i % 2 == 0);
    }
    // pins are released at the end
    assert!(hw.closed.contains(&17));
}

#[test]
fn sos_pattern() {
    let (_, hw) = run_for(&prog("01-03-sos__main.py"), 5.0);
    let w = hw.writes_for(17);
    // S = three 0.2 s flashes with 0.2 s gaps, then O = three 0.6 s flashes
    let ons: Vec<f64> = w.iter().filter(|x| x.1).map(|x| x.0).collect();
    let offs: Vec<f64> = w.iter().filter(|x| !x.1).map(|x| x.0).collect();
    let expect_on = [0.0, 0.4, 0.8, 1.2, 2.0, 2.8];
    for (i, e) in expect_on.iter().enumerate() {
        assert!(close(ons[i], *e), "on {} = {} want {}", i, ons[i], e);
    }
    let expect_off = [0.2, 0.6, 1.0, 1.8, 2.6, 3.4];
    // the first off for every flash (initial setup is not a write)
    for (i, e) in expect_off.iter().enumerate() {
        assert!(close(offs[i], *e), "off {} = {} want {}", i, offs[i], e);
    }
}

#[test]
fn sos_prints_after_each_word() {
    let (_, hw) = run_for(&prog("01-03-sos__main.py"), 12.0);
    assert!(hw.stdout.starts_with("SOS\nSOS\n"), "{:?}", hw.stdout);
}

#[test]
fn button_led_follows_scripted_press() {
    let mut hw = MockHardware::with_stop_at(5.0);
    hw.set_input(2, false, 1.0); // press (pull-up: pressed = low)
    hw.set_input(2, true, 2.5); // release
    let o = run_program(&prog("02-01-button-led__main.py"), "main.py", &mut hw);
    assert_eq!(o, RunOutcome::Stopped);
    let w = hw.writes_for(17);
    assert_eq!(w.len(), 2, "{:?}", w);
    assert!(w[0].1 && close(w[0].0, 1.0));
    assert!(!w[1].1 && close(w[1].0, 2.5));
}

#[test]
fn press_counter_prints_and_blinks() {
    let mut hw = MockHardware::with_stop_at(6.0);
    for (i, t) in [1.0, 2.0, 3.0].iter().enumerate() {
        let _ = i;
        hw.set_input(2, false, *t);
        hw.set_input(2, true, *t + 0.3);
    }
    run_program(&prog("02-04-press-counter__main.py"), "main.py", &mut hw);
    assert_eq!(
        hw.stdout,
        "Pressed 1 times\nPressed 2 times\nPressed 3 times\n"
    );
    // each press: LED on for 0.1 s
    let w = hw.writes_for(17);
    assert_eq!(w.len(), 6, "{:?}", w);
    assert!(close(w[1].0 - w[0].0, 0.1));
}

#[test]
fn heartbeat_blinks_in_background_while_main_prints() {
    let (_, hw) = run_for(&prog("01-05-heartbeat__main.py"), 4.5);
    assert!(hw
        .stdout
        .starts_with("Main program is free to work: tick 1\n"));
    assert!(hw.stdout.contains("tick 3"));
    let w = hw.writes_for(17);
    // on at 0, off at 0.1, on at 1.0, off at 1.1 ...
    assert!(close(w[0].0, 0.0) && w[0].1);
    assert!(close(w[1].0, 0.1) && !w[1].1);
    assert!(close(w[2].0, 1.0) && w[2].1);
    assert!(close(w[3].0, 1.1) && !w[3].1);
}

#[test]
fn rpigpio_blink_and_cleanup() {
    let (_, hw) = run_for(&prog("01-04-blink-rpigpio__main.py"), 3.5);
    let w = hw.writes_for(17);
    assert!(w.len() >= 3);
    assert!(hw.closed.contains(&17));
}

#[test]
fn rpigpio_switch_lamp_follows_input() {
    let mut hw = MockHardware::with_stop_at(3.0);
    hw.set_input(2, false, 1.0);
    hw.set_input(2, true, 2.0);
    run_program(&prog("02-03-switch-lamp__main.py"), "main.py", &mut hw);
    let w = hw.writes_for(17);
    let highs: Vec<f64> = w.iter().filter(|x| x.1).map(|x| x.0).collect();
    assert!(
        !highs.is_empty() && highs[0] >= 0.99 && highs[0] < 1.1,
        "{:?}",
        w
    );
    assert!(!w.last().unwrap().1);
}

#[test]
fn wait_for_press_crossing() {
    let mut hw = MockHardware::with_stop_at(10.0);
    hw.set_input(2, false, 2.0);
    hw.set_input(2, true, 2.2);
    run_program(&prog("05-02-crossing__main.py"), "main.py", &mut hw);
    assert!(
        hw.stdout.starts_with("Pedestrian waiting\nPlease cross\n"),
        "{:?}",
        hw.stdout
    );
    let red = hw.writes_for(17);
    assert!(red[0].1 && close(red[0].0, 2.0 + 1.0 + 1.5));
}

#[test]
fn breathing_led_uses_pwm() {
    let (_, hw) = run_for(&prog("03-01-breathing-led__main.py"), 4.0);
    let p = hw.pwms_for(17);
    assert!(p.len() > 50);
    let max = p.iter().map(|c| c.duty).fold(0.0, f64::max);
    assert!(max > 0.95);
    assert!(p.iter().all(|c| c.freq == 100.0 && !c.hw));
}

#[test]
fn rgb_rainbow_pwm_on_three_pins() {
    let (_, hw) = run_for(&prog("03-04-rainbow__main.py"), 2.0);
    for pin in [17u8, 27, 22] {
        assert!(!hw.pwms_for(pin).is_empty());
    }
}

#[test]
fn servo_sweep_pulse_widths() {
    let (_, hw) = run_for(&prog("07-04-servo-sweep__main.py"), 3.5);
    let p = hw.pwms_for(17);
    // initial mid, then min (0.5 ms), mid (1.5 ms), max (2.5 ms): duty = pulse * 50
    let duties: Vec<f64> = p.iter().map(|c| c.duty).collect();
    assert!(
        close(duties[0], 0.075) || (duties[0] - 0.075).abs() < 1e-9,
        "{:?}",
        duties
    );
    assert!((duties[1] - 0.025).abs() < 1e-9, "{:?}", duties);
    assert!((duties[2] - 0.075).abs() < 1e-9);
    assert!((duties[3] - 0.125).abs() < 1e-9);
    assert!(p.iter().all(|c| (c.freq - 50.0).abs() < 1e-9));
}

#[test]
fn tonal_buzzer_scale() {
    let (o, hw) = run_for(&prog("04-03-scale__main.py"), 10.0);
    assert_eq!(o, RunOutcome::Finished);
    let p = hw.pwms_for(17);
    assert_eq!(p.len(), 8);
    assert!((p[0].freq - 261.6256).abs() < 0.01);
    assert!((p[0].duty - 0.5).abs() < 1e-9);
    assert!((p[7].freq - 523.2511).abs() < 0.01);
    assert!(hw.stdout.starts_with("playing C4\n"));
}

#[test]
fn siren_range_check_with_two_octaves() {
    let (o, _) = run_for(&prog("04-05-siren__main.py"), 3.0);
    assert_eq!(o, RunOutcome::Stopped);
}

#[test]
fn tonal_out_of_range_is_an_error_with_default_octave() {
    let e = err("from gpiozero import TonalBuzzer\nfrom gpiozero.tones import Tone\nb = TonalBuzzer(17)\nb.play(Tone('G3'))\n");
    assert_eq!(e.kind, "ValueError");
}

#[test]
fn dice_with_button() {
    let mut hw = MockHardware::with_stop_at(10.0);
    hw.set_input(2, false, 1.0);
    hw.set_input(2, true, 1.2);
    run_program(&prog("08-04-dice__main.py"), "main.py", &mut hw);
    assert!(hw.stdout.starts_with("Rolled "), "{:?}", hw.stdout);
}

#[test]
fn reaction_timer_measures_simulated_time() {
    let mut hw = MockHardware::with_stop_at(20.0);
    hw.set_input(2, false, 8.0);
    hw.set_input(2, true, 8.1);
    run_program(&prog("09-01-reaction-timer__main.py"), "main.py", &mut hw);
    assert!(
        hw.stdout.contains("Get ready...\nReaction time: "),
        "{:?}",
        hw.stdout
    );
    assert!(hw.stdout.contains(" ms"));
}

#[test]
fn distance_sensor_uses_hardware() {
    let mut hw = MockHardware::with_stop_at(2.0);
    hw.distances.insert((23, 24), 0.1);
    run_program(&prog("10-10-distance-meter__main.py"), "main.py", &mut hw);
    assert!(hw.stdout.starts_with("10 cm\n"), "{:?}", hw.stdout);
    assert!(hw.writes_for(17).iter().any(|w| w.1));
}

#[test]
fn distance_none_gives_max_distance() {
    let (_, hw) = run_for(&prog("10-10-distance-meter__main.py"), 1.0);
    assert!(hw.stdout.starts_with("200 cm\n"), "{:?}", hw.stdout);
}

#[test]
fn rotary_encoder_counts() {
    let mut hw = MockHardware::with_stop_at(3.0);
    // clockwise quadrature step: A falls then B falls, A rises then B rises
    hw.set_input(17, false, 1.0);
    hw.set_input(27, false, 1.01);
    hw.set_input(17, true, 1.02);
    hw.set_input(27, true, 1.03);
    run_program(&prog("12-03-rotary-counter__main.py"), "main.py", &mut hw);
    assert!(
        hw.stdout.contains("Count 1") || hw.stdout.contains("Count -1"),
        "{:?}",
        hw.stdout
    );
}

#[test]
fn combination_lock() {
    let mut hw = MockHardware::with_stop_at(12.0);
    for (i, pin) in [2u8, 3, 4].iter().enumerate() {
        let t = 1.0 + i as f64;
        hw.set_input(*pin, false, t);
        hw.set_input(*pin, true, t + 0.2);
    }
    run_program(&prog("09-03-combination-lock__main.py"), "main.py", &mut hw);
    assert!(
        hw.stdout.contains("Entered [1, 2, 3]\nUNLOCKED\n"),
        "{:?}",
        hw.stdout
    );
}

#[test]
fn keypad_reads_a_key() {
    let mut hw = MockHardware::with_stop_at(3.0);
    // row 5 drives high; when it does, column 12 reads high (key "1")
    // emulate with a script: hold column 12 high from t=1
    hw.set_input(12, true, 1.0);
    run_program(&prog("12-01-keypad-reader__main.py"), "main.py", &mut hw);
    assert!(hw.stdout.contains("Key"), "{:?}", hw.stdout);
}

#[test]
fn pin_in_use_error() {
    let e = err("from gpiozero import LED\na = LED(17)\nb = LED(17)\n");
    assert_eq!(e.kind, "GPIOPinInUse");
    assert!(
        e.message.starts_with("pin GPIO17 is already in use by"),
        "{}",
        e.message
    );
    assert_eq!(e.line, 3);
    // close() frees it
    assert_eq!(
        out("from gpiozero import LED\na = LED(17)\na.close()\nb = LED(17)\nprint('ok')\n"),
        "ok\n"
    );
}

#[test]
fn invalid_pin() {
    let e = err("from gpiozero import LED\nLED(99)\n");
    assert_eq!(e.kind, "PinInvalidPin");
}

#[test]
fn attribute_error_message_and_hint() {
    let e = err("from gpiozero import LED\nled = LED(17)\nled.onn()\n");
    assert_eq!(e.kind, "AttributeError");
    assert_eq!(e.message, "'LED' object has no attribute 'onn'");
    assert!(
        e.traceback.contains("Did you mean: 'on'?"),
        "{}",
        e.traceback
    );
    assert!(e.traceback.starts_with(
        "Traceback (most recent call last):\n  File \"main.py\", line 3, in <module>\n"
    ));
}

#[test]
fn rpigpio_errors() {
    let e = err("import RPi.GPIO as GPIO\nGPIO.setmode(GPIO.BCM)\nGPIO.output(17, 1)\n");
    assert_eq!(e.kind, "RuntimeError");
    assert_eq!(
        e.message,
        "The GPIO channel has not been set up as an OUTPUT"
    );
    let e = err("import RPi.GPIO as GPIO\nGPIO.setup(17, GPIO.OUT)\n");
    assert_eq!(e.kind, "RuntimeError");
    assert!(e.message.starts_with("Please set pin numbering mode"));
}

#[test]
fn rpigpio_board_mode_and_pwm() {
    let (o, hw) = run(
        "import RPi.GPIO as GPIO\nimport time\nGPIO.setmode(GPIO.BOARD)\nGPIO.setup(11, GPIO.OUT)\np = GPIO.PWM(11, 50)\np.start(25)\np.ChangeDutyCycle(75)\np.stop()\nGPIO.cleanup()\n",
    );
    assert_eq!(o, RunOutcome::Finished);
    let p = hw.pwms_for(17);
    assert_eq!(p.len(), 2);
    assert!((p[0].duty - 0.25).abs() < 1e-9 && (p[1].duty - 0.75).abs() < 1e-9);
    assert!((p[0].freq - 50.0).abs() < 1e-9);
    assert!(hw.closed.contains(&17));
}

#[test]
fn rpigpio_event_detect_callback() {
    let mut hw = MockHardware::with_stop_at(4.0);
    hw.set_input(2, false, 1.0);
    let src = "import RPi.GPIO as GPIO\nimport time\nGPIO.setmode(GPIO.BCM)\nGPIO.setup(2, GPIO.IN, pull_up_down=GPIO.PUD_UP)\ndef cb(ch):\n    print('edge on', ch)\nGPIO.add_event_detect(2, GPIO.FALLING, callback=cb, bouncetime=50)\nwhile True:\n    time.sleep(0.1)\n";
    run_program(src, "main.py", &mut hw);
    assert_eq!(hw.stdout, "edge on 2\n");
}

#[test]
fn pause_keeps_servicing_and_stops() {
    let (o, _) = run_for("from signal import pause\npause()\n", 2.0);
    assert_eq!(o, RunOutcome::Stopped);
}

#[test]
fn main_finishing_without_callbacks_is_finished() {
    let (o, hw) = run("from gpiozero import LED\nled = LED(17)\nled.on()\nprint('done')\n");
    assert_eq!(o, RunOutcome::Finished);
    assert_eq!(hw.stdout, "done\n");
    assert!(hw.closed.contains(&17));
}

#[test]
fn callbacks_keep_the_program_alive() {
    let (o, _) = run_for(
        "from gpiozero import Button\nb = Button(2)\nb.when_pressed = lambda: print('x')\n",
        3.0,
    );
    assert_eq!(o, RunOutcome::Stopped);
}

#[test]
fn background_blink_keeps_the_program_alive_until_done() {
    let (o, hw) = run_for(
        "from gpiozero import LED\nled = LED(17)\nled.blink(0.1, 0.1, n=3)\n",
        30.0,
    );
    assert_eq!(o, RunOutcome::Finished);
    assert_eq!(hw.writes_for(17).len(), 6);
    let (o, _) = run_for(
        "from gpiozero import LED\nled = LED(17)\nled.blink()\n",
        5.0,
    );
    assert_eq!(o, RunOutcome::Stopped);
}

#[test]
fn when_held() {
    let mut hw = MockHardware::with_stop_at(6.0);
    hw.set_input(2, false, 1.0);
    hw.set_input(2, true, 4.0);
    let src = "from gpiozero import Button\nb = Button(2, hold_time=2)\nb.when_held = lambda: print('held')\nb.when_released = lambda: print('released')\nfrom signal import pause\npause()\n";
    run_program(src, "main.py", &mut hw);
    assert_eq!(hw.stdout, "held\nreleased\n");
}

#[test]
fn robot_motor_and_board() {
    let (o, hw) = run(
        "from gpiozero import Motor, Robot, LEDBoard\nm = Motor(4, 14)\nm.forward(0.5)\nm.backward()\nm.stop()\nr = Robot(left=(5, 6), right=(7, 8))\nr.forward()\nr.left()\nb = LEDBoard(20, 21, pwm=True)\nb.value = (0.5, 1)\nb.off()\nprint(b.value)\n",
    );
    assert_eq!(o, RunOutcome::Finished);
    assert_eq!(hw.stdout, "(0.0, 0.0)\n");
    assert!((hw.pwms_for(4)[0].duty - 0.5).abs() < 1e-9);
}

#[test]
fn stop_unwinds_busy_loop() {
    let (o, _) = run_for("while True:\n    pass\n", 0.5);
    assert_eq!(o, RunOutcome::Stopped);
    let (o, _) = run_for("x = 0\nwhile True:\n    x += 1\n", 0.5);
    assert_eq!(o, RunOutcome::Stopped);
}

#[test]
fn keyboard_interrupt_is_catchable_on_stop() {
    let (o, hw) = run_for(
        "import time\ntry:\n    while True:\n        time.sleep(0.1)\nexcept KeyboardInterrupt:\n    print('bye')\nfinally:\n    print('cleanup')\n",
        1.0,
    );
    assert_eq!(o, RunOutcome::Stopped);
    assert_eq!(hw.stdout, "bye\ncleanup\n");
}

#[test]
fn sigint_handler_runs_on_stop() {
    let (_, hw) = run_for(
        "import signal, sys\ndef handler(sig, frame):\n    print('stopping')\n    sys.exit(0)\nsignal.signal(signal.SIGINT, handler)\nsignal.pause()\n",
        1.0,
    );
    assert_eq!(hw.stdout, "stopping\n");
}

#[test]
fn tilt_alarm_blinks_and_beeps_then_calms() {
    let mut hw = MockHardware::with_stop_at(5.0);
    hw.set_input(2, false, 1.0);
    hw.set_input(2, true, 2.0);
    run_program(&prog("06-05-tilt-alarm__main.py"), "main.py", &mut hw);
    assert_eq!(hw.stdout, "Tilted!\n");
    let led = hw.writes_for(17);
    let buzz = hw.writes_for(27);
    assert!(led.len() >= 10 && buzz.len() >= 10, "{:?}", led);
    // 0.1 s on / 0.1 s off while tilted
    assert!(close(led[1].0 - led[0].0, 0.1) && close(led[2].0 - led[1].0, 0.1));
    // once released everything is off and stays quiet
    assert!(!led.last().unwrap().1 && !buzz.last().unwrap().1);
    assert!(led.last().unwrap().0 < 2.1);
}

#[test]
fn blocking_blink_takes_its_time() {
    let (o, hw) = run(
        "import time\nfrom gpiozero import LED\nled = LED(17)\nled.blink(0.1, 0.2, n=3, background=False)\nprint(round(time.monotonic(), 1))\n",
    );
    assert_eq!(o, RunOutcome::Finished);
    assert_eq!(hw.stdout, "0.9\n");
    assert_eq!(hw.writes_for(17).len(), 6);
}

#[test]
fn motion_sensor_waits() {
    let mut hw = MockHardware::with_stop_at(10.0);
    hw.set_input(4, true, 2.0);
    hw.set_input(4, false, 3.0);
    run_program(
        "from gpiozero import MotionSensor\nimport time\np = MotionSensor(4)\np.wait_for_motion()\nprint('motion', round(time.monotonic()))\np.wait_for_no_motion()\nprint('quiet', round(time.monotonic()))\nprint(p.wait_for_motion(timeout=1))\n",
        "main.py",
        &mut hw,
    );
    assert_eq!(hw.stdout, "motion 2\nquiet 3\nFalse\n");
}

#[test]
fn unsupported_constructs_are_graceful() {
    for (src, needle) in [
        ("@staticmethod\ndef f(): pass\n", "Decorators"),
        ("def g():\n    yield 1\n", "yield"),
        ("import threading\n", "threading"),
        ("from gpiozero import CPUTemperature\n", "CPUTemperature"),
        ("import gpiozero.pins.mock\n", "gpiozero.pins.mock"),
        ("import os\n", "'os'"),
    ] {
        let e = err(src);
        assert_eq!(e.kind, "NotSupported", "{}", src);
        assert!(e.message.contains(needle), "{}: {}", src, e.message);
    }
}

/// Drive `n` detents on (clk=17, dt=27); clockwise = 11 -> 01 -> 00 -> 10 -> 11, 4 ms per state.
fn spin(hw: &mut MockHardware, start: f64, n: usize, cw: bool) -> f64 {
    let seq_cw = [(false, true), (false, false), (true, false), (true, true)];
    let seq_ccw = [(true, false), (false, false), (false, true), (true, true)];
    let seq = if cw { seq_cw } else { seq_ccw };
    let mut t = start;
    for _ in 0..n {
        for (clk, dt) in seq {
            t += 0.004;
            hw.set_input(17, clk, t);
            hw.set_input(27, dt, t);
        }
        t += 0.05;
    }
    t
}

#[test]
fn rotary_encoder_clockwise_is_positive_and_no_detent_is_lost() {
    let mut hw = MockHardware::with_stop_at(5.0);
    let t = spin(&mut hw, 1.0, 3, true);
    let t = spin(&mut hw, t, 2, false);
    hw.set_input(22, false, t + 0.2);
    hw.set_input(22, true, t + 0.4);
    run_program(&prog("12-03-rotary-counter__main.py"), "main.py", &mut hw);
    assert_eq!(
        hw.stdout,
        "Turn the knob\nCount 1\nCount 2\nCount 3\nCount 2\nCount 1\nReset\n"
    );
}

#[test]
fn rotary_encoder_steps_assignment_and_value() {
    let mut hw = MockHardware::with_stop_at(4.0);
    spin(&mut hw, 1.0, 2, true);
    run_program(
        "from gpiozero import RotaryEncoder\nimport time\ne = RotaryEncoder(17, 27, max_steps=10)\ntime.sleep(3)\nprint(e.steps, e.value)\ne.steps = 0\nprint(e.steps)\n",
        "main.py",
        &mut hw,
    );
    assert_eq!(hw.stdout, "2 0.2\n0\n");
}
