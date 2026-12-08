# Sound sensor

**What it is.** A microphone with a comparator: OUT goes HIGH when the noise passes a threshold (set by a little screw on real modules). A *comparator* is a chip that answers one yes/no question: "is the input above the limit?". Think of a doorbell that rings only if someone knocks loudly enough.

**What it's for.** A clap switch for a lamp, a "someone is noisy" light, a baby-monitor alert, a trigger for a camera or an alarm.

## How it works
- **Step 1:** The microphone turns air vibrations into a tiny, wobbling voltage.
- **Step 2:** An amplifier makes the wobble bigger.
- **Step 3:** The comparator checks whether the loudness is above the trimmer setting. If yes, OUT is driven HIGH (3.3 V); otherwise LOW (0 V).

Because the output is digital (just HIGH or LOW), it tells *loud* from *quiet* and nothing more. It cannot tell a clap from a shout or a song.

Because it actively drives OUT both high and low, no pull resistor is needed on the GPIO (see `concepts/digital-sensors`).

## Pins and legs
- **VCC**: power. Connect to 3V3.
- **OUT**: the yes/no output, HIGH on a loud noise. Data flows from the sensor to the Pi. Connect to a GPIO.
- **GND**: ground.

## Wiring
- **Step 1:** VCC to 3V3, GND to GND.
- **Step 2:** OUT to GPIO17.

`3V3 -> VCC`, `OUT -> GPIO17`, `GND -> GND`

## Example code
```python
from gpiozero import DigitalInputDevice

mic = DigitalInputDevice(17)                  # OUT is on GPIO17
mic.when_activated = lambda: print("clap!")   # runs each time OUT goes HIGH
```
Press and hold the sensor on the canvas: "clap!" appears in the console.

A clap switch that toggles a lamp (a short `bounce_time` ignores the echo of one clap):

```python
from gpiozero import DigitalInputDevice, LED
from signal import pause

mic = DigitalInputDevice(17, bounce_time=0.3)    # ignore echoes for 0.3 s
led = LED(27)

mic.when_activated = led.toggle                  # each clap flips the lamp
print("Clap to toggle the light")
pause()                                          # keep the program running
```

## In Circuitville
Press and hold the sensor on the canvas to make a loud noise.

## Common mistakes
- **Expecting it to recognise words or music.** It only tells loud from quiet.
- **One clap triggers many times.** Echoes and ringing. Use `bounce_time` as above.
- **It never triggers.** The trimmer is turned too far; turn it until it just stops triggering in silence, then a bit further.
- **Triggers constantly.** The trimmer is too sensitive, or the module is near a noisy fan.
- **Powered from 5 V** while OUT goes to a GPIO: OUT then swings to 5 V (`concepts/3v3-vs-5v`).

## Safety and real-life notes
Real modules differ in polarity and sensitivity. Some have an extra analog pin that gives the raw loudness. For a proper microphone input with a measurable level, see `components/mic_max9814`.

## Try next
- Print "clap!" and count the claps.
- Toggle an LED on each clap.
- Require two claps within one second to turn the light on.
- Add a buzzer or an LED bar that reacts to each clap.
