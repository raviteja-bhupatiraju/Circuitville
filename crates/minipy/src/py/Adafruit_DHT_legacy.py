import circuitville_hw

# The older Adafruit_DHT library: read_retry(sensor, pin) -> (humidity, temperature)
DHT11 = 11
DHT22 = 22
AM2302 = 22


def read(sensor, pin):
    r = circuitville_hw.dht(pin, sensor)
    if r is None:
        return (None, None)
    return (r[1], r[0])


def read_retry(sensor, pin, retries=15, delay_seconds=2, platform=None):
    return read(sensor, pin)
