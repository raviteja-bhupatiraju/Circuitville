# Battery / DC supply

**What it is.** The energy source of a circuit. It keeps a fixed **voltage** between its two terminals and pushes **current** out of the **+** terminal, round the circuit, and back into **−**. Think of a pump in a loop of water pipes: the pump gives the push (voltage), and the water that flows is the current.

**What it's for.** Powering everything in your first circuits: LEDs, motors, buzzers and sensors, away from the Pi's own pins.

## How it works
- **Voltage** is measured in volts (V). A 9 V block battery, or six 1.5 V AA cells in a row (6 × 1.5 = 9 V).
- Circuitville treats the **− terminal as 0 V**: every other voltage in the circuit is measured relative to it.
- Current can only flow if there is a complete loop from + to − (`concepts/electricity-basics`).
- How much current flows depends on what you connect: I = V ÷ R (`concepts/ohms-law`). **Worked example:** 9 V across 1 kΩ gives 9 mA. 9 V across 100 Ω would be 90 mA.

## Real batteries
- They have a little **internal resistance** (the `ohms` setting). Draw a lot of current and the voltage sags. **Example:** a 9 V battery with 0.5 Ω supplying 200 mA loses 0.5 × 0.2 = 0.1 V, so you get 8.9 V.
- They can only supply so much current (`max_ma`). A **short circuit** (nothing but wire between + and −) demands far more: the battery and wires get hot. Circuitville shows an error when that happens (`concepts/short-circuit`).

## Pins and legs
- **+ (positive)**: current leaves from here. Connect it to the start of your circuit (for example a resistor feeding an LED anode).
- **− (negative, 0 V)**: current returns here. Connect it to the end of the circuit and to a Pi GND if you share signals with the Pi.

## Wiring
- **Step 1:** `battery + -> resistor -> load`.
- **Step 2:** `load -> battery −`.
- Schematic: `battery + -> 330 ohm -> LED anode ... cathode -> battery −`.
- Never connect + directly to − (`concepts/short-circuit`).
- If using the Pi too, join the battery − to a Pi GND so both share a common 0 V.

## In Circuitville
- Parameters: `volts` (voltage between + and −), `ohms` (internal resistance, default 0.5), `max_ma` (the most current it can safely supply, default 500).
- Over `max_ma` Circuitville warns you; a direct short shows an error.
- The default is 9 V. Change `volts` to see how brightness and speed change.

## Common mistakes
- **Connecting + straight to − with only wire.** Short circuit, overheating. Fix: always have a load or resistor in the path.
- **No resistor for an LED.** The LED burns out at 9 V. Fix: add a resistor (`concepts/current-limiting`).
- **Wrong polarity on LEDs, diodes, capacitors.** They stay off or get damaged. Fix: check the + / − markings.
- **Connecting 9 V to a Pi pin.** Can destroy the Pi. Fix: the Pi pins only take 3.3 V (`concepts/3v3-vs-5v`).
- **Not sharing GND with the Pi.** Signals do not work. Fix: join the − to a Pi GND.

## Safety and real-life notes
- Real batteries have capacity measured in mAh: a 500 mAh battery giving 100 mA lasts about 5 hours.
- Shorted lithium batteries can catch fire. Never short them.
- Do not mix old and new cells; do not charge non-rechargeable ones.

## Try next
- Set `volts` to 3, 5 and 12 and watch what happens to the LED and the meters.
- Measure the current with an ammeter (`components/ammeter`).
- Raise the internal resistance (`ohms`) and watch the voltage sag with a load.
- Put two batteries in series by hand to get double the voltage.
