# The transistor as a switch

A **bipolar transistor (NPN)** has three legs: **base (B)**, **collector (C)** and **emitter (E)**.

- A **small current into the base** lets a **much bigger current** flow from collector to emitter.
- With the base current at zero it is **off**: no current from C to E.
- It is like a tap that you turn with a tiny effort.

## What you need to build a switch
1. The load (LED + resistor, motor…) goes between the supply **+** and the **collector**.
2. The **emitter goes to 0 V**.
3. The base is driven through a **base resistor** from the control signal. The base-emitter junction is a diode that needs about **0.7 V** to conduct, and the resistor sets the base current: `I_B = (V_control − 0.7) ÷ R_base`.
4. The load current is set by the load, not by the transistor: it can be up to about **β × I_B** (β ≈ 100 for a 2N2222). Give the base enough current: ten times the load current ÷ β is a good rule.

## Why bother
A light sensor, a button or a tiny timing circuit can only supply a few tenths of a milliamp. The transistor lets that control a lamp, a buzzer or a motor.
