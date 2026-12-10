# Circuitville: learn electronics by playing with it

Circuitville is a Raspberry Pi and electronics simulator for beginners.
Build circuits on a schematic or a breadboard, watch real voltages and currents flow, write ordinary
`gpiozero` / `RPi.GPIO` Python that controls them, and play through a hand-made game of levels that teaches the ideas one at a time.

![Circuitville running a Raspberry Pi circuit: a knob read through an ADC lights a bar of LEDs through a shift register](screenshots/circuitville.png)

## Getting started

With [Rust](https://rustup.rs) installed:

```sh
cargo run --release -p circuitville
```

Linux also needs the usual windowing libraries (X11 or Wayland, `libxkbcommon`, OpenGL).

The illustrated **Field Guide** for learners is under **Help > Field Guide** in the app.

## For learners

* **Quest**: 14 worlds and 74 hand-made levels, from lighting an LED up to sensors, motors, buses and open-ended
  **Maker Missions**. Each level teaches what it needs in a few short steps, with a free first hint and a quick check question.
* **Habits that help learning**: a daily streak with forgiving freezes, a daily review of earlier questions, trophies, ranks
  and a parts collection.
* **95 guided projects**: *Basic Electronics* (21 lessons, no Pi needed) and a *Starter Kit* (74 projects). Steps check
  themselves, and **Watch demo** shows how.
* **Realistic behaviour**: wires show their live voltage, and moving dots show the direction and size of the current.
* **Mistakes teach**: missing resistors, shorts, backwards LEDs and more are found as you edit, explained in plain words,
  and mostly come with a one-click fix.
* **Help when stuck**: an offline helper answers questions with no account or key. Add your own AI key to build circuits by chat.

## For the workshop

* Schematic and breadboard views that stay in sync.
* 127 simulated parts: LEDs, resistors, capacitors, transistors, motors, servos, relays, logic chips, displays and sensors.
* A code editor with highlighting, syntax checking, find and replace, and readable error messages.
* Scope, GPIO pin and I²C bus views, with pause, single-step and speed controls.
* Movable panels, several themes, adjustable text size and colour-blind-safe colours.
* Export to SVG, SPICE and KiCad, and print the schematic.
* An MCP server (`circuitville --mcp`) so AI tools can work with your circuits.

## Your files

Circuits are saved as `.circuitville` files. Settings and progress live in `~/.circuitville`
(`%USERPROFILE%\.circuitville` on Windows).

## Licence

Apache-2.0 (code), CC-BY (docs and artwork).
