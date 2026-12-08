# Floating inputs, pull-ups and pull-downs

An input pin that isn't connected to anything is *floating*: it picks up stray electricity and reads random HIGH/LOW. To get a clear answer, give it a default level:

- **Pull-up:** a resistor to 3.3 V — the pin reads HIGH until a button connects it to GND.
- **Pull-down:** a resistor to GND — the pin reads LOW until a button connects it to 3.3 V.

The Pi has both built in. gpiozero's `Button(2)` turns on the pull-up for you, so wire the button between the pin and **GND**.
