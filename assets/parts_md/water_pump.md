# Mini water pump (5-6 V)

**What it is.** A small submersible pump driven by a brushed DC motor (about 250 mA at 5 V). A spinning impeller (a tiny paddle wheel) throws the water out of a tube. Used for plant-watering projects. Keep it under water: running dry wears it out.

**What it's for.** An automatic plant waterer (with `components/soil_moisture_sensor`), a small fountain, a drink dispenser, an aquarium top-up.

## How it works
Like any DC motor, the pump spins when current flows through it. Its resistance is about 20 Ω (the `ohms` parameter). By Ohm's law (`concepts/ohms-law`): 5 V / 20 Ω = **250 mA**. A GPIO pin can only supply a few milliamps, so a transistor switches the pump (`concepts/transistor-switch`).

A spinning motor is also a coil, and switching it off makes a voltage spike (`concepts/inductors`). A **flyback diode** across the pump gives the spike a safe path.

Reversing the polarity makes the motor spin the other way, so the pump would try to suck from the other end; the flow is much weaker or none.

## Pins and legs
- **Terminal A**: one motor lead. Connect to +5 V.
- **Terminal B**: the other lead. Connect to the transistor collector or drain.

## Wiring
- **Step 1:** Pump between +5 V and a transistor's collector (`components/npn_tip120`) or drain (`components/nmos_irlz44n`).
- **Step 2:** Emitter/source to GND.
- **Step 3:** **Flyback diode across the pump**, stripe (cathode) to +5 V (`components/diode`).
- **Step 4:** GPIO to the base/gate; use 1 kΩ for a bipolar transistor.
- **Step 5:** Join the supply GND and the Pi GND.

`GPIO17 -> 1 kΩ -> base ; +5 V -> pump -> collector ; emitter -> GND ; diode across the pump, stripe to +5 V`

## Example code
```python
from gpiozero import OutputDevice
from time import sleep

pump = OutputDevice(17)    # the GPIO that drives the transistor
pump.on()                  # pump runs
sleep(5)                   # keep it on for 5 seconds
pump.off()                 # pump stops
```
You should see the blue impeller spin for 5 seconds.

## In Circuitville
A 20 Ω motor that spins (blue impeller) from about 1.5 V. Reversing the polarity reverses it. `back_emf` fires if it is switched off without a diode (1N4007 or Schottky), `load_overvoltage` over 6.5 V. The water itself and the flow rate are not simulated.

## Common mistakes
- **Wired straight to a GPIO.** The pin can be damaged; use a transistor.
- **No flyback diode.** `back_emf` is reported; on real hardware the transistor dies.
- **Diode backwards.** It short-circuits the supply (`concepts/short-circuit`); stripe to +5 V.
- **Running dry.** The pump overheats and wears; keep it submerged.
- **Powered from 12 V.** `load_overvoltage` over 6.5 V.
- **No common ground.** The transistor never switches properly.

## Safety and real-life notes
Water and electronics don't mix: keep all wiring dry and the Pi well away from the water. A 250 mA pump is too much for the Pi's 3V3 pin; power it from 5 V or a separate supply. Stalled pumps draw much more current.

## Try next
- Run the pump for 2 seconds when a button is pressed.
- Pulse it with PWM (`concepts/pwm`) for a slower flow.
- Run it only when the soil is dry.
- Stop it automatically if a water-level sensor says the tank is empty.
