# Speaker (8 Ω)

**What it is.** A small loudspeaker (0.5-3 W). Inside, a coil moves a paper cone back and forth; the moving cone pushes the air, and your ear hears that as sound. A speaker makes sound only when the voltage across it **changes** (PWM or audio): steady DC just gives a click. At 8 Ω it needs far more current than a GPIO pin can give: use an audio amplifier module (PAM8403, LM386) or a transistor, plus a series resistor for a quiet test.

**What it's for.** Tones and melodies, alarms, doorbells, simple music players, voice and sound effects once you add an amplifier.

## How it works
Pitch is how fast the voltage flips: 440 Hz means 440 back-and-forth cycles per second, which is the note A. A GPIO pin can make a **PWM** signal (`concepts/pwm`) that switches on and off at that frequency. The cone follows, and you hear a tone.

Why not just wire it to a pin? Use Ohm's law (`concepts/ohms-law`): current = 3.3 V / 8 Ω = **0.41 A**. A GPIO pin can only safely give a few milliamps. Adding a 100-220 Ω series resistor limits it: 3.3 / (8 + 220) is about 14 mA, which is quiet but safe. For real volume, an amplifier module takes the weak signal and drives the speaker from its own power.

## Pins and legs
- **+**: the signal side. Connect it (through a resistor) to the PWM GPIO pin.
- **−**: the other side. Connect it to GND.

A plain speaker has no real polarity, but marking + and − keeps several speakers moving in step.

## Wiring
- **Step 1:** GPIO17 to a 100-220 Ω resistor.
- **Step 2:** The other end of the resistor to the speaker **+**.
- **Step 3:** Speaker **−** to GND.
- **Step 4 (louder):** feed an amplifier module instead and connect the speaker to its output.

`GPIO17 -> 220 ohm -> speaker + ... speaker - -> GND`

## Example code
```python
from gpiozero import PWMOutputDevice
from time import sleep

sp = PWMOutputDevice(17, frequency=440)   # PWM at 440 Hz = the note A
sp.value = 0.5                             # 50 % duty cycle makes a tone
sleep(1)                                   # let it play for one second
sp.off()                                   # silence
```
You should see concentric rings and a "440 Hz" label for one second.

## In Circuitville
An 8 Ω resistor. It shows concentric rings and a label with the PWM frequency while a PWM pin (duty 0-100 %) drives it. A steady voltage does not sound. `speaker_direct_gpio` warns when more than 20 mA flows from a GPIO pin (8 Ω straight to 3.3 V is about 57 mA and would damage the pin). The sound is not actually played.

## Common mistakes
- **No sound, only a click.** You used a steady on/off signal. Use PWM.
- **Warning `speaker_direct_gpio`.** No series resistor (or amplifier). Add 100-220 Ω.
- **Very quiet.** That is the resistor doing its job. Use an amplifier for volume.
- **Wrong frequency.** `frequency=440` sets the pitch; `value` sets the loudness.
- **No common GND** when using an amplifier: grounds of the Pi and amplifier must be joined.

## Safety and real-life notes
Do not wire an 8 Ω speaker straight across a GPIO pin; the pin or the Pi can be damaged. A speaker is a coil, so switching it with a transistor needs a flyback diode. A loud tone in your ear hurts: start quiet.

## Try next
- Play the notes C (262 Hz), E (330 Hz), G (392 Hz) one after another.
- Make a siren by changing `frequency` in a loop.
- Play a tune from a list of frequencies.
- Compare with `components/passive_buzzer` and `components/buzzer_active`.
