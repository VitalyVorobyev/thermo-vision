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

## How the library estimates a drift

[Motions](deformation.md) and intrinsics are linear in the *temperatures* of the parts, although not in the loads. So the estimate is a sum over the thermometers:

$$\hat d = \sum_j g_j\, y_j$$

$y_j$ is the change of a reading since the calibration, and $g_j$ the drift of each camera per kelvin of this reading: focal length, principal point, tilt, pose and focus. An offset of a thermometer that stays the same cancels in $y_j$.

| What is estimated | For | Against |
|---|---|---|
| The error of a point | directly what one wants to remove | one fit for each point; not valid for another place |
| **The drift of the cameras** | valid in the whole volume; the calibration is simply updated | needs the observed drift of each camera, not only errors of points |

Nothing is lost with the second way. The fit is linear in the observed drifts, and the error of a point is, to first order, linear in the drift too. So the best estimate of the drift is at the same time the best estimate of the error of every point.

The $g_j$ come from observed states, each with its readings and its drift, by least squares. Two sources of such states exist: a **model** of the device, or **measurements** with a target in front of the cameras. The first costs nothing, but has
the [uncertainty of the inputs](uncertainty.md). The second is right for this one device, but only for conditions like those of the measurement.

**Where does the regularisation come from?** The usual ridge regression has a free parameter that must be tuned. Here it has a meaning. Thermometers with the noise $\sigma$ make the estimate wrong by $\sigma^2 \sum_j g_j^2$ on average. Added to the
mean square error over the $m$ states, this is ridge regression with the parameter $m\sigma^2$:

$$\min_g \; \sum_{i=1}^{m} \Big( d_i - \sum_j g_j\, y_{ij} \Big)^2 + m\,\sigma^2 \sum_j g_j^2 .$$

So one states the noise of the thermometers, and the result has the smallest mean square error for it. This is the scatter of a reading, not the accuracy in the data sheet, which is mostly an offset. The reading during the calibration is part of every change,
so average it over many samples. Two thermometers in the same body share the work: each gets nearly half of the drift. Without
noise they could not be told apart, and the library refuses the fit. 

States that were *measured* have the noise in their readings already. If there are many more states than thermometers, this has the same effect as the parameter, and it can be zero. With few states, the fit then follows the noise. An example (*computed here*): six
thermometers with 0.05 K of noise on the example rig, fitted to measured states during a warm-up and a change of the room temperature. The depth error at 0.8 m is about 0.1 mm without a correction, and after it:

| Measured states | Noise not stated: median (worst 5 %) | Noise stated: median (worst 5 %) |
|---|---|---|
| 6 | 2.3 µm (above 20 µm) | 0.9 µm (above 1.1 µm) |
| 24 | 0.9 µm (above 1.0 µm) | 0.8 µm (above 0.9 µm) |

Measured states are expensive, so there will be few of them: state the noise. These errors are for the same conditions as in the fit, and for exactly known drifts, so they are a lower limit.

**What one reading cannot know.** Take two bodies with $d = a\,T_1 + b\,T_2$ and a thermometer on the first one only. In one state the first body is warmer by 1 K, in another both are. The reading is the same. The best estimate for the two states is
$a + b/2$, and it is wrong by $b/2$ in each. More states do not help, only a second thermometer or a memory.

**What remains** is computed with the full geometry: the cameras have drifted, and the calibration is updated by the estimate. If the estimate is right, nothing remains, except for the part that does not repeat.

Limits: the estimate has no memory. It is only as good as the variety of its states: a heat source that never changed in them is unknown to it.

## How good is it under new conditions?

An estimator always looks good on the states of its fit. So the library judges it by **runs** that it does not know. A run begins with a settled device, and then something happens: all heat sources go on, the room gets another temperature at once or slowly, or
a single source goes on or off. Room temperature and powers are drawn at random from stated ranges.

No real device is measured here. Another device plays its part: all quantities of the [manifest](manifest.md) are drawn from their ranges. The estimator knows either only the nominal model, or runs of this device.

**The example rig** (*computed here*). Rooms from 15 to 35 °C, powers from 70 to 130 %, four hours per run, thermometers with 0.05 K of noise. The table has the depth error in µm, as root of the mean square over the runs and the corners of the volume: the
median of five devices, and in brackets the worst. Four thermometers: one on each camera, and one on the front of the bar on each side.

| New runs | No correction | Fitted to the nominal model | Fitted to six warm-ups of the device | Fitted to six different runs of the device |
|---|---|---|---|---|
| warm-up | 168 (205) | 12 (48) | 4 (4) | 4 (5) |
| step of the room temperature | 131 (139) | 10 (28) | 2 (2) | 2 (2) |
| ramp of the room temperature | 163 (171) | 13 (32) | 3 (4) | 2 (3) |
| board on or off | 79 (108) | 15 (45) | 12 (13) | 12 (13) |
| left camera on or off | 204 (258) | 17 (60) | 5 (6) | 3 (3) |
| right camera on or off | 140 (142) | 10 (31) | 4 (7) | 4 (8) |

- **A fit to the device itself is worth the effort.** The nominal model removes most of the error on a typical device, but much less on the worst one: it does not know how the focal length of *this* lens changes, the
  [largest uncertainty](uncertainty.md#the-example-rig) of the rig.
- **With enough thermometers, warm-ups alone teach nearly everything.** Six different runs are not clearly better.

The second question is how many thermometers it takes. Here the fit has six warm-ups of the device:

| Thermometers | Same runs as in the fit | New warm-ups | New: right camera on or off |
|---|---|---|---|
| left camera | 23 (40) | 16 (29) | 61 (66) |
| both cameras | 7 (17) | 9 (21) | 30 (66) |
| both cameras, front of the bar on both sides | 2 (2) | 4 (4) | 4 (7) |

**With one thermometer, the fit looks better than it is.** The error in its own runs says little about a source that is switched alone. With four, all runs are in the range of a few µm, except for the board (first table).

What the numbers do not contain: the drifts and readings in the fit count as exact, although a real calibration has errors of its own. Five devices give an impression and no statistics. And what does not repeat [comes on top](#the-floor).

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
