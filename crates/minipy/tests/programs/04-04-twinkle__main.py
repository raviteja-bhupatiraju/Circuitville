from gpiozero import TonalBuzzer
from gpiozero.tones import Tone
from time import sleep

buzzer = TonalBuzzer(17)

# (note, beats) pairs: the tune is just data
tune = [("C4", 1), ("C4", 1), ("G4", 1), ("G4", 1), ("A4", 1), ("A4", 1), ("G4", 2),
        ("F4", 1), ("F4", 1), ("E4", 1), ("E4", 1), ("D4", 1), ("D4", 1), ("C4", 2)]
BEAT = 0.3

for note, beats in tune:
    buzzer.play(Tone(note))
    sleep(beats * BEAT * 0.9)     # sound for most of the beat...
    buzzer.stop()
    sleep(beats * BEAT * 0.1)     # ...then a tiny gap so repeated notes are separate
print("done")
