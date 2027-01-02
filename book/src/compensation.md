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

Limits: the estimate has no memory of its own; [slow copies](#when-does-a-memory-pay) can give it one. It is only as good as the variety of its states: a heat source that never changed in them is unknown to it.

## How good is it under new conditions?

An estimator always looks good on the states of its fit. So the library judges it by **runs** that it does not know. A run begins with a settled device, and then something happens: all heat sources go on, the room gets another temperature at once or slowly, or
a single source goes on or off. Room temperature and powers are drawn at random from stated ranges.

Each run is looked at at times of its own, more densely at the beginning. This matters more than it seems: if all runs are looked at at the same times after the event, the estimator only has to be right at these. With four thermometers, the error *between* these times was nearly twice as large as at them. The same holds for a
real device: check a calibration at other times than those of its fit, or the error seems too small.

No real device is measured here. Another device plays its part: all quantities of the [manifest](manifest.md) are drawn from their ranges. The estimator knows either only the nominal model, or runs of this device.

**The example rig** (*computed here*). Rooms from 15 to 35 °C, powers from 70 to 130 %, four hours per run, thermometers with 0.05 K of noise. 30 devices are drawn, each with runs of its own for the fit and one new run of each kind. The table has the
depth error in µm, as root of the mean square over a run and the corners of the volume: the median of the devices, and in brackets what one device in ten exceeds. Four thermometers: one on each camera, and one on the front of the bar on each side.

| New run | No correction | Fitted to the nominal model | Fitted to six warm-ups of the device | Fitted to six different runs of the device |
|---|---|---|---|---|
| warm-up | 195.2 (283.2) | 31.3 (52.6) | 3.5 (5.3) | 3.4 (4.9) |
| step of the room temperature | 136.7 (242.0) | 14.9 (45.4) | 1.7 (3.7) | 1.3 (1.8) |
| ramp of the room temperature | 109.7 (258.4) | 14.6 (44.2) | 1.5 (2.8) | 1.2 (2.0) |
| board on or off | 120.9 (244.7) | 15.0 (51.1) | 5.2 (9.3) | 3.5 (6.1) |
| left camera on or off | 148.8 (238.1) | 22.0 (41.8) | 2.7 (4.9) | 1.6 (2.2) |
| right camera on or off | 144.5 (295.3) | 15.4 (63.6) | 2.2 (5.7) | 1.5 (2.3) |

- **A fit to the device itself is worth the effort.** It beats the nominal model on nearly every device. The model does not know how the focal length of *this* lens changes, the
  [largest uncertainty](uncertainty.md#the-example-rig) of the rig.
- **Variety in the fit counts.** Six warm-ups already remove most of the error. Six runs of different kinds leave less when the room changes or a source is switched, on about seven devices of ten. For a new warm-up, they are no better.
- **Few runs are a matter of luck.** If a source only goes *on* in the runs of the fit, the settled state without it may be missing. The fit then guesses it from the others. Look at the settled state before each run too, as here, and let each
  source go on *and* off.

The second question is how many thermometers it takes. Here the fit has six different runs of the device:

| Thermometers | Same runs as in the fit | New warm-up | New: left camera on or off | New: right camera on or off |
|---|---|---|---|---|
| left camera | 37.1 (52.0) | 25.6 (66.4) | 71.4 (114.9) | 37.2 (63.8) |
| both cameras | 12.3 (20.4) | 17.1 (26.9) | 20.7 (42.6) | 10.2 (20.7) |
| both cameras, front of the bar on both sides | 2.1 (2.7) | 3.4 (4.9) | 1.6 (2.2) | 1.5 (2.3) |

**With few thermometers, the error in the runs of the fit deceives.** Take a single one, on the left camera. If this camera is switched alone, the error is 1.5 to 2 times that in the runs of the fit: the thermometer cannot tell a warm camera from a warm device. So judge a correction event by event.

**These numbers are a lower limit**, for four reasons:

- The drawn devices obey the same equations as the library, only with other numbers. In a real one, the temperature varies inside a housing or a lens, and the effects that the [model leaves out](validation.md) are there too.
- Each thermometer shows exactly the temperature that counts, plus noise. A real one sits beside the place, and its contact is not perfect.
- The drifts and readings in the fit count as exact, although a real calibration has errors of its own.
- What does not repeat [comes on top](#the-floor).

## Where should the thermometers sit?

| Approach | For | Against |
|---|---|---|
| At the hottest places | no model needed | heat alone moves nothing; hot places can show the same |
| One after the other, by the remaining error | few trials; gives an order | can miss places that are only good together |
| **All sets, by the remaining error** | finds the best one for each number | 98 sets of up to four of 7 places, 6195 of 20, 102090 of 40 |

The library tries all sets of one thermometer, of two, and so on, and keeps the best for each number. What counts is the *error of the measurement* that remains, not the size of the temperature changes. [Van der Sanden & Philips (2013)](references.md#vandersanden-2013) also look at the displacement, but choose
the sensors by the amplification of noise. Here the noise of the thermometers is a part of the remaining error, and decides when another one is no longer worth it.

**Each number has a set of its own.** The best three need not contain the best two. Take a drift that is the difference of two temperatures: each thermometer alone tells little, both together tell all. Whoever adds one after the other, and never takes one back, can miss such a pair. On the [mesh of the closed frame](mesh.md#where-should-the-thermometers-sit), it costs a factor of eight
with two thermometers (*computed here*): in eight draws, the right camera and the base leave 211 to 253 µm, base and beam 25 to 30 µm.

**Why all sets are affordable.** Fit and error are sums of squares over many states. Let the matrix $A$ have a row for each of the $m$ states, with its readings and its drift, and let $A = QR$ with orthonormal columns in $Q$. Then $\lVert A x \rVert = \lVert Q^T A x \rVert$ for every $x$, and
what any set of thermometers leaves is such a product. So a few combinations of the states, one for each column of $A$, take the place of thousands. A set then takes about a tenth of a millisecond, however many states there are. The result is the same as with all states, except for rounding. The limit is 100000 sets, which is enough for up to
four thermometers at 39 places. With more, the library refuses, and you have to leave out places or thermometers.

**The example rig** (*computed here*). In the design phase no device exists yet, only the nominal model. So the places are chosen with the model. Then 40 other devices are drawn from the ranges, and the estimator is fitted to 12 runs of each. The runs are of all kinds, as above. The table
has the remaining error in µm, here for x, y and z together, which is mostly depth. It is the median of the devices, and in brackets what one device in ten exceeds. For comparison, all 127 sets of the seven nodes were tried on each device:

| Number | Places | Chosen with the nominal model | Best set for the device | Middle of all sets | Worst set |
|---|---|---|---|---|---|
| 1 | bar, right, front | **17.0** (25.7) | 17.0 | 29.3 | 49.3 |
| 2 | bar, right, front; left camera | **9.7** (18.8) | 8.8 | 16.6 | 32.2 |
| 3 | bar, right, back; both cameras | **3.6** (5.2) | 3.5 | 12.8 | 26.3 |
| 4 | bar, right, back; both cameras; board | **2.0** (2.5) | 1.9 | 6.9 | 18.5 |
| 5 | the same and bar, left, front | **1.3** (1.9) | 1.3 | 4.6 | 15.0 |
| 6 | the same and bar, left, back | **1.3** (1.8) | 1.2 | 1.3 | 9.6 |
| 7 | all | **1.2** (1.7) | 1.2 | 1.2 | 1.2 |

- **The places from the model are good for the drawn devices, too**, although its own coefficients are not. In the median, the best set of the device is better by a tenth with two thermometers, and by a few per cent with the other numbers. But with two or three thermometers, the error of one device in ten can be more than 1.5 times that of its best set. From four on, the chosen set is practically the best one.
- **Both cameras need one.** The best three places have both, and leave 3.6 µm. Each set of *five* without one of the cameras leaves at least 6.6 µm in the median.
- **The fourth belongs to the left of the bar**, where none of the three sits. The board, which is screwed on there, is best with 2.0 µm. The bar itself follows with 2.3 µm.
- After four there is less to gain. The fifth, also on the left of the bar, brings about 0.6 µm, and the last two together less than 0.2 µm.

**The sets depend a little on the drawn runs.** We repeated the choice with 40 different sets of runs. Both ends of the right bar are equally good: front or back changes the error by less than 0.1 µm, whatever the other places are. So either of them was chosen, but always one of the two. Three thermometers always had both cameras in addition, and four also the board. With two, the
second was the left camera in 37 draws and the right one in 3.

The candidates here are the nodes of the model. A [cavity](heat.md#cavities) is none of them: a thermometer in the air also feels the radiation of the walls, so it is a small body with a surface of its own. A place between them needs a finer model first. The [reservations above](#how-good-is-it-under-new-conditions) hold here, too.

## Try it on your device

`thermo-vision compensate` does all this for a [device](manifest.md) and a [scenario](scenario.md): it finds the best places for each number of thermometers with the nominal model, draws random devices, fits the corrections and judges them by new runs. The scenario gives the cameras, the volume and the part that does not repeat. What the device
may meet in use is not guessed: the ranges, the time and the noise of the thermometers are options that must be given.

```console
$ thermo-vision compensate examples/stereo-rig.json examples/stereo-rig-switched-on.json \
    --room-celsius 15,35 --power-percent 70,130 --hours 4 --noise-kelvin 0.05
Stereo rig after it is switched on, in the room of the calibration

Error along z in µm, root of the mean square over the states looked at and the volume of 125 points; 0 more are not in both images
Median of 39 random devices, in brackets what one in ten exceeds

In use: room from 15 to 35 °C, power of a source from 70 to 130 % of its reference, 4 h after each event
Thermometers with 0.05 K of noise, at most 4 at 7 possible places

Best places for each number of thermometers, by the nominal model

  1  bar_right_front
  2  bar_right_front, camera_left
  3  bar_right_back, camera_left, camera_right
  4  bar_right_back, camera_left, camera_right, board

Correction fitted to 12 runs of the device itself

  event                        no correction  1 thermometer           2          3          4
  this scenario                222.2 (257.4)    15.0 (23.1)  5.7 (24.1)  3.8 (4.9)  3.4 (4.3)
  all sources go on            172.4 (324.6)    14.7 (24.5)  5.9 (23.6)  3.1 (4.7)  3.0 (3.9)
  room changes at once         142.2 (227.1)     7.1 (19.4)  2.9 (10.0)  1.6 (3.3)  1.2 (1.9)
  room changes slowly          123.0 (213.8)     6.7 (19.3)  3.6 (18.2)  1.2 (2.7)  1.0 (1.2)
  board goes on or off         132.7 (242.1)    10.0 (19.8)  7.8 (17.6)  4.4 (8.4)  3.3 (5.9)
  camera_left goes on or off   120.5 (231.8)    18.9 (48.9)  3.0 (16.5)  1.5 (2.9)  1.3 (1.8)
  camera_right goes on or off  115.2 (229.4)     9.9 (38.9)  7.7 (41.5)  1.7 (2.9)  1.4 (2.1)
  all events                   151.6 (198.9)    13.6 (29.8)  6.7 (23.7)  2.7 (4.1)  2.1 (3.0)
...
```

**Two kinds of runs.** A run on a real device takes hours, so each device gets only two of each kind for its own correction (`--runs`). A run of the model costs only computing time. So the nominal model gets twenty of each kind (`--model-runs`), to choose the places and to fit the correction that needs no measurement, and twenty more to judge a choice.

Why twenty? With few runs, a choice depends on the draw. We counted how many draws give the usual set, the one that is chosen most often with twenty runs (*computed here*). Numbers of thermometers that are not listed had the same set in all draws:

| Runs of each kind | Thermometers | 2 | 5 | 10 | 20 |
|---|---|---|---|---|---|
| Example rig | 2 | 25 of 32 | 31 of 32 | 32 of 32 | 32 of 32 |
| | 3 | 30 of 32 | 31 of 32 | 32 of 32 | 32 of 32 |
| | 4 | 16 of 32 | 24 of 32 | 30 of 32 | 32 of 32 |
| [Closed frame](mesh.md#try-it-two-cameras-on-a-closed-frame), network | 2 | 25 of 32 | 23 of 32 | 54 of 64 | 89 of 96 |
| | 4 | 23 of 32 | 31 of 32 | 63 of 64 | 93 of 96 |
| [Closed housing](mesh.md#try-it-a-board-in-a-closed-housing), network | 1 | 16 of 32 | 16 of 32 | 30 of 64 | 48 of 96 |
| | 3 | 18 of 32 | 27 of 32 | 64 of 64 | 96 of 96 |
| Closed frame, mesh | 1 | – | – | 13 of 32 | 16 of 32 |
| | 3 | – | – | 17 of 32 | 21 of 32 |
| Closed housing, mesh | 1 | – | – | 15 of 32 | 18 of 32 |
| | 2 | – | – | 24 of 32 | 26 of 32 |

Your device can need more. But more runs do not help if several sets are almost equally good. Closed frame and closed housing are nearly the same on the left and on the right, so the draw decides on which side a thermometer sits. Both sides leave about the same. On the mesh of the closed housing, two thermometers sit on a camera and the board, or on front wall and spacers, which leave 32 to 41 µm and 31 to 42 µm.
So the program repeats the choice with a second draw of the runs, and names the sets that are others. `--nodes` with the places of one set then tells what it leaves. The same set twice is a good sign, but no proof.

The program can also compute the device [on a mesh](mesh.md#where-should-the-thermometers-sit), with `--mesh` and `--mesh-map`. That chapter compares the best sets of the network and of the mesh in two examples. In one, the best four places of the network are good on the mesh too, but its best two and three are not. In the other, none of its sets with one to four thermometers is.

A second table follows, for a correction from the nominal model alone. Read four things from the output:

1. **How many thermometers?** Stop where the next column gains less than it costs. If the part that does not repeat is known, look at the last row, which contains it: the squares add up, so a small gain vanishes in it.
2. **Is a calibration of each device needed?** Compare the two tables. If the nominal model seems to be enough, check it on at least one real device.
3. **What can the thermometers not tell apart?** It shows in the row with the largest error. With one or two thermometers, another one helps there. More calibration runs of that kind hardly do.
4. **Is there a caution?** The scenario can have loads that no run reaches, for example a source that was off during the calibration. Then its row is an extrapolation, and the error can even grow with the number of thermometers.

What the scenario does not list stays as in the reference state of each drawn device. The runs are the same for all devices. The errors here are over all 125 points of the volume and one new run of each kind, for other random devices than in the tables above. So the numbers differ a little from those.

The error without a correction is computed in full, the error with one to first order in the drift. That is good while heat turns the cameras by much less than the angle between their rays to a point. In the example, it changes the numbers by about 0.1 % at most. For a point hundreds of metres away with a baseline of 0.24 m, it is a few per cent, and for kilometres it is no longer usable.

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
| runs of all kinds | runs of all kinds | left camera | 39.3 (71.3) | 37.1 (66.8) | **4.2 (5.5)** |
| runs of all kinds | runs of all kinds | both cameras | 14.4 (20.9) | 13.6 (21.2) | **3.0 (3.5)** |
| runs of all kinds | runs of all kinds | both cameras, right of the bar, board | 2.2 (3.0) | 1.7 (2.4) | **1.3 (1.6)** |
| warm-ups, nearly always the same | such warm-ups | left camera | 20.5 (35.0) | 12.1 (21.6) | **3.9 (4.2)** |
| warm-ups, nearly always the same | such warm-ups | both cameras | 11.9 (20.4) | 4.8 (8.0) | **3.6 (4.1)** |
| warm-ups, nearly always the same | such warm-ups | both cameras, right of the bar, board | 2.5 (2.9) | **1.5 (2.1)** | **1.6 (1.9)** |
| warm-ups, nearly always the same | runs of all kinds | left camera | 37.8 (64.6) | 33.8 (61.6) | **10.9 (15.5)** |
| warm-ups, nearly always the same | runs of all kinds | both cameras | 18.6 (43.0) | 28.3 (44.2) | **9.5 (14.1)** |
| warm-ups, nearly always the same | runs of all kinds | both cameras, right of the bar, board | 5.6 (11.2) | 6.6 (10.8) | **2.5 (3.7)** |

- **Known loads with a memory help most.** One thermometer on a camera and the known loads leave 4.2 µm instead of 39.3 µm. Only for warm-ups with four thermometers are slow copies of the readings as good. A device often knows the power of its own electronics, and a thermometer in the air gives the room.
- **Slow copies of the readings gain little for changing conditions.** With one or two thermometers it is nothing or a few per cent, no more than the scatter between draws. With four it is about a fifth.
- **For a device that always warms up in the same way, they pay.** In the median, the error falls to about 60 % with one thermometer and to about 40 % with two. The second thermometer gains about as much as the slow copies of the first. How much a single device gains differs widely.
- **But then they rely on this habit.** If something else happens, they can make things worse: with both cameras, the median grows from 18.6 to 28.3 µm. The known loads suffer too, but still leave less than without a memory.

All this is computed with sources that heat exactly where the model says, so the [reservations above](#how-good-is-it-under-new-conditions) count twice for the known loads.

**In the program**, two options say that the device knows its loads, and how well: `--room-noise-kelvin` and `--power-noise-watts`. The changes of the loads since the calibration are then inputs like the thermometers, with three slow copies of each. This asks for three things:

- **The loads during the calibration are known**, too: the temperature of the room and each power, when the device had settled. Otherwise the changes are wrong by a constant, which the fit does not know.
- **The loads are recorded for hours before the correction counts**, since a slow copy remembers them.
- **The stated noise is the whole error that changes between the fit and the use.** An error that is always the same part of a power does not matter for a fit to runs of the device, which absorbs it. For a correction from the nominal model, it stays. An offset that appears after the calibration is worse than scatter of the same
  size, as the load and all its slow copies have it together. The program counts them as independent.

For the [example above](#try-it-on-your-device), with 0.2 K for the room and 0.1 W for each source, the depth error over all events in µm:

| Inputs of the correction | No thermometer on the device | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| thermometers alone | 151.6 (198.9) | 13.6 (29.8) | 6.7 (23.7) | 2.7 (4.1) | 2.1 (3.0) |
| known loads | 10.0 (12.5) | 3.2 (4.5) | 2.1 (4.1) | 1.5 (1.9) | 1.3 (1.8) |
| thermometers alone, nominal model | 151.6 (198.9) | 23.5 (34.4) | 19.6 (34.3) | 17.8 (32.0) | 17.9 (32.4) |
| known loads, nominal model | 21.4 (35.5) | 19.5 (34.3) | 19.3 (32.4) | 17.9 (32.3) | 17.9 (32.3) |

- **Without any thermometer on the device, the known loads remove more than nine tenths of the error**, if each device is calibrated. They need a thermometer in the air and the powers, which the electronics often know.
- **They replace about two thermometers.** One on the device in addition leaves 3.2 µm; without the loads, three leave 2.7 µm.
- **They cannot replace the calibration of each device.** From the nominal model alone, about 20 µm are left in both cases.

## Images and thermometers complement each other

[The measurement chapter](measurement.md#what-a-stereo-system-can-notice-by-itself) shows that a stereo rig sees a pitch clearly in its own images and a roll weakly, but not a longer baseline, a changed common scale or a
small convergence. The thermal model predicts exactly these. A combination should therefore do better than either. This is a hypothesis; we have not tested it.

## The floor

What does not repeat cannot be compensated. An estimate of the possible gain must subtract it first:

$$\text{remaining error} \;\geq\; \text{non-repeatable drift} .$$

The error of the measurements used for the fit comes on top. If both are independent, they combine as the root of the sum of squares. If this floor is already too high, the mechanics have to change. Compensation is not the tool for it.
