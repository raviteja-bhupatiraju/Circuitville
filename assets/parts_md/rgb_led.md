# RGB LED

**What it is.** Three LEDs, red, green and blue, in one clear bulb. Mixing their brightness makes any colour, just like the pixels of a TV screen. It has four legs: one for each colour and one shared **common** leg.

**What it's for.** Mood lights, status indicators (green = OK, red = error), colour pickers, and temperature or distance displays that change colour. See `components/led` for the basics of a single LED.

## How it works
- Each colour is a separate LED inside the bulb. You light each through its own leg.
- A **common cathode** part shares the minus side: the common leg goes to GND and a HIGH on R, G or B lights that colour.
- A **common anode** part shares the plus side: the common leg goes to 3V3 and a LOW lights the colour (backwards!).
- With PWM (`concepts/pwm`) you can set each colour to any brightness, mixing millions of colours.

Worked example (common cathode, 3.3 V): red uses about 2 V, leaving 1.3 V for the resistor. With 220 Ω that is 1.3 ÷ 220 ≈ **6 mA**. Blue and green use about 3 V, so the resistor sees only 0.3 V and the current is only about 1.4 mA. That is why blue and green look dimmer with equal resistors.

## Pins and legs
- **R:** red LED input. Connect to a GPIO through a resistor.
- **G:** green LED input. Connect to a GPIO through its own resistor.
- **B:** blue LED input. Connect to a GPIO through its own resistor.
- **common:** the shared leg. It is the **longest** leg. For a common-cathode part connect it to GND; for a common-anode part connect it to 3V3.

## Wiring
- **Step 1:** GPIO17 → 220 Ω → R.
- **Step 2:** GPIO27 → 220 Ω → G.
- **Step 3:** GPIO22 → 220 Ω → B.
- **Step 4:** common → GND (common cathode).
- **Why separate resistors?** One resistor on the common leg makes the colours fight each other and change brightness depending on what else is lit (`concepts/current-limiting`).

```
GPIO17 -> 220 ohm -> R ; GPIO27 -> 220 ohm -> G ; GPIO22 -> 220 ohm -> B
common -> GND
```

## Example code
```python
from gpiozero import RGBLED
led = RGBLED(red=17, green=27, blue=22)   # one pin per colour
led.color = (1, 0, 0.5)                   # red + half blue = pink
```
You should see the LED glow pink. Values go from 0 (off) to 1 (full). Try `led.color = (0, 1, 0)` for pure green.

## In Circuitville
- Parameter **common**: `cathode` (common pin goes to GND) or `anode` (common pin goes to 3V3).
- For common anode parts the logic is reversed: LOW = on.

## Common mistakes
- **No light:** the common leg is not connected, or goes to the wrong rail for the type.
- **Colours inverted:** a common-anode part wired as common cathode. Set **common** to match.
- **One shared resistor on the common leg:** colours fight each other.
- **Unequal brightness:** blue and green need more voltage than red, so equal resistors give unequal brightness. Use a lower resistor for them.
- **No resistors at all:** the LED or the pin can burn out.

## Safety and real-life notes
- A real RGB LED has a limit of about 20 mA per colour; stay below.
- Look at an extremely bright LED only briefly.

## Try next
- Show red, green and blue one after another.
- Make white by using (1, 1, 1).
- Fade between colours with `led.pulse()`.
- Build a colour picker with three buttons.

## Key words
- **Common cathode / anode:** which side the three LEDs share.
- **Mixing:** combining red, green and blue to make other colours.
