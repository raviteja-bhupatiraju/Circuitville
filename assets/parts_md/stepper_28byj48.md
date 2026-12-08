# Stepper motor (28BYJ-48 + ULN2003 board)

**What it is.** A motor that turns in tiny exact steps. Four coils (IN1-IN4) are energised in a repeating pattern; the rotor follows. The ULN2003 board is a set of transistors that lets GPIO pins switch the coils. Think of a ratchet wheel: each "click" moves it one tooth, and you can count the clicks to know where it is.

**What it's for.** Clock hands, a rotating camera base, a turntable, a blinds opener, a pen plotter axis, anything that has to turn an exact amount without feedback. See `concepts/stepper-motor`.

## How it works
Inside are four coils around a magnetic rotor. Switch on one coil and the rotor lines up with it. Switch on the next coil and the rotor turns to line up with that one. Repeat in order and it keeps turning. Reverse the order and it runs backwards.

The **half-step pattern** (IN1 IN2 IN3 IN4) is: 1000, 1100, 0100, 0110, 0010, 0011, 0001, 1001, then repeat. Each line is one half-step. The motor has an internal gearbox, so it takes **4096 half-steps for one turn of the output shaft**.

The coils draw too much current for a GPIO pin. The ULN2003 chip on the board switches them instead (see `components/uln2003_array`), so each GPIO only has to supply a tiny control signal.

Speed example: with 2 ms between half-steps, one turn takes 4096 x 0.002 = about 8.2 seconds.

## Pins and legs
- **IN1, IN2, IN3, IN4**: control inputs, one per coil. From four GPIO pins.
- **+ (5V)**: motor power. To the 5V pin.
- **− (GND)**: ground, joined to the Pi GND.

## Wiring
- **Step 1:** + to the Pi's 5V pin.
- **Step 2:** − to GND.
- **Step 3:** IN1-IN4 to four GPIOs in order (for example 17, 18, 27, 22).

`GPIO17 -> IN1 ... GPIO18 -> IN2 ... GPIO27 -> IN3 ... GPIO22 -> IN4 ; 5V -> + ; GND -> −`

## Example code
```python
import RPi.GPIO as GPIO
import time

PINS = [17, 18, 27, 22]                 # IN1..IN4
SEQ = [(1,0,0,0), (1,1,0,0), (0,1,0,0), (0,1,1,0),
       (0,0,1,0), (0,0,1,1), (0,0,0,1), (1,0,0,1)]   # half-step pattern

GPIO.setmode(GPIO.BCM)
for p in PINS:
    GPIO.setup(p, GPIO.OUT, initial=0)

for _ in range(512):                     # 512 x 8 = 4096 half-steps = one turn
    for step in SEQ:
        for p, v in zip(PINS, step):
            GPIO.output(p, v)            # energise the right coils
        time.sleep(0.002)                # 2 ms: about the fastest it can go
for p in PINS:
    GPIO.output(p, 0)                    # switch the coils off so it stays cool
GPIO.cleanup()
```
You should see the shaft turn exactly one revolution in about 8 seconds.

## In Circuitville
It follows the energising pattern on IN1-IN4. Power it from 5V and join the grounds.

## Common mistakes
- **It just buzzes or shakes.** The coils are in the wrong order, or the wires to IN1-IN4 are swapped.
- **It stalls.** Steps are too fast. About 2 ms between steps is the limit.
- **It doesn't move.** No 5V or no common GND.
- **It runs hot.** Coils stay energised after you finish. Switch all four off.
- **Driving the coils straight from GPIO.** Use the ULN2003 board.

## Safety and real-life notes
Do not power it from 3V3. The 28BYJ-48 draws a few hundred mA, so with other loads give it its own 5 V supply and join the grounds.

## Try next
- Reverse the direction by iterating `SEQ` backwards.
- Turn exactly a quarter turn (1024 half-steps).
- Make a clock hand that advances a small angle each second.
- Add two buttons: one for clockwise, one for counter-clockwise.

## Key words
- **Half-step**: one move of the pattern; 8 per cycle, with 4096 for a full output turn.
- **Rotor**: the turning magnetic part.
- **Coil**: wire wound in a loop that becomes a magnet when current flows.
