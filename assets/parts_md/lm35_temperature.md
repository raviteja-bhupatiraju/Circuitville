# Temperature sensor (LM35)

**What it is.** A precision analog temperature chip with three legs. The output voltage is **10 mV for every degree Celsius**, with no offset: 0 °C gives 0 V, 25 °C gives 250 mV, 100 °C gives 1 V. Think of a thermometer where the "mercury level" is a voltage.

**What it's for.**
- Room or fridge thermometers.
- A thermostat that turns a fan or heater on and off.
- Logging temperature over time.

## How it works
Inside the chip, a circuit makes a voltage that rises in a very straight line with temperature. The chip scales it to exactly 10 mV per °C, so you do not need a lookup table. To turn a voltage back into a temperature, multiply by 100:
- Output 0.25 V → 0.25 × 100 = **25 °C**.
- Output 0.37 V → **37 °C**.

The Pi has no analog inputs, so Vout goes to an **ADC** chip that turns the voltage into a number (see `concepts/analog-inputs`). With a PCF8591 on 3.3 V, one step of the 8-bit reading is 3.3 V / 255 ≈ 12.9 mV, which is about **1.3 °C**. That is coarse. For finer steps use a 16-bit ADC such as `components/ads1115_adc`.

The output stays at or below 1.5 V (at 150 °C), so it is safe for a 3.3 V ADC even though the chip itself runs from 5 V.

## Pins and legs
- **+Vs**: the supply. Connect to 5 V (it needs at least 4 V to work).
- **Vout**: the signal. Connect to an ADC input (for example AIN0 of `components/pcf8591`). The chip pushes voltage out here.
- **GND**: ground. Connect to a Pi GND pin.

## Wiring
- **Step 1:** +Vs to the Pi 5 V pin and GND to GND.
- **Step 2:** Vout to the ADC's AIN0.
- **Step 3:** power the ADC from 3V3 and connect it over I2C: SDA to GPIO2, SCL to GPIO3. The ADC and sensor must share GND.

```
5V -> +Vs    Vout -> ADC AIN0    GND -> GND
```

## Example code
```python
import smbus2

bus = smbus2.SMBus(1)                         # I2C bus 1 = GPIO2/GPIO3
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
volts = raw / 255 * 3.3                       # turn the number into volts
print(round(volts * 100, 1), "C")             # 10 mV per degree: volts x 100 = degrees
```
At the default 25 °C you should see a number near 25 (steps of about 1.3 °C).

## In Circuitville
Set the **Temperature** (2-150 °C, default 25). Vout = 10 mV x T, up to 1.5 V, so it is safe for a 3.3 V ADC even when the chip runs from 5 V. On 3.3 V the part is out of spec and Circuitville gives no output. Self-heating and load errors are not simulated.

## Common mistakes
- **Reading is zero.** The sensor is on 3.3 V. It needs at least 4 V, so use 5 V.
- **Wrong temperature scale.** The formula is volts × 100, not × 1000.
- **Values jump in 1.3 °C steps.** That is the 8-bit ADC. Use a better ADC or average several readings.
- **Wrong ADC address or channel.** The PCF8591 is at `0x48`; the channel is the last number in `0x40 | channel`.
- **No common GND** between the sensor, ADC and Pi.

## Safety and real-life notes
- The legs are easy to swap: check the flat face of the TO-92 case. Reversed supply can make the chip very hot.
- The LM35 senses its own body temperature, so a long wire or a hot nearby part changes the reading.
- Long wires pick up noise. Add a 0.1 µF capacitor close to the sensor.

## Try next
- Print the temperature every second and move the slider.
- Turn an LED on when the temperature goes above 30 °C.
- Average 10 readings to smooth the result.
- Add a fan (`components/dc_fan`) switched by a transistor to make a thermostat.
