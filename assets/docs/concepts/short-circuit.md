# Short circuits

A short circuit is a wire with (almost) no resistance between two points at different voltages, e.g. 3V3 straight to GND. Huge current flows, parts overheat, and the Pi can reset or break.

Rule of thumb: between any two different voltages there must always be something (a resistor, an LED + resistor, a button *and* a pull-up…) that limits the current.
