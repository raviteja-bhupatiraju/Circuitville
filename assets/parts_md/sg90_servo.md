# SG90 servo

**What it is.** A small motor with a gearbox and a built-in "brain". Ordinary motors just spin. A servo is different: you tell it an *angle*, it turns there, and then it *holds* that position. Think of a robot arm joint or the steering of a toy car. A *servo* is a motor that goes to a position you ask for.

**What it's for.** Robot arms and grippers, a pan-and-tilt camera mount, a gauge needle, a door latch, a pointer that shows a sensor reading, a sun-tracker that follows the light.

## How it works
Inside the case are a small DC motor, gears, and a tiny circuit that watches the output shaft's position. The circuit compares where the shaft *is* with where you *asked* it to be, and drives the motor until they match.

You ask for a position with a **PWM** signal (see `concepts/pwm` and `concepts/servo-pwm`). The signal repeats 50 times a second (50 Hz, one pulse every 20 ms). What matters is how *long* each pulse is:

- A **0.5 ms** pulse means about **0°**.
- A **1.5 ms** pulse means about **90°** (the middle).
- A **2.5 ms** pulse means about **180°**.

So a pulse of 1.0 ms lands at about 45°. The servo keeps pushing back if you try to twist the arm, as long as the pulses keep coming. Stop sending pulses and it goes limp.

## Pins and legs
- **Signal (orange)**: the angle command. The Pi sends the PWM pulses here, so data flows *from the Pi into the servo*. Connect it to a GPIO pin such as GPIO17.
- **5V (red)**: the servo's power. Connect it to the Pi's **5V** pin. 3.3 V is not enough.
- **GND (brown)**: ground. Connect it to a Pi GND pin so the signal and the power share the same reference.

## Wiring
- **Step 1:** Brown wire to a GND pin.
- **Step 2:** Red wire to the 5V pin. A servo moving a load can pull a few hundred milliamps, more than a GPIO pin could ever give, so it takes power straight from 5V.
- **Step 3:** Orange wire to GPIO17.

`GPIO17 -> orange (signal)`, `5V -> red`, `GND -> brown`

## Example code
```python
from gpiozero import Servo
from time import sleep

# 0.5 ms .. 2.5 ms pulses = the SG90's full 180 degrees
# (gpiozero's default 1..2 ms would only turn about 90 degrees)
servo = Servo(17, min_pulse_width=0.5/1000, max_pulse_width=2.5/1000)

while True:
    servo.min()      # turn to 0 degrees
    sleep(1)         # wait one second so you can see it
    servo.mid()      # turn to 90 degrees (the middle)
    sleep(1)
    servo.max()      # turn to 180 degrees
    sleep(1)
```
You should see the arm swing to one end, the middle, then the other end, pausing a second at each.

## In Circuitville
The servo follows the pulse width on its signal pin. Wire it to a GPIO pin and run code like the above to see the arm move. It has no parameters to change. Powering it from 3V3 isn't enough.

## Common mistakes
- **It only turns half way.** gpiozero's default pulse range is 1-2 ms, about 90°. Pass `min_pulse_width` and `max_pulse_width` as shown.
- **It twitches or does nothing.** The 5V or GND wire is loose, or the signal is on the wrong pin.
- **Wrong wire colours.** Red is power, brown is ground, orange is signal. Swapping red and brown can destroy a real servo.
- **No common ground.** If the servo is powered from a separate battery, join its minus to a Pi GND.
- **Powered from 3V3.** The servo is weak, jittery or resets.

## Safety and real-life notes
- Do not force the arm past its end stops. The plastic gears strip easily.
- A moving load adds current. Several servos should have their own 5 V supply (with the grounds joined), not the Pi's 5V pin.
- A servo that is pushing against something keeps drawing current and gets warm.

## Try next
- Make the servo go to 0°, then 90°, then 180° only when you press a button.
- Sweep it slowly instead of jumping: change the value in tiny steps with a short `sleep`.
- Control it with two buttons (left/right), moving a little at each press.
- Link it to a knob: wire a potentiometer through an ADC and let the knob set the angle.

## Key words
- **Servo**: a motor that turns to a requested angle and holds it.
- **PWM**: a signal that switches on and off quickly; here the pulse length carries the message.
- **Pulse width**: how long each pulse stays high, in milliseconds.
