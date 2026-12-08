# How a servo reads its angle
A hobby servo expects a pulse every **20 ms** (50 Hz). The *width* of the pulse is the command:
| pulse | angle |
|---|---|
| 0.5 ms | 0° |
| 1.5 ms | 90° |
| 2.5 ms | 180° |
`duty cycle = pulse ÷ 20 ms`, so 1.5 ms is 7.5 %. gpiozero's `Servo` defaults to 1–2 ms (about 90° of travel); pass `min_pulse_width` / `max_pulse_width` to use the full range.
Servos need their own **5 V** supply line; the signal wire is only a command.
