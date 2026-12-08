# Servo (MG996R, metal gear)

**What it is.** A strong hobby servo (about 11 kg·cm) with metal gears. A *servo* is a motor with a brain: you tell it an angle and it turns the shaft there and holds. Think of a door closer that you can set to any angle. Supply is 4.8-7.2 V. It draws about 500 mA moving and **up to 2.5 A when it stalls**, so never power it from the Pi's 5 V pin.

**What it's for.** Robot arms, grippers, pan-tilt camera mounts, steering for a car, and anything needing real torque. Smaller loads can use the `components/sg90_servo`.

## How it works
- The Pi sends a pulse 50 times a second (`concepts/servo-pwm`).
- The pulse width sets the angle: 0.5 ms = 0°, 1.5 ms = 90°, 2.5 ms = 180°.
- Inside, a small circuit compares the shaft position with the request and drives the motor until they match.
- It keeps trying to hold the angle, so a load makes it draw current even when still.

Worked example: for 135° the pulse is 0.5 + (135 ÷ 180) × 2.0 = **2.0 ms**. Power for the motor comes from the red and brown wires, not from the signal wire, which only carries pulses (a milliamp or less).

## Pins and legs
- **Signal (orange):** the command pulses. Connect to a GPIO. Pulses flow in.
- **V+ (red):** power, 4.8-7.2 V. Connect to its own supply (battery pack or buck converter).
- **GND (brown):** ground. Connect to the supply ground and **join it to a Pi GND**.

## Wiring
- **Step 1:** Own 5-6 V supply to red (+) and brown (−).
- **Step 2:** Join the supply GND to a Pi GND (a *common ground*, otherwise the signal has no reference).
- **Step 3:** Orange to GPIO17.
- **Step 4:** Add a large capacitor (about 470 µF) across the supply to smooth current surges (`components/capacitor`).

```
GPIO17 -> Signal ; 5-6V supply -> V+ ; supply GND + Pi GND -> GND
```

## Example code
```python
from gpiozero import Servo
s = Servo(17, min_pulse_width=0.5/1000, max_pulse_width=2.5/1000)   # 0.5-2.5 ms pulses
s.min(); s.mid(); s.max()      # go to one end, the middle, then the other end
```
You should see the arm sweep to each end and the middle. Add `sleep(1)` (from `time`) between moves to watch each one.

## In Circuitville
- The 50 Hz pulse maps to the angle as for the SG90: 0.5 ms = 0°, 1.5 ms = 90°, 2.5 ms = 180° (real MG996R travel is about 120° with the standard 1-2 ms pulses).
- It runs from a Pi 5 V pin, or from any supply of 4.8-7.2 V such as a battery or buck converter (`components/buck_converter`).
- `servo_pi_5v_stall` warns when it is on the Pi 5 V pin; `servo_overvoltage` above 7.2 V.
- Idle current is 10 mA; stall current is documented, not simulated.

## Common mistakes
- **Pi reboots when the servo moves:** it is on the Pi's 5 V pin. Use a separate supply.
- **Servo twitches or does nothing:** no common GND.
- **Buzzes at the end of its range:** the pulses ask for more travel than it has. Narrow `min_pulse_width` / `max_pulse_width`.
- **Over 7.2 V:** `servo_overvoltage`; it will overheat.
- **Wires swapped:** orange is signal, red is V+, brown is GND.

## Safety and real-life notes
- Stalled (blocked) servos get very hot and can strip gears. Don't force the arm.
- Keep fingers away from arms that move suddenly at power-on.
- Use thick wires for the supply because of the high current.

## Try next
- Sweep from 0° to 180° slowly.
- Move the servo with a knob (`components/potentiometer` through an ADC).
- Trigger a gate that opens when a button is pressed.
- Add the Pi 5 V pin as the supply and see `servo_pi_5v_stall` in Circuitville.

## Key words
- **Torque:** twisting strength (here kg·cm).
- **Stall:** the motor is blocked and draws maximum current.
- **Pulse width:** how long each 50 Hz pulse stays HIGH.
