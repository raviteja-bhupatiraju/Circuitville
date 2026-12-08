# Microphone amplifier (MAX9814)

**What it is.** An **electret microphone** (a tiny capsule that turns sound into a weak electrical signal) with an **automatic-gain-control (AGC)** amplifier. AGC is like a sound engineer who turns the volume down when it gets loud and up when it gets quiet. The output is an audio signal centred on 1.25 V.

**What it's for.**
- A clap switch or clap counter.
- A sound-level meter.
- A voice-activated light.

## How it works
Sound makes the air pressure wiggle. The microphone turns those wiggles into a tiny wobbling voltage, and the amplifier makes it bigger. A real audio signal goes both up and down, but a chip with only a positive supply can only make voltages above 0. So the amplifier puts the "silent" level at 1.25 V and lets the sound swing above and below it.

- Silence: OUT stays near **1.25 V**.
- Loud sound: OUT swings far above and below 1.25 V, many times per millisecond.

To judge loudness, you measure how far OUT is from 1.25 V. The Pi cannot read analog voltages, so OUT goes to an ADC (see `concepts/analog-inputs`). Worked example with an 8-bit ADC on 3.3 V: a reading of 97 is 97/255 × 3.3 = 1.25 V (silence). A reading of 150 is 1.94 V, so the distance from 1.25 V is 0.69 V (fairly loud).

## Pins and legs
- **VCC**: power. Connect to 3V3.
- **GND**: ground. Connect to a Pi GND pin.
- **OUT**: the audio output. Connect to an ADC input (for example AIN0 of `components/pcf8591`). The signal flows out of this pin.

## Wiring
- **Step 1:** VCC to 3V3 and GND to GND.
- **Step 2:** OUT to the ADC's AIN0.
- **Step 3:** connect the ADC to the Pi over I2C (SDA to GPIO2, SCL to GPIO3).

```
3V3 -> VCC    GND -> GND    OUT -> ADC AIN0
```

## Example code
```python
import smbus2

bus = smbus2.SMBus(1)                    # I2C bus 1 = GPIO2/GPIO3
raw = bus.read_byte_data(0x48, 0x40 | 0)     # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
level = abs(raw / 255 * 3.3 - 1.25)      # distance from the 1.25 V bias = loudness
print(round(level, 2))                   # bigger number = louder sound
```
Raise the **Sound level** slider and the printed number should grow.

## In Circuitville
Set the **Sound level** (0-100 %, default 0). Simplified: Circuitville gives a steady voltage of 1.25 V + 1 V x level instead of a fast audio waveform, so a program that takes the peak-to-peak of many samples sees zero swing. Use the distance from 1.25 V as the loudness.

## Common mistakes
- **Always sees "silence".** You are taking peak-to-peak in Circuitville. Use the distance from 1.25 V instead.
- **Reading near 0 or 255.** Wrong wiring; OUT should sit near 1.25 V in silence.
- **Clap counter misses claps.** The Pi samples too slowly to follow audio; use a threshold on the loudness number.
- **Wrong I2C address.** The PCF8591 is at `0x48`.
- **No common GND** between the module and the ADC.

## Safety and real-life notes
- A real microphone picks up audio at thousands of samples per second. A slow I2C ADC cannot capture sound waves, only the loudness roughly.
- Noise from motors and long wires pollutes a quiet signal.
- AGC makes quiet sounds seem as loud as loud ones after a moment; it is not a calibrated sound meter.

## Try next
- Print the loudness and move the slider.
- Switch an LED on when the loudness passes a threshold.
- Count claps with a counter that only increases when the loudness crosses a level.
- Make a night-light that wakes when it hears a sound.
