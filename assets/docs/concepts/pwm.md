# PWM (pulse-width modulation)

A pin can only be fully on or off. Switching it on/off very fast and changing the fraction of time it's on (the **duty cycle**) makes an LED look dimmer, or a servo turn. `PWMLED(17).value = 0.3` means "on 30 % of the time".

Any pin can do *software* PWM. Only GPIO12, 13, 18 and 19 have *hardware* PWM, which is steadier.
