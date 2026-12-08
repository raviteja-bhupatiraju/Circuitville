from gpiozero import PWMLED
from signal import pause

led = PWMLED(17)
led.pulse(fade_in_time=1.5, fade_out_time=1.5)    # smooth up and down forever

pause()
