# I²C: many chips on two wires
I²C connects several devices to the Pi with just **SDA** (data) and **SCL** (clock), on GPIO2 and GPIO3. The Pi is the *controller*; each device has a 7-bit **address** (the LCD 0x27, the ADC 0x48, the clock 0x68…). Every message starts with an address; only that device answers.
- The Pi board already has pull-up resistors on SDA/SCL.
- Two devices with the same address clash. Circuitville's checker flags that.
- **`i2cdetect`** idea: try every address and see who answers (the *I²C scanner* project). A missing answer means wrong wiring, no power, or the wrong address: Python raises `OSError: [Errno 121] Remote I/O error`.
- Use the **Bus** tab (under the canvas) to watch every transaction.
