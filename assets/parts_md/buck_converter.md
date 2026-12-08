# Buck converter module (LM2596)

**What it is.** A step-down **DC-DC converter**: a small board that takes a higher DC voltage and gives you a lower one that you set with a trimmer (a tiny adjustment screw). The output is 1.25-30 V at up to 3 A. Unlike a linear regulator, which burns the extra voltage as heat, a buck converter switches the power on and off very fast and stores energy in a coil, so it is about **85 % efficient**. Pins: IN+, IN-, OUT+, OUT-. IN- and OUT- are common.

Analogy: a linear regulator is a tap that wastes water by letting it splash down the drain; a buck converter fills a bucket in quick gulps and wastes very little.

**What it's for.** Running 5 V parts from a 12 V adapter or battery pack, powering a Pi from a car battery, making an adjustable bench supply, driving motors at a lower voltage.

## How it works
- The input voltage must be higher than the output, by at least about 1.5 V.
- You set the output voltage (`volts`).
- The input only draws the power the output needs, plus a bit lost as heat. Power in = power out ÷ 0.85.
- **Worked example:** 12 V in, 5 V out at 1 A. Output power = 5 W. Input power = 5 ÷ 0.85 ≈ 5.9 W, so input current = 5.9 ÷ 12 ≈ **0.49 A**. A linear regulator such as the 7805 (`components/lm7805`) would draw the full 1 A from 12 V (12 W) and waste 7 W as heat.

## Pins and legs
- **IN +**: positive input, 4-35 V. Connect to the battery or adapter +.
- **IN −**: negative input. Connect to the supply −.
- **OUT +**: regulated positive output. Connect to the load +.
- **OUT −**: output ground. Connect to the load −. (Joined inside to IN −.)

## Wiring
- **Step 1:** Battery or adapter (4-35 V) to IN+/IN-.
- **Step 2:** Set the output voltage with the trimmer **before** connecting delicate loads.
- **Step 3:** Load to OUT+/OUT-.
- **Step 4:** Join the OUT- (GND) to a Pi GND if the load shares signals with the Pi.
- Schematic: `12 V + -> IN+ ... OUT+ -> load -> OUT- ... IN- -> 12 V −`.

## Example code
```python
# no Python: set the `volts` parameter instead of turning the trimmer
```

## In Circuitville
- Parameter `volts` (1.25-30 V) is the trimmer.
- The output is a stiff source (0.1 Ω) and the input draws the matching power: Pin = Pout / 0.85 + 3 mA.
- The output can never exceed Vin − 1.5 V (`buck_dropout`), shuts down below 4 V in, and flags `buck_overvoltage` (>35 V) and `buck_overload` (>3 A).
- Ripple and switching noise are not modelled.
- This supply powers plain loads (LEDs, motors, resistors, the MG996R servo) but not parts that require a real Pi 3V3/5V pin. Join GND to a Pi GND for shared signals.

## Common mistakes
- **Not setting the voltage first.** The output may be 12 V or more and fry a 5 V part. Fix: set `volts` before connecting the load.
- **Input too low.** The output cannot reach the setting (`buck_dropout`). Fix: use a supply at least 1.5 V above.
- **IN and OUT swapped.** Nothing works. Fix: read the labels.
- **Pulling more than 3 A.** `buck_overload`. Fix: use a smaller load.
- **No common GND with the Pi.** Signals fail. Fix: join the grounds.

## Safety and real-life notes
- Set the output with a multimeter (`concepts/using-meters`) before connecting anything.
- Switching converters add electrical noise; sensitive analog readings may need a capacitor.
- At high current the module gets warm.
- Never feed it more than 35 V.

## Try next
- Set `volts` to 5 and measure OUT with a voltmeter (`components/voltmeter`).
- Change `volts` to 3.3 and power an LED + resistor.
- Compare the input current with and without the converter for the same load.
- Set `volts` above input − 1.5 V and see the dropout event.
