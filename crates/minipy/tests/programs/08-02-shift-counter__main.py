from gpiozero import OutputDevice
from time import sleep

data = OutputDevice(17)
clock = OutputDevice(27)
latch = OutputDevice(22)

def shift_out(byte):
    for i in range(7, -1, -1):
        data.value = (byte >> i) & 1
        clock.on()
        clock.off()
    latch.on()
    latch.off()

for n in range(32):
    shift_out(n)
    print("count", n)
    sleep(0.1)
