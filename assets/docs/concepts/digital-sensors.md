# Digital sensor modules
Many hobby sensors are small boards with **three pins: VCC, GND, OUT**. A comparator on the board turns the measurement into a clean HIGH/LOW on OUT.
- Power them from **3V3** unless the manual says otherwise. A module powered from 5 V often outputs **5 V**, which is unsafe for a GPIO pin.
- Some are **active-high** (HIGH = detected: PIR, touch, sound), others **active-low** (LOW = detected: IR obstacle). Read the datasheet or test it.
- Real sensors need settling time and give noisy edges: wait or *debounce* in code.
