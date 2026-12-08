# Temperature sensor (TMP36)

**What it is.** An analog temperature chip with a 0.5 V offset so it can read below zero: Vout = 0.5 V + 10 mV per °C. Think of a thermometer whose "mercury level" is a voltage. *Analog* means the output can be any value, not just high or low.

**What it's for.** Room or fridge thermometers, a plant-box monitor, a fan that starts above a set temperature, a weather station.

## How it works
Inside the chip, a transistor's voltage changes predictably with temperature. The chip amplifies it so the output voltage rises by exactly 10 mV for every degree. The 0.5 V offset means that at 0 °C you still get 0.5 V, so negative temperatures give a voltage between 0 V and 0.5 V.

Worked example: at 25 °C, Vout = 0.5 + 25 x 0.010 = **0.75 V** (750 mV). At 30 °C it is 0.80 V. To go backwards: T = (Vout - 0.5) x 100.

The Pi has no analog inputs, so read Vout with an ADC (`concepts/analog-inputs`).

## Pins and legs
- **+Vs**: power, 2.7-5.5 V. Connect to 3V3.
- **Vout**: the analog output voltage. Connect to an ADC input such as `components/pcf8591` AIN0 (or `components/ads7830`).
- **GND**: ground.

The flat face of the real TO-92 package faces you, and the pins from left to right are +Vs, Vout, GND. Wiring it backwards heats the chip quickly.

## Wiring
- **Step 1:** +Vs to 3V3, GND to GND.
- **Step 2:** Vout to the ADC's AIN0.
- **Step 3:** The ADC to the Pi's I2C pins (`concepts/i2c`), and powered from 3V3.

`3V3 -> +Vs ... Vout -> ADC AIN0 ... GND -> GND`

## Example code
```python
import smbus2

bus = smbus2.SMBus(1)                          # I2C bus 1
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
volts = raw / 255 * 3.3                        # convert the number to volts
print(round((volts - 0.5) * 100, 1), "C")      # remove the 0.5 V offset, then 100 C per volt
```
At the default 25 °C you should see about 25.

## In Circuitville
Set the **Temperature** (-40 to 125 °C). Vout = 0.5 V + 10 mV x T (750 mV at 25 °C). Self-heating and accuracy tolerances (about 1 °C) are not simulated.

## Common mistakes
- **Forgetting the 0.5 V offset.** The result is 50 °C too high.
- **Reading is a whole degree off.** The 8-bit ADC has steps of about 13 mV, i.e. 1.3 °C. Use a 12/16-bit ADC (`components/ads1115_adc`) for finer results.
- **Wired backwards.** +Vs and GND swapped heats the chip.
- **Vout to a GPIO.** It cannot read analog.
- **Missing common GND.**

## Safety and real-life notes
The chip works from 2.7 to 5.5 V; if you power it from 5 V make sure the ADC input cannot see more than 3.3 V (1.75 V max at 125 °C is fine). Long wires pick up noise: add a 0.1 µF capacitor between +Vs and GND.

## Try next
- Print the temperature in Celsius.
- Convert to Fahrenheit: F = C x 1.8 + 32.
- Switch on a fan above 30 °C.
- Compare with `components/lm35_temperature` and `components/ds18b20`.
