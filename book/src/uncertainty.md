# Uncertainty and error budget

**Question.** Which cause deserves attention, and how far can the result be trusted?

## Three kinds of contribution

| Kind | Example | What helps |
|---|---|---|
| **Repeatable drift**, with a sign | the bar bends by 1 K difference | redesign, compensation |
| **Uncertainty of that drift** | the joint conducts 0.2 or 1.5 W/K | better data, a measurement |
| **Drift that does not repeat** | the sensor board slips under its screws | another mount; no calculation |

They must not be merged into one number. A total of 100 µm that is all repeatable calls for a compensation. The same total from slipping joints cannot be compensated
at all. In the study of [Adamczyk & Nimura (2024)](references.md#adamczyk-2024), the horizontal drift of the unmodified camera was 2.72 pixels at most, and the spread at one and the same
temperature was 1.95 pixels.

The library computes the first kind and its uncertainty [for a scenario](scenario.md), and passes on the third.

The third kind is an input that the user provides, ideally from a test: return to the same temperature several times and measure the spread. If it is missing, the
report says so and does not assume zero.

## Adding contributions

Drifts with a common cause add **with their signs**. If the room gets warmer, the baseline grows and the principal distance grows at the same time. These effects
are not independent, and taking the root of the sum of squares would be wrong. They can also cancel, which a list of magnitudes hides. Only *independent* uncertainties are combined by the root of the
sum of squares, the rule of the [GUM](references.md#jcgm-100).

For design budgets, [Hale (1999)](references.md#hale-1999) calls the plain sum too conservative and the root of squares "somewhat optimistic", and proposes a value in between. We plan to show both.

## Propagating uncertain inputs

| Method | For | Against |
|---|---|---|
| Linear propagation | instant; one share per input | wrong for large ranges |
| **Monte Carlo** ([JCGM 101](references.md#jcgm-101)) | any distribution, any model | many evaluations |
| Changing one input at a time | easy to explain | misses interactions; valid only for linear models |

[Saltelli et al. (2019)](references.md#saltelli-2019) criticise the last method, which is common in practice. With ten inputs, the points it visits lie in a sphere with a quarter of a percent of the volume
of the cube of all combinations.

**An example** (*computed here*). A camera releases 2.5 W. It loses 0.10 W/K to the air, and through a joint of 0.5 W/K into a bracket that passes on 0.15 W/K. It gets
11.6 K warmer. Let the power and the bracket be uncertain by 10 % and the air path by 25 % (standard uncertainties, lognormal). For the joint, take a range (95 %) of a factor of 3, and
then of a factor of 10:

| Method | Joint within a factor of 3 | Joint within a factor of 10 |
|---|---|---|
| Linear propagation | 7.7 to 15.5 K | 6.7 to 16.5 K |
| Monte Carlo | 8.3 to 16.5 K | 8.1 to 20.1 K |

With a badly known joint, the linear method misses the hot end, the one that matters. A joint can get arbitrarily bad, but not better than perfect.

**Our choice.** Linear shares for the ranking, since they are instant and easy to read. Monte Carlo for the interval, with a fixed seed so that results can be repeated. The
two are compared, and a clear difference is reported. In the example above, computed with 20 000 samples, it is, for both ranges of the joint. With 1000 samples, the statistical error hides the difference for the factor of 3 in about a quarter of all runs.

The shares of the variance, by linear propagation, tell what to measure. A joint within a factor of 3 is not the first thing to look at. Within a factor of 10, it is:

| Input | Joint within a factor of 3 | Joint within a factor of 10 |
|---|---|---|
| Air path | 45 % | 29 % |
| Power | 33 % | 22 % |
| Joint | 16 % | 46 % |
| Bracket | 6 % | 4 % |

## What the library does

Every value in the [manifest](manifest.md#a-value-is-more-than-a-number) whose range has a width is an uncertain input. One that is written once is one input: all parts of the same alloy have the same error. The
library then finds, for any numbers that follow from a device:

| Result | How it is computed |
|---|---|
| **share** of each input | linear: the input is moved a little up and down from its median, and everything is computed again. The share is the square of the effect, relative to the sum of all squares |
| **linear interval** | nominal number ± 1.96 times the root of the sum of squares |
| **interval** | Monte Carlo: all inputs are drawn from their distributions. 2.5 % of the samples lie below the interval, 2.5 % above |
| **statistical error** of its two ends | from the ranks of the samples, valid for any distribution. It shrinks with the root of the number of samples |
| **difference** of the two intervals | what the statistical error does not explain, relative to the width. More than 5 % is reported as clear |
| **failed samples** | counted, with the reason of the first one |

**A sample is another device.** It was calibrated in its own reference state, and its drift counts from there. The loads of the scenario stay as they are. If the room is at 306.15 K now and was at 296.15 ± 1 K during the calibration, the
change is 9 to 11 K.

**Slow models.** A device on a mesh takes seconds to minutes. So its samples are computed with a small model made from the mesh, and a few other devices on the whole mesh show [how far it is off](mesh.md#an-interval-on-a-mesh).

**Two sides.** The two sides of a range may differ. The linear method then takes the mean of both. For a single normal input its interval has the right width in the wrong place. Monte Carlo has no such problem. For a uniform
input, the linear method uses the standard deviation of a rectangle.

**When is a difference clear?** Supplement 1 of the GUM compares the ends of the two intervals too ([JCGM 101](references.md#jcgm-101), section 8). It allows a difference of half a unit in the last digit of the standard deviation that matters. With one digit, this is
between a twentieth and a half of the standard deviation, depending on the digit. Our 5 % of the width are a fifth of it, whatever the digit.

A clear difference has one of two causes: the result is not linear within the ranges, or an important input is uniform or has two different sides. In both cases the Monte Carlo interval counts, and the shares are a guide. **No report does not
mean agreement**: with few samples, the statistical error can hide a difference.

**Failed samples.** The distributions can combine values that contradict each other. Such samples are left out, which changes the distribution. If they are more than 2.5 % of all, they could be everything that lies beyond one end of the interval, and
the result is an error. Just below this limit, an interval of 95 % could hold as little as 93 %.

**Number of samples.** The default is 1000. The ends then have a standard error of about 4 % of the half-width of the interval. This is enough for ranges that are judgement. Fewer than 146 are refused: not even the smallest of them would then be a safe bound for the lower end.

## The example rig

We ask about the depth error of the [example](scenario.md#the-example) at its worst point, with 1000 samples (*computed here*):

| Depth error | Room 10 K warmer | All sources off |
|---|---|---|
| Nominal | −299 µm | +481 µm |
| Linear interval | −386 to −211 µm | +314 to +648 µm |
| **Monte Carlo interval** | **−388 to −216 µm** | **+317 to +654 µm** |

Within the model, the sign of the error is certain, and its size is known to about a third. The difference of the two methods is not clear in either case. The causes of the width:

| Share | Room 10 K warmer | All sources off |
|---|---|---|
| 1 | change of the focal length per kelvin, left lens: 70 % | the same: 70 % |
| 2 | room temperature during the calibration: 12 % | shift of the rear principal point per kelvin, left lens: 11 % |
| 3 | shift of the rear principal point per kelvin, left lens: 11 % | power of the board: 5 % |
| 4 | expansion of the aluminium: 4 % | expansion of the aluminium: 3 % |

**What to measure first:** how the image scale of the left camera changes with the temperature of its lens. No published value for such a lens was found, so the manifest has a wide guess. The joints under the cameras are known only to a factor of 3, but at this point they matter little.

Why the left lens and not the right one? The worst point is at the side, in front of the right camera. A change of scale there moves the point in the image of the left camera, but hardly in that of the right one.

In both cases 7 of the 1000 samples failed, for one reason: the drawing has no uncertainty, but the focal length has. In the tail of its distribution, the optics put the sensor more than 5 % away from where the drawing has it, and the library refuses such a camera.

## Over time

The interval of a [warm-up](scenario.md#the-warm-up) follows from the same random devices. Each of them goes through the whole history with the full model, and has its error at each time. So a table of the error over time has an interval in each row, and the last row is that of the budget:

```console
$ thermo-vision warm-up examples/stereo-rig.json examples/stereo-rig-switched-on.json
Stereo rig after it is switched on, in the room of the calibration

Error along z in µm, measured minus true, at the point with the largest error, (0.200, -0.100, 1.000) m

  time      error     95 % interval  still to come  epipolar, px
  0 s      +480.6  +317.0 to +654.3         -480.6        -0.013
  1 min    +467.0  +323.1 to +621.1         -467.0        -0.012
  5 min    +361.5  +259.5 to +482.6         -361.5        -0.005
  10 min   +273.0  +196.2 to +365.3         -273.0        -0.001
  20 min   +155.0  +110.0 to +210.7         -155.0         0.000
  30 min    +87.1   +60.5 to +123.1          -87.1         0.000
  1 h       +15.0     +9.7 to +25.1          -15.0         0.000
  2 h        +0.4      +0.2 to +1.1           -0.4         0.000
  4 h         0.0        0.0 to 0.0            0.0         0.000
  settled     0.0        0.0 to 0.0            0.0         0.000

Epipolar: the largest error in the volume of 125 points; 0 more are not in both images

Largest error at these times and when settled, without its sign: 480.6 µm, 95 % interval 324.4 to 654.3 µm.
It can come at another time for another device.

Inputs whose ranges cause the intervals, by their share of the variance. Only those that reach 5 % at some time.

  input                                                0 s  1 min  5 min  10 min  20 min  30 min   1 h   2 h  largest
  cameras[left].lens.focal_length_slope               70 %   67 %   62 %    57 %    49 %    40 %  21 %   7 %     70 %  assumed
  materials[aluminium_6061_t6].specific_heat           0 %    0 %    1 %     2 %     7 %    13 %  27 %  37 %      0 %
  thermal.nodes[board].body.capacity                   0 %    0 %    0 %     0 %     2 %     4 %   8 %  11 %      0 %  assumed
  cameras[left].lens.principal_point_slope            11 %   10 %    9 %     9 %     8 %     6 %   3 %   1 %     11 %  assumed
  thermal.couplings[bar_left_front_air].film.factor    1 %    1 %    2 %     3 %     5 %     6 %   8 %   9 %      1 %  assumed
  thermal.sources[board].reference_power               5 %    7 %    9 %     8 %     5 %     3 %   1 %   0 %      5 %  assumed
  thermal.couplings[bar_right_back_air].film.factor    0 %    0 %    1 %     1 %     3 %     4 %   6 %   7 %      0 %  assumed
  thermal.couplings[bar_right_front_air].film.factor   1 %    1 %    1 %     2 %     3 %     5 %   7 %   7 %      1 %  assumed
  thermal.couplings[camera_left_air].film.factor       1 %    2 %    2 %     3 %     4 %     5 %   5 %   5 %      1 %  assumed
  all assumed values                                  97 %   96 %   95 %    94 %    90 %    84 %  71 %  62 %     97 %

...
```

**Each interval is about one time.** The errors of one device at two times have the same causes: a device that is above the nominal curve after a minute is nearly always above it after five. So the intervals are not independent, and a curve that jumps between their ends belongs to no device. Each interval has 95 % of the devices, but not
always the same ones. In the example, about 88 % of the random devices stay inside of all intervals of the first two hours (*computed here*).

**The largest error on the way** has its own interval, because each device has it at its own time. For each random device, the largest magnitude among the times of the history and the settled state is taken. It has no sign: if some devices are worst at the beginning with +200 µm and others at the end with −200 µm, an interval from −200 to +200 µm would suggest that a small error
is possible. The rows of the table have the sign. Here nearly every device is worst in the first moments, in the cold, so the interval is nearly that of the first row.

**What matters changes on the way.** At the beginning, nothing has moved yet: the device is settled and cold, and heat capacities have no share. After an hour, the error left depends on how fast the device warms up, so the specific heat of the aluminium comes first and the lens second. The program marks the shares at these late times as a guide only, because the error is not linear in the heat capacities and conductances. Once the device has settled, nothing is left here to be uncertain about.

In a room that is 10 K warmer all the time, the error goes through zero and grows again (*computed here*):

| Time | Depth error | Interval | Largest causes of the width |
|---|---|---|---|
| 0 | +164.1 µm | +75.3 to +266.7 µm | focal length of the left lens per kelvin 41 %, power of the board 14 % |
| 5 min | +46.0 µm | −13.2 to +109.5 µm | power of the board 29 %, room temperature during the calibration 25 % |
| 10 min | −40.9 µm | −93.8 to +15.4 µm | room temperature 30 %, power of the board 18 % |
| 30 min | −219.3 µm | −290.4 to −148.2 µm | focal length per kelvin 58 %, room temperature 17 % |
| settled | −298.5 µm | −387.8 to −216.0 µm | focal length per kelvin 70 %, room temperature 12 % |

After five minutes, not even the sign of the error is certain. And the lens hardly matters at that moment: in the warm room, without the heat of a long time in use, it has about the temperature of its calibration. So what to measure first depends on when the device is used.

**What it costs.** One warm-up of the example takes about 5 ms, 1000 of them 5 to 10 seconds on one processor. The program divides them among all processors, which changes no digit: about one second on twelve. The page in the browser shows the curve at once and the interval some seconds later. Nearly all of the time goes into the steps of the
heat network, half of it into the formulas for natural convection.

## Reading a budget

The ranking has two lists: the largest *contributions* and the largest *uncertainties*. The first says what to change in the design. The second says what to measure. A
value that contributes much but is well known needs no measurement, and an unknown value that contributes nothing needs no attention.

## Assumed values

A value with the source `assumed` has a range like any other, but the range is a guess too. So each result lists **all** assumed values that can change it, also the small ones and those without a range. The program also says what part of the variance they cause, and the page does so for a budget. In the example, 33 assumed values can change the budget. In the warm room, they cause 96 % of the variance of the depth error. Its interval is as good as these guesses, not better.

The list follows from what the library computes with. A material that nothing is made of is not in it, and heat capacities are in it only if the result depends on time. Some listed values have no effect on a result: those of a camera that the scenario does not use, or an elastic modulus that only matters on a mesh. None is missing.

An input without any effect still takes its turn when the random devices are drawn, so adding one changes all later draws. The ends of an interval then move within their statistical error.

## Limits

- The intervals describe the uncertainty of the **inputs**. An effect that the model does not contain is not in them.
- All inputs count as **independent**. Two lenses of the same type probably have the same error, but the library draws them one by one. If the errors of both cancel in the result, the interval is too wide; if they add up, it is too narrow.
- **Geometry is exact**: lengths, areas, poses and the pixel pitch have no range. A tolerance of a dimension is not in the interval.
- The numbers belong to **one point**, the worst one of the nominal device. For another device of the same design, another point may be the worst.
- **Over time**, only the times of the history count. A peak between two of them is missed, for the interval of the largest error too. Where two times are equally bad, a small change of an input says little about the largest error, and its shares are a rough guide.
- On a mesh, the samples come from a [small model](mesh.md#an-interval-on-a-mesh), whose own error is not in the intervals. The report states it.
- The shares are linear, and joint effects of two inputs are not in them. If the two intervals differ clearly, they are a guide and no more.
- Ranges are often judgement. The result is then a judgement too, only a consistent one.
