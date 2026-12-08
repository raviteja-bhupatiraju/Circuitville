# TB6612FNG motor driver

**What it is.** A modern dual motor driver (1.2 A per motor, 3.2 A peak) that wastes far less power than the L293D/L298N (about 0.2 V). Each motor has two direction pins and one PWM pin, and one `STBY` pin switches the whole chip on or off. Think of it as two electronic "reversing switches with a dimmer": the Pi sends tiny signals, the chip does the heavy lifting from a separate battery.

**What it's for.** Robot car wheels (two motors, forward/back/turn), a motorised fan with speed control, any small DC motor that must run in both directions. Compare `components/l293d`, `components/l298n_module` and `components/drv8833_module`.

## How it works
A motor spins one way when current flows through it in one direction and the other way when you reverse the current. The chip contains an **H-bridge** per motor: four switches arranged in an "H" with the motor in the middle. Closing two diagonal switches sends current one way; the other two, the other way.

- The two direction pins (**AIN1**, **AIN2**) choose which switches close.
- The **PWM** pin switches the power on and off very fast, so the motor sees an average: 50 % duty gives about half speed (`concepts/pwm`).
- **STBY** is the master enable: low turns everything off.

The truth table for one motor (IN1, IN2, PWM):
- **H, L, H**: clockwise.
- **L, H, H**: counter-clockwise.
- **H, H, any**: short brake (motor leads shorted together, it stops quickly).
- **H/L, L/H, with PWM low**: short brake.
- **L, L, any**: stop (outputs off, motor coasts).

Because the logic supply and the motor supply are separate, a 3.3 V Pi can control a 9 V motor.

## Pins and legs
- **STBY**: standby. High = chip on. Tie to 3V3 or a GPIO set high.
- **AIN1, AIN2**: direction inputs for motor A. From GPIOs.
- **PWMA**: speed input for motor A. From a PWM GPIO.
- **BIN1, BIN2, PWMB**: the same for motor B.
- **AO1, AO2**: motor A outputs. Connect the motor between them.
- **BO1, BO2**: motor B outputs.
- **VM**: motor supply (2.5-13.5 V), from the battery plus.
- **VCC**: logic supply, 3.3 V from the Pi is fine (2.7-5.5 V).
- **GND**: ground, to the battery minus **and** the Pi GND.

## Wiring
- **Step 1:** VM to the battery +, GND to the battery − and to a Pi GND.
- **Step 2:** VCC to 3V3. STBY to 3V3 (or a GPIO).
- **Step 3:** AIN1, AIN2, PWMA to three GPIOs. The motor between AO1 and AO2.
- **Step 4:** For a second motor repeat with BIN1, BIN2, PWMB and BO1/BO2.

`GPIO17 -> AIN1, GPIO27 -> AIN2, GPIO22 -> PWMA, GPIO23 -> STBY ; motor between AO1 and AO2`

## Example code
```python
import RPi.GPIO as GPIO

GPIO.setmode(GPIO.BCM)                  # use GPIO numbers
for p in (17, 27, 22, 23):
    GPIO.setup(p, GPIO.OUT)             # AIN1, AIN2, PWMA, STBY
GPIO.output(23, 1)                      # STBY high: chip on
GPIO.output(17, 1); GPIO.output(27, 0)  # AIN1 high, AIN2 low: clockwise
pwm = GPIO.PWM(22, 1000)                # 1 kHz PWM on PWMA
pwm.start(50)                           # 50 % duty: about half speed
```
The motor should spin one way at about half speed. Swap the values on pins 17 and 27 to reverse it.

## In Circuitville
The truth table above is modelled including the short brake (both outputs pulled to ground, so the motor is shorted). STBY unwired or low switches everything off (reported). `VCC` outside 2.7-5.5 V, grounds not joined, no motor supply and over 1.2 A per channel are reported. Simplified: current limit/thermal shutdown and the internal drop beyond a small output resistance are not modelled.

## Common mistakes
- **Nothing turns.** STBY is floating or low.
- **No motor power.** VM is not connected; VCC only powers the logic.
- **Grounds not joined.** The battery GND must meet the Pi GND.
- **Wrong direction.** Swap the motor wires or the AIN1/AIN2 values.
- **Motor only runs at full speed.** PWMA is held high instead of using PWM.
- **VM wired to the Pi's 3V3.** The motor gets too little power.

## Safety and real-life notes
Keep the motor within 1.2 A continuous. Add decoupling capacitors if the motor makes the logic reset. A stalled motor draws a lot more current than a spinning one.

## Try next
- Spin forward for 2 seconds, brake, then reverse.
- Change `pwm.start(50)` to 25 and 100 and compare the speed.
- Try other duty values in `pwm.start(...)`, such as 25 and 75.
- Drive two motors like a little car.
