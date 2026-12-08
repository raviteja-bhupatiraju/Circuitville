# Stepper motors
A stepper has several coils. Energising them in order pulls the rotor from one position to the next, so it turns by an exact amount without any feedback.
The 28BYJ-48 has a gearbox: **4096 half-steps** (or 2048 full steps) per turn of the output shaft. Wait ≈2 ms between steps; faster and it stalls. Reverse the order to reverse the direction. De-energise all coils when finished so it doesn't get hot.
