# Measurement error

**Question.** The camera model has changed by a known amount, but the user keeps the old calibration. How wrong is the measurement?

## The computation

No new geometry is needed:

1. Project a point through the **drifted** device. This gives the image positions that the real cameras would report.
2. Triangulate them with the **calibrated** device.
3. Subtract the true point.

The result is a **bias**, not noise. Averaging more images does not reduce it. The same procedure appears in [Yu & Lubineau
(2019)](references.md#yu-2019) for stereo image correlation and, under the name virtual measurement, in [Adamczyk et al. (2020)](references.md#adamczyk-2020).

The full computation is exact and cheap. The formulas below are its linear approximation for a simple case. They explain the result and serve as a check.

## Two parallel cameras

Let the cameras be parallel, with baseline $B$, principal distance $c$, and a point at depth $Z$ near the optical axes. The disparity is $d = cB/Z$. For small
changes (*derived here*):

$$\frac{\delta Z}{Z} = -\frac{\delta B}{B} - \frac{\delta c}{c} + \frac{Z}{B}\,\varphi - \frac{Z}{cB}\,\delta d_0 .$$

$\delta c / c$ is the change common to both cameras. $\varphi$ is the angle by which the cameras have converged. $\delta d_0$ is the shift of the left principal point minus
that of the right one.

- **Baseline and principal distance** cause a depth error proportional to $Z$. They are not the same, though. A longer baseline scales all three coordinates: the
  world keeps its shape. A common change of the principal distance leaves the lateral coordinates $X$ and $Y$ as they are and compresses only the depth: the world
  changes its shape.
- **Convergence and principal point** cause an error proportional to $Z^2$. At a short distance the first group matters, at a long distance the second.

In the plane of the two axes, the term with $\varphi$ grows by the factor $1 + (x/Z)^2$, where $x$ is the distance of the point from the axis of the camera that turns.

The change of sign between the groups can make a device look good at one distance by accident. A budget must therefore be computed over the
whole measuring volume.

## What a stereo system can notice by itself

In a calibrated pair, corresponding points lie on the same row after rectification. A vertical offset, the **epipolar error**, reveals that something has
changed. The next table shows both errors for a point 0.2 m below the axis and midway between the cameras, with $B = 100$ mm, $c = 8$ mm, $Z = 1$ m (*computed here* with the full
procedure). In the rows with one camera, the right one changes; the sign of the roll and of the single principal distance depends on that and on the position of the point:

| Change | Depth error | Epipolar error |
|---|---|---|
| Convergence by 236 µrad, one camera turns | **+2.37 mm** | 0.02 µm |
| Baseline +472 ppm | −0.47 mm | 0 |
| Principal distance of both +421 ppm | −0.42 mm | 0 |
| Principal distance of one +421 ppm | −0.21 mm | 0.67 µm |
| Roll of one camera by 236 µrad | +0.47 mm | 0.09 µm |
| Pitch of one camera by 236 µrad | −0.03 mm | **1.96 µm** |

With pixels of 3.45 µm, the last value is more than half a pixel and easy to detect. The first is below a hundredth of a pixel, and
stays at a few hundredths at the edge of the field.

**The change that does the greatest harm to depth leaves almost no trace in the epipolar error.** The one that is easy to see is almost harmless. A small epipolar
error is not evidence that the depth is right.

This limits every method that corrects a stereo rig from its own images. [Dang et al. (2009)](references.md#dang-2009) track the calibration continuously from
images. [Hansen et al. (2012)](references.md#hansen-2012) estimate five of the six parameters of the relative pose and keep the length of the baseline fixed. Images alone
do not contain the scale. A model of the thermal expansion can supply what the images cannot show.

## Approaches

| Approach | Use |
|---|---|
| **Full propagation** (project, triangulate, subtract) | the reference; any camera model, any number of cameras |
| **Linear sensitivities** | ranking of causes and uncertainty; checked against the full propagation |
| Change of single parameters ("the focal length moved by 3 px") | not used as a result: parameters compensate each other |

The last row deserves a comment. A calibration can trade principal point against rotation and principal distance against depth. [Robson et al.
(2016)](references.md#robson-2016) report a correlation of 0.7 between the principal distance and one coordinate of the principal point.
Comparing two calibrations parameter by parameter can therefore show large differences that cancel, or small ones that do not. We compare what the cameras
measure.

## The measurement error in the library

The library takes two cameras of a rig, their [drifts](lens.md) and points of the scene. For each point it gives the bias in metres and the epipolar error in pixels, by the full computation above.
Camera models and triangulation come from calibration-rs.

**The frame** is a part of the question. The points are at rest in it, and the user states their coordinates in it. It is one of two:

- the frame against which the motions of the device were computed, for example the flange that holds it;
- the first camera, wherever it is. This is the usual frame of a stereo calibration, and drifts that move both cameras together disappear.

**The epipolar error** is the distance of the point in the second image from the line on which the calibration expects it. It has a sign, so that the errors of several loads add up.

**The way of triangulating** matters when the two rays no longer meet. The library takes a linear method that needs no iteration; for a small gap, it gives the point with the smallest distances from the two rays. Other software
minimises the distances in the images. Without an epipolar error both give the same point. We compared the two with $c$ = 3500 pixels and $B$ = 240 mm, for two points at 0.6 and 0.7 m (*computed here*). For each pixel of
epipolar error, the measured point moves by 50 to 100 µm. Between the two methods it differs by up to 3 µm for parallel cameras, and by up to 29 µm for cameras that converge by 26° at unequal distances from the points.

**The example rig.** Bias in the frame of the left camera when everything has settled, for a point midway between the cameras. The epipolar error is that of a point 50 mm further to the right and 50 mm lower, at 0.6 m, since it is zero in the middle:

| Load | Depth at 0.6 m | Depth at 1 m | Sideways at 0.6 m | Epipolar error |
|---|---|---|---|---|
| Ambient, per K | −17.9 µm | −29.9 µm | −2.6 µm | 0.000 px |
| Board, per W | −22.7 µm | −35.2 µm | −3.1 µm | −0.001 px |
| Left camera, per W | −25.1 µm | −44.2 µm | −1.8 µm | −0.008 px |
| Right camera, per W | −28.4 µm | −47.6 µm | −4.9 µm | +0.008 px |

The first row follows from the formula above. The baseline of 240 mm grows by 5.12 µm or 21.3 ppm and the principal distance by 8.5 ppm, and 29.8 ppm of 0.6 m are 17.9 µm. A room that is 10 K warmer gives an error of 0.18 mm, and nothing in the
images shows it.

**Small drifts.** The full computation is not linear, but for a drift of this size it nearly is. Ten times the drifts of the table give ten times the bias, to 0.2 µm of 0.4 mm. The larger error of adding loads lies in the
[temperatures](response.md).

**The linear form.** To say what each cause contributes, the library also gives the derivative of the full computation at zero drift, as a central difference. It is split into five parts that add up: rotation, translation, focal length, principal point
and tilt of the image plane. For converging cameras with different lenses and drifts of up to 60 µrad and 0.4 pixels, it differs from the full computation by 1 µm of 1 mm, and by a quarter of this for half the drift. In the frame of the left camera, one kelvin of the room gives
−17.9 µm of depth at 0.6 m: −12.8 µm from the translation and −5.1 µm from the focal length. A whole volume and several loads are the subject of the chapter [Asking a question](scenario.md).

## Which error to report

The answer depends on what the user measures:

- **Absolute position** in the frame of the device: all terms count.
- **Length or shape of a part**: a common shift cancels; the scale from the baseline and the compressed depth remain.
- **Repeat measurements at the same place**: only the *change* since the last reference measurement counts.

Positions also refer to a frame. If the reference surface of the device moves with the temperature, a part can seem to move although only the device
did. The reference has to be stated with the result.

## Limits

- **Distortion.** The library computes the error for images without distortion, as if it had been removed perfectly. That the distortion itself changes with temperature is not modelled.
- **Field of view.** For single points, the library does not check whether they lie within both images. For the volume of a [scenario](scenario.md) it does.
- **Small drifts only.** A rotation above 0.1 rad or a change of the focal length above a tenth is refused, and so is a point whose rays no longer meet in front of the cameras.
- **Air.** A temperature gradient in the air bends light. [Robson et al. (2016)](references.md#robson-2016) give 50 µm at 10 m for 0.5 K/m. This does not matter
  for a compact rig, but it does for long distances. It is not modelled.
- **The object** expands as well. Its temperature is the user's concern.
