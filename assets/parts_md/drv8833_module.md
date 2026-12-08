# DRV8833 motor driver

**What it is.** A tiny dual **H-bridge** for low-voltage motors (2.7-10.8 V, 1.5 A per motor) with a sleep pin. An H-bridge is a set of four electronic switches arranged like the letter H with the motor in the middle bar. By choosing which switches are closed, you decide which way current flows through the motor, so it can spin forwards, backwards, brake or coast. It is like a railway junction that lets the current take either track. Each motor has two inputs and no separate enable.

**What it's for.** Driving small robot wheels, a two-wheeled car, a model train, or any small DC motor that needs to go both ways at variable speed (`components/dc_motor`).

## How it works
- A Pi pin cannot power a motor, so the driver takes the Pi's logic signals and switches the motor's own supply (`VM`).
- Each motor has two inputs. The pair of input levels sets the mode (written as IN-first, IN-second):
- **1 0**: forward (current one way).
- **0 1**: reverse (current the other way).
- **1 1**: brake (both motor wires tied together, the motor stops quickly).
- **0 0**: coast (outputs off, the motor spins down freely).
- **Speed:** put PWM (`concepts/pwm`) on one input. **Worked example:** PWM 50 % on IN1 with IN2 low gives forward at about half speed; in the low half of each cycle the motor coasts.
- The motor's supply is the battery on `VM`; it can be 2.7-10.8 V, a different voltage from the Pi's 3.3 V logic.

## Pins and legs
- **nSLEEP**: HIGH = awake, LOW = sleep (outputs off). Many boards pull it up, so you may leave it unwired.
- **IN1, IN2**: control inputs for motor A. From Pi GPIO pins.
- **IN3, IN4**: control inputs for motor B. From Pi GPIO pins.
- **OUT1, OUT2**: motor A output. Connect the two motor wires here.
- **OUT3, OUT4**: motor B output. Connect the second motor here.
- **VM**: motor supply input (also powers the chip). From a battery + (2.7-10.8 V).
- **GND**: ground. To the battery − **and** to a Pi GND.

## Wiring
- **Step 1:** `battery + -> VM`, `battery − -> GND`.
- **Step 2:** `Pi GND -> GND` (shared ground is essential).
- **Step 3:** `GPIO17 -> IN1`, `GPIO27 -> IN2`.
- **Step 4:** Motor wires to `OUT1` and `OUT2`.
- **Step 5:** `nSLEEP -> 3V3` (or leave it if the board pulls it up).
- Schematic: `GPIO17 -> IN1, GPIO27 -> IN2 ... OUT1/OUT2 -> motor; battery + -> VM; battery − and Pi GND -> GND`.
- The chip has its own protection, so no flyback diode is drawn here, but read `concepts/transistor-switch` to learn why bigger drivers need one.

## Example code
```python
from gpiozero import Motor
motor = Motor(forward=17, backward=27, pwm=True)   # IN1 on GPIO17, IN2 on GPIO27, with speed control
motor.forward(0.5)       # half speed forward: PWM on the IN pin; the other pin stays low
```
The motor turns at half speed. Try `motor.backward(0.5)` for reverse and `motor.stop()` to stop.

## In Circuitville
- Truth table, sleep, PWM averaging (the low phase of a PWM on one input coasts), grounds not joined, no supply and over 1.5 A are modelled and reported.
- Simplified: the nFAULT output and the chip's current regulation are not modelled.

## Common mistakes
- **Pi GND and battery GND not joined.** The logic signals have no reference; nothing moves (Circuitville reports it). Fix: connect them.
- **Nothing on VM.** No motor supply. Fix: connect the battery to VM.
- **nSLEEP held LOW.** The outputs stay off. Fix: drive it HIGH.
- **Motor takes over 1.5 A.** Circuitville reports overload. Fix: use a smaller motor or a bigger driver.
- **Wrong pins in code.** The motor goes the wrong way or does not spin. Fix: match `forward` and `backward` to IN1/IN2 and swap OUT wires to reverse.

## Safety and real-life notes
- The supply tops out at 10.8 V; a 12 V battery can destroy the chip.
- At high current the chip heats up and shuts itself down.
- Real motors can pull 1 A or more when stalled.

## Try next
- Run `motor.forward(1)` then `motor.backward(1)` with a sleep between.
- Change the speed with `motor.forward(0.25)`.
- Drive two motors with IN3/IN4.
- Add buttons for forward and reverse (`components/button`).

## Key words
- **H-bridge**: four switches that let you reverse a motor.
- **Brake / coast**: stopping quickly versus freewheeling.
- **PWM**: switching on and off quickly to change average power.
