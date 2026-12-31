# Measured thermal drift of cameras and its compensation

Conventions
- Access: **full** (whole text read), **partial** (stated parts read), **abstract**, **secondary** (only as described by another paper), **not read** (existence checked only).
- `[derived]` = my own arithmetic from the paper's numbers, not a statement of the paper. `(read off figure)` = value taken by eye from a plot.
- Bibliographic data checked against Crossref or the publisher unless marked otherwise.
- Drift in ppm/°C means relative change of principal distance (or image scale) per °C of the named temperature. 1 ppm of scale = 1 µε of apparent strain.

---

## 1. Entries

### 1A. Works read

#### beyer-1992
H. A. Beyer, "Advances in Characterisation and Calibration of Digital Imaging Systems", Int. Arch. Photogramm. Remote Sens. XXIX, Part B5, pp. 545 ff., ISPRS Congress, Washington 1992. No DOI. https://www.isprs.org/proceedings/XXIX/congress/part5/545_XXIX-part5.pdf (not in Crossref; the PDF itself is the evidence).
- **Access:** partial (section 2.8 "Temperature", abstract, introduction).
- **Done:** characterisation of CCD cameras and frame grabbers for photogrammetry.
- **Numbers (sec. 2.8):** Sony XC77CE with pixel-synchronous grabbing: 0.005 px in x and 0.1 px in y within the first hour. Internal stability better than 0.01 px after at most three hours, held for several hours. With PLL line synchronisation, warm-up shifts reached several pixels.
- **Interpretation given:** pixel-synchronous drift is thermal deformation of the assembly; the larger PLL drift is a clock-frequency change with temperature.
- **Limitations:** no temperatures given in that section. The dissertation (ETH No. 9701, cited there as Beyer 1992a) was not read.
- **Why it matters:** old analogue-camera "warm-up" numbers of several pixels are electronic, not mechanical. Do not mix them with modern digital cameras.

#### smith-2010
M. J. Smith, E. Cope, "The effects of temperature variation on single-lens-reflex digital camera calibration parameters", Int. Arch. Photogramm. Remote Sens. Spatial Inf. Sci. XXXVIII, Part 5, pp. 554-559, Newcastle 2010. No DOI. https://www.isprs.org/proceedings/XXXVIII/part5/papers/158.pdf
- **Access:** full.
- **Hardware:** Nikon D100, fixed 28 mm lens, 3008x2000, 7.8 µm pixels.
- **Done:** cooled 12-14 h in a refrigerator, then a 32-image self-calibration (Australis) about every 10 min while warming. Interior temperature by IR thermometer after removing the lens.
- **Numbers:** principal distance changes about 0.03 mm over about 30 °C, "reasonably linear", about 0.01 mm per 10 °C (sec. 3.3.2, Fig. 11). [derived: about 35 ppm/°C, 0.13 px/°C.] Principal point varies strongly below 5-10 °C (Fig. 12). K1-K3 show no correlation with temperature (Fig. 13, sec. 4).
- **Repeatability (Tables 1-2):** range of principal distance 0.0115 mm at constant temperature, i.e. over a third of the whole 30 °C effect. Range of xp 0.0036 mm without and 0.0266 mm with lens removal; yp 0.0019 and 0.0048 mm.
- **Regressor:** interior temperature; the exterior warms much faster and is misleading (Fig. 10, sec. 3.3.2, 4).
- **Limitations:** one camera; not in equilibrium during a 32-photo set; lens removal contaminates the principal point.

#### robson-2016
S. Robson, L. MacDonald, S. Kyle, M. R. Shortis, "Close range calibration of long focal length lenses in a changing environment", ISPRS Archives XLI-B5, 115-122, 2016, doi:10.5194/isprs-archives-XLI-B5-115-2016.
- **Access:** full.
- **Hardware:** IDS uEye 5480CP-M, 2.2 µm pixels, Kern 75 mm lens, LED targets at 9.67 m.
- **Numbers:** body 23.5 to 43.5 °C in 90 min; lens about 31 °C (sec. 2.2, Fig. 8). Image y drifts from -2.82 to +1.22 px, i.e. -0.8 to +0.35 mm at the target (sec. 2.4). [derived: 4.04 px is about 0.12 mrad or 24 arcsec.] Steady-state centroid noise 0.016-0.026 px (Table 1). At least 90 min warm-up needed (sec. 4).
- **Key observation:** the drift is **non-monotonic**. y peaks after 6-7 min, is back at its start value at about 30 min, then overshoots to an asymptote; x peaks at about 18 min and returns near zero (Fig. 11). Explanation given: the top of the C-mount warms first and tilts the lens, then the tilt reverses. A detached thermocouple wire caused a 0.1 px jump.
- **Refraction:** a gradient of 0.5 °C/m gives 50 µm at 10 m and 0.4 mm at 30 m (sec. 1.2).
- **Calibration:** correlation 0.7 between principal distance and PPy (Table 4).
- **Limitations:** one camera; the tilt mechanism is inferred, not measured.

#### fiedler-2013
D. Fiedler, H. Müller, "Impact of Thermal and Environmental Conditions on the Kinect Sensor", LNCS (WDIA 2012), pp. 21-31, 2013, doi:10.1007/978-3-642-40303-3_3.
- **Access:** full (author preprint).
- **Done:** Kinect v1 at 27.5 °C room temperature, "cold" (fan-cooled) against "warm" (45 min).
- **Numbers:** RGB fx 1041.60 to 1046.25 px (+0.45 %), cy +3.10 px; IR fx 586.02 to 587.14 px (+0.19 %), cx +1.43 px (Table 1). Maximum optical flow 6.73 px RGB, 1.79 px IR (Fig. 2). Depth after power-on +19.49 mm at 1.5 m, 90 % within 41 min; model-plane distance -6.97 mm, 90 % in 60-63 min (sec. 4.1, Fig. 4a). Room temperature: depth +1.88 mm/°C (sec. 4.4, Fig. 4b). A 10 s air draught: about -3.1 mm, 5-6 min recovery (sec. 4.3).
- **Limitations:** internal temperature not measured, so no coefficient per °C of the device.

#### adamczyk-2018
M. Adamczyk, P. Liberadzki, R. Sitnik, "Temperature Compensation Method for Digital Cameras in 2D and 3D Measurement Applications", Sensors 18(11), 3685, 2018, doi:10.3390/s18113685.
- **Access:** full.
- **Hardware:** Point Grey Grasshopper2 GS2-GE-50S5M-C + Fujinon HF25SA-1B; Basler acA2500 + C125-1218-5M; IDS UI-6280SE + Tamron M23FM12. Camera and target share one granite block; chamber -10 to +70 °C; target outside the chamber; 114 µm/px at the target (sec. 2).
- **Warm-up (sec. 3.1, Figs. 3-5):** body about +20 °C, lens about +16 °C; mean drift 0.3 px horizontal, 1.1 px vertical (Point Grey). The path changes when the camera is rolled by 20° about the lens axis; seen on every camera tested.
- **Chamber cycle (sec. 3.2, Fig. 6):** markers do not return at the reference temperature; the hysteresis is described as unpredictable between repeats.
- **Modified camera (sec. 4-5, Fig. 9):** no housing, sensor and lens held separately on granite; hysteresis no longer evident, orientation has no effect.
- **Model (sec. 6.1):** `I_comp = P_n(I, J, T)`, `J_comp = P_n(I, J, T)`, 4th degree best (sec. 6.2). Regressor: internal sensor temperature.
- **Residuals:** RMS 0.191 to 0.100 px (I) and 0.576 to 0.090 px (J) (sec. 6.2, Fig. 11c). 3D mean translation deviation X 0.0177 to 0.0124, Y 0.1343 to 0.0254, Z 0.1420 to 0.0287 mm (sec. 7, Table 1).
- **Limitations:** the compensation is shown only for the modified laboratory camera, not a stock one; steady states only; one target plane.

#### adamczyk-2020
M. Adamczyk, P. Liberadzki, R. Sitnik, "Temperature Compensation Method for Mechanical Base of 3D-Structured Light Scanners", Sensors 20(2), 362, 2020, doi:10.3390/s20020362.
- **Access:** full.
- **Closest precedent to thermo-vision:** FEM of the support, then device pose change, then virtual measurement, then a polynomial correction. No thermal chamber.
- **Done:** 1 m aluminium profile (23e-6 /K), CATIA FEM, uniform temperature, camera and projector treated as rigid.
- **FEM numbers (Table 2):** at +25 °C camera dX -0.2657 mm, projector +0.2650 mm. [derived: 0.531 mm over about 929 mm = 22.8 ppm/°C, i.e. simply alpha·L·dT.] Direction angles change by up to 0.0085; the table is labelled rad but the nominal values (e.g. -79.57) can only be degrees, so about 31 arcsec.
- **Correction:** virtual errors ±0.6 mm reduced to ±0.1 mm at +25 °C (sec. 6, Fig. 13).
- **Experiment (Table 3):** base heated 23.9 to 42.8 °C, ball bar 107.0162 mm; deviation 0.0892 to 0.1788 mm uncompensated, 0.0648 to 0.0816 mm compensated. [derived: about 44 ppm/°C of apparent length change, roughly twice the CTE of the base.]
- **Limitations stated (sec. 9):** uniform temperature only, steady state only, no camera or projector effects, heating only.

#### adamczyk-2020-projector
M. Adamczyk, "Temperature Compensation Method for Raster Projectors Used in 3D Structured Light Scanners", Sensors 20(20), 5778, 2020, doi:10.3390/s20205778.
- **Access:** partial (test stand, results, conclusions).
- **Numbers:** warm-up drift up to 8.319 px horizontal, 9.224 px vertical (sec. 3.2); chamber run 9.763 / 13.04 px (sec. 4.1). Stand stability 0.156 px and 0.203 px (sec. 3.2). Mean drift 0.892/0.299 px to 0.218/0.095 px after polynomial compensation (sec. 4.2, Fig. 13). "Up to 14 times" reduction over 14-42 °C ambient (abstract).
- **Limitations stated (sec. 5):** valid only in thermal equilibrium, not during warm-up; each projector needs its own chamber calibration; relies on repeatable behaviour.
- **Lesson:** a projector is a camera with a much larger heat source; drift is about ten times larger.

#### adamczyk-2024
M. Adamczyk, K. Nimura, "Optomechanical industrial-level camera modifications for repeatable thermal image drift", Opto-Electronics Review 32, e150185, 2024, doi:10.24425/opelre.2024.150185.
- **Access:** full.
- **Hardware:** IDS UI-5282SE Rev4 (no housing) + 25 mm Fujinon; invar stand; at least 2 h preheating; eight ambient changes with 3 h plateaus, 24 °C reference reached five times (sec. 3, Fig. 10). Sensor about 19 °C above ambient (sec. 3).
- **Stock camera (sec. 3, Fig. 11):** maximum drift 1.55 px vertical, 2.72 px horizontal. **Spread between returns to the same reference temperature: 0.84 px vertical, 1.95 px horizontal.**
- **Cause proposed (sec. 3, Figs. 7-8):** sensor PCB over-constrained by screws, stick-slip friction. All opened cameras (Grasshopper2, Flea1, Flea2, Basler ACE) are built this way. This is a hypothesis; it is supported but not proven, see next line.
- **Camera with invar flexures:** reference spread 0.81 px horizontal, 0.99 px vertical (Fig. 20). The horizontal spread halves; the vertical one does not improve.
- **Compensation:** 3rd-degree polynomial best; residual range vertical 3.36 to 1.51 px, horizontal 1.71 to 1.41 px (Fig. 23, sec. 5). Valid only in thermal equilibrium (sec. 5, 6). For the stock camera the horizontal drift cannot be fully compensated (Figs. 24-25).
- **Regulated sensor:** a Vieworks VP-8MC holding its sensor at 5 °C still drifts while its housing warms to 37 °C in 30 min (sec. 1, Figs. 2-4).

#### nimura-2022
K. Nimura, M. Adamczyk, "Methodology for Designing an Optimal Test Stand for Camera Thermal Drift Measurements and Its Stability Verification", Sensors 22(24), 9997, 2022, doi:10.3390/s22249997.
- **Access:** full.
- **Done:** invar stand; a second camera watches the stage of the tested one. 5-45 °C, 90 min per step, 13.5 h, 1619 frames (sec. 4.2, Fig. 6).
- **Numbers (sec. 5, Figs. 7-8):** maximum image drift 1.49 px; maximum stage motion about 30 µm, i.e. about 0.24 px or 16 % of the drift; mean 0.05 px. Refraction at the chamber opening at most 2.5 µm for 25 °C (sec. 3.3, Fig. 3). Condensation caused outliers on the 5 to 25 °C step.
- **Critique of earlier rigs (sec. 2.1):** fixture stability was not described (Handel), or the fixture was itself steel, wood or a tripod inside the heated volume (Podbreznik, Elias), or the whole room changed temperature (Pan 2015, Yu 2014).
- **Lesson:** published "camera drift" often includes fixture motion.

#### yu-2019
L. Yu, G. Lubineau, "Modeling of systematic errors in stereo-digital image correlation due to camera self-heating", Scientific Reports 9, 6567, 2019, doi:10.1038/s41598-019-43019-7. **Author Correction:** Sci. Rep. 9, 18007, doi:10.1038/s41598-019-54631-y (sign of theta1: `theta1 = -arctan(X1/f1) + phi1`, affects Eqs. 2 and 11). Implement the corrected form.
- **Access:** full, correction included.
- **Model:** axial lens translation dL and sensor translation dS: `L(t) = L0 + dL - dS`, `Zc(t) = Zc0 - dL` (Eq. 5). Points are projected with the changed parameters and triangulated with the fixed calibration: `X = B cot(theta1)/(cot(theta1)+cot(theta2))`, `Z = B/(cot(theta1)+cot(theta2))` (Eqs. 1, 7, 9-12). Rotation and principal point are neglected.
- **Inputs (Table 1):** f 50 mm, 3.45 µm pixels, B 330 mm, phi 76°, Z 730 mm, kS 3.1 µm/°C, kL 4.4 µm/°C (the last two taken from measurements by Ma et al.). [derived: 26 ppm/°C from the focal term plus 6 ppm/°C from stand-off = about 32 µε/°C, inside the 30-50 µε/°C of pan-2015.]
- **Findings:** eps_x about equal to eps_y, shear about zero; error falls with f and B and rises linearly with working distance (Fig. 7).
- **Experiment:** phone (f about 5 mm) with a four-mirror adapter, 2 h, 300-900 mm; plateau after about 40 min; slope of strain against distance 23.51 and 23.95 µε/mm (Fig. 11b).
- **Important negative result:** calibrations before and after warm-up showed "no noticeable or regular changes": calibration scatter hides a drift that ruins the strain.
- **Limitations:** simulated and measured magnitudes are not compared for the phone; dL and dS were not measured for it.

#### elias-2020
M. Elias, A. Eltner, F. Liebold, H.-G. Maas, "Assessing the Influence of Temperature Changes on the Geometric Stability of Smartphone- and Raspberry Pi Cameras", Sensors 20(3), 643, 2020, doi:10.3390/s20030643.
- **Access:** full.
- **Hardware:** Nexus 5 (3.97 mm), Galaxy S8 (4.25 mm), Raspberry Pi camera v2.1 (3.0 mm); single-image resection on 60 targets at about 0.9 m; pose fixed to its first value.
- **Numbers (Table 2, cold start, 25 min):** Nexus dT(battery) 22.9 °C: dc 0.0078 mm (5.60 px), dx0 14.62 px, dy0 -6.11 px. S8 dT 21.3 °C: dc 0.0055 mm (3.95 px), dx0 -29.17 px, dy0 23.46 px. [derived: about 83-86 ppm/°C and 61-66 ppm/°C of battery temperature.]
- **Behaviour:** near-linear in temperature (Figs. 7-8), but the slope differs between runs and devices (sec. 5). The Raspberry Pi principal point does not return after a cycle (sec. 4.2).
- **Object space (sec. 4.4):** Monte-Carlo at 10 m: 1.3 cm cold / 0.6 cm warm (Nexus), 3.0 / 0.8 cm (S8), 1.1 cm (RPi).
- **Limitations:** with the pose fixed, any housing or tripod motion appears as principal-point change, so the principal-point figures are upper bounds.

#### zhou-2020
S. Zhou, H. Zhu, Q. Ma, S. Ma, "Mechanism and Compensation of Measurement Error Induced by Thermal Deformation of Digital Camera in Photo Mechanics", Applied Sciences 10(10), 3422, 2020, doi:10.3390/app10103422.
- **Access:** full, figures inspected. **The most useful single source for a physical model.**
- **Measured slopes:** axial, each against its own temperature: case 0.765, mount 1.709, lens 1.706 µm/°C (Fig. 6). Sensor against case temperature: tX 0.258, tY 0.531, tZ 0.746 µm/°C (Fig. 7c). Sensor rotation negligible.
- **Fixing mode matters most for pose (Fig. 5b, read off figure, about 10 °C case rise):** simple mount about 21, 15 and 33 arcsec about X, Y, Z and about 12 µm in tY; improved mount a few arcsec.
- **Scale model (Eq. 11):** `alpha_e = [(Z+v)(lc dTc + lm dTm + ll dTl) - Z kZ dTc] / [Z v - v(lc dTc + lm dTm + ll dTl)]`; translation `kX dTc/dx`, `kY dTc/dy` (Eq. 12).
- **Four-node network (Eq. 13; board b, case c, mount m, lens l, environment e; heating normalised to 1):**
  - `1 - R1(Tb-Tc) = K1 dTb/dt`
  - `R1(Tb-Tc) - R2(Tc-Te) - R3(Tc-Tm) = K2 dTc/dt`
  - `R3(Tc-Tm) - R4(Tm-Te) - R5(Tm-Tl) = K3 dTm/dt`
  - `R5(Tm-Tl) - R6(Tl-Te) = K4 dTl/dt`
  - R1..R6 = 0.100, 0.055, 0.176, 0.052, 0.034, 0.049; K1..K4 = 0.955, 0.061, 0.841, 0.718 (Table 3). The R act as conductances. Units are not stated.
- **Verification (Fig. 8b, read off figure, 100 min):** scale error about 180 µε, translation about 0.25 px (x) and 0.6 px (y); theory follows the data.
- **[derived] Reproduction check:** I integrated Eq. 13 with Table 3, assuming minutes and °C. At 100 min: board 19.2, case 9.3, mount 6.6, lens 2.7 °C, settled by about 200 min. With the slopes above and v = 105 mm the focal term is about 152 ppm; the stand-off term adds about 23 µm/Z (25 ppm if Z were 0.9 m; Z is not given). That matches the measured plateau of about 180 µε, so the inferred units look right. v would be somewhat larger than 105 mm for a macro lens at finite distance, which lowers the focal term.
- **Compensation options compared:** model, preheating (strain within ±5 µε, translation -0.02 to 0 px at equilibrium, sec. 3.2, Fig. 14), reference specimen.
- **Limitations:** no residual table; parameters are specific to one camera; heating power, Z and pixel pitch not found.

#### zhou-uav-2020
Y. Zhou, E. Rupnik, C. Meynard, C. Thom, M. Pierrot-Deseilligny, "Simulation and Analysis of Photogrammetric UAV Image Blocks - Influence of Camera Calibration Error", Remote Sensing 12(1), 22, 2020, doi:10.3390/rs12010022. Conference version: ISPRS Annals IV-2/W5, 195-200, 2019, doi:10.5194/isprs-annals-IV-2-W5-195-2019.
- **Access:** full for the thermal part (sec. 3.2) and for the conference version.
- **Numbers:** using Daakir's relation, 3.10 px for about 40 °C with a 35 mm lens, 5510 px principal distance, 6.4 µm pixels (sec. 3.2). [derived: 0.077 px/°C, about 14 ppm/°C.] Realistic rise in flight 20-40 °C (Annals sec. 3.1).
- **Effect:** ignored focal drift gives RMSE 0.04 to 0.17 cm depending on the flight order (Table 2), 1.08 cm for a two-nadir configuration.
- **Lesson:** the same drift costs very different object error depending on geometry and on the order of acquisition.
- **Limitations:** synthetic data.

#### vila-2021
O. Vila, I. Boada, D. Raba, E. Farres, "A Method to Compensate for the Errors Caused by Temperature in Structured-Light 3D Cameras", Sensors 21(6), 2073, 2021, doi:10.3390/s21062073.
- **Access:** full.
- **Hardware:** five Orbbec Astra, -20 to 60 °C, target at 1600 mm.
- **Model:** disparity error `D_E(x,T) = (x+a)(bT+c)`, x in [-1, 1] (Eq. 4); mean model `x(-0.3T + 9.1)` px (Eq. 12); b from -0.27 to -0.32 px/°C, neutral point near 30 °C (Table 1).
- **Numbers:** measured depth of the 1600 mm target ranges 1180-2180 mm (sec. 2.1.1). Room test at 2100 mm: maximum RMSE 255.1 to 62 mm (sec. 3.2). At 5.52 / 11.72 / 19.30 °C: 217.75 / 158.1 / 103.96 mm to 32.72 / 22.50 / 27.42 mm (Table 2).
- **Lessons:** correct in disparity, not depth; one set of coefficients per model is nearly as good as per unit.
- **Limitations:** ambient is the regressor although projector temperature is the relevant one; lag noted (sec. 3.5).

#### heindl-2018
C. Heindl, T. Pönitz, G. Stübl, A. Pichler, J. Scharinger, "Spatio-thermal depth correction of RGB-D sensors based on Gaussian processes in real-time", Proc. SPIE (ICMV 2017), paper 41, 2018, doi:10.1117/12.2309639, arXiv:1907.00549.
- **Access:** full (arXiv).
- **Hardware:** Orbbec Astra Mini S on a Peltier-driven heat pipe, 10-35 °C, 0.4-1.0 m, 50 frames per state.
- **Model:** Gaussian process on (x, y, z, T); regressor heat-pipe temperature.
- **Numbers:** IR depth drift 4-5 times the RGB drift; RGB linear, IR strongly nonlinear in T (sec. 5, Fig. 2). RMSE x/y/z 5.7/3.7/16.0 to 0.7/0.5/2.2 mm (Table 1).
- **Open data:** code github.com/cheind/rgbd-correction; data Zenodo record 6827435 (mini about 80 MB, raw about 6 GB). README read; **data not downloaded, licence of the data not checked**. The README gives 25-35 °C in one place while its file names show t10; the paper says 10-35 °C. The raw set has RGB images with the calibration target and its 4x4 pose, so an RGB focal/pose-against-temperature fit looks possible.
- **Limitations:** it is not evident that the reported RMSE uses held-out states.

#### intel-patent
US 9,813,692 B2, "Online compensation of thermal distortions in a stereo depth camera" (same family: US 10,390,002).
- **Access:** partial (text on Google Patents).
- **Content:** calibration change `d_theta = C(t; a)`, per-parameter linear `d_theta1 = alpha1 (t - t0)`; several board temperature sensors (near the IR camera, midway, near the projector); updated per frame, open loop; coefficients from factory characterisation.
- **Limitations:** no measured data. Use only as evidence of industrial practice.

### 1B. Abstract or secondary only

| Key | Reference | Access | What can be said |
|---|---|---|---|
| robson-1993 | S. Robson, T. A. Clarke, J. Chen, "Suitability of the Pulnix TM6CN CCD camera for photogrammetric measurement", Proc. SPIE 2067, 66-77, 1993, doi:10.1117/12.162137 | abstract, secondary | Warm-up assessed; at most 1/5 px in x and y according to zhou-2020 (introduction) |
| handel-2007 / handel-2009 | H. Handel, "Analyzing the Influences of Camera Warm-Up Effects on Image Acquisition", ACCV 2007, LNCS, 258-268, doi:10.1007/978-3-540-76390-1_26; extended: IPSJ Trans. Comput. Vis. Appl. 1, 12-20, 2009, doi:10.2197/ipsjtcva.1.12 | abstract | Shift of some tenths of a pixel; follows sensor-board temperature, stops at equilibrium; sensor displacement; projective model with bi-exponential time terms; behaviour specific to each camera |
| handel-2008a | H. Handel, "Analyzing the influence of camera temperature on the image acquisition process", Proc. SPIE 6805, 68050X, 2008, doi:10.1117/12.766442 | abstract | Optical flow of a static target, LTI model |
| handel-2008b | H. Handel, "Compensation of thermal errors in vision based measurement systems using a system identification approach", ICSP 2008, 1329-1333, doi:10.1109/ICOSP.2008.4697377 | abstract | Device temperature as input, camera parameters as output of an LTI system |
| ma-2012 | S. Ma, J. Pang, Q. Ma, "The systematic error in digital image correlation induced by self-heating of a digital camera", Meas. Sci. Technol. 23(2), 025403, 2012, doi:10.1088/0957-0233/23/2/025403 | abstract | Six cameras of four types; 1-2 h to equilibrium, about +10 °C, 70-230 µε |
| ma-2013 | Q. Ma, S. Ma, "Experimental investigation of the systematic error on photomechanic methods induced by camera self-heating", Opt. Express 21(6), 7686-7698, 2013, doi:10.1364/OE.21.007686 | abstract | Outer case and lens mount, not internal parts, are the main cause |
| ma-2019 | S. Ma, S. Zhou, Q. Ma, "Image distortion of working digital camera induced by environmental temperature and camera self-heating", Opt. Lasers Eng. 115, 67-73, 2019, doi:10.1016/j.optlaseng.2018.11.004 | not read | Origin of the zhou-2020 thermal network |
| pan-2014 | B. Pan, L. Yu, D. Wu, "High-accuracy 2D digital image correlation measurements using low-cost imaging lenses: implementation of a generalized compensation method", Meas. Sci. Technol. 25(2), 025001, doi:10.1088/0957-0233/25/2/025001 | abstract | Reference-specimen compensation |
| pan-2015 | B. Pan, W. Shi, G. Lubineau, "Effect of camera temperature variations on stereo-digital image correlation measurements", Appl. Opt. 54(34), 10089-10095, 2015, doi:10.1364/AO.54.010089 | abstract | Stereo-DIC on a quartz plate: 30-50 µε/°C, correlated with camera temperature |
| podbreznik-2012 | P. Podbreznik, B. Potočnik, "Assessing the influence of temperature variations on the geometrical properties of a low-cost calibrated camera system by using computer vision procedures", Mach. Vis. Appl. 23(5), 953-966, 2012, doi:10.1007/s00138-011-0330-3 | abstract, secondary | Temperature terms in the camera model; effect falls with distance, below 1 px on a building site; steel rig 0-50 °C (per nimura-2022) |
| yu-2014 | Q. Yu et al., "The effects of temperature variation on videometric measurement and a compensation method", Image Vis. Comput. 32(12), 1021-1029, 2014, doi:10.1016/j.imavis.2014.08.011 | secondary | LTI model; drift reduced 95 % (warm-up) and 65 % (ambient) per adamczyk-2024 |
| daakir-2019 | M. Daakir, Y. Zhou, M. Pierrot-Deseilligny, C. Thom, O. Martin, E. Rupnik, "Improvement of photogrammetric accuracy by modeling and correcting the thermal effect on camera calibration", ISPRS J. Photogramm. Remote Sens. 148, 142-155, 2019, doi:10.1016/j.isprsjprs.2018.12.012 | abstract, secondary | Focal length linear in the camera's own temperature reading; 1.4x better 3D accuracy on a corridor (per zhou-uav-2020) |
| merchant-2006 | D. C. Merchant, "Influence of temperature on focal length for the airborne camera", MAPPS/ASPRS Fall Conf., San Antonio 2006 (not in Crossref; reference 29 of zhou-uav-2020) | secondary | 0.5 µm/°C for a 20 mm Nikkor [derived 25 ppm/°C] |
| zhou-hf-2017 | H. F. Zhou et al., "Temperature effects on vision measurement system in long-term continuous monitoring of displacement", Renewable Energy 114, 968-983, 2017, doi:10.1016/j.renene.2017.07.104 | abstract | Vertical error linear in temperature, horizontal scattered |
| dauvin-2018 | L. Dauvin et al., "Optimization of Temperature, Targets, and Illumination for High Precision Photogrammetric Measurements", IEEE Sensors J. 18(4), 1449-1456, 2018, doi:10.1109/JSEN.2017.2777940 | abstract | About 0.1 px over a warm-up of 20 min or more; about 0.02 px after under 10 min when the pixel clock is controlled |
| ferrer-2025 | B. Ferrer, M. B. Tomás, J. Pérez, J. Espinosa, D. Mas, "Quantifying self-heating effects in CMOS cameras using subpixel tracking and Zernike analysis", Opt. Lasers Eng. 195, 109329, 2025, doi:10.1016/j.optlaseng.2025.109329 | abstract | Up to 1 px in 90 min; a heatsink lowers temperature by about 20 °C but does not remove drift; below 0.1 px afterwards |
| gaillard-2025 | L. Gaillard, L. Stubbe, D. Riquet, N. Houel, "Influence of motion capture camera's self-heating on optoelectronic plethysmography accuracy", Measurement 253, 117523, 2025, doi:10.1016/j.measurement.2025.117523 | abstract | +13.86 °C; volume error +58.3 ± 8.1 mL; r = 0.99; at least 50 min warm-up |
| adamczyk-2014 | M. Adamczyk et al., "Effect of temperature on calibration quality of structured-light three-dimensional scanners", Appl. Opt. 53(23), 5154, 2014, doi:10.1364/AO.53.005154 | abstract | Usable temperature range extended 11-fold |
| yang-2022 | S. Yang, J. Lim, "Online Extrinsic Correction of Multi-Camera Systems by Low-Dimensional Parameterization of Physical Deformation", IROS 2022, doi:10.1109/IROS47612.2022.9981254 | abstract | Simulated rig deformations reduced by PCA, estimated online; shock and vibration loads, synthetic data |
| dang-2009 | T. Dang, C. Hoffmann, C. Stiller, "Continuous Stereo Self-Calibration by Camera Parameter Tracking", IEEE TIP 18(7), 1536-1550, 2009, doi:10.1109/TIP.2009.2017824 | abstract | Extended Kalman filter; bundle adjustment most accurate, epipolar constraint instantaneous |
| hansen-2012 | P. Hansen, H. Alismail, P. Rander, B. Browning, "Online continuous stereo extrinsic parameter estimation", CVPR 2012, 1059-1066, doi:10.1109/CVPR.2012.6247784 | abstract | 5-DoF extrinsics per frame with a **fixed baseline length** |
| schneider-2019 | T. Schneider et al., "Observability-Aware Self-Calibration of Visual and Inertial Sensors for Ego-Motion Estimation", IEEE Sensors J. 19(10), 3846-3860, 2019, doi:10.1109/JSEN.2019.2893809 (arXiv:1901.07242) | abstract | Names temperature as a cause of calibration change; gives no thermal figure in the abstract |
| hirschmueller-2009 | H. Hirschmüller, S. Gehrig, "Stereo matching in the presence of sub-pixel calibration errors", CVPR 2009, 437-444, doi:10.1109/CVPR.2009.5206493 | partial | Quarter-pixel calibration errors are strongly amplified on some structures; artefacts of about ±2 px |

**Handel is described inconsistently by later authors** (intrinsics constant in adamczyk-2018; extrinsics ignored in adamczyk-2024; drift of "several pixels" in adamczyk-2018 against "some tenth of a pixel" in his own abstract). Cite him only for his abstract until the original is read.

---

## 2. Quantitative figures for plausibility checks

| Quantity | Value | Unit | Conditions | Source (location) | Access | Inputs a simulation needs that are missing |
|---|---|---|---|---|---|---|
| Principal distance slope | about 35 [derived] | ppm/°C interior | D100, 28 mm | smith-2010 (sec. 3.3.2, Fig. 11) | full | Lens construction, mount materials, gradients |
| Principal distance slope | about 14 [derived] | ppm/°C camera | 35 mm, 6.4 µm px | zhou-uav-2020 (sec. 3.2) after daakir-2019 | full / secondary | Camera materials, sensor location |
| Principal distance slope | 25 [derived from 0.5 µm/°C] | ppm/°C | 20 mm Nikkor | merchant-2006 | secondary | Everything except focal length |
| Image scale | about 33 [derived, all parts equally warm] | ppm/°C | 105 mm macro | zhou-2020 (Figs. 6, 7c) | full | Pixel pitch, Z |
| Stereo-DIC strain | 30-50 | µε/°C | Industrial stereo, quartz plate | pan-2015 (abstract) | abstract | f, Z, baseline, mounting |
| Strain after warm-up | 70-230 | µε | About +10 °C, six cameras | ma-2012 (abstract) | abstract | Lens, distance, power |
| Phone principal distance slope | 61-86 [derived] | ppm/°C battery | 3.97 and 4.25 mm | elias-2020 (Table 2) | full | Lens module temperature |
| Axial part slopes | case 0.765, mount 1.709, lens 1.706 | µm/°C, own temperature | 105 mm macro | zhou-2020 (Fig. 6) | full | Part lengths, materials |
| Sensor shift | X 0.258, Y 0.531, Z 0.746 | µm/°C case | same | zhou-2020 (Fig. 7c) | full | Board layout, screw positions |
| Axial lens / sensor slopes | 4.4 / 3.1 | µm/°C | 50 mm | yu-2019 (Table 1), after Ma et al. | full / secondary | Camera type, regressor |
| Warm-up curve | about 180 µε; 0.25 and 0.6 px at 100 min | - | self-heating, constant ambient | zhou-2020 (Fig. 8b, read off) | full | Z, pixel pitch, power in W |
| Case tilt | about 15-33, improved mount a few | arcsec | about 10 °C case rise | zhou-2020 (Fig. 5b, read off) | full | Fixture geometry, contact conductance |
| Warm-up drift | 0.3 H, 1.1 V | px | +20 °C body, 25 mm lens | adamczyk-2018 (sec. 3.1) | full | Power, housing, mounting |
| Warm-up drift | -2.82 to +1.22, non-monotonic | px | 75 mm, 2.2 µm px, 9.67 m, +20 °C body | robson-2016 (sec. 2.4, Fig. 11) | full | Mount geometry, gradient around the C-mount |
| Warm-up drift | 0.005 x, 0.1 y | px | Sony XC77CE, first hour | beyer-1992 (sec. 2.8) | partial | Temperature, lens |
| Ambient drift, stock camera | 2.72 H, 1.55 V | px | 25 mm, ambient cycling | adamczyk-2024 (sec. 3, Fig. 11) | full | Screw preload, friction, board stiffness |
| **Non-repeatability at the same temperature** | 1.95 H, 0.84 V (range of 5 returns) | px | same | adamczyk-2024 (sec. 3, Fig. 11) | full | Not predictable by an elastic model |
| Fixture motion in a good rig | up to 0.24, mean 0.05 | px | invar stand, 5-45 °C | nimura-2022 (sec. 5) | full | - |
| Aluminium base, 1 m | 0.531 change over about 929 | mm | +25 °C, FEM | adamczyk-2020 (Table 2) | full | None: alpha·L·dT, good unit test |
| Length error of a scanner | 0.0892 to 0.1788 on 107.0162 | mm | base 23.9 to 42.8 °C | adamczyk-2020 (Table 3) | full | Camera/projector temperature, exact poses |
| Projector warm-up drift | 8.319 H, 9.224 V | px | - | adamczyk-2020-projector (sec. 3.2) | partial | Lamp power, optics |
| Structured-light disparity slope | -0.27 to -0.32 at field edge | px/°C ambient | Orbbec Astra | vila-2021 (Table 1) | full | Projector optics, wavelength shift |
| Kinect v1 focal change | +0.45 % RGB, +0.19 % IR | - | cold to warm | fiedler-2013 (Table 1) | full | Internal temperatures |
| Kinect v1 depth against room temperature | +1.88 | mm/°C | at 1.5 m | fiedler-2013 (sec. 4.4) | full | Internal temperatures |
| Time to equilibrium | 40-120 | min | various | yu-2019, fiedler-2013, robson-2016, ma-2012 | mixed | Power, convection |
| Calibration scatter of principal distance | 0.0115 (range) | mm | 28 mm lens, constant temperature | smith-2010 (Table 1) | full | - |

**Suggested plausibility bands** (from the rows above; a sanity check, not a tolerance)
- Interchangeable-lens camera, scale: 10-50 ppm/°C.
- Phone or board module: 50-100 ppm/°C of a nearby internal temperature.
- Warm-up: +10 to +20 °C, 40-120 min, 0.1-1 px for short lenses, several px for long lenses with small pixels.
- Stock industrial camera: a repeatability term of order 1 px per thermal cycle. It rests on **one camera model**; treat it as an order of magnitude.

---

## 3. Synthesis

### 3.1 Approaches

| Approach | Works | Strength | Weakness |
|---|---|---|---|
| Image-space polynomial in (u, v, T) | adamczyk-2018, -2020-projector, -2024 | Simple; no physics needed | Per-device chamber run; equilibrium only; fails with hysteresis; valid for one target distance unless shown otherwise |
| Linear parameters in T | daakir-2019, smith-2010, elias-2020, intel-patent | Few coefficients, works in the field | Parameters are correlated; slope varies between runs; lag ignored |
| Dynamic system (LTI, bi-exponential) | handel-2008/2009, yu-2014 | Covers warm-up | Per-device identification; originals not read |
| Part expansions + lumped thermal network | zhou-2020 (ma-2019) | Physical, transient, needs only ambient temperature online | Coefficients must be measured or simulated; tilt not covered |
| FEM, virtual measurement, correction polynomial | adamczyk-2020 | No chamber; separates causes | Uniform temperature only; cameras assumed rigid |
| Regression (Gaussian process) | heindl-2018 | Handles nonlinear behaviour | Data-hungry, no extrapolation |
| Disparity-space model | vila-2021 | Matches the error source | Depth-camera specific |
| Reference specimen, preheating | pan-2014, zhou-2020 | No model | Needs an object in view or waiting time; ambient changes remain |
| Online self-calibration | dang-2009, hansen-2012, schneider-2019, yang-2022 | Follows any cause, including hysteresis | Baseline length (scale) is not observable from images alone; depends on scene |

### 3.2 Which temperature
Sensor or board (handel, adamczyk-2018, daakir), case + mount + lens (zhou-2020), interior not exterior (smith-2010), ambient + network (zhou-2020), ambient only (vila-2021), battery/CPU (elias-2020). Consequences:
- A slope without its regressor is not transferable. Always store the two together.
- In equilibrium with constant power, one temperature is enough. In warm-up it is not: robson-2016 shows the same image position at two very different thermal states.
- Regulating the sensor temperature does not stop drift (adamczyk-2024, sec. 1).

### 3.3 Contested or unknown
1. **Which part dominates.** Case and mount (ma-2013, zhou-2020), the sensor board and its screws (adamczyk-2024), sensor displacement (handel-2009), lens tilt from an uneven mount (robson-2016). Probably camera dependent. Axial expansion explains scale; board and mount explain translation.
2. **Hysteresis.** Clear in stock industrial cameras (adamczyk-2018, -2024) and one Raspberry Pi camera (elias-2020). DIC papers report smooth, model-like behaviour, but mostly for a single warm-up, not repeated cycles. The flexure redesign did not improve the vertical spread, so the screw-friction explanation is incomplete.
3. **Intrinsic or extrinsic.** Several experiments cannot separate principal-point shift from camera rotation, and fixture motion adds to both.
4. **Distortion.** smith-2010 found no thermal trend in K1-K3; no work read here shows a clear one.
5. **Stereo extrinsics.** I found **no accessible measurement of relative rotation or baseline of a stereo rig against temperature**. A Linköping thesis on exactly this exists but could not be opened. This is the largest gap for thermo-vision.

### 3.4 Recommendations for thermo-vision
1. Use a **thermal state** (at least board, case, mount, lens, plus rig nodes), not one temperature. A single-temperature model should be a declared equilibrium approximation.
2. Report drift as interpretable modes: scale, image translation, tilt, baseline, relative rotation. State regressor and equilibrium/transient validity with every coefficient.
3. Budget three separate terms: reversible (simulated, compensable), **non-repeatable per thermal cycle** (random, not compensable by a T-indexed model), and residual/calibration noise. An elastic FEM result alone would be too optimistic.
4. Treat camera fixing and rig mounting as first-class inputs; they set the pose drift.
5. Include calibration noise in any claim that recalibration detects or removes drift (yu-2019, smith-2010).
6. Fit compensation in the space where the error is generated (camera parameters or disparity), not in depth.
7. Consider thermal FEM modes as a low-dimensional basis for online correction. yang-2022 does this for mechanical loads; I found no thermal version, so it is a possible contribution, not an established method.
8. Say openly in the book that the evidence is a set of single-device studies.

### 3.5 Candidate validation cases, best first
1. **zhou-2020 warm-up**: network + part slopes to 180 µε and translation at 100 min. My quick integration agrees to within the unknown Z and v. Tests thermal network and scale model together, but the parameters came from the same camera, so it checks the implementation, not predictive power.
2. **yu-2019 simulation** (corrected equations, Table 1 inputs): code-to-code check of the stereo error propagation; about 32 µε/°C expected.
3. **adamczyk-2020**: FEM alpha·L·dT (exact check), then ball-bar error (approximate).
4. **Focal slope band** 14-35 ppm/°C across smith, daakir (via zhou-uav-2020), merchant.
5. **heindl-2018 open dataset**: the only raw data found. Check content and licence first.
6. **robson-2016**: qualitative; can a mount with an uneven heat path give a sign reversal within 30 min?
7. **adamczyk-2024**: source for the size of the non-repeatable term; not something an elastic model should reproduce.

---

## 4. Wanted as PDF, not readable from here

Priority 1
- handel-2009, doi:10.2197/ipsjtcva.1.12 (open access on J-STAGE; the connection failed from here)
- daakir-2019, doi:10.1016/j.isprsjprs.2018.12.012 (open manuscript hal-01987463; bot check)
- pan-2015, doi:10.1364/AO.54.010089 (KAUST repository; blocked)
- ma-2019, doi:10.1016/j.optlaseng.2018.11.004 (origin of the thermal network)
- ma-2013, doi:10.1364/OE.21.007686 (open access at Optica; no PDF served)
- "Thermal Impact of a Calibrated Stereo Camera Rig", master thesis, Linköping University 2016, urn:nbn:se:liu:diva-129636 (server returned 503 twice; title and year from search results only, author not verified)

Priority 2
- yu-2014, doi:10.1016/j.imavis.2014.08.011
- ma-2012, doi:10.1088/0957-0233/23/2/025403
- podbreznik-2012, doi:10.1007/s00138-011-0330-3
- handel-2008a, doi:10.1117/12.766442; handel-2008b, doi:10.1109/ICOSP.2008.4697377; handel-2007, doi:10.1007/978-3-540-76390-1_26
- robson-1993, doi:10.1117/12.162137
- ferrer-2025, doi:10.1016/j.optlaseng.2025.109329
- yang-2022, doi:10.1109/IROS47612.2022.9981254
- zhou-hf-2017, doi:10.1016/j.renene.2017.07.104
- merchant-2006 (no DOI)
- Beyer, dissertation ETH No. 9701, 1992 (no DOI found)


