# PIR motion sensor

**What it is.** A module that notices warm things moving. *PIR* stands for Passive InfraRed: it sits quietly and watches the heat coming off the room (it sends out nothing). Think of a guard who notices when a warm patch crosses the view. Its output pin goes HIGH when something warm, like a person, moves.

**What it's for.** Motion-activated night lights, intruder alarms, automatic hallway lamps, a door greeter, or counting people walking past.

## How it works
- A special sensor sees infrared (heat) radiation in the room.
- A plastic lens divides the view into zones. When a warm body crosses from zone to zone, the amount of heat on the sensor changes.
- A small chip spots that change and pushes OUT HIGH for a few seconds.
- A person standing perfectly still produces no change, so it may stop reporting.

Worked example: you walk in; OUT goes to 3.3 V. Your Pi pin sees HIGH. The code runs. After a few seconds with no movement, OUT returns to 0 V.

## Pins and legs
- **VCC:** power, connect to 3V3 (or 5V).
- **OUT:** the signal. HIGH means motion. This module's OUT is 3.3 V even from 5 V power, so it is safe to connect directly to a GPIO.
- **GND:** connect to GND.

## Wiring
- **Step 1:** VCC to 3V3 (or 5V) and GND to GND.
- **Step 2:** OUT to GPIO4.
- **Step 3:** Optionally add an LED (with a 330 Ω resistor) or buzzer on another pin to react to motion.

```
VCC -> 3V3 (or 5V)   GND -> GND   OUT -> GPIO4
```

## Example code
```python
from gpiozero import MotionSensor
pir = MotionSensor(4)       # PIR OUT is wired to GPIO4
pir.wait_for_motion()       # pause here until something moves
print("Hello, human!")
```
You should see the message appear when motion is detected. To check continuously, use `if pir.motion_detected:` inside a loop.

## In Circuitville
Click the sensor to wave a hand in front of it; click again to stop. It acts as a toggle named *motion*: while on, OUT is HIGH.

## Common mistakes
- **Triggers all the time at power-up:** real PIRs need about 30 s to settle after power-up.
- **Stays HIGH too long:** real modules hold OUT HIGH for a few seconds; that's normal.
- **No output:** VCC and GND swapped or missing.
- **Using the wrong voltage assumption:** this module outputs 3.3 V, but check other PIRs before wiring to a GPIO (`concepts/3v3-vs-5v`).
- **No common GND** if powered by a separate supply.

## Safety and real-life notes
- Real PIRs have two small trimmers for sensitivity and hold time.
- Heaters, sunlight and air vents can cause false triggers.
- Pets and still people may not be seen.

## Try next
- Light an LED (`components/led`) when motion is detected.
- Make a burglar alarm that beeps for 5 seconds.
- Only react when it is also dark, with a `components/photoresistor_module`.
- Count how many times it triggers.

## Key words
- **PIR:** passive infrared, senses heat changes.
- **Motion:** change in heat across the sensor's view.
- **Settling time:** the warm-up period after power-up.
