# DC fan (5 V)

**What it is.** A 5 V **brushless** cooling fan (the same kind used to cool a Pi), about 200 mA. It has a small electronic circuit inside that spins the blades when it gets power. Red wire to +, black to GND. A brushless fan only turns one way: it just stays still if reversed.

**What it's for.** Cooling a Pi or a project box, a thermostat fan that switches on when it gets hot, a desk fan, a speed-controlled airflow project.

## How it works
- The fan needs about 200 mA, much more than a GPIO pin can supply (a pin gives only a few mA). So a GPIO pin tells a **transistor** to switch the fan's power on and off (`concepts/transistor-switch`).
- **Worked example:** 5 V ÷ 200 mA = 25 Ω, so the fan behaves roughly like a 25 Ω resistor (that is the `ohms` parameter). A GPIO pin at 3.3 V into 25 Ω would be asked for 132 mA: far too much.
- Spinning blades and coils are an **inductive load**: when you switch the fan off, it makes a high-voltage spike. A **flyback diode** across the fan gives that spike somewhere harmless to go (`components/diode`, `concepts/inductors`).
- Faster or slower: switch the transistor on and off very quickly with **PWM** (`concepts/pwm`). A higher duty cycle means a faster fan.

## Pins and legs
- **Terminal A**: connect to the 5 V side (the red wire on a real fan).
- **Terminal B**: connect to the transistor's collector (the black wire on a real fan). The transistor's emitter goes to GND.
- In Circuitville the fan works with 5 V on A and the lower voltage on B. Reverse voltage: no rotation.

## Wiring
- **Step 1:** Fan between 5 V and a transistor collector (TIP120 or an IRLZ44N drain).
- **Step 2:** Transistor emitter (source) to GND.
- **Step 3:** A flyback diode across the fan, stripe to +5 V.
- **Step 4:** GPIO to the base through 1 kΩ (`components/npn_tip120`, `components/nmos_irlz44n`).
- Schematic: `5V -> fan -> transistor collector ... emitter -> GND; GPIO17 -> 1 kΩ -> base; diode across the fan (stripe to 5V)`.
- Also join the 5 V supply GND to a Pi GND.
- PWM at 25 kHz is not possible in software on a Pi; use 100-1000 Hz or plain on/off.

## Example code
```python
from gpiozero import PWMOutputDevice
fan = PWMOutputDevice(17, frequency=1000)   # PWM signal to the transistor on GPIO17, 1000 times a second
fan.value = 0.6                             # 60 % duty cycle: the fan runs at medium speed
```
Change `fan.value` between 0 and 1 and the blades speed up and slow down.

## In Circuitville
- A 25 Ω load whose blades turn faster with more voltage (starting at about 1.5 V).
- Reverse voltage: no rotation.
- `back_emf` if switched off with no diode, `load_overvoltage` above 6.5 V.
- A real fan's tachometer wire and stall behaviour are not modelled.

## Common mistakes
- **Connecting the fan directly to a GPIO pin.** Too much current. Fix: use a transistor.
- **No flyback diode.** `back_emf` warning, and a real transistor can die. Fix: diode across the fan, stripe to +5 V.
- **Fan reversed.** It does not spin. Fix: swap the two terminals.
- **Missing common GND.** The transistor never switches properly. Fix: join the Pi GND and the supply GND.
- **Powering a 5 V fan from 12 V.** `load_overvoltage` above 6.5 V. Fix: use 5 V.
- **No base resistor.** The GPIO overloads. Fix: 1 kΩ in series with the base.

## Safety and real-life notes
- Keep fingers away from spinning blades.
- Pi GPIO pins are not meant for loads over a few mA.
- A tiny fan at low PWM duty may not start; give it a short full-speed kick.
- Do not use the Pi's 5 V pin for large motors.

## Try next
- Turn the fan on from a button (`components/button`).
- Run `fan.value` at 0.3, 0.6, 1.0 and compare speed.
- Remove the flyback diode and see the `back_emf` warning.
- Build a thermostat: fan on above 28 °C using `components/ds18b20`.
