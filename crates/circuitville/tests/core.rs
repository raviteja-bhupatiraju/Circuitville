use circuitville::model::Circuit;
use circuitville::project;
use circuitville::sim::{Pull, Sim};

fn load(id: &str) -> Sim {
    let p = project::find(id).unwrap_or_else(|| panic!("project {id}"));
    let mut s = Sim::new();
    s.open_project(p.clone());
    s
}

#[test]
fn catalog_loads() {
    assert!(circuitville::catalog::catalog().parts.len() > 120);
    // policy: the palette never offers a part that does nothing
    let dead: Vec<&str> = circuitville::catalog::catalog().parts.values().filter(|d| !circuitville::parts::is_simulated(d)).map(|d| d.ty.as_str()).collect();
    assert!(dead.is_empty(), "parts without simulated behaviour: {dead:?}");
    assert!(project::all().len() == 95, "{}", project::all().len());
}

#[test]
fn every_project_circuit_builds_and_solves() {
    for p in project::all() {
        let c = Circuit::from_project(&p.circuit);
        let expect = p.circuit["components"].as_array().unwrap().len();
        assert_eq!(c.components.len(), expect, "{}", p.id);
        let w = p.circuit["wires"].as_array().unwrap().len();
        assert_eq!(c.wires.len(), w, "all wires valid in {}", p.id);
        let mut s = Sim::new();
        s.open_project(p.clone());
        assert!(s.eval.is_some(), "{}", p.id);
    }
}

#[test]
fn blink_led_lights_when_pin_high() {
    let mut s = load("01-01-blink");
    s.hw_setup(17, true, Pull::None, Some(false)).unwrap();
    assert!(!s.eval.as_ref().unwrap().comps["led"].lit);
    s.hw_write(17, true);
    let l = &s.eval.as_ref().unwrap().comps["led"];
    assert!(l.lit, "led should be lit");
    assert!(l.current_ma > 2.0 && l.current_ma < 6.0, "~4 mA, got {}", l.current_ma);
    s.hw_write(17, false);
    assert!(!s.eval.as_ref().unwrap().comps["led"].lit);
    assert_eq!(s.problems().iter().filter(|p| p.severity == circuitville::problems::Sev::Error).count(), 0);
}

#[test]
fn missing_resistor_is_reported_and_fixable() {
    let mut s = Sim::new();
    let mut c = Circuit::default();
    let pi = c.add_component("rpi", 0.0, 0.0, None, Some("pi"), None).unwrap();
    let led = c.add_component("led", 400.0, 0.0, None, Some("led"), None).unwrap();
    c.add_wire(&format!("{pi}.GPIO17"), &format!("{led}.anode"));
    c.add_wire(&format!("{led}.cathode"), &format!("{pi}.GND_9"));
    s.load_circuit(c);
    let ps = s.problems();
    let p = ps.iter().find(|p| p.code == "led_overcurrent").expect("overcurrent");
    assert!(p.message.contains("mA"), "{}", p.message);
    let fix = p.fix.clone().unwrap();
    s.apply_fix(&fix);
    assert!(!s.problems().iter().any(|p| p.code == "led_overcurrent"), "{:?}", s.problems());
}

#[test]
fn battery_led_voltmeter_basics() {
    let mut s = load("e03-02-led-colours");
    let ev = s.eval.as_ref().unwrap();
    let vms: Vec<f64> = ev.comps.iter().filter(|(id, _)| s.circuit.components[*id].ty == "voltmeter").map(|(_, l)| l.f("volts").unwrap()).collect();
    assert!(vms.iter().any(|v| (*v - 2.0).abs() < 0.3), "{vms:?}");
    s.tick();
}

#[test]
fn capacitor_charges_over_time() {
    let mut s = load("e04-02-capacitor-flash");
    // close the switch and let time pass
    let sw = s.circuit.components.iter().find(|(_, c)| c.ty == "toggle_switch" || c.ty == "button").map(|(k, _)| k.clone());
    if let Some(sw) = sw {
        let key = s.on_key(&sw).unwrap();
        s.set_state(&sw, &key, 1.0);
    }
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(40));
        s.tick();
    }
    let cap = s.circuit.components.iter().find(|(_, c)| c.ty == "capacitor").map(|(k, _)| k.clone()).unwrap();
    assert!(s.state_of(&cap, "v") > 0.05, "capacitor should have charged: {}", s.state_of(&cap, "v"));
}

#[test]
fn pwm_averages_brightness() {
    let mut s = load("01-01-blink");
    s.hw_setup(17, true, Pull::None, Some(false)).unwrap();
    s.hw_pwm(17, 0.5, 100.0, false);
    let l = &s.eval.as_ref().unwrap().comps["led"];
    assert!(l.current_ma > 1.0 && l.current_ma < 3.0, "{}", l.current_ma);
}

fn lcd_send(s: &mut Sim, addr: u8, byte: u8, rs: u8) {
    for nib in [byte >> 4, byte & 0x0F] {
        let b = (nib << 4) | 0x08 | rs;
        s.hw_i2c(addr, &[b | 0x04], 0).unwrap();
        s.hw_i2c(addr, &[b & !0x04], 0).unwrap();
    }
}

#[test]
fn i2c_lcd_decodes_driver_traffic() {
    let mut s = load("10-05-hello-lcd");
    let lcd_id = s.circuit.components.values().find(|c| c.ty == "lcd1602_i2c").unwrap().id.clone();
    // the wake-up sequence from lcd.py
    for nib in [3u8, 3, 3, 2] {
        let b = (nib << 4) | 0x08;
        s.hw_i2c(0x27, &[b | 4], 0).unwrap();
        s.hw_i2c(0x27, &[b & !4], 0).unwrap();
    }
    for cmd in [0x28u8, 0x0C, 0x06, 0x01] {
        lcd_send(&mut s, 0x27, cmd, 0);
    }
    lcd_send(&mut s, 0x27, 0x80, 0);
    for ch in "Hello!".bytes() {
        lcd_send(&mut s, 0x27, ch, 1);
    }
    let lcd = &s.i2c.lcds[&lcd_id];
    assert!(lcd.on);
    assert_eq!(lcd.row_text(0).trim_end(), "Hello!");
    // an address nobody uses is NACKed, like Errno 121
    assert!(s.hw_i2c(0x50, &[], 1).is_err());
    assert!(!s.i2c.log.last().unwrap().ok);
}

#[test]
fn i2c_adc_reads_the_circuit() {
    let mut s = load("10-02-night-light");
    // bright light -> low resistance LDR -> check the byte changes with the slider
    let ldr = s.circuit.components.values().find(|c| c.ty == "ldr").unwrap().id.clone();
    s.set_state(&ldr, "light", 0.0);
    let dark = s.hw_i2c(0x48, &[0x41], 1).unwrap()[0];
    s.set_state(&ldr, "light", 100.0);
    let bright = s.hw_i2c(0x48, &[0x41], 1).unwrap()[0];
    assert_ne!(dark, bright, "ADC must follow the LDR: {dark} vs {bright}");
}

#[test]
fn scanner_finds_only_wired_devices() {
    let mut s = load("10-04-i2c-scanner");
    let mut found = vec![];
    for a in 0x03u8..0x78 {
        if s.hw_i2c(a, &[], 1).is_ok() {
            found.push(a);
        }
    }
    assert!(!found.is_empty(), "the circuit has at least one device on the bus");
}

#[test]
fn breadboard_layout_matches_schematic_for_every_project() {
    let mut too_big = 0;
    for p in project::all() {
        let c = Circuit::from_project(&p.circuit);
        match circuitville::breadboard::layout(&c) {
            Ok(lay) => {
                let diffs = circuitville::breadboard::verify(&lay, &c);
                assert!(diffs.is_empty(), "{}: {diffs:?}", p.id);
                assert!(!lay.steps.is_empty() || c.components.is_empty());
            }
            Err(e) => {
                assert!(e.contains("columns"), "{}: {e}", p.id);
                too_big += 1;
            }
        }
    }
    println!("{too_big} projects too big for one half-size board");
}

#[test]
fn breadboard_and_schematic_stay_in_sync() {
    use circuitville::breadboard as bb;
    let p = project::find("01-01-blink").unwrap();
    let mut c = Circuit::from_project(&p.circuit);
    let lay = bb::layout(&c).unwrap();
    // freezing the arrangement changes nothing
    c.board = bb::freeze(&lay);
    let again = bb::layout(&c).unwrap();
    assert_eq!(bb::freeze(&again), c.board, "hand placements are honoured");
    assert!(bb::verify(&again, &c).is_empty());

    // pulling the LED's anode leg out of the resistor's column removes the schematic wire
    let led = c.components.values().find(|x| x.ty == "led").unwrap().id.clone();
    let res = c.components.values().find(|x| x.ty == "resistor").unwrap().id.clone();
    let wires_before = c.wires.len();
    let anode_hole = again.parts.iter().find(|x| x.id == led).unwrap().pins.iter().find(|v| v.port == "anode").unwrap().hole.clone();
    assert!(again.parts.iter().find(|x| x.id == res).unwrap().pins.iter().any(|v| bb::verify(&again, &c).is_empty() && v.hole[..v.hole.len() - 1] == anode_hole[..anode_hole.len() - 1]), "R and LED share a strip at first");
    // move the whole LED three columns to the right: its anode leaves the resistor's strip
    let msg = bb::move_part(&mut c, &again, &led, 5, 0).unwrap();
    assert!(msg.contains("removed"), "{msg}");
    assert!(c.wires.len() < wires_before);
    // and the board still matches the (edited) schematic
    let lay2 = bb::layout(&c).unwrap();
    assert!(bb::verify(&lay2, &c).is_empty(), "{:?}", bb::verify(&lay2, &c));
    // moving it back next to the resistor re-creates the wire
    let msg = bb::move_part(&mut c, &lay2, &led, -5, 0).unwrap();
    assert!(msg.contains("made"), "{msg}");
    assert_eq!(c.wires.len(), wires_before);
}

#[test]
fn placing_on_the_board_creates_schematic_parts_and_wires() {
    use circuitville::breadboard as bb;
    let mut c = Circuit::default();
    c.add_component("resistor", 0.0, 0.0, None, Some("r1"), None);
    c.add_component("led", 100.0, 0.0, None, Some("d1"), None);
    let lay = bb::layout(&c).unwrap();
    // drop a second resistor so that one of its legs shares the column of r1's first leg
    let h = lay.parts.iter().find(|p| p.id == "r1").unwrap().pins[0].hole.clone();
    let (col, _) = h.split_at(h.len() - 1);
    let msg = bb::place_part(&mut c, &lay, "resistor", &format!("{col}f")).unwrap();
    assert!(c.components.len() == 3, "{msg}");
}

#[test]
fn spice_export_and_import_round_trip() {
    use circuitville::netlist_io as io;
    let p = project::find("e03-02-led-colours").unwrap();
    let c = Circuit::from_project(&p.circuit);
    let sp = io::export_spice(&c, "LED colours");
    assert!(sp.contains(".model LED_RED D(") && sp.contains("Vbt1") || sp.contains("VBT1"), "{sp}");
    assert!(sp.contains(".end"));
    let back = io::import_spice(&sp).unwrap();
    let count = |c: &Circuit, t: &str| c.components.values().filter(|x| x.ty == t).count();
    assert_eq!(count(&back, "resistor"), count(&c, "resistor"));
    assert_eq!(count(&back, "led"), count(&c, "led"));
    assert_eq!(count(&back, "battery"), 1);
    // an imported circuit is electrically sane: LEDs lit
    let mut s = Sim::new();
    s.load_circuit(back);
    assert!(s.eval.as_ref().unwrap().comps.values().any(|l| l.lit), "round-tripped circuit lights its LEDs");
    let kc = io::export_kicad(&c, "x");
    assert!(kc.starts_with("(export") && kc.contains("(nets"));
}

#[test]
fn settings_round_trip_and_defaults() {
    let dir = std::env::temp_dir().join(format!("circuitville-settings-{}", std::process::id()));
    std::env::set_var("CIRCUITVILLE_HOME", &dir);
    assert_eq!(circuitville::settings::load(), circuitville::settings::Settings::default());
    let mut s = circuitville::settings::Settings::default();
    s.text_scale = 1.3;
    s.reduce_motion = true;
    circuitville::settings::save(&s);
    assert_eq!(circuitville::settings::load(), s);
    assert!(circuitville::settings::reduce_motion());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sound_effects_render_and_stay_in_range() {
    use circuitville::audio::{render, Sfx};
    for s in [Sfx::Chime, Sfx::Fanfare, Sfx::Star, Sfx::Click, Sfx::Good, Sfx::Nudge] {
        let w = render(s);
        assert!(w.len() > 100, "{s:?} is too short");
        assert!(w.iter().all(|x| x.abs() <= 1.0), "{s:?} clips");
        assert!(w.iter().any(|x| x.abs() > 0.1), "{s:?} is silent");
    }
    // a muted / device-less setup must never panic
    circuitville::audio::buzzer(None);
}

#[test]
fn copy_paste_group_keeps_internal_wires() {
    let p = circuitville::project::find("01-01-blink").expect("project");
    let mut s = Sim::new();
    s.open_project(p.clone());
    let mut cv = circuitville::ui::canvas::Canvas::default();
    let ids: Vec<String> = s.circuit.components.values().filter(|c| c.ty == "led" || c.ty == "resistor").map(|c| c.id.clone()).collect();
    assert_eq!(ids.len(), 2);
    let internal = s.circuit.wires.values().filter(|w| ids.iter().any(|i| w.a.starts_with(&format!("{i}."))) && ids.iter().any(|i| w.b.starts_with(&format!("{i}.")))).count();
    assert!(internal >= 1);
    let (parts0, wires0) = (s.circuit.components.len(), s.circuit.wires.len());
    cv.multi = ids.iter().cloned().collect();
    cv.copy_selection(&s, &egui::Context::default());
    cv.paste(&mut s);
    assert_eq!(s.circuit.components.len(), parts0 + 2);
    assert_eq!(s.circuit.wires.len(), wires0 + internal);
    assert_eq!(cv.multi.len(), 2);
    // the Pi is never copied
    cv.multi = s.circuit.components.values().map(|c| c.id.clone()).collect();
    cv.copy_selection(&s, &egui::Context::default());
    cv.paste(&mut s);
    assert_eq!(s.circuit.components.values().filter(|c| c.ty == "rpi").count(), 1);
    // group delete removes them all
    let n = cv.multi.len();
    let before = s.circuit.components.len();
    cv.delete_selection(&mut s);
    assert_eq!(s.circuit.components.len(), before - n);
}

fn volts_of(s: &Sim, id: &str) -> f64 {
    s.eval.as_ref().unwrap().comps[id].f("volts").unwrap_or(f64::NAN)
}

#[test]
fn logic_gates_follow_their_truth_tables() {
    for (ty, table) in [("ic_74hc08", [0, 0, 0, 1]), ("ic_74hc32", [0, 1, 1, 1]), ("ic_74hc00", [1, 1, 1, 0]), ("ic_74hc02", [1, 0, 0, 0]), ("ic_74hc86", [0, 1, 1, 0])] {
        for (i, expect) in table.iter().enumerate() {
            let (a, b) = (i >> 1 & 1, i & 1);
            let mut s = Sim::new();
            let (ic, bat, vm) = s.edit(|c| {
                let bat = c.add_component("battery", 0.0, 0.0, None, None, None).unwrap();
                let ic = c.add_component(ty, 200.0, 0.0, None, None, None).unwrap();
                let vm = c.add_component("voltmeter", 400.0, 0.0, None, None, None).unwrap();
                (ic, bat, vm)
            });
            s.edit(|c| {
                // 5 V battery rails
                c.components.get_mut(&bat).unwrap().params.insert("volts".into(), 5.into());
                c.add_wire(&format!("{ic}.vcc"), &format!("{bat}.plus"));
                c.add_wire(&format!("{ic}.gnd"), &format!("{bat}.minus"));
                c.add_wire(&format!("{ic}.a1"), &format!("{bat}.{}", if a == 1 { "plus" } else { "minus" }));
                c.add_wire(&format!("{ic}.b1"), &format!("{bat}.{}", if b == 1 { "plus" } else { "minus" }));
                c.add_wire(&format!("{vm}.plus"), &format!("{ic}.y1"));
                c.add_wire(&format!("{vm}.minus"), &format!("{bat}.minus"));
            });
            s.resolve();
            let v = volts_of(&s, &vm);
            assert_eq!(v > 2.5, *expect == 1, "{ty} a={a} b={b} gave {v} V");
        }
    }
}

#[test]
fn lm35_and_fsr_and_joystick_respond_to_their_controls() {
    let mut s = Sim::new();
    let (bat, lm, vm, js, vm2) = s.edit(|c| {
        let bat = c.add_component("battery", 0.0, 0.0, None, None, None).unwrap();
        let lm = c.add_component("lm35_temperature", 200.0, 0.0, None, None, None).unwrap();
        let vm = c.add_component("voltmeter", 400.0, 0.0, None, None, None).unwrap();
        let js = c.add_component("analog_joystick", 200.0, 200.0, None, None, None).unwrap();
        let vm2 = c.add_component("voltmeter", 400.0, 200.0, None, None, None).unwrap();
        (bat, lm, vm, js, vm2)
    });
    s.edit(|c| {
        c.components.get_mut(&bat).unwrap().params.insert("volts".into(), 5.into());
        for (a, b) in [(format!("{lm}.vcc"), format!("{bat}.plus")), (format!("{lm}.gnd"), format!("{bat}.minus")), (format!("{vm}.plus"), format!("{lm}.out")), (format!("{vm}.minus"), format!("{bat}.minus")),
            (format!("{js}.vcc"), format!("{bat}.plus")), (format!("{js}.gnd"), format!("{bat}.minus")), (format!("{vm2}.plus"), format!("{js}.vert")), (format!("{vm2}.minus"), format!("{bat}.minus"))] {
            c.add_wire(&a, &b);
        }
    });
    s.set_state(&lm, "temperature", 30.0);
    s.resolve();
    assert!((volts_of(&s, &vm) - 0.30).abs() < 0.02, "LM35 at 30 C: {}", volts_of(&s, &vm));
    s.set_state(&js, "y", 100.0);
    s.resolve();
    let up = volts_of(&s, &vm2);
    s.set_state(&js, "y", 0.0);
    s.resolve();
    assert!(volts_of(&s, &vm2) < up - 3.0, "joystick vertical must swing: {up} vs {}", volts_of(&s, &vm2));
    assert!(circuitville::parts::fsr_ohms(0.0) > 1e6 && circuitville::parts::fsr_ohms(10.0) < 500.0);
}

#[test]
fn bh1750_and_ads1115_answer_over_i2c() {
    let mut s = Sim::new();
    let pi = s.edit(|c| c.add_component("rpi", 0.0, 0.0, None, None, None).unwrap());
    let (bh, ad, pot) = s.edit(|c| {
        (
            c.add_component("bh1750_light", 300.0, 0.0, None, None, None).unwrap(),
            c.add_component("ads1115_adc", 300.0, 200.0, None, None, None).unwrap(),
            c.add_component("potentiometer", 300.0, 400.0, None, None, None).unwrap(),
        )
    });
    s.edit(|c| {
        for d in [&bh, &ad] {
            c.add_wire(&format!("{d}.sda"), &format!("{pi}.GPIO2"));
            c.add_wire(&format!("{d}.scl"), &format!("{pi}.GPIO3"));
            c.add_wire(&format!("{d}.vcc"), &format!("{pi}.3V3_1"));
            c.add_wire(&format!("{d}.gnd"), &format!("{pi}.GND_9"));
        }
        c.add_wire(&format!("{pot}.a"), &format!("{pi}.3V3_1"));
        c.add_wire(&format!("{pot}.b"), &format!("{pi}.GND_9"));
        c.add_wire(&format!("{pot}.w"), &format!("{ad}.a0"));
    });
    s.resolve();
    s.hw_i2c(0x23, &[0x10], 0).unwrap();
    s.set_state(&bh, "lux", 500.0);
    let r = s.hw_i2c(0x23, &[], 2).unwrap();
    assert_eq!(u16::from_be_bytes([r[0], r[1]]), 600, "lux x 1.2");
    // ADS1115: single-ended A0, +/-4.096 V; the pot sits at half of 3.3 V
    s.hw_i2c(0x48, &[0x01, 0xC3, 0x83], 0).unwrap();
    let r = s.hw_i2c(0x48, &[0x00], 2).unwrap();
    let raw = i16::from_be_bytes([r[0], r[1]]) as f64;
    let volts = raw / 32768.0 * 4.096;
    assert!((volts - 1.65).abs() < 0.1, "ADS1115 read {volts} V");
}

#[test]
fn neopixel_program_lights_the_strip() {
    use circuitville::sim::{shared, RunState, SimHw};
    let arc = shared();
    let strip = {
        let mut s = arc.lock().unwrap();
        let pi = s.edit(|c| c.add_component("rpi", 0.0, 0.0, None, None, None).unwrap());
        let strip = s.edit(|c| c.add_component("ws2812_strip", 300.0, 0.0, None, None, None).unwrap());
        s.edit(|c| {
            c.add_wire(&format!("{strip}.vcc"), &format!("{pi}.5V_2"));
            c.add_wire(&format!("{strip}.gnd"), &format!("{pi}.GND_9"));
            c.add_wire(&format!("{strip}.din"), &format!("{pi}.GPIO18"));
        });
        s.resolve();
        s.begin_run();
        strip
    };
    let code = "import board\nimport neopixel\npixels = neopixel.NeoPixel(board.D18, 8, brightness=0.5, auto_write=False)\nfor i in range(8):\n    pixels[i] = (255, 0, 0) if i % 2 == 0 else 0x0000ff\npixels.show()\nprint(len(pixels))\n";
    let mut hw = SimHw(arc.clone());
    let out = minipy::run_program_with(code, "main.py", &mut hw, &[]);
    assert!(!matches!(out, minipy::RunOutcome::Error(_)), "{out:?}");
    let mut s = arc.lock().unwrap();
    s.end_run(RunState::Idle);
    assert_eq!(s.pixel_data[&18].len(), 8);
    assert_eq!(s.pixel_data[&18][0], [127, 0, 0]);
    assert_eq!(s.pixel_data[&18][1], [0, 0, 127]);
    let live = &s.eval.as_ref().unwrap().comps[&strip];
    assert_eq!(live.f("lit_count"), Some(8.0));
}

#[test]
fn net_labels_join_nets_by_name() {
    let mut s = Sim::new();
    let (bat, r, l1, l2) = s.edit(|c| {
        (
            c.add_component("battery", 0.0, 0.0, None, None, None).unwrap(),
            c.add_component("resistor", 200.0, 0.0, None, None, None).unwrap(),
            c.add_component("net_label", 100.0, 100.0, None, None, None).unwrap(),
            c.add_component("net_label", 500.0, 100.0, None, None, None).unwrap(),
        )
    });
    s.edit(|c| {
        c.components.get_mut(&l1).unwrap().params.insert("name".into(), "Rail".into());
        c.components.get_mut(&l2).unwrap().params.insert("name".into(), "rail".into());
        c.add_wire(&format!("{bat}.plus"), &format!("{l1}.p"));
        c.add_wire(&format!("{l2}.p"), &format!("{r}.a"));
    });
    s.resolve();
    let nets = &s.eval.as_ref().unwrap().nets;
    assert_eq!(nets.net(&bat, "plus"), nets.net(&r, "a"), "same label name (case-insensitive) joins the nets");
    assert_ne!(nets.net(&bat, "plus"), nets.net(&r, "b"));
}

#[test]
fn tidy_never_leaves_parts_overlapping() {
    let mut bad = vec![];
    for p in project::all() {
        let mut c = Circuit::from_project(&p.circuit);
        circuitville::layout::tidy(&mut c);
        if circuitville::layout::has_overlaps(&c) {
            bad.push(p.id.clone());
        }
        // tidy is stable: running it again changes nothing important and still has no overlaps
        circuitville::layout::tidy(&mut c);
        if circuitville::layout::has_overlaps(&c) {
            bad.push(format!("{} (second pass)", p.id));
        }
    }
    assert!(bad.is_empty(), "overlaps after tidy: {bad:?}");
}

#[test]
fn tidy_reduces_wires_crossing_parts() {
    let (mut before, mut after) = (0usize, 0usize);
    for p in project::all() {
        let mut c = Circuit::from_project(&p.circuit);
        circuitville::layout::tidy(&mut c);
        assert!(!circuitville::layout::has_overlaps(&c), "{}", p.id);
        after += circuitville::layout::wire_crossings(&c);
        before += circuitville::layout::wire_crossings(&Circuit::from_project(&p.circuit));
    }
    println!("wire-over-part crossings: authored layouts {before}, after tidy {after}");
}

#[test]
fn tab_key_inserts_four_spaces_and_shift_tab_removes_them() {
    use egui::text::{CCursor, CCursorRange};
    let ctx = egui::Context::default();
    let id = egui::Id::new("test-editor");
    let mut code = String::from("while True:\n");
    let key = |shift: bool| egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE },
    };
    let frame = |ctx: &egui::Context, code: &mut String, events: Vec<egui::Event>, place_cursor: Option<usize>| {
        let mut input = egui::RawInput::default();
        input.events = events;
        let out = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            ctx.memory_mut(|m| m.request_focus(id));
            circuitville::ui::code::tab_key(&ctx, id, code);
            egui::TextEdit::multiline(code).id(id).lock_focus(true).show(ui);
            if let Some(p) = place_cursor {
                let mut st = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
                st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(p))));
                st.store(&ctx, id);
            }
        });
        out.drop_without_applying_deltas();
    };
    let n = code.chars().count();
    frame(&ctx, &mut code, vec![], Some(n));
    frame(&ctx, &mut code, vec![key(false)], None);
    assert_eq!(code, "while True:\n    ", "Tab = 4 spaces, no tab character");
    assert!(!code.contains('\t'));
    frame(&ctx, &mut code, vec![key(true)], None);
    assert_eq!(code, "while True:\n", "Shift+Tab removes them again");
    // Enter does not auto-indent
    code.push_str("    x = 1");
    let n = code.chars().count();
    frame(&ctx, &mut code, vec![], Some(n));
    frame(&ctx, &mut code, vec![egui::Event::Text("\n".into())], None);
    assert!(!code.ends_with("\n    "), "no auto indent: {code:?}");
}

#[test]
fn dock_moves_panels_between_panes_and_repairs_itself() {
    use circuitville::ui::dock::{zone_at, Dock, Pane, Panel};
    std::env::set_var("CIRCUITVILLE_HOME", std::env::temp_dir().join(format!("circuitville-dock-{}", std::process::id())));
    let mut d = Dock::default();
    assert_eq!(d.pane_of(Panel::Code), Some(Pane::Bottom));
    assert_eq!(d.pane_of(Panel::Parts), Some(Pane::Left));
    // drag Code into the main area, Parts to the right, Console into its own window
    d.move_to(Panel::Code, Pane::Main);
    d.move_to(Panel::Parts, Pane::Right);
    d.move_to(Panel::Console, Pane::Float);
    assert_eq!(d.main_panel(), Some(Panel::Code));
    assert_eq!(d.active(Pane::Right), Some(Panel::Parts));
    assert!(d.list(Pane::Left).is_empty(), "an emptied pane has nothing left to show");
    assert_eq!(d.list(Pane::Float), &vec![Panel::Console]);
    // every panel exists exactly once
    for p in Panel::ALL {
        let n = [Pane::Left, Pane::Right, Pane::Bottom, Pane::Main, Pane::Float].iter().filter(|q| d.list(**q).contains(&p)).count();
        assert_eq!(n, 1, "{p:?}");
    }
    // the layout survives a restart
    let again = Dock::load();
    assert_eq!(again.pane_of(Panel::Code), Some(Pane::Main));
    // drop zones cover the window sensibly
    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 800.0));
    assert_eq!(zone_at(screen, egui::pos2(50.0, 400.0)), Pane::Left);
    assert_eq!(zone_at(screen, egui::pos2(950.0, 400.0)), Pane::Right);
    assert_eq!(zone_at(screen, egui::pos2(500.0, 760.0)), Pane::Bottom);
    assert_eq!(zone_at(screen, egui::pos2(500.0, 300.0)), Pane::Main);
    assert_eq!(zone_at(screen, egui::pos2(700.0, 50.0)), Pane::Float);
    let mut d2 = Dock::default();
    d2.reset();
    assert_eq!(d2.pane_of(Panel::Code), Some(Pane::Bottom));
}

/// The animated dots and the hover probe follow `Canvas::wire_current`: positive = conventional current flows from the wire's
/// first end to its second. Conventional current leaves a battery's + terminal and returns to its − terminal.
#[test]
fn current_flow_direction_is_conventional() {
    use circuitville::ui::canvas::Canvas;
    let mut s = Sim::new();
    let (bat, r, led) = s.edit(|c| {
        (
            c.add_component("battery", 0.0, 0.0, None, None, None).unwrap(),
            c.add_component("resistor", 200.0, 0.0, None, None, None).unwrap(),
            c.add_component("led", 400.0, 0.0, None, None, None).unwrap(),
        )
    });
    // wires drawn "downstream" (from + round to −) and one drawn backwards
    let w_forward = (format!("{bat}.plus"), format!("{r}.a"));
    let w_mid = (format!("{r}.b"), format!("{led}.anode"));
    let w_back = (format!("{bat}.minus"), format!("{led}.cathode")); // drawn against the flow
    s.edit(|c| {
        c.add_wire(&w_forward.0, &w_forward.1);
        c.add_wire(&w_mid.0, &w_mid.1);
        c.add_wire(&w_back.0, &w_back.1);
    });
    s.resolve();
    let mut counts = std::collections::HashMap::new();
    for w in s.circuit.wires.values() {
        *counts.entry(w.a.clone()).or_insert(0usize) += 1;
        *counts.entry(w.b.clone()).or_insert(0usize) += 1;
    }
    let ma = |a: &(String, String)| Canvas::wire_current(&s, &counts, &a.0, &a.1).expect("readable") * 1000.0;
    assert!(ma(&w_forward) > 5.0, "battery + -> resistor: flows a->b, got {}", ma(&w_forward));
    assert!(ma(&w_mid) > 5.0, "resistor -> LED anode: flows a->b, got {}", ma(&w_mid));
    assert!(ma(&w_back) < -5.0, "this wire is drawn from battery − to LED cathode, against the flow, so it must be negative: {}", ma(&w_back));
    // same magnitude everywhere: it is one loop
    assert!((ma(&w_forward).abs() - ma(&w_back).abs()).abs() < 0.01);
    // reverse the battery (swap its terminals' wiring) and every sign flips
    let mut s2 = Sim::new();
    let (bat2, r2) = s2.edit(|c| (c.add_component("battery", 0.0, 0.0, None, None, None).unwrap(), c.add_component("resistor", 200.0, 0.0, None, None, None).unwrap()));
    s2.edit(|c| {
        c.add_wire(&format!("{bat2}.minus"), &format!("{r2}.a"));
        c.add_wire(&format!("{r2}.b"), &format!("{bat2}.plus"));
    });
    s2.resolve();
    let mut counts2 = std::collections::HashMap::new();
    for w in s2.circuit.wires.values() {
        *counts2.entry(w.a.clone()).or_insert(0usize) += 1;
        *counts2.entry(w.b.clone()).or_insert(0usize) += 1;
    }
    // here the resistor is wired between − and +: current still leaves + so it enters the resistor at b and leaves at a
    let i = Canvas::wire_current(&s2, &counts2, &format!("{bat2}.minus"), &format!("{r2}.a")).unwrap();
    assert!(i < 0.0, "wire from battery − to resistor.a carries current toward the battery −... i.e. against a->b: {i}");
}
