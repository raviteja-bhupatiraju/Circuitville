# DC motor

**What it is.** A motor that spins when powered; reverse the wires and it reverses. Inside, current flows through coils that become magnets and push against permanent magnets, turning the shaft. Think of a toy car's wheel motor.

**What it's for.** Toy cars and robots, fans, pumps, spinning displays. Anything that needs continuous rotation (for exact angles use a servo instead).

## How it works
- More voltage across the motor means faster spinning. A motor given its rated voltage turns at full speed.
- A motor needs far more current than a GPIO pin can give (about 100 mA or more, and much more when starting or stuck). A GPIO pin must only **control** a transistor that switches the motor's power (`concepts/transistor-switch`).
- **Worked example:** the motor here is about 20 Ω (the `ohms` parameter). On 5 V: I = 5 ÷ 20 = **250 mA**. A GPIO pin would be asked for 3.3 ÷ 20 = 165 mA, far more than it can supply.
- Spinning coils are **inductors**: when you switch them off they make a voltage spike called **back-EMF** (`concepts/inductors`). A **flyback diode** across the motor absorbs it (`components/diode`).
- To change speed, switch the transistor on and off very fast with **PWM** (`concepts/pwm`).

## Pins and legs
- **Terminal A**: one motor wire. Connect to the supply + (or to the transistor).
- **Terminal B**: the other motor wire. Connect to the transistor's collector (and then emitter to GND).
- The two terminals are interchangeable; swapping them reverses the direction.

## Wiring
- **Step 1:** `5V -> motor terminal A`.
- **Step 2:** `motor terminal B -> transistor collector`, emitter to GND.
- **Step 3:** `GPIO17 -> 1 kΩ -> transistor base`.
- **Step 4:** Flyback diode across the motor, stripe towards +.
- Schematic: `5V -> motor -> collector ... emitter -> GND; GPIO17 -> 1 kΩ -> base; diode across motor (stripe to +)`.
- Share GND between the Pi and the motor supply. See `components/npn_2n2222` and `components/diode`.

## Example code
```python
from gpiozero import PWMOutputDevice
from time import sleep

motor = PWMOutputDevice(17)       # PWM into the transistor base

while True:
    for speed in (0.25, 0.5, 0.75, 1.0, 0.5, 0.0):
        print("Speed", speed)
        motor.value = speed       # duty cycle = average power
        sleep(1.5)
```
The motor speeds up in steps, then slows down and stops.

## In Circuitville
- Speed follows the voltage across the motor; PWM on the transistor base slows it down.
- The motor behaves like a resistor of `ohms` (default 20 Ω).
- Overcurrent from a pin and back-EMF without a diode are reported.

## Common mistakes
- **Driving the motor from a pin.** Circuitville shows the overcurrent. Fix: use a transistor.
- **No diode.** Back-EMF warning. Fix: add a flyback diode, stripe to +.
- **Diode backwards.** It short-circuits the supply (`concepts/short-circuit`). Fix: stripe towards +.
- **No shared GND.** The motor never turns. Fix: join Pi GND and supply GND.
- **No base resistor.** Fix: 1 kΩ from the GPIO to the base.

## Safety and real-life notes
- A stalled motor draws many times its normal current and gets hot.
- Never power a motor from the Pi's 5 V pin if it draws over a few hundred mA; use a separate supply.
- Motors make electrical noise that can reset the Pi; add a capacitor across the motor if needed.

## Try next
- Turn the motor on with a button (`components/button`).
- Change the speeds in the list above.
- Remove the diode and see the back-EMF warning.
- Swap terminals A and B and watch the direction reverse (needs a driver, see `components/drv8833_module`).
