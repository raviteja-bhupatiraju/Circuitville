# Relay module (1 channel)

**What it is.** A switch moved by an electromagnet: you can hear it click. A small current in a coil pulls a metal lever, which opens or closes a separate circuit. It is like asking a friend to flip a light switch for you: you never touch the lamp circuit yourself. The module has an input side (VCC 5 V, GND, IN) and a switch side (COM, NO, NC). This isolation keeps your Pi apart from the load.

**What it's for.** Switching bigger or higher-voltage loads than a transistor can handle: a lamp, a fan, a pump, a heater controller, or a garden valve. Use it for timers, remote switches and automatic watering.

## How it works
- A coil of wire is energised when IN is driven (HIGH on an active-high module).
- The coil becomes an electromagnet, pulling the lever from the NC contact to the NO contact.
- **COM** is the common (middle) terminal.
- **NO** (normally open) is connected to COM only when the relay is **ON**.
- **NC** (normally closed) is connected to COM when the relay is **OFF**.
- On the board, a transistor and flyback diode already drive the coil, so a Pi pin can control it directly.

Worked example: the coil needs about 70 mA at 5 V. A Pi pin can't supply that, but the module's input only needs a few milliamps (an opto-isolator or transistor), so GPIO17 is fine.

## Pins and legs
- **VCC (5V):** power for the coil. Connect to the **5V** pin, not 3V3.
- **GND:** connect to a Pi GND.
- **IN:** the control signal from a GPIO. Which level turns it on depends on the **trigger** setting.
- **COM:** the common contact. Connect one side of the load circuit here.
- **NO:** connect here if the load should be on only when the relay is energised.
- **NC:** connect here if the load should be on when the relay is off.

## Wiring
- **Step 1:** VCC to the Pi's **5V** pin, GND to GND.
- **Step 2:** IN to GPIO17.
- **Step 3:** Connect a low-voltage supply's + wire to COM.
- **Step 4:** Connect NO to the load's + side; the load's other side goes to the supply's −.

```
5V -> VCC ; GND -> GND ; GPIO17 -> IN
Supply(+) -> COM ; NO -> load -> Supply(-)
```

## Example code
```python
from gpiozero import OutputDevice
relay = OutputDevice(17)       # active-high module
relay.on()                     # coil energised: you hear a click, NO closes
```
You should hear a click and see the load turn on. `relay.off()` clicks again. For an active-low module use `OutputDevice(17, active_high=False)`.

## In Circuitville
- Parameter **trigger**: `high` (energises when IN is HIGH) or `low` (many modules are active-low).
- The switch side is completely separate from the input side, so the load circuit can be on its own supply.

## Common mistakes
- **No click, nothing happens:** powered from 3V3. The coil won't pull in; use 5 V.
- **Works backwards:** many modules are *active-low*. Set `trigger` to `low` or use `active_high=False`.
- **Load stays off:** you wired it to NC or COM only; use COM and NO.
- **Missing common GND** between Pi and module.
- **Rattling:** supply too weak for the coil.

## Safety and real-life notes
- **Never wire mains yourself.** Use low-voltage loads while learning. Mains can kill.
- Relay contacts are rated (for example 10 A at 250 V AC); never exceed it.
- The clicking wears out contacts after many thousands of switches; use a transistor or MOSFET for fast switching.
- Inductive loads such as motors create sparks at the contacts; add a flyback diode across the load.

## Try next
- Switch an LED circuit with the relay.
- Toggle it every 2 seconds.
- Make an active-low module work by changing **trigger**.
- Use the NC contact to make a lamp that is on by default.

## Key words
- **COM / NO / NC:** common, normally open, normally closed.
- **Coil:** the wire loop that becomes a magnet.
- **Active-low:** turns on when the input is LOW.
