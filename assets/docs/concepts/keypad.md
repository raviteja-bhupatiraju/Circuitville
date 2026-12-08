# Matrix keypads: 16 keys, 8 wires
Wiring every key to its own pin would need 16 pins. A **matrix** arranges the keys in rows and columns; pressing a key joins its row wire to its column wire. To find the key, **scan**: turn on one row at a time and look at which column comes on. Row + column = key.
- Rows are outputs, columns are inputs with a **pull-down** (`pull_up=False`) so they read 0 when nothing is pressed.
- Scan quickly and give signals a moment to settle (`sleep(0.02)`).
- Remember the previous key so one long press counts once.
