# Relay (KS2E-M-DC5)

**What it is.** A bare 5 V relay (no driver board) with two change-over contacts. A relay is an electrically-operated switch: a small current in a coil makes an electromagnet, which clicks a metal switch inside. Think of using a tiny push of your finger to flip a big light switch, where your finger and the switch are electrically separate. The coil needs about 36 mA, so **never** drive it straight from a GPIO pin.

**What it's for.** Switching a lamp, fan or pump that needs more current or voltage than a GPIO can handle, with the Pi and the load kept apart.

## How it works
- **Coil side:** current through the coil makes it a magnet. Above about 3.75 V (5 V rated), the magnet pulls the switch.
- **Contact side:** each of the two contact sets has three terminals. **COM** (common) is the moving part. **NO** (normally open) is disconnected from COM when idle and connects when the coil is on. **NC** (normally closed) is connected to COM when idle and disconnects when the coil is on.
- A GPIO can give only a few milliamps and 3.3 V, so a transistor (`concepts/transistor-switch`) switches the coil's current.
- When the coil is switched off it makes a voltage spike (`concepts/inductors`), so a **flyback diode** is wired backwards across the coil to absorb it.

Worked example: base current through a 1 kΩ resistor is (3.3 V - 0.7 V) / 1 kΩ ≈ 2.6 mA. A small NPN transistor like the 2N3904 (`components/npn_2n3904`) turns that into the 36 mA the coil needs.

## Pins and legs
- **Coil +** (passive): connect to 5V.
- **Coil −** (passive): connect to the transistor's collector.
- **COM 1, NO 1, NC 1** (passive): first set of contacts.
- **COM 2, NO 2, NC 2** (passive): second, independent set.

The two contact sets are separate switches that move together.

## Wiring
- **Step 1:** `Coil + -> 5V`.
- **Step 2:** `Coil − ->` collector of an NPN transistor. Transistor emitter to GND.
- **Step 3:** `GPIO17 -> 1 kohm -> transistor base`.
- **Step 4:** A diode (`components/diode`) across the coil: cathode (striped end) to `Coil +`, anode to `Coil −`.
- **Step 5 (load):** `supply + -> COM 1`, `NO 1 -> load`, load back to supply −. The load is on when the coil is energised. Use `NC` instead for a load that is on when idle.
- **Step 6:** Join the Pi GND with the transistor's emitter GND.

```
5V -> coil+ ... coil- -> collector;  emitter -> GND;  GPIO17 -> 1 kohm -> base;  diode across the coil
```

## Example code
```python
from gpiozero import OutputDevice
from time import sleep

relay = OutputDevice(17, active_high=True, initial_value=False)   # drives the transistor

while True:
    relay.on()          # coil energised: COM connects to NO, the lamp lights
    sleep(2)
    relay.off()
    sleep(2)
```
You should hear the relay click every 2 seconds, and a lamp on `NO 1` turns on and off.

## In Circuitville
The relay clicks when the coil sees at least 3.75 V.

## Common mistakes
- **Driving the coil straight from a GPIO.** It draws about 36 mA, which can damage the pin. Use a transistor.
- **Missing flyback diode.** The spike can damage the transistor.
- **Diode backwards.** It conducts when it should not (`components/diode`).
- **Missing common GND** between the Pi and the transistor emitter.
- **Coil on 3.3 V.** It needs about 3.75 V or more, so 5 V.
- **Swapping NO and NC** and getting a load that is on when you expect off.

## Safety and real-life notes
Never switch mains voltage on a breadboard. Only use contacts within their rating (check the data sheet), and treat mains as a job for a qualified person with a proper enclosed relay module. Relays click, wear out and are slow compared with transistors.

## Try next
- Switch a lamp or LED circuit with `NO 1`.
- Switch the same load with `NC 1` and compare.
- Use the second contact set for an indicator LED.
- Turn the relay on with a push button.
