# Current sensor (ACS712)

**What it is.** A small board that measures how much **current** (the flow of electricity, in amperes or "amps", A) is passing through a wire, and tells you the answer as a voltage. Think of a water meter on a pipe: the water goes straight through the meter, and a dial shows how fast it flows. Here the "pipe" is the pair of screw terminals **IP+** and **IP-**, and the "dial" is the **OUT** pin. Inside is a **Hall-effect** sensor: current makes a magnetic field, and the chip measures that field without any electrical connection to your signal side.

**What it's for.** Power monitors (how many amps does my motor take?), a "motor is stuck" alarm, battery-use meters, or a project that switches a load off when it draws too much.

## How it works
- The current you want to measure flows in at **IP+**, through a very thin piece of metal inside the chip, and out at **IP-**.
- The chip senses the magnetic field of that current and moves its **OUT** voltage.
- With **no current**, OUT sits at half the supply: about **2.5 V** when VCC is 5 V.
- Current in the IP+ → IP- direction pushes OUT **above** 2.5 V. Current the other way pushes it **below**.
- How much OUT moves per amp is the *sensitivity*: **185 mV/A** (5 A version), **100 mV/A** (20 A) or **66 mV/A** (30 A).

**Worked example (5 A version).** A motor draws 1 A. OUT = 2.5 V + 0.185 V/A × 1 A = **2.685 V**. At 2 A it is 2.87 V. To go back from voltage to amps: amps = (OUT − 2.5) ÷ 0.185. See `concepts/ohms-law` for how current relates to voltage and resistance.

## Pins and legs
- **VCC**: power input, 4.5-5.5 V. Connect to the Pi 5V pin.
- **GND**: ground. Connect to a Pi GND pin.
- **OUT**: the measurement voltage, an *output*. Goes to an ADC input (see `components/ads1115_adc` or `components/ads7830`), never straight to a GPIO.
- **IP+**: current enters here. Connect towards the power source.
- **IP-**: current leaves here. Connect towards the load.

## Wiring
- **Step 1:** Power the module: `5V -> VCC`, `GND -> GND`.
- **Step 2:** Put IP+ and IP- **in series** with the load, like an ammeter: break the loop and insert the sensor in the gap.
- **Step 3:** `OUT -> ADC input`. OUT can reach 5 V, but the Pi's pins only tolerate 3.3 V (`concepts/3v3-vs-5v`), so use a voltage divider (`concepts/voltage-dividers`) or an ADC that is happy with the level.
- Schematic: `supply+ -> IP+ ... IP- -> load -> supply-`, and `OUT -> ADC channel`.

## Example code
```python
import smbus2

bus = smbus2.SMBus(1)             # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
SENS = 0.185                      # V per A for the 5 A version (0.100 for 20 A, 0.066 for 30 A)
bus.read_byte_data(0x48, 0x40)    # first read: the ADC returns the previous sample, so ignore it
raw = bus.read_byte_data(0x48, 0x40)   # ADC channel 0, a number from 0 to 255
volts = raw / 255 * 5.0           # ADC powered from 5 V, OUT through a divider: undo it here
print((volts - 2.5) / SENS, "A")  # subtract the 2.5 V "zero current" level, then divide by sensitivity
```
With no load current you should see about 0 A; with a load, a positive number.

## In Circuitville
- Pick the `variant` parameter (5A / 20A / 30A: 185 / 100 / 66 mV per A).
- OUT = VCC/2 + sensitivity x I (scaled by VCC/5).
- Circuitville really measures the current in your circuit: the part is a 1.2 mΩ resistor between IP+ and IP- and OUT follows the current found by the previous solver pass. Current from IP+ to IP- raises OUT.
- There is no control slider: the load decides.
- Simplified: AC ripple, noise and the 80 kHz bandwidth are not simulated; a warning appears above the variant's range.

## Common mistakes
- **Wiring IP+/IP- across the load instead of in series.** The sensor shows nothing useful (or shorts the supply). Fix: break the circuit and insert it in the gap.
- **Reading 0 A as 0 V.** Zero current is about 2.5 V. Fix: subtract 2.5 V first.
- **Using the wrong sensitivity.** Readings are off by a fixed factor. Fix: match `SENS` to the `variant`.
- **Feeding 5 V OUT to a 3.3 V input.** Can damage the chip. Fix: divide it down.
- **No common ground** between the module and the ADC: readings jump around. Fix: join the GNDs.

## Safety and real-life notes
- A real ACS712 board isolates the measured current from the signal side, but the screw terminals can carry mains power in some projects: **never experiment with mains voltage**.
- The 5 A chip resolves small currents poorly (a few tens of mA); the 30 A one even less.
- Real readings are noisy; average several samples.

## Try next
- Switch `variant` to 20A and update `SENS`: do you still get the right amps?
- Light an LED through IP+/IP- and read its current (see `components/led`).
- Add a second LED in parallel and watch the current double (`concepts/series-and-parallel`).
- Make the program print "TOO MUCH" above 0.5 A.

## Key words
- **Current**: the flow of charge, measured in amperes (A).
- **Hall effect**: a magnetic sensing method that needs no electrical contact.
- **Sensitivity**: how many millivolts the output moves per amp.
