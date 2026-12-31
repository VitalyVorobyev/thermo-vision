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
others fit polynomials of measured temperatures to the image drift. [Handel (2009)](references.md#handel-2009) describes the warm-up as a function of time instead, with two time constants for each
parameter of the motion.

## What a few sensors can know

$k$ sensors distinguish at most $k$ patterns of temperature. A pattern that moves the camera but changes no sensor reading remains uncorrected. Sensors should
sit where they reveal the patterns that *move* something, not where it is hottest. [Van der Sanden & Philips (2013)](references.md#vandersanden-2013) choose positions in this way from a finite element
model: they rank patterns by their effect on the displacement, and then choose sensors that keep the amplification of noise low. [Koevoets & Dekkers (2011)](references.md#koevoets-2011) describe the
related method that computes displacement directly from the sensors. The good results of the first study (a residue of 1 to 8 %) come from a simulation.

## Many sensors need regularisation

Thermometers in one device show similar curves. If two of them correlate with 0.99, the uncertainty of their coefficients in an ordinary least-squares fit grows by a factor of 7
(*computed here*). [Wei et al. (2023)](references.md#wei-2023) collected 46 series over one year on a machine tool. With more sensors, the coefficients changed their signs, a warning that they no longer mean
anything one by one. The *prediction* was nevertheless best with all ten sensors, because the authors used a regularised linear model that suppresses the superfluous ones.

Two other findings deserve attention:

- **Varied training data matter as much as the model.** In the direction with the most detailed results, series chosen to cover different conditions gave a prediction error of 2.8 µm, series chosen at random 4.4 µm. The five
  types of model spanned 2.8 to 4.6 µm. The regularised linear model was best, and a recurrent neural network reached 3.5 µm.
- **The choice of sensors matters as much, too.** In the study of [Liu et al. (2022)](references.md#liu-h-2022), the same regularised linear model had an error of 15.0 µm with sensors chosen by the conventional method and 8.7 µm with
  sensors chosen for stability. A neural network had 21.9 and 16.4 µm.

**Our choice.** A regularised linear model, with sensors placed by means of the thermal response. Their number follows from the error on new data. It is judged only by load histories that were not used for the fit, and these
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
