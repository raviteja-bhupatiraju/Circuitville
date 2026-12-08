# Debouncing
A mechanical button does not switch cleanly: for a few milliseconds the contacts bounce, so one press can look like several. gpiozero's `Button` already ignores bounces shorter than `bounce_time`; pass `bounce_time=0.05` if you see double counting. With raw RPi.GPIO use `bouncetime=200` in `add_event_detect`.
