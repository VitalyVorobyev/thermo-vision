# D-007: The budget separates what repeats from what does not

**Decision.** An error budget has three kinds of terms and never merges them into one number without showing the parts:

1. **Repeatable drift**, signed, per cause: from the `ThermalResponse`. A compensation can remove it.
2. **Uncertainty of that drift**, from the ranges of the inputs (conductances, film coefficients, `df/dT`, pupil magnification).
   A measurement or better data can reduce it.
3. **Non-repeatable drift** per thermal cycle: slip of joints, play, hysteresis. Neither the model nor a compensation removes it.
   It is a user input. If it is missing, the report says so and shows the published order of magnitude next to the total; it is never
   set to zero or filled in. A slip check per screwed joint tells the user when it matters.

**Why.** In one published study, an industrial camera returned to the same temperature five times and the image of a marker was spread
over 1.95 px, of 2.72 px total drift (Adamczyk & Nimura 2024). A budget of elastic terms alone would promise a compensation that cannot work.

**Consequences.** The published figure rests on one camera model: label it as an order of magnitude.
Reports say how much of the total a perfect compensation could remove.
