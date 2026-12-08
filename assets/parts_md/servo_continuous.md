# Continuous-rotation servo (FS90R)

**What it is.** A normal servo is a motor that turns to an *angle*. This one has been modified to turn like a gear motor instead, spinning round and round. It is like a car's accelerator pedal rather than a steering wheel: the signal sets **speed and direction**, not position. A 50 Hz pulse train sets the speed (`concepts/servo-pwm`). Pulse width of 1.5 ms = stop, 1 ms = full speed one way, 2 ms = full speed the other way.

**What it's for.** Robot wheels, a small conveyor, a rotating display, or a simple drive for a rover. It has a gearbox and driver electronics built in, which makes it easier than a bare DC motor.

## How it works
- The Pi sends a pulse 50 times a second.
- The width of the pulse tells the servo how fast and which way to spin.
- 1.5 ms means stop; each 0.5 ms shift from that gives full speed in either direction.
- A small trimmer screw (or the code) sets where "stop" really is, because the middle can drift.

Worked example: pulse = 1.75 ms gives speed = (1.75 − 1.5) ÷ 0.5 = **0.5**, so half speed forward. Pulse = 1.25 ms gives −0.5, half speed back.

## Pins and legs
- **Signal (orange):** the control pulses from a GPIO. Pulses flow in.
- **V+ (red):** power, 4.8-6 V. Connect to a 5-6 V supply.
- **GND (brown):** ground. Connect to the supply ground *and* a Pi GND.

## Wiring
- **Step 1:** Red wire to 5-6 V (a battery pack or the Pi's 5V pin for light loads).
- **Step 2:** Brown wire to GND, **joined with the Pi's GND**.
- **Step 3:** Orange wire to GPIO17.
- **Step 4:** Trim the small screw (or the code) until 1.5 ms really stops it.

```
GPIO17 -> Signal ; 5-6V -> V+ ; GND (joined with Pi) -> GND
```

## Example code
```python
from gpiozero import Servo
from time import sleep
wheel = Servo(17)              # servo signal wire on GPIO17
wheel.value = 1; sleep(2)      # full speed one way for 2 seconds
wheel.value = 0                # stop
wheel.value = -0.5             # half speed the other way
```
You should see it spin one way, stop, then spin back more slowly. `1` is full speed one way, `0` is stop and `-1` is full speed the other way.

## In Circuitville
- speed = (pulse - 1.5 ms) / 0.5 ms, clamped to -1..+1, with a 30 µs dead band around 1.5 ms.
- With no pulse it does not turn.
- Powered from the Pi 5 V pin or any 4.8-6 V source; `servo_pi_5v_stall` warns about the load on the Pi pin.
- Speed in rps is not a datasheet number; the canvas only shows the direction and relative speed.

## Common mistakes
- **Keeps creeping when it should stop:** 1.5 ms is not exactly its centre; trim the screw or adjust the code.
- **Does nothing:** no common GND, or no power on V+.
- **Jitters or resets the Pi:** it is drawing too much from the Pi 5 V pin. Use a separate supply.
- **Expecting angles:** it will not hold a position. Use `components/sg90_servo` for that.
- **Signal on the wrong wire:** orange is signal, red is power, brown is GND.

## Safety and real-life notes
- Never power from 3.3 V; use 4.8-6 V.
- A stalled servo draws a lot of current and heats up.
- Wheels and gears can trap fingers.

## Try next
- Run forward, stop, run back in a loop.
- Increase speed in steps (0.2, 0.4 ...).
- Control the speed with a knob (`components/potentiometer`).
- Build a two-wheel robot that turns by driving the wheels at different speeds.

## Key words
- **Dead band:** a small range around stop where nothing moves.
- **Pulse width:** how long each pulse stays HIGH.
