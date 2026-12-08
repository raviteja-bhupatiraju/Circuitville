from gpiozero import TonalBuzzer, Button
from gpiozero.tones import Tone
from time import sleep

buzzer = TonalBuzzer(17, octaves=2)      # G3 is below the default one-octave range
button = Button(2)
CHIME = [("E4", 0.25), ("C4", 0.25), ("D4", 0.25), ("G3", 0.5)]       # (note, seconds)

while True:
    button.wait_for_press()
    print("Ding dong!")
    for note, length in CHIME:
        buzzer.play(Tone(note))
        sleep(length)
    buzzer.stop()
    button.wait_for_release()
