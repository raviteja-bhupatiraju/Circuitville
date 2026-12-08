# Passive buzzer

**What it is.** A tiny speaker element. Unlike the *active* buzzer (`components/buzzer_active`), it has no tone generator inside: **you** supply the pitch by switching the pin on and off quickly. Think of a drum: it only makes a sound when you hit it, and how fast you hit it sets the note. The speed is the **frequency**, measured in hertz (Hz). 440 Hz is the musical note A4.

**What it's for.** Playing melodies, door chimes, alarms with a rising siren, game beeps, or keypad tones. If you want just one fixed beep, use an active buzzer instead.

## How it works
- A thin disc (or coil) moves each time the voltage changes.
- Each move pushes the air, which you hear as sound.
- Switching 440 times a second gives a 440 Hz tone. Switching faster gives a higher pitch.
- A steady HIGH only moves the disc once (a click), so a changing signal is needed. This is done with PWM (`concepts/pwm`): the pin alternates between HIGH and LOW.

Worked example: for note A4 (440 Hz) the pin must flip every 1 ÷ 440 ≈ 2.3 ms. The library does this for you.

## Pins and legs
- **+ (plus):** connect to the GPIO pin. The signal enters here.
- **− (minus):** connect to GND.

The + leg is marked on the case and is usually the longer leg on a bare part.

## Wiring
- **Step 1:** GPIO17 → buzzer +.
- **Step 2:** Buzzer − → GND.
- **Step 3 (optional):** a resistor in series for a softer sound. Real parts are happy with 3.3 V.

```
GPIO17 -> buzzer(+) ... buzzer(-) -> GND
```

## Example code
```python
from gpiozero import TonalBuzzer
from gpiozero.tones import Tone
b = TonalBuzzer(17)      # buzzer on GPIO17
b.play(Tone("A4"))       # play note A4 (440 Hz)
```
You should hear a steady note (turn the sound icon on in Circuitville's toolbar). Use `b.stop()` to silence it. For notes outside one octave use `TonalBuzzer(17, octaves=2)`.

## In Circuitville
- Parameter **ohms** (default 42) is the buzzer's coil resistance.
- It makes whatever pitch you drive it at (PWM frequency).
- Turn the sound icon on in the toolbar to hear it.

## Common mistakes
- **Only a click:** a steady HIGH makes no tone. Use `TonalBuzzer` or PWM.
- **Used an active buzzer by mistake:** it ignores your pitch and just beeps.
- **Nothing at all:** + and − not connected to a pin and GND, or sound is muted.
- **Note too low or high:** very low or very high pitches are quiet; mid notes sound best.
- **Powered separately without common GND:** join the grounds.

## Safety and real-life notes
- Most small buzzers work at 3.3 V directly, but bigger ones need a transistor (`components/npn_2n3904`).
- Very high-pitched tones for long periods are tiring for ears.

## Try next
- Play a scale (C4, D4, E4 ...) with `sleep(0.3)` between notes.
- Play a short tune.
- Make a siren that sweeps up and down.
- Add a button (`components/button`) that plays a note while held.

## Key words
- **Frequency:** how many times per second something repeats, in Hz.
- **Pitch:** how high or low a note sounds.
