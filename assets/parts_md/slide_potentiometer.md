# Slide potentiometer

**What it is.** A potentiometer you slide instead of turning, like a fader on a mixing desk or a volume slider. A *potentiometer* ("pot") is a resistor with a movable contact, the *wiper*. The wiper pin gives a voltage between the two ends. Think of a water pipe with a tap you can slide along the pipe: the further along, the less pressure is left.

**What it's for.** Volume or brightness sliders, a manual speed control, an input for a game, a "set point" for a thermostat.

## How it works
Between End A and End B there is a strip of resistive material (10 kΩ here, the `ohms` parameter). If you connect End A to 3.3 V and End B to GND, the voltage falls evenly along the strip from 3.3 V to 0 V. The wiper touches the strip at the slider's position and picks off the voltage there. This is a **voltage divider**; see `concepts/voltage-dividers`.

Worked example: slider in the middle (50 %), ends on 3.3 V and GND. The wiper sits at 3.3 x 0.5 = **1.65 V**. At 25 % from the GND end it is 0.83 V; at 100 % it is 3.3 V.

The Pi can only read *high* or *low*, not in-between voltages. So you need an ADC chip to turn the voltage into a number. See `concepts/analog-inputs`.

## Pins and legs
- **End A**: one end of the track. Connect to 3V3.
- **Wiper**: the sliding contact. This is the output. Connect to an ADC input (for example AIN0 of `components/pcf8591`, or `components/ads7830`).
- **End B**: the other end. Connect to GND.

Swapping the ends just flips the direction (slide right = lower instead of higher).

## Wiring
- **Step 1:** End A to 3V3, End B to GND.
- **Step 2:** Wiper to an ADC analog input.
- **Step 3:** Connect the ADC to the Pi's I2C pins (see `concepts/i2c`).

`3V3 -> End A ... Wiper -> ADC AIN0 ... End B -> GND`

## Example code
```python
import smbus2

bus = smbus2.SMBus(1)                          # I2C bus 1
raw = bus.read_byte_data(0x48, 0x40 | 0)       # PCF8591 channel 0: 0-255 means 0-3.3 V
print(round(raw / 255 * 100), "% along the slider")
```
Move the slider and run again: the percentage follows it.

## In Circuitville
Use the **Knob** slider (0-100 %, default 50) in the inspector to move it. The parameter `ohms` (10 000) is the total track resistance.

## Common mistakes
- **Reading never changes.** The wiper is not connected to the ADC, or the ends have no 3V3/GND.
- **Reads always max or zero.** An end is unconnected.
- **Feeding it 5 V into a 3.3 V ADC.** Keep the ends on 3V3.
- **Connecting the wiper straight to a GPIO.** The GPIO only reads high or low.

## Safety and real-life notes
Never connect the wiper straight across a supply. Real sliders get scratchy and noisy with age, so average a few readings.

## Try next
- Print the slider position as a percentage.
- Light an LED only when the slider is above 50 %.
- Make it dim an LED with PWM (`concepts/pwm`).
- Use it to set the angle of an `components/sg90_servo`.
