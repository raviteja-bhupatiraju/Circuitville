# Rotary encoders: knobs that never stop
A rotary encoder has two contacts, **A** (CLK) and **B** (DT). Turning the knob makes them open and close in a repeating pattern called **quadrature**. Which one changes first tells you the direction; counting the changes tells you how far. gpiozero's `RotaryEncoder` does the decoding and keeps `steps`.
- Many modules also have a push button (**SW**), read like any button.
- If it counts the wrong way, swap the CLK and DT pin numbers.
- Unlike a potentiometer, an encoder reports *change*, not position.
