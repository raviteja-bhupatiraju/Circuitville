# Ultrasonic distance sensor (HC-SR04)

**What it is.** A sensor that measures distance with sound, like a bat. It has two round "eyes": a speaker that sends a short burst of ultrasound (too high for people to hear), and a microphone that listens for the echo. The longer the echo takes, the farther away the object. Distance = time × speed of sound ÷ 2 (÷ 2 because the sound travels there *and* back).

**What it's for.** A parking sensor, a robot that avoids walls, a water-level gauge, a "hand wave" switch, or a digital measuring tape.

## How it works
- **Step 1:** your program sends a very short pulse (about 10 microseconds) on **TRIG**.
- **Step 2:** the sensor sends out a burst of ultrasound.
- **Step 3:** **ECHO** goes HIGH and stays HIGH until the echo comes back.
- **Step 4:** the length of that HIGH pulse is the travel time.

Worked example: an object 100 cm away. Sound travels about 343 m/s (34 300 cm/s). The round trip is 200 cm, so time = 200 / 34300 ≈ 5.8 ms. The library does this maths for you. See `concepts/ultrasonic`.

## Pins and legs
- **VCC (5V)** (power in): needs **5 V**, from the Pi's 5V pin.
- **TRIG** (input): a short pulse here starts a measurement. Connect to a GPIO.
- **ECHO** (output): a 5 V pulse whose length is the echo time. Connect through a voltage divider to a GPIO.
- **GND** (ground): Pi GND.

## Wiring
- **Step 1:** `VCC -> 5V`, `GND -> GND`.
- **Step 2:** `TRIG -> GPIO23`.
- **Step 3:** `ECHO -> 1 k -> GPIO24`, and from that junction `2 k -> GND`.
- **Why the divider?** ECHO is a 5 V signal. A GPIO pin may not see more than 3.3 V. The divider gives 5 V × 2/3 = 3.3 V (`concepts/voltage-dividers`). Circuitville damages the pin if you skip the divider.

```
ECHO -> 1 kohm -> GPIO24 -> 2 kohm -> GND
```

## Example code
```python
from gpiozero import DistanceSensor              # ready-made helper for the HC-SR04
sensor = DistanceSensor(echo=24, trigger=23)     # the GPIO pins you wired
print(sensor.distance * 100, "cm")               # .distance is in metres, so x100 gives cm
```
You should see roughly the distance you set with the slider (100 cm by default).

## In Circuitville
Move the **Distance** slider (2 to 400 cm). The ECHO pin is 5 V, and Circuitville damages the GPIO if you wire it directly without the divider.

## Common mistakes
- **ECHO straight to the GPIO.** Damages the pin. Use the 1 k / 2 k divider.
- **VCC on 3V3.** The sensor needs 5 V.
- **Pins swapped in code.** `echo=24, trigger=23` must match your wires.
- **Missing common GND** between sensor and Pi.
- **Soft or slanted objects** (cloth, sharp angles) give poor echoes on real hardware.

## Safety and real-life notes
Real range is about 2 cm to 4 m, and readings jump around, so average several. Objects closer than about 2 cm cannot be measured.

## Try next
- Print the distance twice a second in a loop.
- Light an LED when something is closer than 20 cm.
- Make a buzzer beep faster as you get closer.
- Move a servo to a position that depends on the distance.
