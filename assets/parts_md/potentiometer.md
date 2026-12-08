# Potentiometer (knob)

**What it is.** A resistor you can turn. Picture a long strip of resistive material with a sliding contact (the **wiper**) that rolls along it as you rotate the knob. The two ends of the strip are fixed; the wiper picks off a voltage anywhere in between. A "pot" is a *variable voltage divider* (`concepts/voltage-dividers`). This one is 10 kΩ.

**What it's for.** Volume knobs, brightness dials, speed controls, game paddles, and setting thresholds. Any time a human wants to give a smoothly changing value to the Pi.

## How it works
- The strip between End A and End B has a fixed total resistance (10 kΩ).
- The wiper touches the strip somewhere along it and splits it into two resistors.
- If End A is at GND and End B is at 3.3 V, the wiper voltage is a fraction of 3.3 V that matches the knob position.

Worked example: knob at 25 %: wiper voltage = 0.25 × 3.3 V ≈ **0.83 V**. At 50 % it is 1.65 V and at 100 % it is 3.3 V. The current through the whole strip is only 3.3 ÷ 10 000 = 0.33 mA (Ohm's law, `concepts/ohms-law`), so it uses almost no power.

## Pins and legs
- **End A:** one end of the strip. Connect to GND.
- **Wiper (w):** the middle pin. The voltage you read comes out here. Connect to an ADC input, not directly to a GPIO.
- **End B:** the other end. Connect to 3V3. (Swap A and B and the knob works backwards.)

## Wiring
- **Step 1:** End A to GND.
- **Step 2:** End B to 3V3, so the voltage rises as you turn it up.
- **Step 3:** Wiper to an ADC input, for example AIN0 of `components/pcf8591`. The Pi has no analog inputs (`concepts/analog-inputs`).

```
GND -> End A ; 3V3 -> End B ; Wiper -> PCF8591 AIN0
```

## Example code
```python
import smbus2
bus = smbus2.SMBus(1)                         # open I2C bus 1
value = bus.read_byte_data(0x48, 0x40 | 0)    # PCF8591 channel 0 -> 0..255
print(value / 255 * 3.3, "volts")             # convert to volts
```
You should see a number between 0 and 3.3 that follows the knob.

## In Circuitville
Select it and drag the **Knob** slider in the inspector (0-100 %). The **ohms** parameter is the total resistance (10 000 by default).

## Common mistakes
- **Wiper wired to a GPIO pin:** a GPIO only sees HIGH/LOW, not a smooth value. Use an ADC.
- **Ends not connected to power:** the wiper floats and reads rubbish.
- **Both ends to the same rail:** no variation.
- **Using 5 V:** with a 3.3 V ADC or GPIO this over-voltages (`concepts/3v3-vs-5v`).
- **Knob works backwards:** swap End A and End B.

## Safety and real-life notes
- Connecting the wiper straight to a power rail through a low resistance can burn the track.
- Cheap pots are noisy; average a few readings.

## Try next
- Dim an LED with the knob (value ÷ 255 into `PWMLED`).
- Print the knob as a percentage.
- Use it to set a servo angle.
- Compare with `components/slide_potentiometer`.

## Key words
- **Wiper:** the sliding contact.
- **Voltage divider:** two resistors that split a voltage.
- **ADC:** converts voltage to a number.
