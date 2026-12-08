import smbus2
bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
found = []
for address in range(0x03, 0x78):            # the 7-bit addresses I2C allows
    try:
        bus.read_byte(address)               # a device that exists answers (ACK)
        found.append(address)
    except OSError:                          # nobody home: Errno 121
        pass

print(f"Found {len(found)} device(s):", ", ".join(hex(a) for a in found))
