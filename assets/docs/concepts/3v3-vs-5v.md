# 3.3 V and 5 V

The Pi has two power rails on the header: **3V3** and **5V**. The GPIO pins themselves work at **3.3 V** and are **not 5 V tolerant**: connecting a 5 V signal to a GPIO pin can permanently damage the chip.

- Power a 5 V sensor from a **5V** pin, but make sure its *signal* wire to the Pi is 3.3 V (use a voltage divider or level shifter).
- Never connect **5V** or **3V3** to a **GPIO** pin directly.
- Never connect **5V**/**3V3** to **GND**: that's a short circuit.
