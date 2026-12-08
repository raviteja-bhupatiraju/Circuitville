import circuitville_hw


class DHTBase:
    def __init__(self, pin, use_pulseio=False):
        self._pin = pin

    # temperature / humidity are read from the sensor every time they are asked for
    def __getattr__(self, name):
        if name == "temperature":
            return self._read()[0]
        if name == "humidity":
            return self._read()[1]
        raise AttributeError("'DHT' object has no attribute '" + name + "'")

    def _read(self):
        r = circuitville_hw.dht(self._pin, self._kind)
        if r is None:
            raise RuntimeError("DHT sensor not found, check wiring")
        return r

    def exit(self):
        pass


class DHT11(DHTBase):
    _kind = 11


class DHT22(DHTBase):
    _kind = 22


class DHT21(DHTBase):
    _kind = 22
