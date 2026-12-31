# Thermal behaviour of lenses and sensors, and calibrated intrinsics

Access levels: full, partial, abstract, secondary (known only through another source), not read.
"Derived here" marks our own derivation. Numeric checks: `checks/lens_thermal_check.py`.


---

## 1. Works

### Glass and thermal optics

**jamieson-1981.** T. H. Jamieson, "Thermal effects in optical systems", Optical Engineering 20(2), 156-160, 1981.
DOI 10.1117/12.7972683. Copy read: wp.optics.arizona.edu/optomech (Jamieson-1981.pdf). Access: full.
- Thin lens in air (eq. 8, p. 157): `x_f = (1/f) df/dT = x_g - (1/(n - n_air)) (dn/dT - n dn_air/dT)`, with absolute
  `dn/dT`; `x_g` is the glass CTE. `x_f` does not depend on lens shape. This is the opto-thermal expansion coefficient.
- `dn_air/dT = -0.964e-6 /K` at 0.55 um, 15 C (eq. 4, p. 157).
- Doublet: `x_f = (f/f1) x_f1 + (f/f2) x_f2` (eq. 9); achromat: `(V1 x_f1 - V2 x_f2)/(V1 - V2)` (eq. 10, p. 157).
- Table II (p. 158), `x_f` in 1e-6/K: BK7 0.98, BaK4 -0.23, SF11 -10.61, FK52 27.50, acrylic 137.17,
  polycarbonate 132.04, germanium -85.19. Text p. 157: a BK7/SF11 achromat has 8.51.
- Focus athermalization = matching the mount CTE to `x_f` (p. 157). Mount CTEs quoted: Invar 0.9, aluminium 23.6,
  magnesium 26.0 (1e-6/K, p. 157).
- Radial gradient in one element (eq. 16, p. 159): OPD = `T0 [(n - n_air) x_g dt + dn]`, `T0` the centre thickness.
  10 mm of SF11 with 1 K centre to edge gives 0.3 waves (p. 160). We reproduce 0.296 waves at 546 nm.
- Limitations: paraxial, thin elements. It treats focus and aberration only, never image scale or calibration.
  Table II is for older glass types.

**schott-tie19.** SCHOTT, "TIE-19 Temperature Coefficient of the Refractive Index", Technical Information,
August 2023. media.schott.com/api/public/content/0dcd87a2d36942a3946d033f0a9065e6. Access: full (text; plots not digitised).
- Eq. 2 (p. 2), absolute index, `T0 = 20 C`, wavelength in um:
  `dn_abs/dT = (n^2 - 1)/(2n) [D0 + 2 D1 dT + 3 D2 dT^2 + (E0 + 2 E1 dT)/(lambda^2 - lambda_TK^2)]`.
- Eq. 3 (p. 2) is its integral, `D0 dT + D1 dT^2 + D2 dT^3 + (E0 dT + E1 dT^2)/(lambda^2 - lambda_TK^2)` in the bracket.
- Eq. 7 (p. 2): `dn_rel/dT = (dn_abs/dT - n_rel dn_air/dT)/n_air`. Eqs. 8-10 (pp. 2-3) give the air index and its derivative.
- Valid -100 to +140 C and 0.365 to 1.014 um; data-sheet coefficients are "guideline values"; melt-specific
  measurement better than +-5e-7/K on request (p. 3).
- Relative coefficient at the e-line, +20/+40 C, runs from +24.1e-6 (P-SF68) to -6.7e-6/K (N-PK51) (p. 3 and Table 1).
- Check: eqs. 2, 7-10 with the N-BK7 constants give abs 1.62, rel 2.95 at 30 C; the data sheet lists 1.6 and 3.0.

**hoffmann-1990.** H. J. Hoffmann, W. W. Jochs, G. Westenberger, "Dispersion formula for the thermo-optic coefficient
of optical glasses", Proc. SPIE 1327, 219-230, 1990. DOI 10.1117/12.22537. Access: abstract.
- Origin of the formula used in TIE-19. Per the abstract, tested on more than 140 glasses, with an extended temperature
  range for 22 of them.

**schott-datasheets.** SCHOTT, "Optical Glass Datasheets" (collection, sheets dated 2013-2014),
media.schott.com/api/public/content/38cbbe876d324e03b1881d33f3d26635; N-BK7 sheet of 01-Dec-2023,
.../41e799d0bf874807a0bb8e702fbb75b5. Access: partial (sheets listed in section 3).

**jamieson-1992.** T. H. Jamieson, "Athermalization of optical instruments from the optomechanical viewpoint",
Proc. SPIE 10265, 1026508, 1992. DOI 10.1117/12.61105. Access: abstract.
- The abstract defines two material coefficients, one for uniform temperature change and one for spatial gradients, and
  calls plastics, infrared materials and liquids the critical cases.

**wallace-2021.** N. Wallace, "Methods for thermally balanced mounting of refractive optical elements", master's report,
University of Arizona, 2021. wp.optics.arizona.edu (Wallace-Nathan-Dissertation-2021.pdf). Access: partial (sections 3, 4, 8).
- Eqs. 1-2a (p. 6): absolute versus relative index, `df = [alpha - (1/(n-1)) dn_rel/dT] f dT`.
- The relative coefficient suits a uniform steady change with the air at lens temperature; the absolute one suits
  gradients or air at another temperature (p. 6).
- Defines flange focal length over temperature as the quantity the mechanical designer needs (section 8, p. 35), and says
  its sign depends on the design.

**irvin-2009.** R. Irvin, OPTI 521 report on Riedl, "Optical Design Fundamentals for Infrared Systems", ch. 7,
University of Arizona, 2009. Access: full (a student summary of a book we did not read).
- Table 2 (p. 3): thermal glass constant BK7 -1, Si 60, Ge 126; aluminium 24, steel 1015 12, Invar 36 1.3 (1e-6/K).
- Warning: its "change in focal length", `df = -f dT (TGC + alpha_H)`, includes the housing CTE. That is defocus, not
  a change of focal length. The two are often mixed up in teaching material.

**wang-chen-2025.** K.-C. Wang, C.-H. Chen, "Athermal design of star tracker optics with factor analysis on lens power
distribution and glass thermal property", Photonics 12(11), 1057, 2025. DOI 10.3390/photonics12111057.
Access: partial (web page read through a summarising reader; check before quoting).
- Multi-element power drift `dPhi/dT = sum y_i^2 phi_i gamma_i`, `gamma = (1/(n-1)) dn/dT - alpha_g` (eqs. 5-9).
- For a 28.3 mm f/1.8 design over 120 K, the thin-lens sum predicts 0.0003-0.011 mm of drift where the full lens model
  gives 0.029-0.039 mm (results table). Thickness and air gaps, which the sum omits, dominate once the glass is balanced.

**tangelder-1993.** R. Tangelder, L. Beckmann, J. Meijer, "Influence of temperature gradients on the performance of ZnSe
lenses", Proc. SPIE 1780, 1993. DOI 10.1117/12.142816. Access: abstract.
- Heated centre and cooled rim shorten the focal length; ray tracing with a radial index profile agreed reasonably with
  measurement. High-power laser optics, not imaging.

### Projection geometry

**aggarwal-ahuja-2001.** M. Aggarwal, N. Ahuja, "A new imaging model", Proc. ICCV 2001, vol. 1, 82-89.
DOI 10.1109/ICCV.2001.937502. Access: partial (pp. 82-87).
- The centre of projection is the entrance pupil. Equivalent pinhole distance `V = v + a - v a/F` (eq. 4, p. 86), where
  `a` is the entrance pupil's distance in front of the first principal plane.
- Moving the sensor by `dv` changes the pinhole distance by only `dv (1 - a/F)` (eq. 6, p. 86).
- The blur centre is the chief ray's intersection with the sensor (section 3.1, p. 85), so geometry holds out of focus.
- Table 1 (p. 85), measured commercial lenses. We computed `m_p = 1/(1 - a/F)`: 23FM16 (16.28 mm) 2.74,
  C31630 (16.2) 2.74, DO1614 (16) 4.07, C22525 (25) 1.26, 23FM25 (25) 0.78, DO2514 (25) 0.67.
- This is exactly the formula thermo-vision needs. The paper does not treat temperature.

**aggarwal-ahuja-2002.** Same authors, "A pupil-centric model of image formation", IJCV 48(3), 195-214, 2002.
DOI 10.1023/A:1016324132583. Access: not read (record verified). The journal version of the above.

**kumar-ahuja-2014.** A. Kumar, N. Ahuja, "Generalized pupil-centric imaging and analytical calibration for a
non-frontal camera", CVPR 2014, 3970-3977. DOI 10.1109/CVPR.2014.507. Access: partial (sections 1-5).
- Extends the model to a sensor tilted about any axis; `alpha = (F - a_n)/F` (eq. 7) and `lambda_g = lambda_p + a_n/alpha` (eq. 8).
- States that decentering distortion only approximates small sensor tilt (section 1, citing earlier work).
- Steger criticises the model as over-parameterised.

**steger-2017.** C. Steger, "A comprehensive and versatile camera model for cameras with tilt lenses", IJCV 123(2),
121-159, 2017 (online 2016). DOI 10.1007/s11263-016-0964-8. Access: partial (sections 4, 7, 9, 11).
- Projection centre = entrance pupil centre; object and image ray angles differ by the pupil magnification (section 4).
  `m_p = d/c` (eq. 33, p. 136): `d` = exit pupil to image plane, `c` = principal distance.
- `c` and `d` separate only when the lens or sensor is tilted.
- Calibrated `m_p` (p. 143): Cosmicar C1614-M 16 mm about 3; B1214D-2 12.5 mm about 2.7; Schneider BK-Makro 50 mm
  close to 1; Sigma 150 mm macro about 0.3; Nikon 105 mm about 0.73 near focus.
- Practical: `m_p` can be estimated by eye from the front and back pupils; some makers publish the exit pupil distance (p. 140).

### Measured cameras and lenses

**smith-2010.** M. J. Smith, E. Cope, "The effects of temperature variation on single-lens-reflex digital camera
calibration parameters", Int. Arch. Photogramm. XXXVIII-5, 554-559, 2010. isprs.org/proceedings/XXXVIII/part5/papers/158.pdf.
Access: full.
- Nikon D100, 28 mm lens, cooled in a refrigerator: calibrated `c` rises about 0.03 mm over about 30 K (p. 558 and
  Fig. 11), i.e. 1 um/K or 35 ppm/K (ppm derived here).
- Repeatability at constant temperature is 0.0115 mm range over three calibrations (Table 1), a third of the effect.
- The principal point moves mostly below 5-10 C (Fig. 12); K1-K3 show no correlation with temperature (Fig. 13).
- Limitations: surface temperatures by infrared thermometer, lens removed between runs, transient warming.

**burmeister-2018.** S. Burmeister et al., "Thermal effects on camera focal length in MESSENGER star calibration and
orbital imaging", Int. Arch. Photogramm. XLII-3, 103-105, 2018. DOI 10.5194/isprs-archives-XLII-3-103-2018. Access: full.
- Stars give a target at infinity, so distance changes cannot imitate scale. This is the cleanest measurement found.
- Wide-angle camera, clear filter: `f = 78.2712 mm + 1.23e-3 (+-2.04e-4) mm/K * T` (eq. 3, p. 104) = 15.7 ppm/K.
- Same camera, filter G, by bundle adjustment: -0.00359 mm/K (Table 1, p. 105) = -46 ppm/K. The authors call it puzzling.
- Narrow-angle camera (549.465 mm): +0.0107 mm/K (Table 1) = 19.5 ppm/K.
- The affine distortion term B1 does not depend on temperature (p. 104).
- Shows that sign and size can depend on filter and estimation method.

**robson-2016.** S. Robson, L. MacDonald, S. Kyle, M. Shortis, "Close range calibration of long focal length lenses in a
changing environment", Int. Arch. Photogramm. XLI-B5, 115-122, 2016. DOI 10.5194/isprsarchives-XLI-B5-115-2016.
Access: partial (pp. 115-120).
- IDS uEye with a Kern 75 mm C-mount lens. Body warms from 23.5 to 43.5 C in 90 min; lens reaches 30.5-31.0 C (p. 117).
- Target image moves -2.82 to +1.22 px in y, far less in x; the y motion reverses sign during warm-up (pp. 118-119).
- Their explanation: heat enters the top of the C-mount first and tilts the lens down, then the bottom catches up;
  lens weight on the cantilevered mount adds to it (p. 119).
- Derived here: 1.2 px * 2.2 um over a (75 - 17.5) mm arm is a 46 urad tilt, which needs about 2.8 K between the top and
  bottom of a 17.5 mm long, 25.4 mm wide aluminium front. The mechanism is plausible.

**handel-2009.** H. Handel, "Analyzing the influences of camera warm-up effects on image acquisition", IPSJ Trans.
Computer Vision and Applications 1, 12-20, 2009. DOI 10.2197/ipsjtcva.1.12. Access: partial.
- Two cases (Fig. 3 and section 3): board expansion moves only the sensor (C-mount cameras), or it moves sensor and
  projection centre together (lens holder on the board). Only the first can be corrected without knowing scene depth (section 3.4).
- Attributes drift to sensor displacement, with intrinsics of the lens unchanged. Others dispute this (section 4.2).

**ma-2012.** S. Ma, J. Pang, Q. Ma, "The systematic error in digital image correlation induced by self-heating of a
digital camera", Meas. Sci. Technol. 23, 025403, 2012. DOI 10.1088/0957-0233/23/2/025403. Access: abstract.
- Six cameras, 1-2 h to equilibrium, about 10 K rise, 70-230 microstrain apparent expansion. That is 7-23 ppm/K (derived here).

**yu-2019.** L. Yu, G. Lubineau, "Modeling of systematic errors in stereo-digital image correlation due to
camera self-heating", Sci. Rep. 9, 2019. DOI 10.1038/s41598-019-43019-7; an author correction exists
(10.1038/s41598-019-54631-y, not read). Access: partial (open XML).
- Axial translations, taken from Ma 2012: sensor 3.1 um/K, lens 4.4 um/K (Table 1).
- A before/after calibration showed no regular change, because calibration noise hides it (text to Fig. 9).
- Uses `L = f` in a pinhole model, so focal length and image distance are not distinguished.

**adamczyk-2018.** M. Adamczyk, P. Liberadzki, R. Sitnik, "Temperature compensation method for digital cameras in 2D and
3D measurement applications", Sensors 18(11), 3685, 2018. DOI 10.3390/s18113685. Access: full text (open XML, some symbols lost).
- Three industrial cameras with C-mount lenses. Drift depends on camera orientation, and heating and cooling
  differ (hysteresis) (section 2).
- Warm-up mean drift 0.3 px horizontal, 1.1 px vertical for one camera (section 2).
- They blame the C-mount and the sensor support and had to rebuild the camera before a compensation model would fit.

**adamczyk-2024.** M. Adamczyk, K. Nimura, "Optomechanical industrial-level camera modifications for repeatable
thermal image drift", Opto-Electronics Review, 150185, 2024. DOI 10.24425/opelre.2024.150185. Access: full.
- Invar frame and thermal chamber, 25 mm Fujinon lens. After returning five times to the reference temperature, markers
  differ by up to 1.95 px horizontally and 0.84 px vertically (Fig. 11 text).
- Cause: the sensor board is bolted with four screws and slips when thermal force exceeds friction (Fig. 8 text).
  A flexure mount restores repeatability.
- Says lens athermalization keeps focus but leaves small zoom changes, so calibration still drifts (introduction).

**elias-2020.** M. Elias, A. Eltner, F. Liebold, H.-G. Maas, "Assessing the influence of temperature changes on the
geometric stability of smartphone- and Raspberry Pi cameras", Sensors 20(3), 643, 2020. DOI 10.3390/s20030643. Access: partial.
- Principal distance and principal point follow temperature (section 4.3); average change of `c` about 0.007 mm at cold start on
  roughly 4 mm lenses (section 4.1), i.e. about 0.2 %. Small camera modules look like the worst case.
- Images visibly defocus as `c` changes (section 4.2). The start position is not recovered after a cycle (section 4.2).
- Exterior orientation was held fixed, so camera motion is folded into the intrinsics.

**daakir-2019.** M. Daakir et al., "Improvement of photogrammetric accuracy by modeling and correcting the thermal effect
on camera calibration", ISPRS J. 148, 142-155, 2019. DOI 10.1016/j.isprsjprs.2018.12.012. Access: secondary
(HAL and ScienceDirect refused automated access; search extracts only).
- The extracts attribute 0.5 um/K for a 20 mm lens to Merchant (2006, 2012). Not verified.

### Sensor, blur, silicon

**swenson-1983.** C. A. Swenson, "Recommended values for the thermal expansivity of silicon from 0 to 1000 K", J. Phys. Chem.
Ref. Data 12(2), 179-182, 1983. DOI 10.1063/1.555681. Access: partial. 2.555e-6/K at 293.15 K, 2.432 at 280 K, 2.816 at 325 K (Table 2, p. 181).

**canon-patent-2020.** K. Shimizu et al. (Canon), US 10,735,673 B2, "Imaging device module, imaging system, imaging device
package, and manufacturing method", 2020. Access: partial (Google Patents text). A patent, not peer reviewed.
- APS-C sensor on an organic board. Example 1: warp +20 um at -40 C, +10 um at room temperature, 0 um at 60 C.
  Example 2: +30, +20, +10 um. That is roughly -0.2 um/K at the sensor centre (derived here).

**bell-2016.** T. Bell, J. Xu, S. Zhang, "Method for out-of-focus camera calibration", Applied Optics 55(9), 2346, 2016.
DOI 10.1364/AO.55.002346. Access: partial.
- With phase-coded targets, focal length differs by about 0.2 % between focused and strongly defocused calibration
  (abstract and conclusions). So 2000 ppm is "good" there, about 100 times a 1 K thermal effect.

**shi-2024.** Z. Shi, "Accurate checkerboard corner detection under defoucs" (sic), arXiv:2410.13371, 2024. Access: partial.
Argues that defocus is the dominant blur for visible cameras and that symmetric blur can be modelled in corner refinement.

**schneider-thermal.** Schneider-Kreuznach, "Temperature-stabilized lenses" (vendor page). Access: full. Claims "virtually no
focus shift" from -25 to +70 C for the OPAL 2.8/12 C, with graphs but no number, and nothing on focal length or image scale.
**edmund-2023.** "What are athermalized machine vision lenses?", Vision Systems Design (vendor-supplied article). Access: full.
Says simulations of thermal behaviour are "quite limited in scope and are often inaccurate" and recommends chamber MTF tests. No numbers per kelvin.

---

## 2. Derivation: fx and defocus (derived here)

Sign convention as in `etendue-optics`: `v0` = rear principal point to sensor, `e = z_E - z_H` positive toward the
object, `p` = pixel pitch, `m = v0/f - 1` = magnification at focus. `c = fx p` is the principal distance.

### 2.1 Principal distance

Chief rays leave the exit pupil with slopes divided by `m_p = f/(f - e)`, and the exit pupil is `v0 + f e/(f - e)` from the sensor:

    c = [v0 + f e/(f - e)] / m_p = v0 (1 - e/f) + e

This equals Aggarwal & Ahuja 2001 eq. 4. Eliminating `e` gives the most useful form:

    c = v0 / m_p + f (1 - 1/m_p)                                                       (A)

**The principal distance is a weighted mean of image distance and focal length, with weight 1/m_p on the image distance.**

| lens (script part 1) | m_p | c traced | divided form | multiplied form (brief) |
|---|---|---|---|---|
| retrofocus, f 16.36 mm | 2.430 | 16.700337 | 16.700337 | 98.61 |
| telephoto, f 42.86 mm | 0.727 | 45.803571 | 45.803571 | 24.23 |
| f 25.00 mm | 1.265 | 25.988520 | 25.988520 | 41.56 |

### 2.2 Temperature derivative of fx

With `e` as the variable:

    dc/dT = (1/m_p) dv0/dT - m de/dT + (v0 e / f^2) df/dT                              (B1)

With `m_p` as the variable:

    dc/dT = (1/m_p) dv0/dT + (1 - 1/m_p) df/dT + (v0 - f) d(1/m_p)/dT                  (B2)

    (1/fx) dfx/dT = (1/c) dc/dT - alpha_pitch                                          (C)

`alpha_pitch` is the CTE of silicon, 2.56e-6/K at 20 C, if the die expands freely. A die bonded to a stiff board can differ.
The last term of (B2) scales with `v0 - f` and is small except in close-up work.

### 2.3 Defocus

The sharp image of an object at distance `u` from the front principal point is at `v_i = f u/(u - f)`:

    d(v0 - v_i)/dT = dv0/dT - (1 + m)^2 df/dT + m^2 du/dT                              (D)

Geometric blur diameter = `|v0 - v_i| / N_w`, with working f-number `N_w = N (1 + m/m_p)`.

### 2.4 When does a change of f alone change fx?

- **It does not** when `m_p = 1` (pupils at the principal planes) with `v0` and `e` held. The thin-lens rule "f alone gives
  only defocus" is this special case.
- **It does** when `m_p != 1`, with weight `1 - 1/m_p` (`m_p` held, or any lens focused at infinity). For `m_p = 2.7` the
  weight is 0.63: most of `df` reaches fx, and only 0.37 of `dv0` does. For `m_p < 1` the weight is negative, so fx falls as f rises.
- **Image-side telecentric limit** (`m_p` to infinity): `c = f`, and moving the sensor does not change fx at all.
- **If the camera is refocused** so that `v0` follows `v_i`, fx changes by about the full `df`, for any `m_p`.
- **A lens athermalized for focus is not athermal in scale.** Setting (D) to zero needs `dv0 = (1 + m)^2 df`, and then
  fx still drifts at about `(1/f) df/dT - alpha_pitch`. Published athermal designs and MTF-versus-temperature curves say nothing about this.

`df/dT` for a real lens follows from its elements: `(1/f) df/dT = alpha_g - (1/(n - 1)) dn_rel/dT` per thin element, plus
air-gap changes. It cannot be computed without the lens prescription.

### 2.5 Checks

- **Uniform expansion, no index change:** traced `d ln(c/p)/dT` = 1e-13, -8e-14 and 0 per kelvin for the three lenses. fx is
  invariant as required. Focus is kept too if the object distance also scales; if `u` is fixed, `-m^2 alpha u` remains.
- **Finite differences:** all three partial derivatives match to 8 digits for `m_p` = 0.5, 1 and 2.7, and so do both derivatives in (D).
- **Real two-group lenses** with different group coefficients and an aluminium barrel, traced against (B1), in mm/K:
  1.274333e-4 (retrofocus), 1.359455e-3 (telephoto), 5.148417e-4 (third lens). All agree to 7 digits.

Example: f = 25 mm, object at 500 mm, N = 2.8, `df/f` = +5 ppm/K, aluminium mount (`dv0/v0` = 23.6 ppm/K), `m_p` held:

| case | fx drift, m_p = 1 | fx drift, m_p = 2.7 | defocus | blur diameter at 10 K (m_p = 2.7) |
|---|---|---|---|---|
| f only | -2.6 ppm/K | +0.5 ppm/K | -0.14 um/K | 0.5 um |
| mount only | +21.0 | +6.5 | +0.62 | 2.2 um |
| both | +21.0 | +9.6 | +0.48 | 1.7 um |
| focus-athermal | +2.7 | +2.6 | 0 | 0 |

The same mechanics give a threefold difference in fx drift depending on pupil magnification alone.

### 2.6 Consequences

- **Two measurements separate f from v0.** fx drift and best-focus drift are two equations in `df` and `dv0`. The determinant of
  the system is `-(1 + m)(1 + m/m_p)` with `e` held, or `-(1 + (2m + m^2)/m_p)` with `m_p` held; neither is zero for `m, m_p > 0`.
  `m_p` must be known. fx alone cannot separate them.
- **Extrinsics move too.** The centre of projection is the entrance pupil at `v0 + g + e` from the sensor (`g` = gap between
  principal planes). A fixed object at depth Z changes its image size by `d ln fx - d ln Z`. At close range these partly cancel or add,
  and a single-view calibration cannot separate them.
- **Defocus alone does not bias position.** On an untilted sensor the blur disc is centred on the chief ray. Bias needs an
  asymmetric pupil: with the light centroid off by `q` in the exit pupil, the shift is `delta q/(m_p c)`. For 6.2 um of defocus and
  `q` = 5 % of the pupil radius it is 0.054 um, or 0.016 px at 3.45 um pitch. Vignetting grows with field, so the bias looks like
  scale or distortion. Threshold-based detectors can add their own bias.
- **Radial gradients are strong.** An edge warmer than the centre by `DT` adds power `-2 t G DT/a^2`, with
  `G = (n - 1) alpha_g + dn_abs/dT`, `t` thickness, `a` semi-aperture (parabolic profile, free expansion, no stress). For N-BK7 with
  t = 4 mm, a = 6 mm, this is about +29 ppm in f per kelvin centre to edge for f = 25 mm, against 1.3 ppm/K for uniform heating
  of a thin N-BK7 lens. One element only; a compound lens may partly cancel it.

---

## 3. Typical coefficients (1e-6/K)

Glass values from the Schott data-sheet collection (PDF page given): CTE -30/+70 C; relative and absolute `dn/dT` at the
e-line, +20/+40 C. `df/f` = `alpha - dn_rel/(n_e - 1)` for one thin element in air, derived here.

| glass | PDF page | CTE | dn_rel | dn_abs | df/f |
|---|---|---|---|---|---|
| N-BK7 | 13 | 7.1 | 3.0 | 1.6 | 1.3 |
| N-BAK4 | 26 | 7.0 | 3.9 | 2.6 | 0.2 |
| N-SK16 | 41 | 6.3 | 2.3 | 0.9 | 2.6 |
| N-LAK9 | 53 | 6.3 | 3.7 | 2.2 | 1.0 |
| N-LAF2 | 74 | 8.1 | 1.0 | -0.5 | 6.8 |
| N-LASF44 | 87 | 6.2 | 5.3 | 3.7 | -0.4 |
| N-SF5 | 99 | 7.9 | 3.4 | 2.0 | 2.9 |
| N-SF6 | 100 | 9.0 | 1.5 | 0.0 | 7.2 |
| N-SF11 | 105 | 8.5 | 2.4 | 0.8 | 5.5 |
| N-SF57 | 108 | 8.5 | 2.2 | 0.6 | 5.9 |
| N-FK51A | 7 | 12.7 | -5.7 | -7.0 | 24.4 |
| N-PK52A | 10 | 13.0 | -6.4 | -7.7 | 25.8 |
| SF11 (lead) | 123 | 6.1 | 12.9 | 11.3 | -10.2 |

| material | CTE | dn/dT | source |
|---|---|---|---|
| acrylic (PMMA) | 67.9 | -105 | Jamieson 1981, Table II |
| polycarbonate | 65.5 | -107 | Jamieson 1981, Table II |
| PMMA / PC / COP | 67 / 66-70 / 60-70 (at 70 C) | -85 / -118 to -143 / about -80 (abs) | Apollo Optical polymer table (vendor; column order read from page text, check) |
| aluminium 6061 | 23.6 | - | Wallace 2021, Table 1 (p. 4) |
| stainless steel 316 | 16.0 | - | Wallace 2021, Table 1 |
| titanium 6Al-4V | 8.6 | - | Wallace 2021, Table 1 |
| Invar | 0.9; Invar 36: 1.3 | - | Jamieson 1981 p. 157; Irvin 2009 Table 2 |
| silicon | 2.555 (293 K) | - | Swenson 1983, Table 2 |
| air | - | -0.96 (15 C, 0.55 um) | Jamieson 1981 eq. 4 |

No brass value was sourced, although many lens barrels use it. PMMA `dn/dT` differs by about 20 % between the two sources
(-85 and -105); wavelength and grade probably explain part of it.

---

## 4. Synthesis

### 4.1 Approaches

1. **Material-level optics** (Jamieson, Schott, Wang & Chen): predicts focus from the lens prescription. Rigorous, but needs data
   that lens vendors do not publish, and stops at focus.
2. **Pupil-centric projection** (Aggarwal & Ahuja, Kumar & Ahuja, Steger): the correct link between lens geometry and calibrated
   intrinsics. None of the parts we read treats temperature.
3. **Empirical temperature models of calibrated parameters** (Smith & Cope, Burmeister, Elias, Daakir): linear slopes of `c` and principal
   point. They fit one camera and explain nothing.
4. **Sensor-motion or image-space models** (Handel, Adamczyk): describe drift without the lens. Useful after a mechanical redesign.

We found no source that joins 1 and 2. Equations (A)-(D) do, and look like a real contribution of the project. This is a claim about
our search, not proof of novelty; the unread works in section 5 (Yu 2014 above all) must be checked first.

### 4.2 What is contested

- **Do intrinsics change?** Handel holds the lens intrinsics fixed. Smith & Cope, Burmeister and Elias measure changes in `c`. The
  studies differ in temperature range, camera type and what they hold fixed.
- **What "focal length" means.** Most papers use f for the calibrated principal distance. A quoted "df/dT" from calibration is
  `dc/dT`, not the optical `df/dT`.
- **Sign and size.** Measured slopes: +35 ppm/K (28 mm SLR lens), +15.7 and -46 (same space camera, two filters and methods), +19.5
  (space narrow-angle camera), 7-23 (machine-vision cameras, apparent strain). An aluminium `v0` alone gives
  about 21 ppm/K net of silicon at `m_p = 1`, less for `m_p > 1` and more for `m_p < 1`.
- **Principal point.** Correlated with temperature in Elias; unsystematic in Smith & Cope. Robson, Handel and Adamczyk
  attribute shifts to mechanical tilt and slip rather than optics.
- **Distortion.** No temperature trend in Smith & Cope or Burmeister (B1); moderate correlation in Elias for phone-type modules.
- **Repeatability.** Adamczyk & Nimura show up to 1.95 px of non-repeatability from sensor-board slip. No thermo-elastic
  model can predict this.

### 4.3 What thermo-vision should adopt

- Compute fx through (A), never `fx = f/p`. Take `m_p` or the exit pupil distance as an input.
- Keep `df/dT`, `dv0/dT`, `d(m_p)/dT` and pixel expansion as separate parameters, each with an uncertainty. Mechanics from the FE
  model supply `dv0/dT`, decentre and tilt; the lens supplies `df/dT`.
- Report scale, centre-of-projection motion, principal point and defocus separately.
- Use relative `dn/dT` when the air is at lens temperature and absolute with an explicit air term otherwise. For N-BK7 the thin-lens
  `df/f` is 1.4 with relative and 4.0 ppm/K with absolute alone.
- Hold distortion constant by default for glass lenses, and say so. Warn for plastic lenses.
- Add a non-repeatable term (barrel play, board slip) to the uncertainty budget. A purely thermo-elastic prediction is optimistic.
- Treat a radial gradient in a lens as a warning condition: it can exceed the uniform effect per kelvin.
- Validation target: predicted fx slopes should fall in the 7-35 ppm/K range for metal-barrel cameras with glass lenses.
  This is a plausibility range, not a proof.

### 4.4 Lens inputs a user can realistically obtain

| input | source | quality |
|---|---|---|
| f, N, focus distance, pitch | data sheet | good (f nominal; use the calibrated value) |
| `c` at reference temperature | calibration | good |
| `m_p` | exit pupil distance from the maker, pupil diameters measured from both ends, or a tilted-lens calibration | fair, about 10 % by eye (our estimate) |
| `v0` | from (A) with `c`, f, `m_p`; or from f and focus distance | fair |
| barrel and mount material | drawing or vendor question; aluminium by default | fair |
| `df/dT` | almost never published; vendor lens design files if lucky | poor: use a prior |
| best-focus shift per kelvin | sometimes MTF or focus graphs of "athermal" lenses | gives (D) only |
| both `df` and `dv0` | user test: fx and best focus at two temperatures | good, via section 2.6 |

Suggested prior when nothing is known (our judgement, not from a source): `(1/f) df/dT = 5 +- 15 ppm/K` for short glass lenses, and `0 +- 10 ppm/K` of `f` for the shift of the rear
principal point inside the lens. Expanding air gaps give up to 0.6 times the CTE of the barrel in `df/f` and 0.4 times in the shift (two thin lenses, book). Single glasses
span -10 to +26, common ones -0.4 to +7, and a BK7/SF11 achromat is 8.5. For plastic lenses start near +130 ppm/K per element
and refuse a tight prediction.

---

## 5. Works worth having that were not read

- Q. Yu et al., "The effects of temperature variation on videometric measurement and a compensation method", Image and Vision
  Computing 32(12), 1021-1029, 2014, DOI 10.1016/j.imavis.2014.08.011. Highest priority: described by others as the model
  that includes changing intrinsics.
- M. Daakir et al., 2019 (above): full text, for measured coefficients.
- P. Podbreznik, B. Potocnik, Machine Vision and Applications 23(5), 953-966, DOI 10.1007/s00138-011-0330-3.
- S. Ma et al., 2012 (above): full text, for measured sensor and lens translations.
- M. Aggarwal, N. Ahuja, IJCV 2002 (above).
- A. Kumar, N. Ahuja, "On the equivalence of moving entrance pupil and radial distortion for camera calibration", ICCV 2015,
  2345-2353, DOI 10.1109/ICCV.2015.270. Relevant to distortion change.
- Hoffmann et al. 1990 and Jamieson 1992 (above): full texts.
- K. Straw, "Control of thermal focus shift in plastic-glass lenses", Proc. SPIE 0237, 386, 1980, DOI 10.1117/12.959106.
- H. Bednarski, B. Hajduk, "Dispersion of thermo-optic coefficient of optical polymers", Polymer 230, 124074, 2021,
  DOI 10.1016/j.polymer.2021.124074.
- B. W. Denevi et al., 2017 (MESSENGER camera calibration), cited in Burmeister.
- Merchant 2006 and 2012, known only through search extracts; bibliographic data not verified.

Gaps: no published `df/dT` or image-plane shift per kelvin for a named machine-vision lens was found, and no peer-reviewed measurement of
image-sensor warp against temperature (only the Canon patent).
