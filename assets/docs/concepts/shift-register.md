# Shift registers: more outputs from fewer pins
Running out of GPIO pins? A **74HC595** takes data in *serially* and gives it out in *parallel*.

1. Put one bit on **DS**.
2. Pulse **SHCP** (shift clock): the chip shifts every stored bit along and takes your bit in.
3. Repeat 8 times.
4. Pulse **STCP** (latch): the 8 stored bits appear on Q0–Q7 together.

The first bit you send ends up on **Q7**, the last on **Q0**. Because the latch is separate, the outputs don't flicker while you shift.
