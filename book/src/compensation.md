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

Limits: the estimate has [no memory](#when-does-a-memory-pay). It is only as good as the variety of its states: a heat source that never changed in them is unknown to it.

## How good is it under new conditions?

An estimator always looks good on the states of its fit. So the library judges it by **runs** that it does not know. A run begins with a settled device, and then something happens: all heat sources go on, the room gets another temperature at once or slowly, or
a single source goes on or off. Room temperature and powers are drawn at random from stated ranges.

Each run is looked at at times of its own, more densely at the beginning. This matters more than it seems: if all runs are looked at at the same times after the event, the estimator only has to be right at these. With four thermometers, the error *between* these times was nearly twice as large as at them. The same holds for a
real calibration: measure all the time, or at other times in each run.

No real device is measured here. Another device plays its part: all quantities of the [manifest](manifest.md) are drawn from their ranges. The estimator knows either only the nominal model, or runs of this device.

**The example rig** (*computed here*). Rooms from 15 to 35 °C, powers from 70 to 130 %, four hours per run, thermometers with 0.05 K of noise. 30 devices are drawn, each with runs of its own for the fit and one new run of each kind. The table has the
depth error in µm, as root of the mean square over a run and the corners of the volume: the median of the devices, and in brackets what one device in ten exceeds. Four thermometers: one on each camera, and one on the front of the bar on each side.

| New run | No correction | Fitted to the nominal model | Fitted to six warm-ups of the device | Fitted to six different runs of the device |
|---|---|---|---|---|
| warm-up | 199.3 (283.3) | 31.7 (52.8) | 2.9 (5.2) | 3.3 (4.6) |
| step of the room temperature | 110.2 (204.7) | 15.3 (48.7) | 1.7 (4.2) | 1.2 (1.8) |
| ramp of the room temperature | 122.9 (206.7) | 16.0 (33.6) | 1.7 (3.1) | 1.2 (1.5) |
| board on or off | 145.8 (247.2) | 19.1 (42.8) | 4.7 (8.9) | 4.0 (5.4) |
| left camera on or off | 108.8 (280.2) | 16.0 (58.5) | 2.9 (9.3) | 1.7 (2.4) |
| right camera on or off | 115.9 (243.0) | 16.4 (36.2) | 2.4 (4.9) | 1.6 (2.3) |

- **A fit to the device itself is worth the effort.** It beats the nominal model on nearly every device. The model does not know how the focal length of *this* lens changes, the
  [largest uncertainty](uncertainty.md#the-example-rig) of the rig.
- **Variety in the fit counts.** Six warm-ups already remove most of the error. Six runs of different kinds leave clearly less when the room changes or a source is switched, on about three devices of four. For a new warm-up, they are no better.
- **Few runs are a matter of luck.** If a source only goes *on* in the runs of the fit, the settled state without it may be missing. The fit then guesses it from the others. Look at the settled state before each run too, as here, and let each
  source go on *and* off.

The second question is how many thermometers it takes. Here the fit has six different runs of the device:

| Thermometers | Same runs as in the fit | New warm-up | New: left camera on or off | New: right camera on or off |
|---|---|---|---|---|
| left camera | 42.4 (60.8) | 25.4 (47.1) | 60.9 (114.6) | 35.0 (62.2) |
| both cameras | 11.7 (20.3) | 16.4 (28.5) | 13.6 (48.8) | 12.2 (32.6) |
| both cameras, front of the bar on both sides | 2.2 (2.8) | 3.3 (4.6) | 1.7 (2.4) | 1.6 (2.3) |

**With few thermometers, the error in the runs of the fit deceives.** Take a single one, on the left camera. If this camera is switched alone, the error is about 1.5 times that in the runs of the fit: the thermometer cannot tell a warm camera from a warm device. So judge a correction event by event.

**These numbers are a lower limit**, for four reasons:

- The drawn devices obey the same equations as the library, only with other numbers. In a real one, the temperature varies inside a housing or a lens, and the effects that the [model leaves out](validation.md) are there too.
- Each thermometer shows exactly the temperature that counts, plus noise. A real one sits beside the place, and its contact is not perfect.
- The drifts and readings in the fit count as exact, although a real calibration has errors of its own.
- What does not repeat [comes on top](#the-floor).

## Where should the thermometers sit?

| Approach | For | Against |
|---|---|---|
| At the hottest places | no model needed | heat alone moves nothing; hot places can show the same |
| Try all sets | finds the best one | 127 sets for 7 places, a million for 20 |
| **One after the other, by the remaining error** | few trials; gives an order | can miss a pair that is only good together |

The library starts with the place that is best alone, and adds the one that helps most, again and again. What counts is the *error of the measurement* that remains, not the size of the temperature changes. [Van der Sanden & Philips (2013)](references.md#vandersanden-2013) also look at the displacement, but choose
the sensors by the amplification of noise. Here the noise of the thermometers is a part of the remaining error, and decides when another one is no longer worth it.

**The example rig** (*computed here*). In the design phase no device exists yet, only the nominal model. So the places are chosen with the model. Then 40 other devices are drawn from the ranges, and the estimator is fitted to 12 runs of each. The runs are of all kinds, as above. The table
has the remaining error in µm, here for x, y and z together, which is mostly depth. It is the median of the devices, and in brackets what one device in ten exceeds. For comparison, all 127 sets of the seven nodes were tried on each device:

| Number | Added | Chosen with the nominal model | Best set for the device | Middle of all sets | Worst set |
|---|---|---|---|---|---|
| 1 | bar, right, front | **16.8** (29.0) | 16.8 | 29.8 | 49.1 |
| 2 | left camera | **9.2** (20.6) | 8.3 | 16.2 | 34.3 |
| 3 | right camera | **3.5** (4.8) | 3.3 | 12.8 | 28.2 |
| 4 | board | **2.0** (2.7) | 2.0 | 6.6 | 19.2 |
| 5 | bar, left, front | **1.4** (1.9) | 1.4 | 4.5 | 14.8 |
| 6 | bar, left, back | **1.3** (1.8) | 1.3 | 1.4 | 10.0 |
| 7 | bar, right, back | **1.3** (1.8) | 1.3 | 1.3 | 1.3 |

- **The places from the model are good for the drawn devices, too**, although its own coefficients are not. In the median, the best set of the device is better by less than 1 %. But with two thermometers, the error of one device in ten is about 1.6 times that of its best set, or more. From three on, nine devices in ten are within 1.3 times.
- **Both cameras need one.** The first three places have both, and leave 3.5 µm. Each set of *five* without one of the cameras leaves at least 6.7 µm in the median.
- **The fourth belongs to the left of the bar**, where none of the first three sits. The board, which is screwed on there, is best with 2.0 µm. The bar itself is nearly as good with 2.5 µm.
- After four there is less to gain. The fifth, also on the left of the bar, brings 0.6 µm, and the last two together less than 0.2 µm.

**The order depends a little on the drawn runs.** With 40 different sets of runs, the first four places were always the right of the bar, both cameras and the board. But in one of the 40, the right camera came before the left.

A greedy choice on each device itself was as good as the best set (within 0.1 %) in 168 of 200 cases with two to six thermometers. The candidates here are the nodes of the model. A place between them needs a finer model first. The [reservations above](#how-good-is-it-under-new-conditions) hold here, too.

## Try it on your device

`thermo-vision compensate` does all this for a [device](manifest.md) and a [scenario](scenario.md): it chooses the places with the nominal model, draws random devices, fits the corrections and judges them by new runs. The scenario gives the cameras, the volume and the part that does not repeat. What the device
may meet in use is not guessed: the ranges, the time and the noise of the thermometers are options that must be given.

```console
$ thermo-vision compensate examples/stereo-rig.json examples/stereo-rig-switched-on.json \
    --room-celsius 15,35 --power-percent 70,130 --hours 4 --noise-kelvin 0.05
Stereo rig after it is switched on, in the room of the calibration

Error along z in µm, root of the mean square over the states looked at and the volume of 125 points; 0 more are not in both images
Median of 39 random devices, in brackets what one in ten exceeds

In use: room from 15 to 35 °C, power of a source from 70 to 130 % of its reference, 4 h after each event
Thermometers with 0.05 K of noise, at most 4 at 7 possible places

Thermometers, the most useful first

  1  bar_right_front
  2  camera_left
  3  camera_right
  4  board

Correction fitted to 12 runs of the device itself

  event                        no correction  1 thermometer           2          3          4
  this scenario                222.2 (257.4)    14.9 (24.0)  6.8 (21.2)  3.7 (5.0)  3.4 (4.6)
  all sources go on            201.2 (348.7)    16.9 (28.5)  7.3 (22.8)  3.5 (4.6)  2.2 (4.4)
  room changes at once         141.3 (227.3)     8.8 (19.6)  4.0 (12.9)  1.5 (3.0)  1.1 (1.8)
  room changes slowly          128.6 (215.5)     7.3 (20.9)  3.6 (17.2)  1.3 (2.7)  1.0 (1.4)
  board goes on or off         133.6 (244.3)    10.5 (25.4)  8.5 (20.3)  4.6 (7.9)  2.5 (5.0)
  camera_left goes on or off   116.3 (227.3)    20.4 (45.9)  3.3 (16.2)  1.7 (3.2)  1.4 (1.9)
  camera_right goes on or off  118.3 (232.5)    10.8 (41.0)  8.8 (41.7)  1.7 (3.3)  1.3 (2.0)
  all events                   156.6 (196.5)    14.6 (30.9)  7.5 (23.3)  2.8 (4.1)  2.1 (2.7)
...
```

A second table follows, for a correction from the nominal model alone. Read four things from the output:

1. **How many thermometers?** Stop where the next column gains less than it costs. If the part that does not repeat is known, look at the last row, which contains it: the squares add up, so a small gain vanishes in it.
2. **Is a calibration of each device needed?** Compare the two tables. If the nominal model seems to be enough, check it on at least one real device.
3. **What can the thermometers not tell apart?** It shows in the row with the largest error. With one or two thermometers, another one helps there. More calibration runs of that kind hardly do.
4. **Is there a caution?** The scenario can have loads that no run reaches, for example a source that was off during the calibration. Then its row is an extrapolation, and the error can even grow with the number of thermometers.

What the scenario does not list stays as in the reference state of each drawn device. The runs are the same for all devices. The errors here are over all 125 points of the volume and one new run of each kind, for other random devices than in the tables above. So the numbers differ a little from those.

## When does a memory pay?

A thermometer and a deformation do not follow the same clock. In a steady state, one number may describe the device. During warm-up, the same reading occurs in a different state. The polynomial of [Adamczyk & Nimura (2024)](references.md#adamczyk-2024) is valid only in thermal equilibrium, as the authors state.

If each part that moves something has a thermometer, no memory is needed to know the elastic drift: it follows from the temperatures of the *moment*. So a memory can replace missing thermometers, or average their noise.

| Approach | For | Against |
|---|---|---|
| More thermometers | the state is measured | cables, cost; the fit needs variety, as always |
| Slow copies of the readings | only needs the past readings | the same reading can still have several causes |
| **Slow copies of the loads** | the causes themselves; a linear thermal network, learned from runs | the powers and the room temperature must be known all the time |

A slow copy follows a value as if it had a large thermal mass. Here there are three of each value, with time constants of 5, 20 and 80 minutes. They are more columns in the same fit. The loads are the room temperature and the power of each heat source, also with their value of the moment, and a constant.

**The example rig** (*computed here*). The table has the remaining error in µm for x, y and z together, as the median of 40 drawn devices, and in brackets what one device in ten exceeds. Each fit has 12 runs of the device. "Nearly always the same" means rooms from 20 to 30 °C and powers from 95 to 105 %. The
runs of all kinds have the [wider ranges from above](#how-good-is-it-under-new-conditions). Every column has a noise of 0.05 K or 0.05 W, the slow copies too, although they would average a part of it.

| Fitted to | Judged by | Thermometers | No memory | Slow copies of the readings | Loads and their slow copies |
|---|---|---|---|---|---|
| runs of all kinds | runs of all kinds | left camera | 40.4 (71.6) | 41.7 (70.2) | **4.2 (5.6)** |
| runs of all kinds | runs of all kinds | both cameras | 12.3 (25.6) | 12.3 (20.1) | **3.0 (3.7)** |
| runs of all kinds | runs of all kinds | both cameras, right of the bar, board | 2.1 (2.7) | 1.8 (2.2) | **1.3 (1.8)** |
| warm-ups, nearly always the same | such warm-ups | left camera | 21.0 (35.6) | 11.2 (19.7) | **3.8 (4.2)** |
| warm-ups, nearly always the same | such warm-ups | both cameras | 12.0 (20.2) | 4.6 (8.7) | **3.6 (4.1)** |
| warm-ups, nearly always the same | such warm-ups | both cameras, right of the bar, board | 2.4 (3.0) | 1.6 (2.0) | **1.5 (2.0)** |
| warm-ups, nearly always the same | runs of all kinds | left camera | 38.8 (74.6) | 39.0 (68.1) | **12.0 (16.4)** |
| warm-ups, nearly always the same | runs of all kinds | both cameras | 18.4 (38.1) | 30.2 (45.2) | **10.5 (15.2)** |
| warm-ups, nearly always the same | runs of all kinds | both cameras, right of the bar, board | 5.4 (10.2) | 7.4 (10.5) | **2.5 (3.4)** |

- **Known loads with a memory help most, in every row.** One thermometer on a camera and the known loads leave 4.2 µm instead of 40.4 µm. A device often knows the power of its own electronics, and a thermometer in the air gives the room.
- **Slow copies of the readings gain little for changing conditions.** With one or two thermometers it is nothing or a few per cent, no more than the scatter between draws. With four it is about a fifth, or 0.4 µm.
- **For a device that always warms up in the same way, they pay.** In the median, the error falls to about half with one thermometer and to about 40 % with two. The second thermometer gains about as much as the slow copies of the first. How much a single device gains differs widely.
- **But then they rely on this habit.** If something else happens, they can make things worse: with both cameras, the median grows from 18.4 to 30.2 µm. The known loads suffer too, but still leave less than without a memory.

The library has no type for a memory, because the [fit](#how-the-library-estimates-a-drift) is the same: add the columns to the readings of each state. All this is computed with exact places and sources that heat exactly where the model says, so the [reservations above](#how-good-is-it-under-new-conditions) count twice for the
known loads.

## Images and thermometers complement each other

[The measurement chapter](measurement.md#what-a-stereo-system-can-notice-by-itself) shows that a stereo rig sees a pitch clearly in its own images and a roll weakly, but not a longer baseline, a changed common scale or a
small convergence. The thermal model predicts exactly these. A combination should therefore do better than either. This is a hypothesis; we have not tested it.

## The floor

What does not repeat cannot be compensated. An estimate of the possible gain must subtract it first:

$$\text{remaining error} \;\geq\; \text{non-repeatable drift} .$$

The error of the measurements used for the fit comes on top. If both are independent, they combine as the root of the sum of squares. If this floor is already too high, the mechanics have to change. Compensation is not the tool for it.
