# Heart-beat sensor

**What it is.** An optical pulse sensor. An LED shines into your fingertip, and a light sensor (a photodiode) watches how much light comes back. Each heartbeat pushes a little more blood into your finger, which absorbs a bit more light. The analog **SIGNAL** output wiggles up and down with each beat. Think of a flashlight behind your hand: you can see your pulse as a faint flicker.

**What it's for.** A pulse meter, a "heartbeat" LED that blinks with your pulse, or a biofeedback toy.

## How it works
- The LED lights your finger; blood flow changes how much light reaches the sensor.
- The signal is a smooth wave with a small bump for every beat.
- To count beats, read the voltage many times a second (through an ADC, `concepts/analog-inputs`) and count how often it rises through a chosen level.

Example: you count 12 beats in 10 seconds. That is 12 × 6 = 72 beats per minute.

## Pins and legs
- **GND** (ground): Pi GND.
- **VCC** (power in): Pi 3V3.
- **SIGNAL** (output): the analog pulse waveform. Connect to an ADC input such as `components/pcf8591`.

## Wiring
- **Step 1:** `VCC -> 3V3`, `GND -> GND`.
- **Step 2:** `SIGNAL ->` ADC input (AIN0 of `components/pcf8591`).
- **Step 3:** ADC to the Pi over I2C (`concepts/i2c`).

```
3V3 -> VCC     GND -> GND     SIGNAL -> ADC AIN0
```

## Example code
```python
import smbus2                                   # I2C library
from time import sleep

bus = smbus2.SMBus(1)                           # open I2C bus 1
beats = 0
was_high = False
for _ in range(100):                            # 100 readings, 0.1 s apart = 10 s
    raw = bus.read_byte_data(0x48, 0x40 | 0)    # read the signal (0-255)
    high = raw > 150                            # above this level counts as a beat
    if high and not was_high:                   # count only the moment it rises
        beats += 1
    was_high = high
    sleep(0.1)
print(beats * 6, "beats per minute")            # 10 s x 6 = 60 s
```
Move the **Signal level** slider up and down while it runs; each rise above the level counts one beat.

## In Circuitville
There is no real finger: move the **Signal level** slider yourself, up and down, to mimic beats, and write the code that counts them from an ADC reading.

## Common mistakes
- **Wrong level in the code.** If nothing counts, 150 may be above your signal. Print raw values to choose a level.
- **Counting the whole time it is high** instead of only the moment it rises.
- **Reading too slowly** and missing beats.
- **Wrong ADC address** (0x48 for the PCF8591).
- **Powering from 5 V** into a 3.3 V ADC. Stay on 3V3.

## Safety and real-life notes
This is a hobby toy, **not a medical device**. Real readings are noisy: bright room light, finger movement and pressure all disturb them.

## Try next
- Print the raw reading each loop.
- Change the level and see the count change.
- Blink an LED on every counted beat.
- Average the last three results for a steadier BPM.
