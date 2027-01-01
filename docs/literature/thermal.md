# Thermal network models, input data, uncertainty and compensation

Access levels: **full**, **partial** (which parts is stated), **abstract**, **secondary** (known only through another
source, which is named), **not read**.
"Derived here" marks our own derivation or computation. Scripts are in `checks/`.
Bibliographic data of journal papers with a DOI were checked at Crossref unless a note says otherwise.

---

## 1. Works

### 1.1 Networks, reduction, integration

**lienhard-2024.** J. H. Lienhard V, J. H. Lienhard IV, *A Heat Transfer Textbook*, 6th ed., Phlogiston Press, Cambridge MA,
2024 (v6.00). Open: ahtt.mit.edu. Access: partial (sections cited below).
- Lumped capacity: Biot number `Bi = hL/k`; lumped solution accurate within about 3 % if `Bi < 0.1` (pp. 23-24).
- Two lumped bodies in series: coupled equations and two-exponential solution, Eqs. 5.15-5.20, pp. 200-202. It requires
  `h_c L1/k1`, `h_c L2/k2` and `h L2/k2` all much less than 1.
- Fin with insulated tip, Eqs. 4.41-4.44 (around p. 169): tip ratio `1/cosh(mL)`, `Q = sqrt(k A h P) (T0 - Tinf) tanh(mL)`,
  efficiency `tanh(mL)/(mL)`.
- Linearised radiation `h_rad = 4 sigma Tm^3 F` (Eq. 2.29, p. 72), about 6 W/m2K for black surfaces at 300 K, i.e. the size
  of natural convection in gases. Condition for small error: `(dT/Tm)^2/4 << 1`.
- Natural convection on a vertical plate: Churchill-Chu, Eqs. 8.13a and 8.13b, pp. 419-420, properties at film temperature.
- Typical `h` (Table 1.1, p. 21), contact conductance (Table 2.1, p. 76), property tables A.1 and A.2 (pp. 739-743).
- Limitation: Table 2.1 gives wide ranges only; the text on polymers (p. 733) says that manufacturer data are
  substantially less reliable.

**zhou-network-2020.** S. Zhou, H. Zhu, Q. Ma, S. Ma, "Heat Transfer and Temperature Characteristics of a Working Digital Camera",
*Sensors* 20(9):2561, 2020. DOI 10.3390/s20092561. Open. Access: partial (model, calibration, verification, conclusions).
**The closest published precedent for the camera part of thermo-vision.**
- Four lumps in a chain: circuit board, case, mount, lens; Eq. 2 (p. 4) and simplified Eq. 3 (p. 5). Mount and lens are
  then refined as 1-D fins, Eqs. 5-6. Camera IPX-16M3-L with a Sigma 28-300 mm lens (section 2.3).
- All parameters are fitted to one warm-up at constant ambient, not computed from geometry. Values divided by the
  power: Table 1 (p. 8) `r1..r6 = 0.21, 0.03, 0.09, 0.06, 0.03, 0.21`; `k1..k4 = 0.76, 0.17, 0.97, 0.87`.
- Verification with varying ambient: mean errors -0.6 to 0.5 K, spread 0.2 to 0.3 K (text p. 8, Fig. 6 p. 9).
- Equilibrium temperatures of seven points, Fig. 7 caption (p. 9): 34.2, 30.4, 28.4, 27.7, 26.4, 24.2, 21.4 C with the
  ambient near 20 C. The case is about 14 K, the lens end about 1 K above ambient: **a camera with a lens is not isothermal.**
- The authors state that parameters must be recalibrated when the ambient range is large (Conclusions).
- Limitations: no radiation term is named; parameters lump convection and radiation; the power in watts and the time
  unit of Table 1 were not found in the parts read; one camera, one posture.
- Reproduced here (`zhou.py`): the steady state of Eq. 3 with Table 1 gives rises of 13.51 K (case), 6.90 K (mount end),
  0.86 K (lens end). Read from Fig. 7: 34.2 - about 20.5 = 13.7; 27.7 - 20.5 = 7.2; 21.4 - 20.5 = 0.9. Second plateau (27.0,
  20.5, 14.2 C; ambient about 13.4 C from the plot): 13.6, 7.1, 0.8. Consistent. Usable as an external regression test.

**fan-2024.** Fan, Feng, Ren, Liu, Wang, "Lumped Parameter Thermal Network Modeling and Thermal Optimization Design of
an Aerial Camera", *Sensors* 24(12):3982, 2024. DOI 10.3390/s24123982. Open. Access: partial (model sections, tables, test).
- 23 nodes plus ambient, 43 resistances of four kinds: conduction, contact, convection, radiation. Node capacities in
  Table 2 (lens nodes 2.3-27 J/K, barrel nodes 51-755 J/K).
- Lenses are split radially into three nodes because glass conducts poorly (k = 1.114 W/mK); metal parts are single nodes.
- Cavity convection Eq. 24, concentric cylinders Eqs. 26-28, radiation Eqs. 30-31. Screws are ignored.
- Chamber test with active heating at low ambient: 19-22 C, gradients below 3 C.
- Limitation (our reading): the test shows a heater-controlled camera. We found no node-by-node comparison of an
  uncontrolled prediction with measurements, so it does not establish the accuracy of the network itself.

**hernandez-becerro-2020.** Hernandez-Becerro, Spescha, Wegener, "Model order reduction of thermo-mechanical models with
parametric convective boundary conditions: focus on machine tools", *Computational Mechanics* 67(1):167-184
(online 2020). DOI 10.1007/s00466-020-01926-x. Access: abstract.
- Krylov modal subspace reduction with an error bound; convection coefficients stay free parameters after reduction;
  coupled to the mechanical response.
- Relevance: the way to derive a small model from finite elements without freezing `h`.

**dong-2020.** Dong, Griffo, Wang, "Multiparameter Model Order Reduction for Thermal Modeling of Power Electronics",
*IEEE Trans. Power Electronics* 35(8):8550-8558, 2020. DOI 10.1109/TPEL.2020.2965248. Access: partial (accepted version).
- Reduction of a finite-difference model with 48 595 states and 12 inputs, with parameters kept.
- States that Foster and Cauer networks need empirical calibration and are typically one-dimensional, without coupling between
  heat sources (introduction).

**rohm-2020.** ROHM, "Two-Resistor Model for Thermal Simulation", application note 62AN156E, 2020. Access: full.
- Describes the JEDEC two-resistor model (JESD15-3; junction, case, board nodes; `theta_JB = (TJ - TB)/P`) and the DELPHI
  multi-resistor model (JESD15-4). The two-resistor model is the least accurate; neither covers transients; errors occur
  when the environment differs from the JEDEC test. The JEDEC standards themselves were not read.

**patera-2014.** A. T. Patera, M. Yano, "Numerical Treatment of IVP ODEs ... in a Nutshell", MIT course notes, draft V1.3,
31 Oct 2014. Access: partial.
- Backward Euler: first order, unconditionally stable. Forward Euler: stable only for `dt <= 2/|lambda|` (p. 12).
  Use implicit methods for stiff, explicit for non-stiff problems (p. 16).
- Crank-Nicolson: second order and unconditionally stable, but the amplification factor can approach unity in
  magnitude, which can cause difficulties (p. 19).

**bonaventura-2018.** L. Bonaventura, F. Casella, L. Delpopolo, A. Ranade, "A self adjusting multirate algorithm based on the TR-BDF2 method",
arXiv:1801.09118, 2018. Open. Access: partial (section 4, pp. 8-10).
- TR-BDF2 as a Runge-Kutta method with `gamma = 2 - sqrt(2)`, `d = gamma/2`, `w = sqrt(2)/4`: L-stable, one matrix for both stages, embedded
  third-order weights `(1-w)/3, (3w+1)/3, d/3` (p. 9). The companion is not L-stable, so the estimate is passed through the matrix (Eq. 4.2, p. 10).
- Attributes both to **hosea-1996**: M. E. Hosea, L. F. Shampine, "Analysis and implementation of TR-BDF2", *Appl. Numer. Math.* 20(1-2), 21-37, 1996,
  10.1016/0168-9274(95)00115-8. Access: secondary.
- Checked here: order conditions; for one mode with `z = h/tau` from 1e-3 to 1e6 the filtered estimate has no zero and is at least the true error.

**ussa-1976.** NOAA, NASA, USAF, *U.S. Standard Atmosphere, 1976*, NOAA-S/T 76-1562, Washington DC, 1976. Open (NTRS 19770009539). Access: partial
(pp. 19-20 and the errata sheet).
- Dry air: `mu = 1.458e-6 T^1.5/(T + 110.4)` (Eq. 51), `k = 2.64638e-3 T^1.5/(T + 245.4 x 10^(-12/T))` (Eq. 53), p. 19. At 288.15 K 1.7894e-5
  kg/(m s) and 2.5326e-2 W/mK (Table 10, p. 20). Table 2 prints 110 for the constant 110.4 (errata).
- Limitation: no temperature range is given, only that Eq. 51 fails at very high and very low temperatures.

**smith-1991.** T. F. Smith, C. Beckermann, S. W. Weber, "Combined Conduction, Natural Convection, and Radiation Heat Transfer in an Electronic Chassis", *J. Electronic Packaging* 113(4), 382-391, 1991.
DOI 10.1115/1.2905424. Access: partial (abstract, Tables 1-2, discussion of the modes; authors' copy at the University of Iowa).

- Computed, not measured: a sealed chassis, three boards held by card guides, 118 W per metre of depth, two-dimensional flow. Emittance 0.8 of boards and components, 0.5 of the inner walls (Table 1).
- Mean rise of the boards (Table 2): 63.1 C with all modes, 63.1 without convection, 66.0 without radiation, 66.2 without both.
- With guides of 0.01 W/(m K) instead of 4.69: 100.1 C with all modes, 101.7 without convection, 142.5 without radiation. So radiation matters when conduction is poor, and the air little in both.

**energyplus-mrt.** U.S. Department of Energy, *EnergyPlus Engineering Reference* 9.6, "Inside Heat Balance", section CarrollMRT. Access: full (this section, bigladdersoftware.com).

- Carroll's method (1980, not read): one mean radiant temperature, `F_i = 1/(1 - A_i F_i / sum A_j F_j)`, resistance `(1 - eps)/eps + 1/F`. Says that the iteration for `F` need not converge for two or three surfaces of very different area.
- Our solution by one unknown, and its error against exact radiosity of boxes: `checks/cavity_radiation.py` (derived here).

### 1.2 Contact conductance

**yovanovich-2005.** M. M. Yovanovich, "Four decades of research on thermal contact, gap, and joint resistance in
microelectronics", *IEEE Trans. Components and Packaging Technologies* 28(2):182-206, 2005. DOI 10.1109/TCAPT.2005.848483.
Access: partial.
- Cooper-Mikic-Yovanovich (CMY, 1969) correlation with constants 1.45 and 0.985. For lapped or bead-blasted laboratory
  specimens the extended theory agrees with data to 4-6.4 % RMS, 9.3 % for bare surfaces (p. 197).
- A compact model has 13.8 % RMS against more than 880 points (p. 203).
- For thermal interface materials it is "not possible to develop" one comprehensive model (p. 201).

**bahrami-2006.** M. Bahrami, J. R. Culham, M. M. Yovanovich, G. E. Schneider, "Review of Thermal Joint Resistance Models
for Nonconforming Rough Surfaces", *Applied Mechanics Reviews* 59(1):1-12, 2006. DOI 10.1115/1.2110231. Access: partial.
- Real joints are both rough and out of flat, so a macroscopic constriction is added to the micro-contacts.

**mantelli-1998.** M. B. H. Mantelli, M. M. Yovanovich, "Compact analytical model for overall thermal resistance of bolted
joints", *Int. J. Heat Mass Transfer* 41(10):1255-1266, 1998. DOI 10.1016/S0017-9310(97)00204-4. Access: partial
(pp. 1255 and 1265, i.e. abstract, introduction, last comparison, conclusions).
- Network of plate, constriction, contact and radiation resistances. Radiation and the bolt path were negligible in
  the cases treated (p. 1265). Vacuum.
- **With clamping stress measured by a load cell and controlled parts: mean difference 12.7 % (Fig. 10, p. 1265). With parts not well
  controlled: "a large range of variation among similar mountings" (p. 1265).**

**hakkak-2007.** Hakkak, Farhani, "Thermal Resistance in Satellite Bolted Joints", ICME2007, paper TH-10, 2007. Access: full.
- Restates the Mantelli-Yovanovich formula (Eqs. 3-4). With washers:
  `R = [ln(c/b) - 0.75 - Phi]/(pi k_p t_p) + n t_w/(k_w pi (b^2 - a^2)) + (n-1)(sigma/m)_w / (1.25 k_w pi (b^2 - a^2) (P/H)^0.95)`,
  for `b/c < 0.3`, `Phi` about 0.1.
- Tables 1-2 quote Welch and Ruttner (1989): aluminium plates 279 x 152 mm, 16 bolts, vacuum. Local conductance
  1420-2560 W/m2K at the screws and 0.6-5.7 W/m2K in the middle of the plate; overall 284-398 bare, 506-705 with filler.
- Interface filler helps about 1.5 times for large thin plates and 3-5 times for small stiff ones. Only a measurement is
  reliable where precision is needed.

**hasselstrom-2012.** Hasselstrom, Nilsson, "Thermal Contact Conductance in Bolted Joints", diploma work 85/2012, Chalmers,
2012. hdl.handle.net/20.500.12380/159027. Access: partial.
- One bolt at 1.1 N m: total 0.98-1.06 W/K for the nickel-plated configurations (section 5.2.1, pp. 53-54). Adding bolts scales in proportion only for
  the thin top plate.
- Cylinder test, Q/dT bare 0.52, 0.79, 0.89 W/K at 0.8, 1.1, 1.4 N m; with a filled pad 19.6-21.2 W/K (Table 4.1, p. 51).
- A model "can be several hundred percent off"; CMY agreed best overall (section 5.3, p. 55). The authors advise a
  test for each application. Clamping force from torque depends strongly on assumed friction (section 2.4.1).
- Formulas: CMY `h_c = 1.45 (k m/sigma)(P/H)^0.985` (Eq. 2.23, p. 9); Yovanovich `h_c = 1.25 (k m/sigma)(P/H)^0.95`
  (Eq. 2.24, p. 10; `1e-6 <= P/H <= 2.3e-2`).

### 1.3 Camera self-heating (measurements)

**adamczyk-2024.** M. Adamczyk, K. Nimura, "Optomechanical industrial-level camera modifications for repeatable thermal
image drift", *Opto-Electronics Review*, art. 150185, 2024. DOI 10.24425/opelre.2024.150185. Open. Access: full.
- Warm-up takes several minutes to 2 h. Sensor board 43 C in a 24 C chamber (IDS UI-5282SE).
- **Returning five times to the same temperature gave marker positions spread over 1.95 px horizontally and 0.84 px vertically.** Cause:
  board over-constrained by screws, friction slip. Image drift was therefore not a function of temperature.
- With a flexure mount the drift became repeatable; polynomial compensation then reduced the standard deviation 3.99
  times and the range 2.53 times.
- Consequence: contradicts any purely thermo-elastic drift model for unmodified cameras.

**yu-2019.** Yu, Lubineau, "Modeling of systematic errors in stereo-digital image correlation due to camera
self-heating", *Scientific Reports* 9:6567, 2019. DOI 10.1038/s41598-019-43019-7 (correction 10.1038/s41598-019-54631-y).
Access: partial. Apparent strain grows for about 40 min, then stays (p. 13; smartphone cameras). The simulated
motions of 3.1 um/C (sensor) and 4.4 um/C (lens) are assumptions of the simulation (p. 8), not measurements.

Manufacturer data (not peer reviewed): **lucid-heat** (LUCID, "Heat management for LUCID products", full),
**alvium-heat** (Allied Vision application note V2.5.0, 2025, full), **basler-aca1300** (product documentation), **zivid-warmup**. Values in Table 3.2.

### 1.4 Material data

**swyt-1994.** D. A. Swyt, "Uncertainties in dimensional measurements made at nonstandard temperatures", *J. Res. NIST*
99(1), from p. 31, 1994 (the copy read has 9 pages). DOI 10.6028/jres.099.004. Open. Access: partial (sections 1-5). The key source on the spread of CTE.
- Expanded uncertainty of CTE (p. 37): material known only as "carbon steel", "stainless steel" or "cast iron": 5 to more than
  10 ppm/K; gauge-quality known: about 10 % or 1 ppm/K; composition known: 6-9 %; measured on the part: about 0.3 %.
- Invar: 0.14 to 2.0 ppm/K depending only on processing (Table 3, p. 36). Can be negative after cold work and
  varies with time (p. 35).
- Same material, 20 C value against 20-107 C mean: aluminium 23.1 against 24.2, Invar 0.13 against 0.56 ppm/K (Table 4, p. 36).

**nist-materials.** NIST, "Material Properties" cryogenic fits, trc.nist.gov/cryogenics/materials. Access: full (pages used).
- Fits with stated error, valid to 300 K. We evaluated them at 293 K, i.e. near the end of the range.

**rae-2024.** Rae, "The linear thermal expansion of 11 polymers from approximately -100 to +100 C", LA-UR-24-26094, Los Alamos,
OSTI 2377322, 2024. Access: full. Fits per polymer (Table 2); systematic error at most 3 %; variation between samples "probably
considerably greater".

**schott-tie31**, **schott-nbk7.** SCHOTT, TIE-31 "Mechanical and thermal properties of optical glass", Oct 2018 (partial);
N-BK7 data sheet (full). Range over optical glasses (TIE-31 Tab. 2): k 0.5-1.4 W/mK, E 50-130 GPa, CTE 4-16 ppm/K.

**lechleiter-jannot.** F. Lechleiter, Y. Jannot, "Development of a Consistent and Reliable Thermal Conductivity
Measurement Method, Adapted to Typical Composite Materials Used in the PCB Industry". Venue and year not established. Access: partial.
- Few laminate data sheets state the direction of k. For one filled laminate the sheet gives 2.0 (z) and 3.5 (xy) W/mK, the
  measurement 1.6-1.7 and 2.5-2.6 (Table 4): the data sheet is about 20-40 % high (percentage derived here).

**ledbetter-1980.** H. M. Ledbetter, N. V. Frederick, M. W. Austin, "Elastic-constant variability in stainless-steel 304", J. Appl. Phys. 51(1), 305-309.
DOI 10.1063/1.327371. Access: partial (abstract, Table V, in NBSIR 79-1609, printed p. 177-192).
- Table V (p. 192), 20 samples, ultrasound, presumably at room temperature (not stated in what was read): E = 199.6 GPa (sd 1.7), G = 77.4 (sd 0.9), nu = 0.290 (sd 0.004).

**datta-1982.** S. K. Datta, H. M. Ledbetter, "Elastic constants of fiber-reinforced boron-aluminum", in NBSIR 82-1667. Access: partial (abstract, sections 1-3, Table 3).
- Table 3 (printed p. 471), "aluminum alloy": E = 71.5 GPa, G = 26.7, nu = 0.341, density 2.702. Ultrasound on a bulk specimen, below 1 % (p. 453).
- The matrix of the composite is 6061 in temper F (section 2); that the specimen is the same is inferred.

**rehmer-2023.** B. Rehmer et al., Sci. Data 10, 474. DOI 10.1038/s41597-023-02387-6; data DOI 10.5281/zenodo.14617243. Access: partial (text; the sheets of Ti-6Al-4V at 24 to 100 C).
- At 24 C, conventional: lamellar E 117, 116, G 45, 45; equiaxed E 111, 111, G 43, 43 GPa. Additive (DED-LB): 115, 116; 45, 45. About 4 % less at 100 C.
- Stated uncertainty at room temperature: E 1 %, G 3 %. nu = E/2G - 1 = 0.29 to 0.30 (ours).

**folkner-2024.** D. A. Folkner et al., J. Appl. Phys. 136, 221101. DOI 10.1063/5.0238723, arXiv:2409.09551. Access: partial (Table I).
- Table I quotes measured values of silicon at 300 K: c11 165.6, c12 63.9, c44 79.5 GPa; E 130.0 <100>, 169.0 <110>, 187.7 <111>.
- Ours from these c: over random directions E 130-164-188 and nu 0.063-0.236-0.362 (least, median, largest); polycrystal (Hill) 162.6 GPa and 0.223.

**Not accessible to a script**: DTIC (AD0735966, 6061-T6) and EverySpec (MIL-HDBK-5J) refuse automated requests; hopcroft-2010 (silicon) was not read.

### 1.5 Uncertainty, sensitivity, error budgets

**jcgm-100**, **jcgm-101.** Guide to the expression of uncertainty in measurement; Supplement 1 (Monte Carlo).
bipm.org. Access: partial.
- Linear propagation: Eq. 10 (section 5.1.2, uncorrelated), Eq. 13 (section 5.2.2, correlated inputs).
- Monte Carlo: `M = 1e6` usually gives a 95 % interval to one or two digits (101, 7.2.1); at least `1e4/(1-p)` runs
  (7.2.2); 50-100 runs may be acceptable for expensive models (7.2.3); adaptive procedure 7.9; section 8 gives the test
  that decides whether linear propagation is good enough: no interval end may differ by more than half a unit in the last
  meaningful digit of the standard uncertainty (Eqs. 18-20, 7.9.2 and 8.1.3).

**saltelli-2019.** Saltelli, Aleksankina, Becker, Fennell, Ferretti, Holst, Li, Wu, "Why so many published sensitivity
analyses are false", *Environmental Modelling & Software* 114:29-39, 2019. DOI 10.1016/j.envsoft.2019.01.012, arXiv 1711.11359. Access: partial.
- Varying one factor at a time is adequate only for linear models; in 10 dimensions its points stay inside a sphere
  with 0.0025 of the volume of the input cube (preprint p. 12; checked here: 0.00249).
- The earlier **saltelli-annoni-2010** (*Environmental Modelling & Software* 25(12):1508-1517, 10.1016/j.envsoft.2010.04.012) makes the geometric argument; access: abstract.

**hale-1999.** L. C. Hale, *Principles and Techniques for Designing Precision Machines*, thesis, LLNL, 1999. DOI 10.2172/8431.
Open. Access: partial (sections 2.1.1, 2.8, 9.2).
- Error budget: adding magnitudes is too conservative, root-sum-square "somewhat optimistic" (pp. 39-41). Proposed
  p-norm `e = (sum |e_i|^p)^(1/p)` (Eq. 2.1, p. 41); p = 1.22 approximates the arithmetic, p = 1.33 the geometric mean of the two.
  Never mix rms and peak-to-valley values (p. 41).
- Bending of a bar by a gradient, Eqs. 2.27-2.29 (pp. 85-86); diffusion time `(rho C/k) dx^2` (Eq. 2.30).
- Compensation of thermal errors only where the behaviour is reliable; otherwise control the temperature (p. 308).
  Parts cannot all have equal time constants, so any rate of change creates gradients (p. 309).

### 1.6 Compensation in machine tools and precision equipment

**koevoets-2011.** Koevoets, Dekkers, "Dynamic Thermal Center for High Precision Applications", euspen 11th Int. Conf., 2011
(euspen.eu ICE11326). Access: full (4 pp.).
- Displacement from sensors: `p = C T_s`, `C = S^T P Phi_mn Phi_kn^+` (Eqs. 1-8), with `Phi` the temperature modes at
  sensors (k) and mesh nodes (m). Sensor positions minimise `cond(Phi^T Phi)`.

**vandersanden-2013.** van der Sanden, Philips, "FEM model based POD reduction to obtain optimal sensor locations for
thermo-elastic error compensation", euspen 13th Int. Conf., 2013 (ICE13317). Access: full.
- Ranks modes by singular value times displacement sensitivity; sensors by condition number, which
  bounds noise amplification (one candidate per rank of the nodes, the best row is taken; not greedy). Residual below 8 % (X) and 1 % (Y), **in simulation only**.

**liu-h-2022.** H. Liu, E. Miao, J. Wang, L. Zhang, S. Zhao, "Temperature-Sensitive Point Selection and Thermal Error Model
Adaptive Update Method of CNC Machine Tools", *Machines* 10(6):427, 2022. DOI 10.3390/machines10060427. Open. Access: partial.
- 20 batches, 10 sensors. The "best" sensors change between batches. Prediction error (Table 3): clustering with least squares
  28.7 um, stable sensors with ridge regression 8.65 um. Neural network 16.4-21.9 um.

**wei-2023.** X. Wei, H. Ye, J. Zhou, S. Pan, M. Qian, "A Regularized Regression Thermal Error Modeling Method for CNC
Machine Tools under Different Ambient Temperatures and Spindle Speeds", *Sensors* 23(10):4916, 2023.
DOI 10.3390/s23104916. Open. Access: partial. The strongest evidence on robustness: 46 batches over a year.
- Fit error falls from 4.02 um (2 sensors) to 1.85 um (9-10 sensors) while coefficients change sign (Table 4).
- Training batches spread over operating conditions: 2.82 um; random batches: 4.43 um (Table 5).
- Regularised linear 2.82, LSTM 3.47, ARX 4.55, Gaussian process 2.88 um (Table 7).

**mayr-2012.** Mayr et al. (13 authors), "Thermal issues in machine tools", *CIRP Annals* 61(2):771-791, 2012. DOI 10.1016/j.cirp.2012.05.008.
Access: abstract. The standard review; states that finite elements are state of the art and NC compensation is widespread.

---

## 2. Closed-form cases for tests

All values derived here (`cases.py`). Use a relative tolerance of 1e-6 for exact cases.

**T1. Series and parallel conduction.** `R = L/(kA)`, `R_c = 1/(h_c A)`. Assumes 1-D flow, constant k.
Two bars k = 167 W/mK, L = 0.1 m, A = 4e-4 m2, joint h_c = 3000 W/m2K.
Bar 1.49701 K/W, joint 0.83333, total 3.82735 K/W. Q = 2 W gives 7.65469 K. In parallel with 0.05 W/K: 3.21257 K/W.

**T2. Fin with adiabatic tip.** `m = sqrt(hP/(kA))`, `Q = sqrt(hPkA) theta_b tanh(mL)`, tip `theta_b/cosh(mL)`.
Section 20 x 3 mm, L = 0.1 m, k = 167, h = 10 W/m2K, theta_b = 10 K.
m = 6.775558 1/m, mL = 0.677556, tip ratio 0.807456, Q = 0.400509 W, efficiency 0.870671.
Error of a network with n equal elements: n = 1, 2, 4, 8, 16, 32: -6.59, -1.75, -0.446, -0.112, -0.028, -0.0070 %
(second order). An isothermal part would lose 0.46 W (+15 %).

**T3. Lumped warm-up.** `dT(t) = P R (1 - exp(-t/(RC)))`. Assumes Bi << 1, constant R.
C = 81 J/K (0.09 kg x 900 J/kgK), R = 10 K/W, P = 2.5 W: tau = 810 s, final 25 K, 13.0810 K at 600 s, 95 % after 40.44 min.

**T4. Two nodes, heat in node 1.** `C1 T1' = P - G12 (T1 - T2)`, `C2 T2' = G12 (T1 - T2) - G2 T2`.
C1 = 20, C2 = 80 J/K, G12 = 0.25, G2 = 0.10 W/K, P = 2.5 W. Final 35 K and 25 K. Time constants 1017.07 s and 62.926 s.
`th1 = 35 - 28.923794 exp(l1 t) - 6.076206 exp(l2 t)`, `th2 = 25 - 26.648736 exp(l1 t) + 1.648736 exp(l2 t)`,
`l1 = -9.832122e-4`, `l2 = -1.5891788e-2` 1/s.

| t, s | th1, K | th2, K |
|---|---|---|
| 60 | 5.391455 | 0.513275 |
| 300 | 13.412883 | 5.172470 |
| 900 | 23.061435 | 14.000491 |
| 3600 | 34.160459 | 24.226494 |

Checked with 40 digits from the characteristic polynomial. Forward Euler is unstable above 125.9 s.

**T5. Camera box with convection and radiation (non-linear).** `P = A [h_c(dT) dT + eps sigma (T^4 - Ta^4)]`, h_c from Churchill-Chu
Eq. 8.13a with H = 29 mm on all faces (an approximation: horizontal faces and the mount are treated as vertical plates).
Box 60.3 x 29 x 29 mm, A = 8.6768e-3 m2, Ta = 296.15 K, air by ussa-1976.

| P, W | eps | dT, K | h_c | h_r, W/m2K | dT/P, K/W |
|---|---|---|---|---|---|
| 1 | 0.9 | 9.716 | | | 9.72 |
| 2.5 | 0.9 | 21.475 | 7.510 | 5.907 | 8.59 |
| 4 | 0.9 | 31.959 | | | 7.99 |
| 2.5 | 0.05 | 33.392 | 8.280 | 0.348 | 13.36 |

The resistance falls with power, and bare metal instead of paint adds 55 %. Compare within 1 %, since it depends on
air property formulas. Our correlation code gives 4.228 against 4.22 W/m2K in the textbook's Example 8.1 (p. 421).

**T6. Radiation linearisation.** `h_r = 4 eps sigma Tm^3` with Tm the mean of the two temperatures: error -0.007, -0.107, -0.40 % at
dT = 5, 20, 40 K. With the ambient temperature instead of the mean: -2.5, -9.6, -18.1 %.

**T7. Layered board.** `k_in = sum(k_i t_i)/t`, `k_through = t/sum(t_i/k_i)`. 1.6 mm board, 70 um copper in total (390), FR-4 (0.25 W/mK): 17.30
and 0.261 W/mK. *Electronics Cooling* (May 1998, "Conduction heat transfer in a printed circuit board") gives 17.4 and 0.26.

**T8. Published camera model.** zhou-network-2020 Eq. 3 with Table 1: steady rises 13.506, 6.897, 0.862 K (case, mount end, lens end);
board 18.268 K. Compare with the measured plateaus in section 1.1; allow 0.6 K.

---

## 3. Input data

### 3.1 Materials near 20 C

k in W/mK, cp in J/kgK, CTE in ppm/K, E in GPa. L = lienhard-2024 Tables A.1/A.2; N = nist-materials at 293 K (fit error in
brackets); S = swyt-1994 Table 1 (range over handbooks) unless noted. A dash means no source read.

| Material | rho, kg/m3 | k | cp | CTE | E | Spread to assume (judgement) |
|---|---|---|---|---|---|---|
| Al 6061-T6 | 2700 L | 167 L; 154 N (0.5 %) | 896 L; 943 N (5 %) | 22.6 N (4 %); 22.0-23.4 S | 70.4 N; 71.5 datta-1982 | k 8 %, CTE 5 % |
| Al 7075-T6 | 2800 L | 130 L | 841 L | - | - | k 10 % |
| Al, alloy unknown | 2700-2800 L | 130-237 L | 841-905 L | 22.4-25 S | - | k 30 %, CTE 6 % |
| Carbon steel | 7830 L | 54-64 L | 434-465 L | 10.7-15.2 S | - | CTE 10 %; unknown grade 35 % |
| Stainless 304 | 8000 L | 13.8 L; 15.1 N (2 %) | 400 L; 471 N (5 %) | 15.4 N (5 %); 10.6-17.8 S | 199.5 N; 199.6 ledbetter-1980 | k 10 %, cp 15 %, CTE 8 % |
| Invar 36 | 8030 hale-1999 | 13.8 N (2 %); 11 hale-1999 | 460 hale-1999 | 0.13-2.0 S; 0.94 N; 1.56 rae-2024 | 151.9 N | **CTE 0-2, may be negative** |
| Ti-6Al-4V | 4430 L | 7.1 L; 7.36 N (2 %) | 580 L | 7.71 N (1.5 %) | 111-117 rehmer-2023 | 5 % |
| FR-4 / G-10 | 1800 L | through 0.25-0.60; in plane 0.85 N | 977 N; about 1600 L | warp 11.8, through 42.7 N (1.5 %) | - | **k 2x, cp 1.6x** |
| N-BK7 | 2510 | 1.114 | 858 | 7.1 (-30/70 C) | 82 | data sheet; CTE of glasses 4-16 |
| Silicon | 2330 L | 153 L | 705 L | 2.6-5 S (2.6 +-5 % for reference data) | 130-188 by direction, folkner-2024 | small; E and nu by direction |
| Epoxy, cast | 1200 L | 0.22 L | - | 45-65 (secondary) | - | CTE 30 % |
| Polycarbonate | 1200 L | 0.29 L | 1250 L | 59.4 rae-2024 | - | CTE 10 %; glass-filled about 21 (secondary) |
| ABS | 1060 L | 0.14-0.31 L | - | 72-108 (secondary) | - | CTE 25 % |
| PEEK | - | - | - | 45.4 rae-2024; 30 % fibre 15 (secondary) | - | filler decides |
| PMMA | 1180 L | 0.17 L | - | 74.3 rae-2024 | - | rises 35 % from 0 to 60 C |

- Two open sources differ by 8 % on k of 6061-T6, 18 % on cp of 304, and 60 % on cp of FR-4. The NIST laminate is G-10 CR.
- "Secondary" values come from search extracts of supplier tables; replace them before use in the library.
- FR-4 through-thickness: 0.25 (*Electronics Cooling* 1998), 0.29 (L), 0.30-0.79 depending on method
  (lechleiter-jannot), 0.60 normal (N, G-10 CR).
- E of carbon steel and glass-filled plastics needs a source.

### 3.2 Boundary values

| Quantity | Range | Source |
|---|---|---|
| h, free convection, 0.3 m wall, dT 30 K | 4.2 W/m2K | lienhard-2024 Table 1.1 |
| h, free convection, vertical plate 30 mm, dT 5-30 K | 5.4-8.0 W/m2K | derived here, Eq. 8.13a |
| h, same, 100 mm / 300 mm | 3.7-5.7 / 2.8-4.2 W/m2K | derived here |
| h, radiation, black, 20-60 C surfaces | 6.0-7.2 W/m2K, times emissivity | derived here |
| Air gap 2 / 5 / 10 mm (dT 20 K) | 13.3 / 5.3 / 2.7 W/m2K, conduction only | derived here (Ra 14 / 217 / 1737) |
| Contact, Al-Al, 1-10 atm, in air | 2200-12 000 W/m2K | lienhard-2024 Table 2.1 |
| Contact, steel-steel, in air | 2000-3700 W/m2K | same |
| Contact, Al-Al, low pressure, vacuum | 100-400 W/m2K | same |
| Bolted plate, local, vacuum | 0.6 (centre) to 2560 (at screw) W/m2K | hakkak-2007 Tables 1-2 |
| One small bolt, 1.1 N m, nickel-plated Al, vacuum | about 1 W/K | hasselstrom-2012 p. 53 |
| Gain from a filled pad | 1.5-5x large plates; 15-38x small vacuum joints | hakkak-2007; hasselstrom-2012 Table 4.1 (ratios partly derived here) |
| Camera power, small GigE | 2.0-3.0 W; PoE adds 0.5-0.6 W | basler-aca1300, lucid-heat |
| Case to ambient, 29 mm camera, free | 8-13 K/W | T5; about 10 K/W Balluff (secondary) |
| Interior to ambient, no heat sink | about 14 K/W (42 K at 3 W) | lucid-heat (ratio derived here) |
| Sensor board above ambient | 19 K | adamczyk-2024 |
| Warm-up time | minutes to 2 h; 40 min | adamczyk-2024; yu-2019 |
| Room air drift | 0.03 K/min | zivid-warmup |

---

## 4. Synthesis

### 4.1 Approaches

| Approach | For | Against |
|---|---|---|
| Network from geometry (fan-2024) | fast, explains, works before hardware exists | needs joint and surface data; we found no published accuracy for uncontrolled cameras |
| Network fitted to a warm-up (zhou-network-2020) | 0.6 K for a camera under varying ambient | needs the hardware; parameters lump several effects |
| Finite elements, reduced (hernandez-becerro-2020, koevoets-2011) | gradients and displacement come out directly; convection can stay a parameter | needs a mesh and solver; same uncertain inputs |
| Compact component models (two-resistor, DELPHI) | standard for chips | steady state only; tied to the test environment |
| Regression of drift on temperatures (wei-2023, liu-h-2022) | no physics needed; works after broad training | does not extrapolate; needs a reference measurement |

### 4.2 When one lump, or a network, is not valid

1. **Biot number is not enough.** A 0.5 m long 20 x 20 mm aluminium bar has a tiny cross-section Biot number but
   `(mL)^2 = h P L^2/(kA) = 3.0` (derived here, h = 10): one node is wrong. Check `Bi < 0.1` across and `mL` along each part.
2. Low conductors: glass (Bi 0.09 for 10 mm radius), 3 mm plastic (0.15), a board along its plane (0.11) are at or
   over the limit (derived here). fan-2024 splits lenses radially for this reason.
3. Fast changes: a node is valid only for times longer than `L^2/(pi^2 alpha)`, 132 s for a 0.3 m aluminium bar.
4. Transverse gradients that bend a part. A network with one node per section cannot give bending, yet bending is
   often what moves the optical axis. Two nodes across the section, or finite elements, are required.
5. Spreading around bolts: heat crosses in a zone of about 7-10 mm radius (hasselstrom-2012), so a uniform `h_c`
   over the plate is a wrong picture even if the total is right.
6. Air flow that couples parts (plumes, fans, enclosures).

### 4.3 Contested or contradictory

- **Contact models.** Laboratory specimens agree with theory to 4-14 % (yovanovich-2005), and a bolted joint with measured
  clamping force to 12.7 % (mantelli-1998). Joints assembled by torque scatter widely, and models can be several hundred
  percent off (hasselstrom-2012). These do not conflict: the theory is good, its inputs (true pressure, flatness, finish) are unknown.
- **Is drift a function of temperature?** Compensation work assumes it. adamczyk-2024 measured up to 1.95 px at one and the same
  temperature. For screwed sensor boards the assumption fails; repeatability must be measured before compensating.
- **Error combination.** RSS is standard under the GUM with independent inputs; hale-1999 calls it optimistic for
  budgets. Thermal contributions share one ambient temperature and are correlated, so RSS over them is wrong (our argument).
- **More sensors or models of higher order.** Without regularisation, fit improves and prediction need not (liu-h-2022). With it, wei-2023 predicts best with all ten sensors (section 5.2).

### 4.4 Which input matters: an example (derived here, `gum_demo.py`)

Camera 2.5 W, 0.10 W/K to air, joint 0.5 W/K in series with a 0.15 W/K bracket. Rise 11.6 K. Assumed standard uncertainties:
power 10 %, air path 25 %, joint a factor 3, bracket 10 %. Contributions: joint 14 %, air path 12 %, power 10 %, bracket 4 %; linear
total 21 %. Joint from 0.05 to 20 W/K moves the rise from 18.2 to 10.0 K.
Monte Carlo 95 % interval: 8.1 to 19.6 K; linear propagation: 6.9 to 16.4 K. **Linear propagation misses the upper tail.**
Above roughly ten times the neighbouring conductance the joint no longer matters: a design advice the tool can give.

### 4.5 Recommendations for thermo-vision

1. Nodes with fins: generate elements along each part from `mL` and check convergence by doubling; warn on Biot > 0.1.
2. Integrate with an L-stable implicit method (TR-BDF2). Avoid plain Crank-Nicolson after steps in power. For a linear network, the matrix exponential is exact and a good cross-check.
3. Compute convection from Churchill-Chu and radiation at the mean temperature, iterate; do not offer one constant `h` as
   default. Treat gaps under about 10 mm as conduction. Require an emissivity: it changes the camera rise by 55 % (T5).
4. Enter joints as total conductance (W/K per bolt or joint) with a log-scale interval, default factor 3 each way (our
   judgement). Offer the contact formula only for flat joints with known pressure. Never give one number without a range.
5. Camera model: at least board, case, mount and lens, fitted to a warm-up record where one exists; zhou-network-2020 as the first
   validation case.
6. Material records carry source, temperature range and spread. For Invar, laminates and filled plastics force the user to choose.
7. Uncertainty: linear propagation with correlated inputs for speed, Monte Carlo as reference, and the JCGM 101 section 8 test
   to decide. Rank inputs with variance-based indices, not one factor at a time. Show sum and RSS together.
8. Compensation: sensor positions from the model, weighted by displacement sensitivity and limited by condition
   number; ridge-type regularisation; validation on conditions not used in training.
9. Report an uncompensable floor from non-repeatability, entered by the user or measured, never silently zero.

### 4.6 What limits compensation from few sensors

- **Unobserved modes.** k sensors determine at most k temperature modes. A mode with large displacement and small signal at the
  sensors is lost; hence the weighting by displacement in vandersanden-2013.
- **Collinear sensors.** For two sensors with correlation 0.99 the standard error of coefficients grows 7.1 times, at 0.999
  22 times (`1/sqrt(1 - rho^2)`, derived here). wei-2023 shows it as sign changes.
- **Noise amplification**, bounded by the condition number.
- **Loads absent from training**: sun, a new fan, another mounting surface (our inference; wei-2023 shows the effect for operating conditions).
- **Dynamics**: temperature at a sensor and displacement have different time constants; static regression lags.
- **Hysteresis**: no temperature sensor sees slip.

---

## 5. Worth having, not read

| Work | Why | Reason |
|---|---|---|
| Mayr et al. 2012, 10.1016/j.cirp.2012.05.008 | main review of thermal errors in machine tools | repository copy access-restricted; abstract only |
| Cooper, Mikic, Yovanovich 1969, 10.1016/0017-9310(69)90011-8 | original contact model | paywall; formula via hasselstrom-2012, yovanovich-2005 |
| Churchill, Chu 1975, 10.1016/0017-9310(75)90243-4 | original correlation and its scatter | paywall; formula via lienhard-2024 |
| Mantelli, Yovanovich 1998, pp. 1256-1264 | derivation of the bolted-joint formula | scan without text; two pages read |
| Handel 2009, 10.2197/ipsjtcva.1.12; 2008, 10.1117/12.766442 | camera warm-up drift against sensor temperature | site connection failed; paywall |
| Lasance 2008, 10.1080/01457630701673188 | review of compact models and their accuracy | paywall |
| Hernandez-Becerro et al. 2021 | reduction with convection as a parameter | download failed; abstract only |
| Hollands, Raithby, Konicek 1975, 10.1016/0017-9310(75)90179-9 | enclosures heated from below | paywall |
| Fontenot, Whitehurst 1968, NTRS 19680024042 | bolted-joint data in air and vacuum | NTRS timed out |
| Mares, Horejs, Havlik 2020, 10.1016/j.precisioneng.2020.06.010 | transfer functions against regression | site not reachable |
| Mares, Horejs, Fiala 2019, 10.17973/MMSJ.2019_11_2019065 | validity outside the calibration range | found only through search |
| Koevoets et al. 2007, 10.1109/THERMINIC.2007.4451779 | sensor placement, longer version | paywall |
| Sobol 2001, 10.1016/S0378-4754(00)00270-6; Saltelli et al. 2010, 10.1016/j.cpc.2009.09.018 | formulas for the indices | paywall |
| Azar, Graebner 1996, 10.1109/STHERM.1996.545107; Graebner, Azar 1997, 10.1115/1.2824111 | measured k of boards in both directions | paywall |
| Hopcroft, Nix, Kenny 2010, 10.1109/JMEMS.2009.2039697 | E of silicon by direction | paywall |
| Slocum, *Precision Machine Design*; Donaldson 1980 | origin of error budgets | book; known through hale-1999 |
| JEDEC JESD15-3, JESD15-4 | definition of the compact models | registration; known through rohm-2020 |
