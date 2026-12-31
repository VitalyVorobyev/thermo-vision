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
images. [Hansen et al. (2012)](references.md#hansen-2012) estimate five of the six parameters of the relative pose and keep the length of the baseline fixed, because
images alone do not contain the scale. A model of the thermal expansion can supply what the images cannot show.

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

## Which error to report

The answer depends on what the user measures:

- **Absolute position** in the frame of the device: all terms count.
- **Length or shape of a part**: a common shift cancels; the scale from the baseline and the compressed depth remain.
- **Repeat measurements at the same place**: only the *change* since the last reference measurement counts.

Positions also refer to a frame. If the reference surface of the device moves with the temperature, a part can seem to move although only the device
did. The reference has to be stated with the result.

## Limits

- **Air.** A temperature gradient in the air bends light. [Robson et al. (2016)](references.md#robson-2016) give 50 µm at 10 m for 0.5 K/m. This does not matter
  for a compact rig, but it does for long distances. It is not modelled.
- **The object** expands as well. Its temperature is the user's concern.
