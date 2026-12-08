from gpiozero import TonalBuzzer
from gpiozero.tones import Tone
from time import sleep

buzzer = TonalBuzzer(17, octaves=2)      # allow a wider range than the default one octave

while True:
    for hz in range(500, 1000, 25):          # rising
        buzzer.play(Tone(frequency=hz))
        sleep(0.01)
    for hz in range(1000, 500, -25):         # falling
        buzzer.play(Tone(frequency=hz))
        sleep(0.01)
