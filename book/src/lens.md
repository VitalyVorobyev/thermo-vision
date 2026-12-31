# Lens and sensor

**Question.** The lens gets warmer, the barrel gets longer, the sensor moves. What does calibration see of it?

## Three things called "focal length"

- The **focal length** $f$ is a property of the glass: where the lens focuses light from infinity.
- The **image distance** $v_0$ is a property of the mechanics: how far the sensor sits behind the rear principal plane of the lens.
- The **principal distance** $c$ is what calibration finds. In pixels it is $f_x = c / p$, with the pixel pitch $p$.

Papers on camera drift use the word focal length for the third. Datasheets and optics books use it for the first. A slope of
"focal length against temperature" from a calibration is not the $df/dT$ of the lens.

## Principal distance

The rays through the centre of the aperture decide where a point appears in the image. They enter through the **entrance pupil**, the image of the
aperture seen from the front, and leave through the **exit pupil**. The entrance pupil is the centre of projection. The ratio of the diameters of the two is
the pupil magnification $m_p$. In image space the rays leave with slopes divided by $m_p$. For an ideal thick lens this gives

$$c = \frac{v_0}{m_p} + f\left(1 - \frac{1}{m_p}\right).$$

**The principal distance is a combination of image distance and focal length, with weights that add up to 1.** For $m_p > 1$ it lies between the two. This is formula (4) of [Aggarwal & Ahuja (2001)](references.md#aggarwal-ahuja-2001)
in other variables. [Steger (2017)](references.md#steger-2017) uses the same geometry for tilted lenses.

Pupil magnifications of real lenses are far from 1:

| Lenses | $m_p$ | Source |
|---|---|---|
| three lenses with 16 mm focal length | 2.7 to 4.1 | computed from Table 1 of Aggarwal & Ahuja (2001) |
| three lenses with 25 mm | 0.67 to 1.3 | the same |
| 12.5 mm and 16 mm C-mount lenses | about 2.7 and 3 | Steger (2017) |
| 150 mm macro lens | about 0.3 | Steger (2017) |

## Drift of scale

Differentiating with respect to temperature (*derived here*):

$$\frac{dc}{dT} = \frac{1}{m_p}\frac{dv_0}{dT} + \left(1 - \frac{1}{m_p}\right)\frac{df}{dT} + (v_0 - f)\,\frac{d}{dT}\!\left(\frac{1}{m_p}\right),
\qquad
\frac{1}{f_x}\frac{df_x}{dT} = \frac{1}{c}\frac{dc}{dT} - \alpha_{\text{pixel}} .$$

The last term is the expansion of the sensor itself: 2.56 ppm/K for free silicon ([Swenson, 1983](references.md#swenson-1983)).

What follows from it:

- With $m_p = 1$, the thin lens of the textbooks, **a change of $f$ alone does not change the scale**. It only blurs the image. The mechanics
  alone decide.
- With $m_p = 2.7$, 63 % of a change of $f$ reaches the scale, and only 37 % of a change of $v_0$.
- With $m_p < 1$, the scale *falls* when $f$ rises.
- With a very large $m_p$ (a lens telecentric on the image side), moving the sensor does not change the scale at all.

## Drift of focus

An object at distance $u$ is sharp where $1/v = 1/f - 1/u$. With the magnification $m = v_0/f - 1$, the distance between sensor and sharp image changes
by (*derived here*)

$$\frac{d(v_0 - v)}{dT} = \frac{dv_0}{dT} - (1+m)^2\,\frac{df}{dT} + m^2\,\frac{du}{dT} .$$

An example: $f = 25$ mm, object at 500 mm, $df/f = 5$ ppm/K, aluminium between lens and sensor (23.6 ppm/K), constant $m_p$:

The scale columns are changes of $f_x$ and contain the expansion of the sensor, −2.56 ppm/K, in every row.

| What changes | Scale, $m_p = 1$ | Scale, $m_p = 2.7$ | Focus |
|---|---|---|---|
| only $f$ | −2.6 ppm/K | +0.5 ppm/K | −0.14 µm/K |
| only the mount | +21.0 ppm/K | +6.5 ppm/K | +0.62 µm/K |
| both | +21.0 ppm/K | +9.6 ppm/K | +0.48 µm/K |

With the same mechanics and the same glass, the scale of one lens drifts more than twice as much as that of the other, only because of their pupils.

**A lens made athermal for focus still drifts in scale.** Setting the focus drift to zero requires $dv_0 = (1+m)^2 df$, and the scale then changes with
$f$. Manufacturers of temperature-stabilised lenses advertise a constant focus. That says nothing about a constant calibration.

**Blur alone does not move a point.** The blur disc of a symmetric aperture is centred on the same ray. A shift needs asymmetry: vignetting at the edge of the
field, a tilted sensor, or a detector with a bias of its own.

## Where $df/dT$ comes from

For one thin element in air ([Jamieson, 1981](references.md#jamieson-1981)):

$$\frac{1}{f}\frac{df}{dT} = \alpha_g - \frac{1}{n-1}\frac{dn_{\text{rel}}}{dT},$$

with the expansion $\alpha_g$ of the glass, its index $n$, and the temperature coefficient of the index relative to air. The two terms partly cancel, so most
glasses give a small number:

| Glass | $\alpha_g$ (ppm/K) | $dn_{\text{rel}}/dT$ (10⁻⁶/K) | $df/f$ (ppm/K) |
|---|---|---|---|
| N-BK7 | 7.1 | 3.0 | 1.3 |
| N-BAK4 | 7.0 | 3.9 | 0.2 |
| N-LAF2 | 8.1 | 1.0 | 6.8 |
| N-SF6 | 9.0 | 1.5 | 7.2 |
| N-PK52A | 13.0 | −6.4 | 25.8 |

The data are from the [Schott datasheets](references.md#schott-datasheets) (green light, 20 to 40 °C), the last column is computed. Plastic lenses are another world: Jamieson gives
137 ppm/K for acrylic.

Two traps. The coefficient is published both *absolute* and *relative to air*; the relative one belongs to a slow change in which the air has the temperature of the lens
([Schott TIE-19](references.md#schott-tie19)). And some teaching texts give a "change of the focal length" that already contains the expansion of the housing. That is the
change of focus.

A real lens has many elements. Its $df/dT$ depends on the powers of all of them, on the glasses and on the air gaps. Without the prescription, it cannot be computed.
**We found no published $df/dT$ for any named machine vision lens.**

## Approaches and our choice

| Approach | Needs | Gives |
|---|---|---|
| Ray tracing through the prescription | the lens design, which vendors do not publish | everything |
| **Thick lens with pupils** | $f$, $m_p$, $v_0$ and their slopes | scale, focus, centre of projection |
| Pinhole with $c = f$ | $f$ | mixes scale and focus |
| Fit of $c(T)$ to a calibration | measurements | one camera |

We use the thick lens with pupils. It is the simplest model that keeps scale and focus apart, and its inputs can be found:

| Input | Where a user finds it | Quality |
|---|---|---|
| $f$, aperture, pixel pitch, focus distance | datasheet | good |
| $c$ at the reference temperature | calibration | good |
| $m_p$ | exit pupil distance from the maker, or the pupil diameters measured from both ends | about 10 % |
| $dv_0/dT$ | materials and lengths of barrel and mount, and the shift of the principal point inside the lens | fair |
| $df/dT$ | almost never published; otherwise a prior | poor |

**The spaces between the elements** matter as much as the glass. They expand with the barrel, which changes the focal length and shifts the principal points inside the lens. For two thin lenses with powers that do not
change, in a barrel of aluminium (*computed here*; focused at infinity, the shift counted towards the scene and beyond a plain expansion of the barrel by the length $f$):

| Focal lengths and distance | $f$ | $df/f$ | Shift over $f$ |
|---|---|---|---|
| −30 and 15 mm, 20 mm apart (wide angle) | 12.9 mm | −13 ppm/K | +9 ppm/K |
| 30 and 30 mm, 20 mm apart | 22.5 mm | +12 ppm/K | +8 ppm/K |
| 20 and −60 mm, 8 mm apart | 25 mm | −4 ppm/K | −2 ppm/K |
| 100 and −50 mm, 60 mm apart (telephoto) | 500 mm | −142 ppm/K | −85 ppm/K |

The shift acts like a longer mount: it is a part of $dv_0$. The telephoto design is so sensitive that makers must compensate it, and only their data help.

For a short glass lens of unknown design we assume $df/f = 5 \pm 15$ ppm/K, and $0 \pm 10$ ppm/K of $f$ for the shift. This is our judgement from the two tables above, not a published figure. A user who measures
both $f_x$ and the best focus at two temperatures can determine $df/dT$ and $dv_0/dT$ separately, if $m_p$ is known. The scale alone cannot separate them.

## Tilt, decentring and the principal point

If the lens tilts on its mount or the sensor shifts on its board, the image moves. This is the largest visible effect in many
measurements. In the experiment of [Robson et al. (2016)](references.md#robson-2016), a tilt of 46 µrad would explain a shift of 1.2 px, and a difference of about 3 K between the
top and the bottom of the lens mount would cause it (*our estimate*). The principal point of a calibration also absorbs a small rotation of
the whole camera. The two are hard to tell apart in an experiment. In a model they are separate: a shift of the sensor changes the
principal point, a rotation of the housing changes the pose.

A sensor on its package also curves with temperature, like a bimetal strip. This acts like a curved image field and not like a motion.

## The drift of a camera in the library

The library takes the small motions of the [sensor frame and the lens frame](manifest.md#cameras) and their changes of temperature. From these it computes, to first order:

| Result | From |
|---|---|
| change of $f_x$ and $f_y$ | the formula for $dc$ above, and the expansion of the pixels |
| change of $c_x$ and $c_y$ | where the optical axis now meets the sensor |
| tilt of the image plane | the rotation of the sensor against the lens, divided by $m_p$. This is the tilt that a calibration with a tilted sensor finds |
| motion of the camera | the motion of the entrance pupil with the rotation of the lens; about the optical axis, with that of the sensor |
| change of the focus | the defocus, which is the distance between the sensor and the sharp image of the old plane; and the change of $1/D$, which is the defocus divided by $c^2$ |

The reciprocal of the distance is used because it stays nearly linear. The distance does not: the lens of the example, focused at 100 m, is sharp at 24 m when the sensor goes back by 5 µm, while the derivative would put the sharp plane behind the camera.

Different from the formula above, the old plane keeps its distance from the entrance pupil and not from the principal plane. At a small magnification there is hardly a difference.

For the left camera of the [example](manifest.md) with $f = 12.5$ mm, pixels of 3.45 µm and a sharp plane at 0.6 m, this gives:

| Change | $f_x$ | $c_x$ | Image of a point 0.2 m beside the axis at 0.6 m | Sharp plane |
|---|---|---|---|---|
| sensor 1 µm to the right | 0 | +0.29 px | +0.29 px | 0 |
| sensor 1 µm away from the lens | +29 ppm | 0 | +0.04 px | −2.3 mm |
| lens 1 µm to the right | 0 | −0.29 px | −0.30 px | 0 |
| lens turned by 50 µrad about its rear principal point | 0 | +0.18 px | −0.01 px | 0 |
| all 10 K warmer, housing held 50 mm behind the lens | +90 ppm | 0 | +0.14 px | −5.0 mm |

The fourth row shows why single parameters say little. The principal point and the direction of the camera both change, and in the image they almost cancel. A lens that turns about its rear principal point leaves the middle of the image of a distant scene at rest. Towards the edge a small shift remains unless $m_p = 1$.
In practice a lens turns about its flange, so that this point also moves sideways, and the third row counts.

**The example rig.** With the [response](response.md#the-response-of-the-library) of the device, the library gives the drift of all cameras for each load, and the motion of one camera against the other. Settled, for the example:

| Load | $f_x$ left | $f_x$ right | Sharp plane left | Baseline | Rotation about $y$ |
|---|---|---|---|---|---|
| Ambient, per K | +8.5 ppm | +8.5 ppm | −0.48 mm | +5.12 µm | 0.00 µrad |
| Board, per W | +11.7 ppm | +8.5 ppm | −0.65 mm | +7.74 µm | −1.66 µrad |
| Left camera, per W | +26.6 ppm | +6.7 ppm | −1.49 mm | +6.19 µm | +0.78 µrad |
| Right camera, per W | +6.7 ppm | +26.9 ppm | −0.37 mm | +6.25 µm | +0.79 µrad |

The baseline here is that of the entrance pupils, which is what a stereo calibration finds. It differs by about 0.01 µm from that of the lens frames in the response chapter. The principal points stay at rest only because this simple device has no
gradient across a camera.

The changes do not arrive together. One minute after 1 W more in the left camera, its own $f_x$ has changed by 7.8 ppm and that of the other camera not at all; after ten minutes by 21.0 and 1.5 ppm. The rotation peaks at 0.94 µrad after about six minutes and falls back to 0.78 µrad.

When a heat source sits on a node that gives the lens its temperature, the library warns that a gradient in the glass is not in the result. A lens with a node of its own gets no warning, although heat from the housing can cause a gradient there too.

## Limits

- **A sensor that is tilted on purpose** (Scheimpflug) is refused. With $m_p \ne 1$, a further tilt about the other axis would need a skew that common camera models do not have. For a sensor that is parallel in the reference state, this skew is
  of second order, $\tau_x \tau_y\,|1 - 1/m_p^2|$ of $f_x$ with the tilts of the sensor against the lens: about 10⁻⁸ for 100 µrad and $m_p = 2.7$.
- **First order only.** The neglected part grows with the square of the change and with $f_x$. When sensor and lens turn by 100 µrad, move by 5 µm and get 50 K warmer or colder, it is at most about 0.001 px of 5 px for the lens of the example, and 0.01 px of 20 px for a 50 mm lens focused at 50 mm. With ten
  times larger motions, the example reaches 0.08 px.
- **Distortion** is held constant. [Smith & Cope (2010)](references.md#smith-2010) found no trend of the distortion coefficients over 30 K.
  Phone cameras with plastic lenses may differ.
- **A radial gradient inside a lens** can matter more than uniform heating. For a single N-BK7 element with $f = 25$ mm, 4 mm thick and with 6 mm
  semi-aperture, one kelvin between the centre and the edge changes $f$ by about 33 ppm (*derived here*, with the absolute coefficient of the index and a free expansion of the thickness), against 1.3 ppm for one kelvin of uniform
  heating. The model does not include it.
- **Play in threads and loose elements** are not modelled. They belong to the part that does not repeat.
