# Getting started

Circuitville has three steps: **design** a circuit on the canvas, **check** it (the Problems panel does this for you all the time), and **run** your Python code against it.

1. Drag the **Raspberry Pi** onto the canvas, then an **LED** and a **resistor**.
2. Click a port (a little dot) and drag to another port to make a wire.
3. Press **Run**. Your `gpiozero` code runs unchanged — the same file works on a real Pi.

**Pin numbers.** gpiozero uses *BCM* numbers (the "GPIO17" labels), not the physical position (pin 11). Toggle BCM/BOARD in the toolbar to see both.
