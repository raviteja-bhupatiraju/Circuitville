# Vibration motor (coin)

**What it is.** A flat coin-sized DC motor with an off-centre weight: it buzzes when powered. 2.5-3.5 V, about 60-80 mA. The same part that makes a phone vibrate. Think of a washing machine with an unbalanced load, only tiny.

**What it's for.** Silent alarms, haptic feedback (a button that "clicks" in your hand), wearable notifications, a gamepad rumble, a "found it!" signal for a robot.

## How it works
A normal motor spins a shaft. This one spins a small weight that is heavier on one side. Because the weight is lopsided, every turn tugs the whole motor sideways, and you feel that as a buzz. Faster spin means a stronger, higher buzz.

The motor behaves like a resistor of about 50 Ω (the `ohms` parameter): by Ohm's law (`concepts/ohms-law`) 3 V / 50 Ω = **60 mA**. That is more than a GPIO pin should supply, so a transistor switches it (`concepts/transistor-switch`).

A spinning motor is also a coil, and switching it off makes a voltage spike (see `concepts/inductors`). A **flyback diode** across the motor gives the spike a safe path.

Strength is set with PWM (`concepts/pwm`): `value = 0.7` means 70 % average power.

## Pins and legs
- **Terminal A**: one motor lead. Connect to 3.3 V.
- **Terminal B**: the other lead. Connect to the transistor collector (or drain).

Polarity just sets the spin direction; the buzz is the same either way.

## Wiring
- **Step 1:** Motor between 3.3 V and the transistor collector (`components/npn_2n3904`, or `components/nmos_irlz44n` drain).
- **Step 2:** Flyback diode across the motor, stripe (cathode) to the + side (`components/diode`).
- **Step 3:** Emitter to GND. GPIO to the base through 1 kΩ.

`GPIO17 -> 1 kΩ -> base ; 3.3 V -> motor -> collector ; emitter -> GND ; diode across the motor, stripe to +`

## Example code
```python
from gpiozero import PWMOutputDevice

buzz = PWMOutputDevice(17)   # PWM pin that drives the transistor
buzz.value = 0.7             # 70 % power: a medium buzz (0 = off, 1 = full)
```
You should see the motor show its power as a percentage and move.

## In Circuitville
A 50 Ω load (3 V / 60 mA); moves when the voltage is above 30 % of 3 V and shows the power as a percentage. `back_emf` fires when it is switched off with no diode across it (a 1N4007 or Schottky counts), `load_overvoltage` when it gets over 3.9 V (a 5 V supply is too much). Vibration frequency is not simulated.

## Common mistakes
- **Wired straight to a GPIO.** The pin can be damaged; use a transistor.
- **No flyback diode.** `back_emf` is reported.
- **Powered from 5 V.** `load_overvoltage` over 3.9 V; the motor burns out.
- **Diode backwards.** It shorts the supply when the transistor is on (`concepts/short-circuit`).
- **No resistor on the base.** Too much base current.
- **Doesn't move at low PWM.** Below 30 % of the supply voltage there is not enough force to spin.

## Safety and real-life notes
Do not exceed about 3.5 V, or the brushes wear out fast. Coin motors are tiny; glue or tape them to the thing that should shake.

## Try next
- Buzz for one second when a button is pressed.
- Make a short-short-long vibration pattern.
- Ramp the strength up from 0 to 1 in a loop.
- Combine with `components/tilt_switch` for a silent "don't move" alarm.
