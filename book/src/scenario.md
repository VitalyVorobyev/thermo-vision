# Asking a question

**Question.** The device is described. How wrong will its measurements be in *my* room and *my* working volume, and what causes the error?

## The scenario

A question is a second JSON file, the **scenario**, next to the [manifest](manifest.md). It says which cameras measure, where, and what is different from the calibration.
The repository has one for the example device
([`examples/stereo-rig-warm-room.json`](https://github.com/VitalyVorobyev/thermo-vision/blob/main/examples/stereo-rig-warm-room.json)) and a JSON Schema
([`schemas/scenario.json`](https://github.com/VitalyVorobyev/thermo-vision/blob/main/schemas/scenario.json)):

```json
{
  "version": 1,
  "name": "Stereo rig in a room that is 10 K warmer than during the calibration",
  "cameras": { "first": "left", "second": "right" },
  "frame": { "kind": "first_camera" },
  "volume": { "min": [0.04, -0.1, 0.6], "max": [0.2, 0.1, 1.0], "points": [5, 5, 5] },
  "loads": { "ambient_temperature": 306.15, "sources": [] }
}
```

| Field | Meaning |
|---|---|
| `cameras` | the stereo pair. The epipolar error is measured in the image of the second camera |
| `frame` | where the measured points are at rest: `first_camera`, or `device` with the id of a `frame` of the manifest, such as the flange that holds the device |
| `volume` | a box in this frame, in metres, with a regular grid of points that includes its faces; at most 10 000 points |
| `loads` | the new state: `ambient_temperature` in kelvin, or no such field if it does not change, and a list of `sources` such as `{ "source": "board", "power": 0 }` in watts |
| `history` | optional, for a [warm-up](#the-warm-up): the loads before the new ones, and the times to look at |
| `non_repeatable` | optional: standard deviation of a measured position per axis, in metres, after a thermal cycle back to the same state, with its source |

**Loads are absolute values, not changes.** What is not listed stays as in the reference state. The library knows that state from the manifest and forms the difference itself. This way, a scenario keeps
its meaning when the reference state is corrected.

As with the manifest, unknown fields are errors, and all broken rules are reported together, each with its place.

## The budget

The answer has the [bias](measurement.md) at every point of the volume that both cameras see:

| Result | How it is computed |
|---|---|
| one entry per **load** | linear: the response to this load times its change, then the derivative of the measurement |
| its five **parts** | the same for only the rotation, translation, focal length, principal point or tilt of the image plane |
| **linear total** | all loads together. The loads add up to it, and so do the parts |
| **full model** | the nonlinear heat network with the new loads, then projection and triangulation with the drifted cameras |
| **error of the linearisation** | linear total minus full model |
| **non-repeatable** part | as given in the scenario, or marked as unknown |

For each field there is the worst point with its signed error, the root mean square per axis, and the largest epipolar error. The loads are sorted by the error at their worst point.

**Why both ways?** Only linear contributions add up, so only they can say what a cause is worth. Only the full model says what the sum is worth. If the error of the linearisation is as large as a contribution, the ranking
of the causes is still a guide, but the total must come from the full model.

**What the parts mean.** They are parts of the motion against the frame of the scenario. With `first_camera`, rotation and translation are those of the second camera relative to the first. A
camera rotates about its entrance pupil. With another centre, a part of the rotation would count as translation, so the two are comparable only with this convention.

A point that is not in both images is left out and counted. If no point is left, that is an error.

## The example

We asked three questions about the [example rig](response.md#the-response-of-the-library): a room that is 10 K warmer, all heat sources off, and both. In all three, the error is largest in the corner at $x$ = 0.2 m, $y$ = −0.1 m, $z$ = 1 m. Its mirror image at $y$ = +0.1 m has the same error.
Depth error there, by load and part (*computed here*):

| Load | Rotation | Translation | Focal length | Sum |
|---|---|---|---|---|
| Ambient, +10 K | 0.0 µm | −213.4 µm | −85.3 µm | **−298.6 µm** |
| Board, −5 W | −34.7 µm | +161.0 µm | +55.7 µm | **+181.9 µm** |
| Left camera, −2.5 W | +8.2 µm | +63.2 µm | +58.1 µm | **+129.4 µm** |
| Right camera, −2.5 W | +8.2 µm | +66.4 µm | +25.3 µm | **+99.9 µm** |

Principal point and tilt contribute nothing here, because each camera of the example has one temperature and its parts lie on one axis. The right camera has its own worst point elsewhere, at $x$ = 0.04 m, with 138.4 µm. It therefore ranks before the left one.

And altogether:

| Depth error | Room 10 K warmer | All sources off | Both |
|---|---|---|---|
| Linear total | −298.6 µm | +411.3 µm | +112.6 µm |
| Full model | −298.5 µm | +480.6 µm | +164.1 µm |
| **Error of the linearisation** | −0.1 µm | −69.4 µm | −51.4 µm |
| Full model, root mean square over the volume | 242.6 µm | 387.4 µm | 130.3 µm |

- The largest part is the **baseline**. It grows with the aluminium bar.
- For the warmer room, the linear approximation is as good as exact. For the sources off, it misses a seventh.
- **Effects do not add up in the full model.** The results of the first two columns have the sum +182.1 µm, but both changes together give +164.1 µm. No list of single effects shows these 18 µm.
- The third case looks better than the first two only because two large errors have opposite signs. This holds for one temperature of the room.
- The epipolar error stays below 0.02 pixels in all three cases. The images do not show that anything is wrong.

The library also warns that in the warmer room the housing of the left camera, at 323.5 K, leaves the range for which its expansion coefficient is meant, that some nodes are long, and that a heat source sits in the node of each lens.

## The warm-up

The budget is for a device that has settled. How long does that take, and how wrong is a measurement until then? The scenario can say what came before
([`examples/stereo-rig-switched-on.json`](https://github.com/VitalyVorobyev/thermo-vision/blob/main/examples/stereo-rig-switched-on.json), shortened):

```json
"loads": { "sources": [] },
"history": {
  "before": [
    {
      "time": 0,
      "loads": {
        "sources": [
          { "source": "board", "power": 0 },
          { "source": "camera_left", "power": 0 },
          { "source": "camera_right", "power": 0 }
        ]
      }
    }
  ],
  "times": [0, 60, 300, 600]
}
```

The device has settled under the first loads of `before`. From one entry to the next, the loads change linearly, for example the temperature of a room in the morning. At the time of the last entry, the `loads` of the scenario take over at once and stay.
So a device that is switched on needs one entry, and every warm-up ends at the full model of the budget for the same scenario.

In `before` too, **what is not listed is as in the reference state**, not as in the entry before or in the new `loads`. A room that is warmer all the time must therefore be in every entry and in `loads`.

The library follows the temperatures with the nonlinear [heat network](heat.md), or with [finite elements](mesh.md#how-long-until-the-error-is-there), and computes motion, drift and measurement at each time. It states two numbers per point: the **error** now, and the change **still to come** until the device has settled.

For the example, all three heat sources are switched on at time 0. The device was calibrated with its electronics on and settled. For the right column, the temperature of the warmer room is in `before` and in `loads`. Depth error in the same corner as above (*computed here*):

| Time | Room as in the calibration | Room 10 K warmer |
|---|---|---|
| 0 | +480.6 µm | +164.1 µm |
| 1 min | +467.0 µm | +150.5 µm |
| 5 min | +361.5 µm | +46.0 µm |
| 10 min | +273.0 µm | −40.9 µm |
| 20 min | +155.0 µm | −154.9 µm |
| 30 min | +87.1 µm | −219.3 µm |
| 1 h | +15.0 µm | −285.6 µm |
| 2 h | +0.4 µm | −298.2 µm |
| 4 h | 0.0 µm | −298.5 µm |

- **Half of the change takes about 12 minutes**, and 97 % an hour. Waiting removes only the part that comes from switching on.
- **A small error is not a settled device.** In the warmer room, the error passes through zero after about seven and a half minutes, and then grows to 0.3 mm. A test against a reference object at that moment would pass. The change still to come tells the difference: it is 0.3 mm at that time.
- These are the nominal values. [How uncertain they are](uncertainty.md#over-time) changes on the way.
- The times depend on the heat capacities, which the manifest must have, and on the conductances. If all capacities are wrong by a factor, so is the waiting time.

## Alternatives

| Approach | Why not |
|---|---|
| Loads as changes | the user would have to know the reference state, and a correction there would silently change the question |
| The question inside the manifest | one device has many questions |
| Contributions from the full model, one load at a time | they do not add up, as the example shows, and what is missing belongs to no cause |
| A single number for the volume | the sign and the place of an error say what to do about it |

## Limits

- **Budget and warm-up have the nominal values** of the manifest. Many of these have wide ranges, so the numbers show size and order, not micrometres. How uncertain they are is a separate result: the next chapter has it for
  this example, [settled](uncertainty.md#the-example-rig) and [over time](uncertainty.md#over-time).
- **Only the chosen times** are in the result. A peak between two of them is missed, and an error can be larger on the way than at both ends. After switching on the example, the largest error in the volume first grows from 486 to 496 µm, twenty seconds later, and only then falls.
- **Contributions of single loads** exist only for the settled state, not over time.
- **What does not repeat** is only passed on. If it is unknown, it is not zero: in one study the spread was as large as [most of the drift](uncertainty.md#three-kinds-of-contribution).
- **Two cameras**, images without distortion, and the other [limits of the measurement error](measurement.md#limits).
- The grid can miss an extreme between its points. The error changes smoothly and is usually largest at a corner, which the grid contains.
