# Gas sensor (MQ-2)

**What it is.** A module with a small heated sensor that reacts to smoke and combustible gases such as LPG, methane and hydrogen. Inside is a tiny hot element: when gas molecules land on it, its resistance changes. Think of a nose that gets "stuffier" the more smoke is around. The board gives an analog output **AO** (rises with gas) and a digital output **DO** (goes **LOW** past the trimmer threshold).

**What it's for.** A kitchen smoke alert, a gas-leak demo, or a classroom air-quality monitor.

## How it works
- A heater inside warms the sensing material. This is why real sensors need a **warm-up** of a few minutes.
- Gas changes the material's resistance. The board turns this into a voltage on AO. More gas means a higher AO.
- A comparator checks the level against the trimmer screw setting. Past it, DO goes LOW (active-LOW).

Example: trimmer at 50 %. Clean air gives 15 %, so DO stays HIGH. A cloud of smoke raises it to 70 %, so DO goes LOW.

## Pins and legs
- **VCC** (power in): 3V3 here (the real heater prefers 5 V).
- **GND** (ground): Pi GND.
- **DO (digital)** (output): LOW when the gas level passes the trimmer. Connect to a GPIO.
- **AO (analog)** (output): voltage that rises with gas. Connect to an ADC such as `components/pcf8591` (`concepts/analog-inputs`).

## Wiring
- **Step 1:** `VCC -> 3V3`, `GND -> GND`.
- **Step 2:** `DO -> GPIO17`.
- **Step 3 (optional):** `AO ->` ADC.
- If you power a real module from 5 V, put a voltage divider on DO (`concepts/voltage-dividers`) before the GPIO, because DO then swings to 5 V.

```
3V3 -> VCC     GND -> GND     DO -> GPIO17
```

## Example code
```python
from gpiozero import DigitalInputDevice   # simple on/off input
g = DigitalInputDevice(17)                # DO on GPIO17
# DO is active-LOW: value 0 means gas detected
print("gas!" if not g.value else "air is fine")
```
At the default level you should see `air is fine`; raise the slider and run again to see `gas!`.

## In Circuitville
Raise **Gas concentration**. The `threshold` parameter (0-100 %, default 50) is the trimmer. In real life the sensor needs a few minutes to warm up before readings mean anything.

## Common mistakes
- **DO read backwards.** It is active-LOW.
- **DO straight to a GPIO while powered from 5 V.** DO swings to 5 V and can damage the pin (see `concepts/3v3-vs-5v`).
- **Reading right after power-on.** Wait for the warm-up.
- **DO not connected.** The pin floats (`concepts/floating-input`).
- **Expecting exact ppm numbers.** The module is uncalibrated.

## Safety and real-life notes
The heater gets hot; do not touch it. This is not a certified gas alarm. In a real leak, leave the room and ventilate.

## Try next
- Lower `threshold` to 30 and see when DO triggers.
- Turn on an LED when gas is found.
- Add a buzzer alarm.
- Read AO with an ADC and print a percentage.
