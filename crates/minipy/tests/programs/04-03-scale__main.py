from gpiozero import TonalBuzzer
from gpiozero.tones import Tone
from time import sleep

buzzer = TonalBuzzer(17)

for note in ["C4", "D4", "E4", "F4", "G4", "A4", "B4", "C5"]:
    print("playing", note)
    buzzer.play(Tone(note))      # the note name becomes a frequency in hertz
    sleep(0.4)
buzzer.stop()
