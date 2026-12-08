# L298N motor driver module

**What it is.** The red L298N board from robot-car kits. It can drive two DC motors in both directions, up to 2 A each, and has a screw terminal for the motor supply plus a small 5 V regulator on board. Think of it as a pair of strong "direction switches" controlled by a few small signals from the Pi. An H-bridge (four switches shaped like the letter H) swaps the motor's connections so it can run forwards or backwards.

**What it's for.** Robot cars, motorised toys, a pump or a fan that needs more current than the L293D (`components/l293d`) can give.

## How it works
- Pins **IN1/IN2** set the direction of motor A. IN1 HIGH and IN2 LOW is one way; the opposite is the other way. Both the same stops the motor.
- **ENA** is the enable pin for motor A. If it is HIGH, the channel is on. If you give ENA a PWM signal (`concepts/pwm`), the motor speed follows the duty cycle.
- On the board, a **jumper** (a small plastic cap) ties ENA to 5 V. While it is fitted, the channel is always on and only IN1/IN2 matter. **Remove it** to control speed with ENA. ENB and motor B work the same way.
- The chip wastes about 2 V inside, so a 9 V supply gives the motor about 7 V.
- The **5V-EN jumper** lets the on-board regulator make 5 V on the **+5V** pin from the motor supply (7 to 12 V).

Example: ENA jumper removed, ENA gets 50 % PWM. The motor sees about half the average voltage, so it spins at about half speed.

## Pins and legs
- **+12V** (power): the motor supply, battery +.
- **GND** (ground): battery minus **and** a Pi GND pin (shared).
- **+5V** (power): the regulator's 5 V output (jumper fitted, 7-12 V supply), or an input you feed yourself if the jumper is removed.
- **IN1, IN2** (inputs): direction of motor A. **IN3, IN4** (inputs): direction of motor B.
- **ENA** (input): enable and speed for motor A. **ENB** (input): the same for motor B.
- **OUT1, OUT2** (outputs): motor A. **OUT3, OUT4** (outputs): motor B.

## Wiring
- **Step 1:** Battery + to `+12V`, battery minus to `GND` **and** to a Pi GND pin.
- **Step 2:** `IN1 -> GPIO17`, `IN2 -> GPIO27`. For speed, remove the ENA jumper and wire `ENA -> GPIO18`.
- **Step 3:** Motor A on `OUT1` and `OUT2`. Motor B on `OUT3` and `OUT4`, controlled by `IN3`, `IN4`, `ENB`.
- **Step 4:** `+5V` is the regulator's output when the 5V-EN jumper is fitted (and the supply is 7-12 V). If you remove that jumper you must feed `+5V` yourself, for example from the Pi's 5 V pin.

```
GPIO17 -> IN1     GPIO27 -> IN2     GPIO18 -> ENA (jumper removed)     motor on OUT1/OUT2
```

## Example code
```python
from gpiozero import Motor
motor = Motor(forward=17, backward=27, enable=18, pwm=True)   # ENA jumper removed
motor.forward(0.5)                                            # half speed
```
You should see the motor spin at about half speed. Replace `forward(0.5)` with `backward(0.5)` to reverse.

## In Circuitville
Parameters `ena_jumper`, `enb_jumper` and `reg_jumper` are `fitted` or `removed`. About 2 V is lost inside the chip. Circuitville warns about: a GPIO wired to ENA while its jumper is fitted, ENA unwired with the jumper removed (channel never runs), the regulator jumper left on above 12 V, `+5V` fed from the Pi while the regulator also drives it, no 5 V for the logic, grounds not joined, and more than 2 A per channel. PWM on ENA is solved per phase. Simplified: the sense pins are not modelled, and the supply current is not drawn from the battery.

## Common mistakes
- **GPIO on ENA with the jumper fitted.** The jumper fights your signal. Remove it.
- **ENA unwired with the jumper removed.** The channel never runs.
- **Grounds not joined.** The motor stays off.
- **Regulator jumper left on above 12 V.** The regulator overheats; remove it and feed 5 V yourself.
- **Feeding +5V from the Pi while the regulator also drives it.** Two supplies fight.
- **Over 2 A per channel.** Use a bigger driver.

## Safety and real-life notes
The L298N wastes power as heat (about 2 V × the current), so it can get hot; the heat sink is there for that reason. Do not power a motor from the Pi's pins. Real motors also spike (`concepts/inductors`); the board has clamp diodes, but keep wires short.

## Try next
- Fit the ENA jumper and see that the speed control stops working.
- Remove it and change the speed from 0.2 to 1.0.
- Drive two motors for a robot car.
- Make a car that stops when an obstacle sensor sees a wall (`components/ir_obstacle`).
