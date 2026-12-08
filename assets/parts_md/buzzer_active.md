# Active buzzer

**What it is.** A small buzzer with its own tiny tone generator inside. Give it power and it beeps at one fixed pitch. "Active" means it makes the sound by itself, like a doorbell: you only switch it on and off. (A *passive* buzzer, `components/passive_buzzer`, is more like a speaker: you must supply the pitch.)

**What it's for.** Alarms, timers, "button pressed" feedback, doorbells, a beeping reminder.

## How it works
- Inside is an oscillator (a circuit that makes a repeating signal) and a small disc that vibrates.
- When + gets voltage and − is at GND, current flows and the disc buzzes at a fixed pitch.
- Switch it on and off to make beeps: short beeps, long beeps, patterns.
- **Worked example:** the buzzer draws about 30 mA when on. A GPIO pin should supply only a few mA to about 16 mA, so a loud buzzer should be driven through a transistor (`concepts/transistor-switch`). A small one often works straight from a pin.

## Pins and legs
- **+**: positive leg (longer leg on a real part, usually marked +). Connect to the GPIO pin (or to the transistor).
- **−**: negative leg. Connect to GND.
- Polarity matters: reverse it and it stays silent.

## Wiring
- **Step 1:** `GPIO17 -> buzzer +`.
- **Step 2:** `buzzer − -> GND`.
- Schematic: `GPIO17 -> buzzer(+) ... buzzer(−) -> GND`.
- For a loud or large buzzer: `GPIO17 -> 1 kΩ -> transistor base`, buzzer between 5 V and the transistor collector, emitter to GND (see `components/npn_2n2222` and `concepts/transistor-switch`).

## Example code
```python
from gpiozero import Buzzer
b = Buzzer(17)          # the buzzer's + leg is on GPIO17
b.beep(0.2, 0.2)        # beep: 0.2 s on, 0.2 s off, repeated in the background
```
You should hear (and see) the buzzer pulse five times a second.

A plain on/off beeper, as in the beeper project:
```python
from gpiozero import Buzzer
from time import sleep

buzzer = Buzzer(17)     # buzzer on GPIO17

while True:
    buzzer.on()         # beep
    sleep(0.2)          # for 0.2 seconds
    buzzer.off()        # silence
    sleep(0.8)          # for 0.8 seconds
```

## In Circuitville
- It is a resistive load with the `ohms` parameter (default 220 Ω).
- It sounds when it gets the right polarity and enough voltage; reverse polarity stays silent.
- Each time the pin goes HIGH you get a beep.
- It can only sound one fixed pitch.

## Common mistakes
- **Wrong polarity.** It stays silent. Fix: look for the **+** marking and swap the legs.
- **Using a passive buzzer.** On/off gives only a click. Fix: use PWM tones (`concepts/pwm`) or an active buzzer.
- **Wiring it to a power pin.** It buzzes forever. Fix: use a GPIO pin.
- **Pin overloaded.** Large buzzers draw too much current for a pin. Fix: use a transistor.
- **Forgetting GND.** No loop, no sound. Fix: join − to GND.

## Safety and real-life notes
- A Pi pin gives only a few mA safely; a transistor is the right way to drive a big buzzer.
- Active buzzers can be 5 V parts; at 3.3 V they are quieter.
- Loud buzzers near ears are unpleasant; keep beeps short.

## Try next
- Change `beep(0.2, 0.2)` to `beep(0.5, 0.1)` for a different rhythm.
- Make a doorbell: beep once when a button is pressed (`components/button`).
- Add a transistor driver for loud alarms.
- Build an alarm that beeps faster as something gets closer.
