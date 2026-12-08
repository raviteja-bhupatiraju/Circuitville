# ULN2003 Darlington array

**What it is.** Seven transistor switches in one chip. A HIGH on `INx` pulls `OUTx` down to ground, which switches on whatever is connected between the supply and that output: a relay, a solenoid, a small motor or the coils of a 28BYJ-48 stepper. It only **sinks** current (500 mA per channel) and it cannot output a high. Think of seven "taps to ground" that a tiny signal can open.

**What it's for.** Driving relays, small motors and steppers (`components/stepper_28byj48`), solenoids (`components/solenoid`), or a row of LED strings from just a few GPIO pins.

## How it works
Each channel is a **Darlington pair**: two transistors connected so a tiny current at the input becomes a large current at the output (`concepts/transistors-basics`). When the input goes above about 2.5 V, the output is connected to ground. When it is low, the output is disconnected (it "floats").

Current only flows if the load has power on its other side. That is why the load connects between its + supply and the OUT pin: the chip **sinks** current to ground. It cannot push a high out.

Coils create a voltage spike when switched off (`concepts/inductors`). The chip contains seven flyback diodes, joined to the **COM** pin. Connect COM to the load's + supply and the spike goes safely back there.

Worked example: a 5 V relay coil of 70 Ω draws 5 / 70 = 71 mA, well within 500 mA. The chip drops about 1 V, so the coil sees about 4 V.

## Pins and legs
- **IN1 ... IN7**: the control inputs. 3.3 V from a GPIO is enough. HIGH = switch on.
- **OUT1 ... OUT7**: the open-collector outputs. Connect one end of each load here.
- **COM (flyback)**: joins the flyback diodes. Connect to the load's + supply.
- **GND**: ground. Connect to the Pi GND and the load supply's minus.

## Wiring
- **Step 1:** GND to the Pi GND (and the load supply's minus).
- **Step 2:** Load + side to its supply (for example 5 V); load other side to `OUTx`.
- **Step 3:** COM to the same + supply.
- **Step 4:** `INx` to a GPIO.

`GPIO17 -> IN1 ; 5 V -> relay coil -> OUT1 ; 5 V -> COM ; GND -> GND`

## Example code
```python
from gpiozero import OutputDevice

relay_coil = OutputDevice(17)     # IN1; the coil sits between 5 V and OUT1
relay_coil.on()                   # IN1 high: OUT1 pulls to ground, the coil is energised
```
You should see the load switch on.

## In Circuitville
When an input is above about 2.5 V the output is pulled to ground through roughly 1 V of saturation (2.8 ohm equivalent). If a coil load is switched off while `COM` is not connected, Circuitville warns. Over 500 mA per channel and a ground not joined to the Pi's are reported. Simplified: the input base current is not drawn from the GPIO pin.

## Common mistakes
- **Load between OUT and GND.** It won't work: the chip only pulls the output low. Put the load between + supply and OUT.
- **COM not connected.** A coil switched off warns of a flyback spike.
- **Grounds not joined.** The Pi GND and the load supply's minus must meet.
- **Expecting a HIGH output.** Outputs are only "grounded" or "open".
- **More than 500 mA per channel.** Overload; use a larger driver or a MOSFET.

## Safety and real-life notes
All seven channels together should stay below the chip's total rating (heat). Real chips drop about 1 V, so a 5 V coil sees only about 4 V. They also get warm with large currents.

## Try next
- Switch a relay with it and listen to the click.
- Turn on two outputs at the same time.
- Drive the 28BYJ-48 stepper through it.
- Use IN1-IN3 to switch three LED strings.
