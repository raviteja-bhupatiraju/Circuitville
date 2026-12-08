# Diode (1N4007)

**What it is.** A one-way valve for electricity. Current flows **anode → cathode** (towards the striped end) and is blocked the other way. Think of a turnstile at a station: people can go through in one direction only.

**What it's for.** The **flyback diode** across a motor, fan or relay coil; protecting a circuit from reversed batteries; blocking current from flowing backwards.

## How it works
- Forward (anode more positive than cathode): the diode conducts, with a small voltage drop of about 0.7 V on a silicon diode like the 1N4007.
- Backward: it blocks, and almost no current flows.
- A motor or relay coil stores energy in a magnetic field. When you switch it off, the coil pushes the current to keep going and makes a high-voltage spike (back-EMF; `concepts/inductors`). Put the diode **backwards** across the coil (stripe towards +): normally it blocks, but the spike gives it somewhere safe to go.
- **Worked example:** a 5 V motor with the diode stripe to the +5 V side. While the motor runs, the diode sees 5 V on the cathode side and blocks. When the transistor turns off, the motor's wire that was at 0 V is pushed *above* the supply, and the diode conducts and absorbs the spike.

## Pins and legs
- **+ anode**: the side current enters when the diode conducts. No stripe.
- **− cathode**: the striped end. Current leaves here.
- Polarity matters: a diode wired the wrong way does the opposite job.

## Wiring
- **Step 1:** Motor or relay coil between the supply + and the transistor.
- **Step 2:** Put the diode **across** the coil, **cathode (stripe) to +**, anode to the transistor side.
- Schematic: `+5V ---+--- motor ---+--- transistor collector` with `diode anode -> collector side, diode cathode (stripe) -> +5V`.
- See `concepts/transistor-switch` and `components/dc_motor`.

## Example code
```python
# no Python: a diode is a passive part wired into the circuit
```

## In Circuitville
- No parameters. It is a standard one-way part (1N4007).
- If you switch off a motor without a diode, Circuitville warns you of the back-EMF spike.
- A diode put the wrong way round across the supply is reported as a short circuit.

## Common mistakes
- **Putting it the wrong way round.** It would short the supply (`concepts/short-circuit`). Fix: stripe towards +.
- **Using it for an LED.** A diode is not an LED. Use `components/led` with a resistor.
- **Leaving it out of a motor circuit.** Spikes can destroy the transistor. Fix: add the flyback diode.
- **Expecting full voltage across it.** It drops about 0.7 V when conducting.
- **Mixing up anode and cathode.** Fix: the stripe is the cathode.

## Safety and real-life notes
- The 1N4007 handles 1 A forward and 1000 V reverse, plenty for flyback jobs.
- A diode in series loses about 0.7 V, so it is a poor choice in low-voltage supply lines (a Schottky diode, `components/schottky_1n5819`, drops less).
- Diodes get hot if they carry more than their rated current.

## Try next
- Remove the diode from the motor project and watch Circuitville warn you.
- Put the diode backwards and see the effect.
- Add a diode in series with an LED and measure the voltages.
- Compare with `components/zener_diode`.
