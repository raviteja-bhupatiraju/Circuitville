import csv, time
from w1thermsensor import W1ThermSensor

sensor = W1ThermSensor()                      # finds the DS18B20 on the 1-Wire bus (GPIO4)
print("Sensor", sensor.id)

with open("log.csv", "a", newline="") as f:
    writer = csv.writer(f)
    for sample in range(5):
        celsius = sensor.get_temperature()
        writer.writerow([sample, round(celsius, 2)])
        f.flush()
        print(f"Logged {celsius:.1f} C")
        time.sleep(1)
print("Saved log.csv")
