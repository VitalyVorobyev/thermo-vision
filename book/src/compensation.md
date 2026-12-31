# Compensation

**Question.** Can the drift be corrected during operation, with a few thermometers?

## Approaches

| Approach | For | Against |
|---|---|---|
| Wait for warm-up, control the temperature | needs no model | time, power; ambient changes remain |
| Fit the drift to one temperature | simple | the same reading can belong to different states |
| **Fit the drift to several temperatures** | covers several causes | needs well-chosen sensors and varied training data |
| Physical model, driven by temperatures or loads | few free values; can extrapolate | needs the model |
| Correction from the images themselves | needs no thermometers | blind to baseline and scale |

Machine tools have the longest experience; [Mayr et al. (2012)](references.md#mayr-2012) review it. For cameras, [Adamczyk et al. (2018)](references.md#adamczyk-2018) and
others fit polynomials of measured temperatures to the image drift.

## What a few sensors can know

$k$ sensors distinguish at most $k$ patterns of temperature. A pattern that moves the camera but changes no sensor reading remains uncorrected. Sensors should
sit where they reveal the patterns that *move* something, not where it is hottest. [Van der Sanden & Philips (2013)](references.md#vandersanden-2013) choose positions in this way from a finite element
model: they rank patterns by their effect on the displacement, and then choose sensors that keep the amplification of noise low. [Koevoets & Dekkers (2011)](references.md#koevoets-2011) describe the
related method that computes displacement directly from the sensors. The good results of the first study (a residue of 1 to 8 %) come from a simulation.

## More sensors can make it worse

[Wei et al. (2023)](references.md#wei-2023) collected 46 series over one year on a machine tool. With more sensors, the fit to the training data improved from 4.0 to 1.9 µm, while
the coefficients changed their signs, a warning that they no longer mean anything. Training data that covered different conditions reduced the prediction error from 4.4 to 2.8 µm, more than the choice
between models did: a regularised linear model reached 2.8 µm and a recurrent neural network 3.5 µm. In the study of [Liu et al. (2022)](references.md#liu-h-2022), a regularised linear
model reached 8.7 µm on new data and neural networks 16 to 22 µm.

The cause is similar readings. If two sensors correlate with 0.99, the uncertainty of their coefficients grows by a factor of 7 (*computed here*).

**Our choice.** A linear model with regularisation on few sensors, placed by means of the thermal response. It is judged only by load histories that were not used for the fit, and these
must include a warm-up *and* a change of the ambient temperature.

## Warm-up is the hard case

A thermometer and a deformation do not follow the same clock. In a steady state, one number may describe the device. During warm-up, the same reading occurs in a different
state. The polynomial of [Adamczyk & Nimura (2024)](references.md#adamczyk-2024) is valid only in thermal equilibrium, as the authors state. A model with memory, such as the thermal network itself, is
the natural solution.

## Images and thermometers complement each other

[The measurement chapter](measurement.md#what-a-stereo-system-can-notice-by-itself) shows that a stereo rig sees a pitch clearly in its own images and a roll weakly, but not a longer baseline, a changed common scale or a
small convergence. The thermal model predicts exactly these. A combination should therefore do better than either. This is a hypothesis; we have not tested it.

## The floor

What does not repeat cannot be compensated. An estimate of the possible gain must subtract it first:

$$\text{remaining error} \;\geq\; \text{non-repeatable drift} .$$

The error of the measurements used for the fit comes on top. If both are independent, they combine as the root of the sum of squares. If this floor is already too high, the mechanics have to change. Compensation is not the tool for it.
