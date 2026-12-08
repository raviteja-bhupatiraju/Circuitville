# Thermistor (NTC 10 kΩ)

**What it is.** A resistor that gets smaller as it warms: 10 kΩ at 25 °C. "NTC" stands for *negative temperature coefficient*: resistance goes down when temperature goes up. Think of a ski slope that gets less steep as it warms: the warmer it is, the easier current flows.

**What it's for.** A digital thermometer, a "too hot" alarm, a fan that switches on above a set temperature, an electronic room thermostat.

## How it works
The Pi cannot measure resistance directly. So make the resistance change a *voltage* with a **voltage divider** (`concepts/voltage-dividers`): a fixed 10 kΩ resistor from 3V3 to a middle node, and the thermistor from that node to GND. An ADC measures the node's voltage (`concepts/analog-inputs`).

Worked example (3.3 V supply):
- At 25 °C the thermistor is 10 kΩ, equal to the fixed resistor, so the node sits at **1.65 V**.
- At 50 °C it falls to about 3.6 kΩ, so the node voltage is 3.3 x 3.6 / (10 + 3.6) = about **0.87 V**.

The voltage drops as it gets warmer. To turn the reading back into degrees, find the thermistor's resistance from the voltage: R = 10 000 x V / (3.3 - V). Then use the Steinhart/β equation: `1/T = 1/T0 + ln(R/R0)/β`, where T0 = 298.15 K (25 °C), R0 = 10 kΩ (`r25`), β = 3950 (`beta`), and T is in kelvin (subtract 273.15 for °C).

## Pins and legs
- **A**: one leg. Connect to the divider node and the ADC input.
- **B**: the other leg. Connect to GND.

There is no polarity: either leg can go either way.

## Wiring
- **Step 1:** 3V3 through a 10 kΩ resistor to a node.
- **Step 2:** The thermistor from that node to GND.
- **Step 3:** The node to an ADC input (for example `components/pcf8591` or `components/ads7830`).

`3V3 -> 10 kΩ -> node (ADC) -> thermistor -> GND`

## Example code
```python
import smbus2
import math
from time import sleep

bus = smbus2.SMBus(1)                    # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
ADC = 0x4B                               # ADS7830, channel 0 -> command 0x84
R_FIXED, R0, T0, BETA = 10000, 10000, 298.15, 3950

def read_celsius():
    value = bus.read_byte_data(ADC, 0x84)           # 0..255
    volts = max(value, 1) / 255 * 3.3               # turn it into volts
    r_therm = R_FIXED * volts / (3.3 - volts)       # thermistor resistance from the divider
    kelvin = 1 / (1 / T0 + math.log(r_therm / R0) / BETA)
    return kelvin - 273.15                          # kelvin to Celsius

while True:
    print(f"Temperature: {read_celsius():.1f} C")
    sleep(0.5)
```
You should see about 25.0 C at the default slider, changing as you move it.

## In Circuitville
Move the **Temperature** slider (-10 to 100 °C, default 25). The parameters are `r25` (resistance at 25 °C, default 10 000 Ω) and `beta` (default 3950).

## Common mistakes
- **Temperature is wildly wrong.** The fixed resistor is not 10 kΩ, or you used °C where kelvin is needed in the equation.
- **Reading goes the wrong way.** You swapped the thermistor and the fixed resistor in the divider.
- **Division by zero or a huge number.** The ADC reads 0 or 255. The code uses `max(value, 1)` to avoid dividing by zero.
- **Connecting the node to a GPIO.** It only reads high or low; use an ADC.
- **Missing common GND** between the ADC and the Pi.

## Safety and real-life notes
A real thermistor is accurate only to a degree or two, and its current can warm it slightly (self-heating). Measure quickly or use a larger fixed resistor to keep the current small.

## Try next
- Print the temperature in Celsius.
- Print "HOT!" above 35 °C.
- Switch on an LED or a fan above a set limit.
- Compare with `components/tmp36_temperature` or `components/lm35_temperature` for an easier maths-free option.
