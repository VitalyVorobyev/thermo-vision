# What heat does to a camera

## Four mechanisms

**The structure expands.** Aluminium grows by 23.6 ppm per kelvin. The distance between two cameras of a stereo rig grows with it.

**The structure bends.** If one side of a plate is warmer than the other, the plate curves. The angle between two cameras
changes, and angles are amplified by the working distance.

**The camera changes inside.** The lens barrel gets longer, the refractive index of the glass changes, and the sensor moves with the
board that carries it. The image scale, the principal point and the focus change.

**Joints slip.** Screwed parts with different expansion slide when the thermal force exceeds friction. They do not slide
back in the same way.

The first three are elastic and can be computed. The fourth is history: it can only be bounded.

## Orders of magnitude

Take two parallel cameras 100 mm apart that look at an object 1 m away. The focal length is 8 mm, the bar and the
barrels are aluminium, the sensors are silicon, and the lenses are treated as thin (pupil magnification 1, constant focal length). The error of the measured depth is (*derived here*; the formulas are in
[Measurement error](measurement.md)):

| Cause | Change of the camera model | Depth error |
|---|---|---|
| Everything 20 K warmer: the bar | baseline +472 ppm | −0.47 mm |
| Everything 20 K warmer: the barrels | principal distance +421 ppm | −0.42 mm |
| Bar 10 mm thick, its back 1 K warmer than its front | cameras converge by 236 µrad (0.014°) | +2.4 mm |
| One sensor shifts sideways by 1 µm | principal point moves by 1 µm | 1.25 mm |

If the front is warmer, the cameras diverge and the sign changes. For a lens with pupil magnification 2.7, the error from the barrels is less than half as large, see [Lens and
sensor](lens.md).

One kelvin *across* the bar does more harm than twenty kelvin of the *whole* bar. This is a property of this geometry, not a law:
at a distance of 0.2 m, or with a bar five times thicker, both errors are equal. That is the reason to compute a budget for each device
instead of trusting a rule of thumb.

## What has been measured

Measured drift of real cameras falls into a surprisingly narrow band, although most studies cover a single device.

| Observation | Value | Source |
|---|---|---|
| Image drift during warm-up | some tenths of a pixel | [Handel (2009)](references.md#handel-2009) |
| The same, 25 mm lens, body 20 K warmer | 0.3 px horizontal, 1.1 px vertical | [Adamczyk et al. (2018)](references.md#adamczyk-2018) |
| The same, 75 mm lens, 2.2 µm pixels | from −2.8 to +1.2 px | [Robson et al. (2016)](references.md#robson-2016) |
| Apparent strain of a rigid object after warm-up | 70 to 230 µε | [Ma et al. (2012)](references.md#ma-2012) |
| The same for a stereo system | 30 to 50 µε per kelvin | [Pan et al. (2015)](references.md#pan-2015) |
| Principal distance of a 28 mm lens | about 35 ppm per kelvin | [Smith & Cope (2010)](references.md#smith-2010), our conversion |
| Principal distance of phone cameras | about 40 to 115 ppm per kelvin of the battery, depending on phone and run | [Elias et al. (2020)](references.md#elias-2020), our conversion |
| Time until the drift settles | 40 minutes to 2 hours | several of the above |

Three observations contradict what one might expect.

**The drift can turn round.** In the experiment of Robson et al., the image moved one way for seven minutes, was back at its start
after about thirty, and then went on in the other direction. The authors explain it mainly by the top of the lens mount
warming before the bottom, so that the lens first tilts and then recovers, and partly by the weight of the long lens. The same image position therefore occurs at two very
different temperatures. A correction that reads one thermometer cannot be right both times.

**Some cameras repeat well, others do not.** [Handel (2009)](references.md#handel-2009) repeated the warm-up of one camera five times over several weeks, and the size of the fitted rotation varied by half a percent.
[Adamczyk & Nimura (2024)](references.md#adamczyk-2024) found the opposite for another camera with changes of the ambient temperature. Starting cold each time and passing through several temperatures are different tests, and only the
second shows hysteresis.

**A regulated sensor still drifts.** A camera that held its sensor at a constant 5 °C drifted nevertheless while its housing
warmed up ([Adamczyk & Nimura, 2024](references.md#adamczyk-2024)). The sensor's temperature is not the temperature of
the structure.

**Calibrating again may not show it.** [Yu & Lubineau (2019)](references.md#yu-2019) calibrated before and after warm-up and
found no regular change: the scatter of the calibration hid a drift that was large enough to spoil the strain measurement.

Read published values with care. The stand that holds the camera also expands, and few authors say how much.
[Nimura & Adamczyk (2022)](references.md#nimura-2022) built an invar stand for this purpose and still found that it contributed
up to 16 % of the drift. Values from analogue cameras of the 1990s do not transfer at all: part of their drift was a
clock frequency ([Beyer, 1992](references.md#beyer-1992)).

## Who predicted it before

Most published work *corrects* drift: it fits a function of temperature to measurements of one camera. Few authors compute it from the
design. The closest to our approach are:

- [Zhou et al. (2020)](references.md#zhou-2020), who describe one camera by four temperatures (board, case, mount, lens) and
  measured expansion rates of its parts, and reproduce its warm-up curve.
- [Adamczyk et al. (2020)](references.md#adamczyk-2020), who compute the deformation of a scanner's base with finite elements, simulate
  the measurement through the deformed device, and derive a correction. They assume one uniform temperature and rigid cameras.
- [Turella et al. (2019)](references.md#turella-2019), who carry out a complete STOP analysis for a space camera and relate its
  line of sight to a few temperature sensors.

We found no published measurement of the baseline and relative rotation of a stereo rig against temperature that we could open. For
the device this project cares about most, the evidence is the thinnest.
