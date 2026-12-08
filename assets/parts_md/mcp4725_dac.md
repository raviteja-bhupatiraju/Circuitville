# 12-bit DAC (MCP4725)

**What it is.** The opposite of an ADC. You send a number from 0 to 4095 and the chip puts out that fraction of its supply voltage on `VOUT`. A **DAC** (digital-to-analog converter) is like a dimmer knob that you turn by typing a number. Useful for a variable reference voltage, test signals, or slow waveforms.

**What it's for.**
- A programmable voltage source to test other parts (for example feed an ADC).
- Slow waveforms such as a sine or triangle wave.
- Controlling things that take 0-3.3 V or 0-5 V, such as a motor driver's speed input.

## How it works
Digital pins can only be HIGH or LOW. A DAC fills the space between with 4096 steps. **12-bit** means 2^12 = 4096 different values.

The output is: supply × code / 4096.
- At 3.3 V supply and code 2048 (half), VOUT = 3.3 × 2048 / 4096 = **1.65 V**.
- Each step is 3.3 V / 4096 ≈ **0.8 mV**, very smooth.
- At 5 V supply, full scale is nearly 5 V.

The Pi tells the chip the number over I2C (see `concepts/i2c`). The chip also has a small memory (**EEPROM**) that can remember a value across power-offs.

This is different from PWM (`concepts/pwm`): PWM switches quickly between 0 and 3.3 V to fake an average, while a DAC gives a true steady voltage.

## Pins and legs
- **VCC**: power. Connect to 3V3 (or 5 V; the output then scales with the supply).
- **GND**: ground. Connect to a Pi GND pin.
- **SDA**: I2C data. Connect to GPIO2.
- **SCL**: I2C clock. Connect to GPIO3.
- **VOUT**: the analog output. Connect to whatever you want to drive. Voltage flows out of here (it is a weak source, so do not load it heavily).

## Wiring
- **Step 1:** VCC to 3V3 and GND to GND.
- **Step 2:** SDA to GPIO2 and SCL to GPIO3.
- **Step 3:** VOUT to the thing you want to drive, for example an ADC input or an LED with a resistor.
- **Step 4:** check the address. On Adafruit's board it is 0x62 (0x63 with A0 high); other variants use 0x60-0x61.

```
3V3 -> VCC    GND -> GND    SDA -> GPIO2    SCL -> GPIO3    VOUT -> target
```

## Example code
```python
import board, busio, adafruit_mcp4725
i2c = busio.I2C(board.SCL, board.SDA)     # open the I2C bus
dac = adafruit_mcp4725.MCP4725(i2c)       # address 0x62
dac.normalized_value = 0.5                # half of VCC (1.65 V on 3.3 V)
dac.raw_value = 4095                      # full scale (almost all of VCC)
```
Measure VOUT or feed it to an ADC. You should see 1.65 V first, then about 3.3 V.

## In Circuitville
- Set the **address** parameter (default 98 = `0x62`; options 0x60-0x63). It replaces the A0 pin.
- Understands fast mode (2 bytes, with the power-down bits), "write DAC register" (0x40) and "write DAC and EEPROM" (0x60), and a 5-byte read-back (ready bit, DAC value, EEPROM value). The EEPROM ships at mid-scale and is loaded at power-up.
- `VOUT` = supply x code / 4096 behind about 5 ohm. Power-down modes pull `VOUT` to ground through 1 kohm, 100 kohm or 500 kohm.
- EEPROM writes are instant (no busy time).

## Common mistakes
- **Nothing happens.** Wrong address. Scan the I2C bus; the default is `0x62`.
- **Output only 0 V.** The chip is in a power-down mode, or VCC is missing.
- **Value does not match.** `normalized_value` is 0-1, `raw_value` is 0-4095. Mixing them up gives wrong voltages.
- **VOUT sags.** The load is too heavy. The output has about 5 Ω of internal resistance and is meant for light loads. Use an op-amp buffer for more current.
- **Expecting more than VCC.** The output can never exceed the supply.

## Safety and real-life notes
- VOUT is not a power output. It is for signals, not motors or lamps.
- Writing the EEPROM too often wears it out on a real chip (about a million writes).
- On 5 V supply, do not send VOUT straight into a 3.3 V Pi pin.

## Try next
- Set `normalized_value` to 0, 0.25, 0.5, 0.75 and 1 and note VOUT each time.
- Make a staircase: loop `raw_value` from 0 to 4095 in steps of 512.
- Read VOUT with an ADC (such as `components/pcf8591`) and check the numbers.
- Build a slow triangle wave with a loop.
