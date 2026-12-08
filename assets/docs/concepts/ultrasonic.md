# Measuring distance with sound
Sound travels about 343 m/s. The HC-SR04 sends a pulse and times the echo; `distance = time × 343 / 2`. Its ECHO output is **5 V**, so protect the GPIO with a voltage divider (see *analog-inputs* for the formula).
