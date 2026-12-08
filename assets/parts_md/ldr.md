# Light sensor (LDR)

**What it is.** A **light-dependent resistor**: a resistor whose value changes with light. In the dark it is about 200 kΩ (it hardly lets current through); in bright light it is about 1 kΩ (it lets current through easily). Think of a window blind that opens wider the more sunshine hits it. It has no polarity: the two legs are the same.

**What it's for.**
- An automatic night-light that turns on when it gets dark.
- A "is the fridge door open?" or "is the lamp on?" detector.
- A beam-break sensor with a laser (`components/laser_module`).
- A simple light meter or a sun-tracking toy.

## How it works
The LDR is made from a material that frees up more electrons when light hits it, so more current can flow, so its resistance falls. See `concepts/electricity-basics` and `concepts/ohms-law`.

The Pi cannot measure resistance directly, and its GPIO pins only see HIGH or LOW. So we turn the resistance into a voltage with a **voltage divider** (see `concepts/voltage-dividers`): two resistors in series, with the sensor as one of them. The voltage at the junction between them follows the LDR.

Worked example with a 10 kΩ fixed resistor from the junction to GND, LDR from 3V3 to the junction:
- Dark (LDR 200 kΩ): junction = 3.3 V × 10 / (200 + 10) ≈ **0.16 V** (a reading of about 12 out of 255).
- Bright (LDR 1 kΩ): junction = 3.3 V × 10 / (1 + 10) = **3.0 V** (a reading of about 232).

So brighter light gives a higher voltage. A chip called an **ADC** turns that voltage into a number (see `concepts/analog-inputs`).

## Pins and legs
- **A**: one leg of the LDR. Connect to 3V3.
- **B**: the other leg. Connect to the junction, and from there to the ADC input and to a 10 kΩ resistor to GND.

The two legs are interchangeable. Current can flow either way.

## Wiring
- **Step 1:** 3V3 to LDR leg **A**.
- **Step 2:** LDR leg **B** to a junction point. Connect this junction to the ADC input (for example AIN1 of a `components/pcf8591`).
- **Step 3:** from the junction, a 10 kΩ resistor (`components/resistor`) to GND.
- **Step 4:** connect the ADC to the Pi: SDA to GPIO2, SCL to GPIO3, plus power and GND.

```
3V3 -> LDR -> junction -> 10 kohm -> GND
                 |
               ADC input
```

## Example code
This is the night-light pattern: read the divider through a PCF8591 and switch an LED when it is dark.
```python
import smbus2
from gpiozero import LED
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
led = LED(17)                # the night-light LED
DARK = 60                    # below this reading (0..255) it is "dark"

while True:
    light = bus.read_byte_data(0x48, 0x40 | 1)    # channel 1: the LDR divider
    if light < DARK:
        led.on()             # dark: lights on
    else:
        led.off()            # bright: lights off
    print("light", light)    # watch the number change
    sleep(0.3)
```
Move the **Light level** slider down and the LED should switch on.

## In Circuitville
Move the **Light level** slider (0-100 %, default 50). Low values mean darkness (resistance near 200 kΩ), high values mean bright light (near 1 kΩ). Place it in a divider as shown; on its own it is just a resistor.

## Common mistakes
- **Reading never changes.** The LDR is wired straight from 3V3 to GND with no second resistor, or the ADC input is not at the junction.
- **Reading goes the wrong way.** If you swap the LDR and the fixed resistor, brighter light gives a *lower* voltage. That works too; just flip your code.
- **Always near 0 or 255.** The fixed resistor is far from the LDR's range. Pick about 10 kΩ.
- **Wrong I2C address** for the ADC (`0x48` for the PCF8591).
- **3.3 V vs 5 V**: if the divider is powered from 5 V the ADC input may exceed 3.3 V. Power it from 3V3.

## Safety and real-life notes
- An LDR reacts slowly (tens of milliseconds) and varies a lot from part to part. Calibrate it for your room.
- It is not an accurate light meter, only a good "brighter or darker?" sensor.
- Real LDRs differ by colour: they respond best to green-yellow light.

## Try next
- Print the light reading and move the slider to see the numbers.
- Change `DARK` to make the night-light switch earlier or later.
- Use `PWMLED` to make the LED get brighter as the room gets darker.
- Swap the LDR and the 10 kΩ resistor and fix your code to match.
