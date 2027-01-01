# Validation

**Question.** Why should anyone believe the numbers?

## Three kinds of evidence, one missing

A model can be wrong in two ways. The equations may be solved wrongly, or they may be the wrong equations. Closed-form solutions and comparisons between
solvers find the first kind of error. Only measurements find the second.

**We have no measurements of our own.** Published ones replace them in part. Their weakness is always the same: the paper reports the drift, but not all
the inputs that a prediction needs, such as the power, the materials or the distance to the object. Such a comparison is a check of plausibility. It can refute
the model, but a match does not confirm it.

## Closed-form solutions (A)

| Case | What it tests |
|---|---|
| Conduction in series and parallel, cooling fin | steady heat network |
| Warm-up of one body, two coupled bodies | transient heat network |
| Heat entering equals heat leaving | assembly of the network |
| Free expansion | growth without rotation |
| Linear gradient in a free body | bending; exact for any shape |
| Bimetal strip | bending of bonded parts |
| Uniform camera, uniform temperature | no pixel moves if the scene grows alike |
| Change of the focal length alone with $m_p = 1$ | focus changes, scale does not |
| Sum of loads | superposition |

What the library computes so far, temperatures, motions, the drift of cameras, the error of a stereo measurement, its budget per cause and its uncertainty, runs as tests against these cases:

| Case | Largest deviation |
|---|---|
| Conduction in series and parallel | 1.4 · 10⁻⁶ relative, from the six digits of the reference |
| Cooling fin in 1 to 32 elements | falls from 6.6 % to 0.007 %, by a factor of about four each time the elements are halved |
| Body that only radiates | below 10⁻¹⁴ relative, for its temperature and for its response |
| Warm-up of one and of two bodies | 0.2 mK of 25 K |
| Cooling by radiation alone | 0.5 mK of 204 K |
| Two plates with a cavity between them, [on a mesh](mesh.md#what-supports-it): settled; between plates of nearly one temperature over time | 0.2 mK of 1260 K; 1.2 mK of 24 K |
| Energy balance of the example device | 2 · 10⁻¹³ W of 30 W |
| Sum of loads in a linear network | 1.3 · 10⁻¹² K of 418 K |
| Free expansion, linear gradient | below 10⁻¹⁸ of motions from 10⁻⁵ to 10⁻³ (rad or m) |
| Bimetal strip after Timoshenko | below 10⁻¹⁴ relative |
| Shift of a pixel against an exact ray through the moved and heated camera | below 10⁻⁸ px of 0.5 px and more |
| Defocus against the lens equation | below 10⁻¹³ m of 0.1 µm and more |
| Uniform camera, uniform temperature | below 10⁻¹¹ px |
| Change of the focal length alone with $m_p = 1$ | scale unchanged, focus not |
| Depth error of two parallel cameras against the formula | below 2 · 10⁻⁴ relative |
| Stereo error against its linear form, for converging cameras | 1 µm of 1 mm, falls with the square of the drift |
| Parts of the linear stereo error against first-order formulas, for converging cameras | below 5 · 10⁻⁸ relative |
| Contributions of the loads against the linear error of all together | 4 · 10⁻¹³ m of 0.1 mm |
| Stereo error during a warm-up: both ends against the settled states; small changes against the linear response over time | below 10⁻⁹ m of 0.5 mm; 4 · 10⁻⁴ of the settled error |
| Uniform rig measures a scene that does not grow | below 10⁻¹² m of 0.1 µm and more |
| Percentage points of the normal distribution, down to a probability of 10⁻³⁰⁰ | below 10⁻¹⁵ relative |
| Shares of the inputs of the [camera on a bracket](uncertainty.md#propagating-uncertain-inputs) against their formula | below 10⁻⁷ |
| Sums of normal inputs: interval by Monte Carlo with 10 000 samples against the exact one | up to 1.5 standard errors |
| Interval of the error over time, for one body with an uncertain heat capacity or an uncertain way to the surroundings, with 20 000 samples, against the closed form at the ends of the range | 1 % of the width, 3 standard errors are 1.5 % |
| The same for the largest error on the way, when it has another sign in another device | below half a standard error |
| Stated statistical error of the interval ends | holds the true end in 98.2 % of 600 cases, expected 98.1 % |

For the example device, the linear approximation of the error at the [worst point of a volume](scenario.md#the-example) is 0.1 µm of 299 µm off for a room 10 K warmer, and 69 µm of 481 µm with all heat sources off. This is no numerical error, but the price of adding up causes.

The two methods for the uncertainty agree for this device: no end of the interval for the depth error differs [clearly](uncertainty.md#the-example-rig).

A native build and one for browsers give the same bits for all results of the example.

## Published measurements (P)

The first three run as tests, from the description of the device to the image or the measured point. In order of usefulness:

**Warm-up of a camera with a 105 mm lens** ([Zhou et al., 2020](references.md#zhou-2020)). The paper gives a network of four temperatures with all its coefficients, the
measured expansion of each part per kelvin, and the measured drift. After 100 minutes the library finds that the case is 9.3 K, the mount 6.6 K and the lens 2.7 K warmer. The change of the scale depends on two numbers that the paper does not state:

| Assumption for an object at 0.9 m | From the image distance | With the change of the distance to the object |
|---|---|---|
| lens focused on the object, image distance 119 mm | 134 ppm | 160 ppm |
| image distance 105 mm | 152 ppm | 178 ppm |

The plateau of the measurement is at about 180 µε (read from a figure). So the size is right, but a gap of up to 20 ppm stays open as long as the object distance is unknown.
We also assumed the units of the coefficients, minutes and kelvin. The coefficients were measured on the same camera, so this case tests an
implementation and not the ability to predict.

**Strain error of a stereo system** ([Yu & Lubineau, 2019](references.md#yu-2019)). Given are the geometry and the displacement of lens and sensor per kelvin. The library finds 32.5 µε/K where the two axes meet,
at 662 mm, and 34.8 µε/K at the stated distance of 730 mm. A separate calculation of the rays gives the same, and at the first place so does a formula: 26 ppm from the image distance and 6.5 ppm because the cameras come closer. The result lies in the range of 30 to 50 µε/K that
[Pan et al. (2015)](references.md#pan-2015) measured. The two are not independent: the simulated geometry is that of the system of
Pan et al., and the displacements were measured on a third camera. The
published correction of the paper has to be used: a sign was wrong in the original.

**Base of a scanner** ([Adamczyk et al., 2020](references.md#adamczyk-2020)). The computed change of 0.531 mm between the mounts at +25 K is the free expansion of aluminium. The measured
length error of the scanner was about 44 ppm/K (*our conversion*), twice as large as the expansion of the base alone. The cameras and the projector, which the paper treats as rigid,
probably contribute the rest. We have not computed the scanner itself, since the temperatures of its cameras are not given.

**Drift of the principal distance.** Measured values of other cameras (*our conversions* to ppm/K):

| Camera | Drift | Source |
|---|---|---|
| 28 mm lens, single-lens reflex | about 35 ppm/K | [Smith & Cope (2010)](references.md#smith-2010) |
| 35 mm lens, airborne | about 14 ppm/K | [Daakir et al. (2019)](references.md#daakir-2019), as used by [Zhou, Rupnik et al. (2020)](references.md#zhou-uav-2020) |
| space camera, 78 mm | 15.7 ppm/K | [Burmeister et al. (2018)](references.md#burmeister-2018) |
| the same camera, another filter and method | −46 ppm/K | the same |
| space camera, 549 mm | 19.5 ppm/K | the same |

The left camera of our example gets 9.0 ppm/K when all its parts get warmer by 1 K, which is below this band. The reason is the [ratio of its pupils](lens.md) of 2.7, which lets only a part of the
expansion of the housing reach the scale. With equal pupils the same camera gets 20.0 ppm/K. The publications do not state the pupils, so the band is a check of the size and not more.

The value with the opposite sign belongs in the table. The authors call it puzzling. It warns against reading too much into the agreement of the others.

**Star cameras on a common bench** ([Herceg et al., 2017](references.md#herceg-2017)). Years of data from three satellites follow a linear relation between a few temperatures
and the angles between the cameras. This supports the linear model for a structure without slipping joints.

**Tilt that turns round during warm-up** ([Robson et al., 2016](references.md#robson-2016)). The qualitative test: can a mount that is heated on one side first show a drift that changes its
direction within half an hour?

**Open data.** The only raw data set that we found belongs to a depth camera at controlled temperatures ([Heindl et al., 2018](references.md#heindl-2018)). We have not evaluated it.

## What the evidence does not cover

- Baseline and relative rotation of a stereo rig against temperature: no published measurement that we could read.
- Any machine vision lens: no published $df/dT$ that we found.
- Repeatability: one careful study of one camera model.

A measurement that would help most is simple to describe: a stereo rig that looks at a stable target, thermometers on board, housing, mount and lens, and
repeated warm-ups *and* changes of the ambient temperature that return to the starting point.
