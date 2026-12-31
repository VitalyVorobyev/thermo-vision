# Structural-thermal-optical performance (STOP) and optomechanics: research notes

Access levels: full = whole text read; partial = the named sections read in the text; abstract; secondary = known only through another source; not read = existence and bibliographic data verified (Crossref/OpenAlex), content not seen.
"Derived here" marks results that come from these notes, not from a publication. Numeric examples were computed with scripts in `checks/calc.py` and `checks/fem.py`.

---

## 1. Works

### 1.1 Influence matrices and STOP workflows

**delicata-2019** — M. Delicata, *The comparison of numerical methods for the calculation of thermo-elastic deformations of satellite structures*, MSc thesis, Politecnico di Torino (internship at Thales Alenia Space France), academic year 2018-2019. https://webthesis.biblio.polito.it/11576/ (no DOI). Access: partial (Summary, Ch. 1.1-1.2, 2.2, 3.1, 3.2.3, 4). Industrial thesis, not peer reviewed.
- The closest published statement of thermo-vision's design. Raise each thermal zone by 1 degC in turn, run one linear static FEM per zone, assemble the columns (Sec. 3.1). `[Q] = [IM][TM]`, `q_ik = sum_j gamma_ij Theta_jk` (Eq. 3.1). IM is n outputs (translations and rotations of recovery nodes) by m zones; TM is m zones by p time instants.
- Stated uses: many transient temperature vectors for one set of FEM solves, and ranking of zones by contribution (Ch. 3 intro).
- **Warning 1, thermal model coarseness.** Replacing the fine thermal model (TMM-A) by a coarse one (TMM-B) on the Euclid service module changed results by up to 70 um and more than 100 urad at some nodes, in most cases more than 20 um (Sec. 2.2.2, Ch. 4). Tuning the inverse-distance interpolation had negligible effect by comparison (Ch. 4). So thermal-node resolution matters more than the interpolation formula.
- **Warning 2, zone assignment.** Two ways of building the IM for the same IRIDIUM NEXT platform disagreed: on panel +z, 58% of translations differed by 50-200 um and 58% of rotations by 50-200 urad (Ch. 4); the largest Rx difference was 536 urad (Sec. 3.2.3). Neither was checked against experiment (Ch. 4).
- Modelling caution (Sec. 1.2): rigid elements (RBE2) without a CTE add non-physical constraint; bolts, inserts, washers and glue are a source of uncertainty; honeycomb panels as mid-plane plates can introduce important thermo-elastic errors.

**turella-2019** — A. Turella, V. Della Corte, R. Paolinetti, P. Palumbo, M. Amoroso, M. M. Castronuovo, R. Mugnuolo, "Structural-Thermal-Optical-Performance (STOP) analysis for the prediction of the line-of-sight stability of JANUS camera on board JUICE ESA mission", Proc. SPIE 11103, 111030E (2019). DOI 10.1117/12.2529279. Access: abstract.
- STOP for a *camera*: ESATAN-TMS temperatures -> NASTRAN -> ZEMAX. The line-of-sight change is tied to the dominant temperature gradients by a proportionality relation with an uncertainty, so it can be estimated during operation from installed temperature sensors. This is the runtime use of an influence matrix.
- No numbers available from the abstract.

**jiang-2024** — F. Jiang, L. Wang, H. Deng, L. Zhu, D. Kong, H. Guan, J. Liu, Z. Wang, "Thermal Deformation Analysis of a Star Camera to Ensure Its High Attitude Measurement Accuracy in Orbit", Remote Sensing 16(23), 4567 (2024), Technical Note. DOI 10.3390/rs16234567 (open access). Access: partial (read through an extraction tool; check numbers against the PDF before quoting).
- Star camera, Thermal Desktop -> MSC NASTRAN. Rigid tilt of a mounting surface is taken from a least-squares plane through its displaced nodes (Sec. 3, 4.3).
- Contributions: optics no more than 0.24 arcsec, mounting surface 0.31, support 0.31; root sum square 0.50 arcsec (Sec. 4.2-4.5). Thermal model against thermal-balance test: up to 1.80 degC difference (Sec. 5).
- Limitation: a plane fit yields two rotations and one translation, not six degrees of freedom. Attitude accuracy, not the deformation itself, was checked in orbit.

**herceg-2017** — M. Herceg, P. S. Jorgensen, J. L. Jorgensen, "Characterization and compensation of thermo-elastic instability of SWARM optical bench on micro Advanced Stellar Compass attitude observations", Acta Astronautica 137, 205-213 (2017). DOI 10.1016/j.actaastro.2017.04.018 (open PDF at orbit.dtu.dk). Access: full.
- **Best published measurement of a linear temperature-to-rotation law for several cameras on one bench.** Each camera angle: `alpha = a0 + a1 T1 + a2 (T2 - T1) + a3 (T3 - T1)` and the same for beta, gamma (Eqs. 8-10); T1 is the camera CCD temperature, T2 and T3 are bench temperatures. Fitted by SVD to orbital averages (Sec. 2).
- Coefficients for Swarm Alpha in Table 2, e.g. camera B beta: 2.40e-1 arcsec/degC on (T3 - T1); camera B gamma 2.08 arcsec/degC on (T3 - T1).
- Result: RMS of the inter-boresight angle A-B went from 3.6, 3.7, 6.4 to 2.1, 2.6, 2.6 arcsec for the three satellites (Table 3, Sec. 3.1).
- Two lessons. (a) A bench of silicon carbide-carbon fibre with exhaustive pre-launch analysis still showed a residual thermal signal, so in-service identification was needed (Sec. 1.2, 2.1). (b) In a heater test the model over-compensated one angle pair, because heat entered by another path than in the fitting data (Sec. 3.2). A law fitted to a few sensors is valid for the temperature shapes it was fitted on.

**hernandez-becerro-2020** — P. Hernandez-Becerro, D. Spescha, K. Wegener, "Model order reduction of thermo-mechanical models with parametric convective boundary conditions: focus on machine tools", Computational Mechanics 67(1), 167-184 (online 2020). DOI 10.1007/s00466-020-01926-x (open access). Access: partial (introduction, formulation, coupling section, conclusions).
- States and justifies the one-way coupling: temperature drives deformation, deformation work does not change temperature; holds for small strain rates (Formulation section, before Eq. 5).
- Quasi-static mechanics: `K x_mech = [K_th B_ext][x; u_ext]`, `y = C_mech x_mech` (Eqs. 17-18). Hence the influence matrix is `M = C K^-1 K_th` (derived here from their equations).
- **Key idea for thermo-vision:** the mechanical inputs are "the possible independent temperature distributions". In general that is every thermal degree of freedom, but if the thermal solution lives in a reduced basis V, only `F_th = K_th V` is needed (Eqs. 73-74), and the reduced model then matches the static response exactly for those distributions.
- Convection coefficients are kept as parameters through bilinearisation; reduced size `r_p = r(1 + n_me n_c)` (Eq. 72). Relative error below 0.01 in the frequency range of interest (Conclusions).

**naumann-2016** — A. Naumann, N. Lang, M. Partzsch, M. Beitelschmidt, P. Benner, A. Voigt, J. Wensch, "Computation of thermo-elastic deformations on machine tools a study of numerical methods", Production Engineering 10(3), 253-263 (2016). DOI 10.1007/s11740-016-0674-7. Access: partial (Sec. 2, 7, 8).
- Full coupled system (Eq. 1) and the argument for dropping inertia and the piezo-caloric term: thermal deformation is slow (Sec. 2).
- FEM and reduced model differ by less than 10% (Sec. 7). The authors say explicitly that agreement with a real machine is irrelevant to their question (Sec. 2), so this is verification only.

**garcia-perez-2024** — A. Garcia-Perez, A. Fernandez-Soler, G. Morgante, J. Perez-Alvarez, G. Alonso, L. Garcia-Moreno, A. Scippa, D. Gottini, R. Lilli, "Temperature mapping methods for thermoelastic analyses of the ARIEL spacecraft payload module", Acta Astronautica 223, 77-97 (2024). DOI 10.1016/j.actaastro.2024.07.009. Access: abstract (both open repositories returned a bot check).
- Compares two ways to transfer temperatures from a thermal to a structural model; one runs an extra conduction solve on the structural mesh. Compares temperatures, stresses, forces, displacements.

**hwo-2026** — A. Liu, M. Levine, et al., *Early Architecture Concepts for the Habitable Worlds Observatory -- System Design, Modeling, and Analysis*, arXiv:2602.11046 (2026). Access: partial (Sec. 3.2, 4.3.1). Full author list on arXiv.
- Current NASA practice (Sec. 4.3.1): map thermal predictions onto structural nodes; fill unmapped nodes by a conduction-only solve on the structural mesh; one linear static solution per thermal state; pass displacements either to a *linear optical model* or, through SigFit, to CODE V ray tracing.
- The linear optical model holds rigid-body motion sensitivities of every optic plus figure sensitivities (Sec. 3.2.1). NASA runs the linear and ray-traced routes in parallel: linear for trade studies, ray tracing for detail.

**johnston-cofie-2011** — J. Johnston, E. Cofie, "Cryogenic thermal distortion model validation for the JWST ISIM structure", Proc. SPIE 8150, 81500A (2011). DOI 10.1117/12.893942. Access: secondary (search summary only; NTRS did not respond).
- Reported there: predictions multiplied by a modelling uncertainty factor of 1.6 had to bound the measured motion. **Confirm in the paper before citing.** If right, it is a useful indication that even a flight-grade model needs about 60% margin.

### 1.2 Software and textbooks

**doyle-2002** — K. B. Doyle, V. L. Genberg, G. J. Michels, *Integrated Optomechanical Analysis*, SPIE Press (2002). DOI 10.1117/3.460595, ISBN 9780819478658. Access: not read. The standard text for this topic; a later edition exists but was not verified here.

**genberg-1984** — V. L. Genberg, "Optical Surface Evaluation", Proc. SPIE 0450, 81-87 (1984). DOI 10.1117/12.939270. Access: abstract. NASTRAN post-processor that fits Zernike polynomials to a deformed surface by least squares, because raw nodal displacements are hard to interpret.

**doyle-2005** — K. B. Doyle, V. L. Genberg, G. J. Michels, G. R. Bisson, "Optical modeling of finite element surface displacements using commercial software", Proc. SPIE 5867, 58670I (2005). DOI 10.1117/12.615336. Access: abstract. Compares Zernike, interferogram and grid representations of rigid-body and elastic surface errors.

**SigFit** (Sigmadyne, commercial). Vendor pages read: line-of-sight error is computed "by linearly superimposing the sensitivities" of the rigid-body motions of all optical surfaces and the image plane (sigmadyne.com, line-of-sight page). The public pages do not state how nodes are weighted in the rigid-body fit.

**yoder-vukobratovich-2015** — P. Yoder, D. Vukobratovich, *Opto-Mechanical Systems Design*, 4th ed., CRC Press (2015). Vol. 1 DOI 10.1201/b18147, ISBN 9781482257700; Vol. 2 DOI 10.1201/b18136, ISBN 9781482257724. Access: not read.

**appel-wijker-2021** — S. Appel, J. Wijker, *Simulation of Thermoelastic Behaviour of Spacecraft Structures*, Springer Aerospace Technology (2022, online 2021), DOI 10.1007/978-3-030-78999-2, ISBN 9783030789985. Ch. 8 "Prescribed Average Temperature Method", pp. 195-223, DOI 10.1007/978-3-030-78999-2_8. Access: not read. By the developers of the PAT method (temperature of a lumped node imposed as the *average* over its patch, conduction solve for the rest).

**Open-source STOP.** No open end-to-end tool was found. STOP-utils (BSD-3, github.com/arielmission-space/STOP-utils) analyses wavefront maps only. ESO SENSITIZER (GPLv3, Matlab/Mathematica with Zemax) was seen only in a search summary. HabEx (arXiv:2001.06683) used open Python workflow software around commercial solvers.

### 1.3 Rigid motion from displacement fields

**kabsch-1976** — W. Kabsch, "A solution for the best rotation to relate two sets of vectors", Acta Cryst. A 32(5), 922-923 (1976). DOI 10.1107/S0567739476001873. Access: not read.

**arun-1987** — K. S. Arun, T. S. Huang, S. D. Blostein, "Least-Squares Fitting of Two 3-D Point Sets", IEEE TPAMI 9(5), 698-700 (1987). DOI 10.1109/TPAMI.1987.4767965. Access: secondary (through umeyama-1991).

**horn-1987** — B. K. P. Horn, "Closed-form solution of absolute orientation using unit quaternions", J. Opt. Soc. Am. A 4(4), 629-642 (1987). DOI 10.1364/JOSAA.4.000629. Access: partial (Appendix A2). Per-point weights enter the same solution: minimise `sum w_i |e_i|^2` with weighted centroids `r = sum w_i r_i / sum w_i` (App. A2). This is the citation for area weighting.

**umeyama-1991** — S. Umeyama, "Least-squares estimation of transformation parameters between two point patterns", IEEE TPAMI 13(4), 376-380 (1991). DOI 10.1109/34.88573. Access: full.
- `Sigma_xy = U D V^T`, `R = U S V^T`, `t = mu_y - c R mu_x`, `c = tr(DS)/sigma_x^2` (Eqs. 38-42). `S = diag(1,..,1,-1)` when det(Sigma_xy) < 0 (Eq. 39), or by the sign of det(U)det(V) when the rank is m-1 (Eq. 43).
- **Planar faces are the rank-deficient case.** A flat mounting face gives rank 2 in 3-D, so Eq. 43 applies, not Eq. 39. The rotation is still unique if the points are not collinear (Conclusion).
- The scale c separates mean expansion from the residual (use suggested here).

**eggert-1997** — D. W. Eggert, A. Lorusso, R. B. Fisher, "Estimating 3-D rigid body transformations: a comparison of four major algorithms", Machine Vision and Applications 9(5-6), 272-290 (1997). DOI 10.1007/s001380050048. Access: not read.

**klimchik-2013** — A. Klimchik, A. Pashkevich, D. Chablat, "CAD-based approach for identification of elasto-static parameters of robotic manipulators", Finite Elements in Analysis and Design 75, 19-30 (2013). DOI 10.1016/j.finel.2013.06.008; preprint arXiv:1311.6685. Access: partial (preprint Sec. 3-6; equation and table numbers are the preprint's).
- **The most directly relevant paper for face reduction:** fits a rigid transform to the FEM displacement field of a face, one unit load per compliance column (Eqs. 2-4).
- Linear fit about the centroid: `p = mean(dp_i)`, `dphi = (sum P_i^T P_i)^-1 sum P_i^T dp_i`, P_i the skew matrix of the centred position (Eq. 18).
- Uncertainty under independent identical noise: `cov(p) = sigma^2/n I`, `cov(dphi) = sigma^2 (sum P_i^T P_i)^-1` (Eq. 23); sigma^2 from residuals divided by (3n - 6) (Eq. 24).
- The linear fit is as accurate as SVD and more robust to round-off. Rotation error from linearisation stays below about 0.01 deg for angles below 1 deg (Sec. 5.2). Recommended angles 0.01-0.2 deg for about 0.2% accuracy (Sec. 5.4).
- Element order, cantilever 1000x10x10 mm: linear mesh best case 12% error in compliance at 1 mm elements, parabolic mesh 0.10% at 2 mm (Table 5).
- Limitation: residuals of a deformed face are systematic, not random. Eq. 23 then describes noise, not the ambiguity of the frame.

**shah-2016** — M. Shah, M. Franaszek, G. Cheok, "Propagation of Error from Registration Parameters to Transformed Data", J. Res. NIST 121, 196 (2016). DOI 10.6028/jres.121.009 (open). Access: partial (Sec. 1, 2.1, 4, 5).
- First-order covariance of a registration by implicit differentiation of the optimality condition (Eqs. 82-83), and its transfer to a transformed point: `Sigma_p = J Sigma J^T` (Eq. 12).
- Test for systematic bias: relative distances must be preserved between data sets (Eqs. 95-100). The authors caution against using the covariance when they are not. Thermal strain fails that test by construction.

**code-aster-rbe3** — EDF, code_aster documentation R3.03.08, *Expression of kinematic relationships of the RBE3 type* (gitlab.io mirror, machine translated). Access: partial (Sec. 3.1).
- RBE3 motion of the master: `d_M = sum B_i^T d_i`, `B_i = W_i S_i X`, `X = (S^T W S)^-1` (Eqs. 3.4-3.6). With W = I this is the least-squares rigid motion (Eqs. 3.7-3.8).
- So RBE3 averaging and the weighted small-rotation least-squares fit are the same operator, if the weights are the same and the rotation length factor L_c is 1.

### 1.4 Joints, hysteresis, repeatability

**adamczyk-2024** — M. Adamczyk, K. Nimura, "Optomechanical industrial-level camera modifications for repeatable thermal image drift", Opto-Electronics Review, article 150185 (2024); Crossref lists no volume, take it from the publisher page. DOI 10.24425/opelre.2024.150185 (open access). Access: full (text; figures not seen).
- **The strongest published evidence against a purely linear model of an industrial camera.** The sensor board is usually fixed to the C-mount block with about four small screws, which over-constrains it. When thermal force exceeds bolt friction the board slips, unpredictably, and need not return (Sec. 3, Fig. 8).
- Experiment (IDS UI-5282SE, 25 mm lens): chamber returned to 24 degC five times. Spread of marker position *at the same temperature* was 1.95 px horizontal and 0.84 px vertical, against a maximum total drift of 2.72 px and 1.55 px (Figs. 11-12). **About 72% (horizontal) and 54% (vertical) of the drift range is not a function of temperature** (ratios computed here).
- With the board on flexures and an invar block: spread 0.81 px and 0.99 px (Fig. 20). Horizontal improves, vertical does not. After a cubic polynomial compensation, the standard deviation of central shifts falls by a factor 3.99 and the absolute range by 2.53 (Conclusions).
- Repeated warm-up (as opposed to ambient cycling) was repeatable in both designs (Sec. 5).
- Limitation: one camera model; material and constraint were changed together; slip is inferred, not observed.

**eliot-2010** — F. Eliot, C. Thizy, A. Shannon, Y. Stockman, D. Logut, "Thermo-elastic distortion measurements by holographic interferometry and correlation with finite element models for SiC connections/junctions on spacecraft", International Astronautical Congress, paper IAC-10-C2.2.6, Prague (2010). https://orbi.uliege.be/handle/2268/136037 (no DOI). Access: partial (abstract, Sec. V-VIII).
- Measured glued and bolted samples (SiC/SiC, SiC/TA6V), -20 K to +15 K, 20 nm to 20 um range. With correct interface modelling, FEM agrees with measurement to better than 10% or within test tolerance (Sec. VIII).
- **Interface assumptions change the answer.** For the SiC/SiC bolted sample, merged washer/disc overestimated the out-of-plane displacement and perfect sliding matched; the washers turned out to be lubricated (friction about 0.1) (Sec. V, VIII).
- Guidelines (Sec. VII): at least two hex/penta elements through a part's thickness; one element through the glue; temperature-dependent glue modulus, CTE and Poisson ratio; washers in 3-D; bolts as beams so preload follows temperature; RBE3 under the bolt head.

**eliot-2012** — F. Eliot, C. Thizy, D. Ballhause, G. Laduree, D. Logut, "3D thermo-elastic distortion measurements on OSIRIS SiC hardware by holographic interferometry and correlation with finite element models" (about 2012). https://orbi.uliege.be/handle/2268/136040. Access: partial (abstract, results, conclusions). Venue and year not verified; a related journal-indexed paper is Thizy et al., Proc. SPIE 8788, 878807 (2013), DOI 10.1117/12.2020542.
- Same guidelines on a flight-representative instrument: overall average difference 0.26-0.31 um in plane and 0.33 um out of plane over five load cases, about the measurement uncertainty (0.23 and 0.40 um) (Conclusions). Mean displacements were about 0.6-3 um (Table 1). Temperature-field quality named as a remaining uncertainty.

Dimensional stability, not read: S. F. Jacobs, "Variable invariables: dimensional instability with time and temperature", Proc. SPIE 10265, 102650I (1992), 10.1117/12.61115; S. F. Jacobs, S. C. Johnston, D. E. Schwab, "Dimensional instability of Invars", Applied Optics 23(20), 3500 (1984), 10.1364/AO.23.3500_1; R. Edeson, G. S. Aglietti, A. R. L. Tatnall, "Conventional stable structures for space optics: The state of the art", Acta Astronautica 66, 13-32 (2010), 10.1016/j.actaastro.2009.06.015; M. D. Ingham et al., "Experimental Characterization of Thermal Creak Response of Deployable Space Structures", J. Spacecraft and Rockets 37(3), 342-349 (2000), 10.2514/2.3584.
Kinematic couplings, not read: L. C. Hale, A. H. Slocum, Precision Engineering 25(2), 114-127 (2001), 10.1016/S0141-6359(00)00066-0; A. Slocum, Int. J. Machine Tools and Manufacture 50(4), 310-327 (2010), 10.1016/j.ijmachtools.2009.10.006.

### 1.5 Closed forms, boards, sensor packages

**timoshenko-1925** — S. Timoshenko, "Analysis of Bi-Metal Thermostats", J. Opt. Soc. Am. 11(3), 233-255 (1925). DOI 10.1364/JOSA.11.000233. Access: secondary (Blonder, arXiv:1702.03243, Eqs. 3-6 restates the result). Formula verified here independently, see 2.4.

**frater-2012** — E. Frater, "Athermal bond thickness for axisymmetric optical elements" (tutorial, University of Arizona, 2012), wp.optics.arizona.edu/optomech. Access: full, but equations were images and did not extract; they were re-derived and matched to the printed results. Student tutorial. It cites Bayar, van Bezooijen and Monti. A peer source on the same topic is Doyle, Michels, Genberg, "Athermal design of nearly incompressible bonds", Proc. SPIE 4771, 296 (2002), 10.1117/12.482171 (not read).

**liu-2025** — N. Liu, S. Seyedmohammadi, H. Yun, M. Tsai, "Advanced Modeling of Cure Shrinkage and Viscoelasticity for Warpage Prediction on Image Sensor Packaging", IMAPSource Proceedings 2025 (IMAPS 2025 Symposium). DOI 10.4071/001c.147119. Access: partial (Sec. I-III). Vendor paper (Henkel, an encapsulant supplier).
- Including cure shrinkage reduced room-temperature warpage error from 42% to 16% (Sec. III). No measured warpage *against temperature* is given.
- **Polymer properties change strongly inside a camera's operating range** (Table 1): encapsulant E = 23.7 GPa at -65 degC, 19.6 GPa at 25 degC, 63 MPa at 150 degC, Tg = 48 degC, CTE 14 then 44 ppm/K; die attach E = 1.54 GPa, 159 MPa, 13 MPa at the same temperatures, Tg = -15 degC, CTE 125 then 221 ppm/K. Die: 169 GPa, 2.62 ppm/K. Substrate: 27.3 GPa at 20 degC, 14.5 ppm/K in plane, 32.5 ppm/K out of plane.
- The encapsulant is viscoelastic and leaves residual stress after a thermal cycle; elastic models miss it (Sec. III).

**marsavina-2020** — L. Marsavina, A. Falk, O. Pop, "Analysis of Printed Circuit Boards strains using finite element analysis and digital image correlation", Frattura ed Integrita Strutturale 14(51), 541-551 (2020). DOI 10.3221/IGF-ESIS.51.41 (open). Access: partial (p. 545, Table 1).
- FR-4, measured by the authors | ANSYS library: CTE x, y 13.5 | 12.5, 14.0 ppm/K; CTE z 45 | 82 ppm/K; E x, y 16.9 | 20.4, 18.4 GPa; E z 7.4 | 15.0 GPa; G xy 7.6 | 9.2 GPa; nu xy 0.11 | 0.11 (Table 1).
- The same material name differs by a factor 1.8 in CTE z and 2.0 in E z. Board data needs an uncertainty.

**pandey-2023** — A. Pandey, D. Unruh, M. Kettelgerdes, B. Wunderle, G. Elger, "Evaluation of thermally-induced change in sharpness of automotive cameras by coupled thermo-mechanical and optical simulation", SPIE Future Sensing Technologies 2023. DOI 10.1117/12.2665475. Access: abstract, seen through a search summary. Production automotive lens, FEM plus optics, checked on ten heated samples: MTF changed by about 10% from room temperature to 85 degC.

### 1.6 Element choice and benchmarks

**schneider-2022** — T. Schneider, Y. Hu, X. Gao, J. Dumas, D. Zorin, D. Panozzo, "A Large-Scale Comparison of Tetrahedral and Hexahedral Elements for Solving Elliptic PDEs with the Finite Element Method", ACM Trans. Graphics 41(3) (2022). DOI 10.1145/3508372; arXiv:1903.09332. Access: partial (beam experiments, Sec. 4).
- Beam bending: linear tets are "significantly worse" than linear hexes; quadratic tets and quadratic hexes are similar; quadratic tets are better overall than linear hexes (Sec. 4). No thermal loads.

**cifuentes-1992** — A. O. Cifuentes, A. Kalbag, "A performance study of tetrahedral and hexahedral elements in 3-D finite element structural analysis", Finite Elements in Analysis and Design 12(3-4), 313-318 (1992). DOI 10.1016/0168-874X(92)90040-J. Access: abstract (search summary): quadratic tets and hexes equivalent in accuracy and CPU time.

**abaqus-gsa-4.1** — Abaqus 2016, *Getting Started*, Sec. 4.1. Access: partial (Tables 4-1, 4-2). Cantilever tip deflection normalised to theory: fully integrated linear hex 0.077 (one element through depth) and 0.563 (8 x 24 mesh); quadratic hex 0.994 and 1.000. Vendor documentation.

**nafems-le11** — NAFEMS, *The Standard NAFEMS Benchmarks*, TNSB Rev. 3 (October 1990), test LE11, solid cylinder/taper/sphere, temperature loading. Access: secondary (Abaqus Benchmarks Guide and Altair OptiStruct OS-V:0070).
- E = 210 GPa, nu = 0.3, alpha = 2.3e-4 /degC; T = sqrt(x^2 + y^2) + z; u_x = 0 on x = 0, u_y = 0 on y = 0, u_z = 0 on z = 0 and on face HIH'I'. Target sigma_zz = -105 MPa at A.
- Reference spread: Abaqus C3D20 -96.71 coarse, -103.26 fine; OptiStruct Tetra10 -91.97 coarse, -98.68 fine. A pass band of 1% is not reasonable on normal meshes.
- **The geometry is only in figures; coordinates were not obtained.** Get them from the NAFEMS report or an Abaqus input file. LE11 tests stress, which thermo-vision does not use; case 2.2 below tests displacement and is exact.

---

## 2. Closed-form cases usable as tests

Common data unless stated: aluminium alpha = 24e-6 /K (frater-2012 Table 1 lists 6061-T6 at 24), E = 70 GPa, nu = 0.33.

### 2.1 Free uniform expansion
`u = alpha dT (x - x0)`, no stress, for a homogeneous isotropic body with statically determinate support.
Example: 50 mm length, dT = 10 K: 12 um. A 20 x 20 mm face: rigid fit gives rotation 0, translation 0 about the centroid, and a non-rigid residual (1.95 um RMS on the test grid).
Checks: rotation is exactly zero; the residual is reported and is not a failure. Umeyama's scale returns 1 + alpha dT. Source: standard; follows from the thermal stress term in hernandez-becerro-2020 Eq. 7 with zero stress.

### 2.2 Linear gradient, free body: exact 3-D solution (derived here)
T = G z gives
`u = alpha G (x z, y z, (z^2 - x^2 - y^2)/2)`.
Check: e_xx = e_yy = e_zz = alpha G z, all shear strains vanish (e.g. g_xz = alpha G x - alpha G x = 0), so stress is zero and the field is exact for any shape. Curvature `kappa = alpha dT / h`, slope `kappa L`, sag `kappa L^2 / 2`.
Example: 2 K across h = 5 mm, L = 60 mm: kappa = 9.6e-6 /mm (radius 104 m), slope 576 urad, sag 17.3 um.
**The best single FEM test:** the displacement is a quadratic polynomial, so straight-sided quadratic elements must reproduce it to solver precision on any mesh. Linear tets must not. Computed here for a 100 x 10 x 5 mm bar, end-face rotation relative to exact:

| Element | Mesh | DOF | Ratio |
|---|---|---|---|
| Linear tet | 20x2x1 | 378 | 0.470 |
| Linear tet | 40x4x2 | 1845 | 0.699 |
| Linear tet | 40x4x4 | 3075 | 0.801 |
| Linear tet | 80x8x4 | 10935 | 0.884 |
| Quadratic tet | 4x1x1 | 243 | 1.0000 (max nodal error 1.4e-10 relative) |

A linear-tet field therefore *underestimates* camera rotation, by 12-53% in these meshes.

### 2.3 Loss of bending from lumped temperatures (derived here)
Through-thickness linear gradient dT, replaced by N equal layers each at its mean temperature. Curvature is `(12/h^3) * integral alpha T z dz`, which gives
`kappa_N / kappa = 1 - 1/N^2`.
Values: N = 1: 0; 2: 0.750; 3: 0.889; 4: 0.9375; 8: 0.984 (confirmed by direct summation).
Consequence: one thermal node through a plate gives **zero** bending; two nodes with piecewise-constant temperature lose 25%. Interpolating linearly between node values, or carrying a gradient as its own load, removes the loss.

### 2.4 Bimetal strip (Timoshenko 1925)
m = t1/t2, n = E1/E2, h = t1 + t2:
`kappa = 6 (a2 - a1) dT (1+m)^2 / ( h [ 3(1+m)^2 + (1 + m n)(m^2 + 1/(m n)) ] )`
Assumptions: beam theory, perfect bond, uniform temperature, constant properties. For a plate with equal biaxial curvature use E/(1 - nu) (derived here from biaxial plane stress; valid for small deflection).
Verified three ways to 1e-15 relative: this form, Blonder's Eqs. 3-5, and a two-layer laminate solve.
Examples: (a) equal E and thickness: kappa = 1.5 (a2-a1) dT / h. (b) steel/aluminium 1 + 1 mm (210/70 GPa, 12/24 ppm/K), 10 K: 8.31e-5 /mm, radius 12.0 m. (c) die 0.3 mm (169 GPa, nu 0.26, 2.62 ppm/K) on substrate 0.5 mm (27.3 GPa, nu 0.19, 14.5 ppm/K), materials from liu-2025, thicknesses assumed: 2.12e-5 /mm per K, i.e. 0.68 um sag at 8 mm radius per K, or 27 um for 40 K. This is an upper bound: a soft die attach decouples the layers.

### 2.5 Two parallel posts at different temperature (derived here)
Tilt = `alpha L dT / b`. L = 50 mm, spacing b = 40 mm, dT = 1 K: 30 urad.
If the plate cannot tilt (a guide, a stiff closed loop), the motion is the stiffness-weighted mean `sum k_i alpha_i L dT_i / sum k_i`, which a tree without stiffness cannot produce.

### 2.6 Kinematic mounts (derived here)
- Three radial V-grooves at 120 deg: each groove lets its ball move radially, so uniform relative expansion leaves the centre fixed with no rotation.
- Cone, groove, flat: the cone is the fixed point. A frame at offset d from the cone moves by `(alpha_part - alpha_base) dT d`. Example: d = 40 mm, 12 ppm/K difference, 10 K: 4.8 um. Same parts, same temperatures, different motion: the mount type belongs in the model.

### 2.7 Full constraint
All displacements blocked: `sigma = -E alpha dT / (1 - 2 nu)` (hernandez-becerro-2020 Eq. 7 with zero strain). Aluminium: 4.94 MPa/K; uniaxial blocking: 1.68 MPa/K.

### 2.8 Bolt slip threshold (derived here, illustrative)
Board held by screws on a block: slip starts when `E A |d alpha| dT > mu N`, so `dT_slip = mu N / (E A |d alpha|)`. Block rigid, board uniaxial, no hole clearance used.
Example: E = 16.9 GPa, 13.5 ppm/K (marsavina-2020), section 20 x 1.6 mm, aluminium 24 ppm/K; mu = 0.2 and N = 200 N assumed: **7 K**; with 1800 N (Falk et al. 2022, screw at 0.7 N m) 63 K. For low clamping forces within a normal warm-up, which is consistent with the slip explanation of adamczyk-2024. It assumes stiff clamps, so it is a lower estimate of dT.

### 2.9 Athermal bond thickness (re-derived here; formulas not legible in the source)
`h = r (a_c - a_o) / ( a_b - a_c + C [nu/(1-nu)] [a_b - (a_o + a_c)/2] )`, C = 0 Bayar, 1 modified van Bezooijen, 2 van Bezooijen.
Example (frater-2012: BK7 7.1, 6061 24 ppm/K, r = 12.7 mm): adhesive 2216 (102 ppm/K, nu 0.43): 2.75, 1.50, 1.03 mm for C = 0, 1, 2. RTV566 (200, 0.499): 1.22, 0.60, 0.40 mm. All six match the values printed in the tutorial. Not needed by the tool itself.

### 2.10 Rigid-fit uncertainty (klimchik-2013 Eq. 23)
Cube 10 mm, 1331 nodes, noise 5e-5 mm: translation 1.37e-6 mm, rotation 1.76e-5 deg. The paper prints 1.37e-6 mm and 1.8e-5 deg (Sec. 5.4).

### 2.11 Weights matter (derived here)
Face 20 x 20 mm bent symmetrically with kappa = 9.6e-6 /mm, element spacing 0.25 mm for x > 5 mm and 2.5 mm elsewhere. True rotation is zero.

| Weights | Spurious rotation | Translation at centre |
|---|---|---|
| Node count | 12.8 urad | -334 nm |
| Facet area (nodal shape-function weights fail for quadratic faces: zero or negative at corners) | 0.42 urad (midpoint quadrature error) | -317 nm |
| Exact | 0 | -320 nm |

Even with exact weights, the frame moves by the mean sag `kappa <r^2>/2` relative to the centre. "The" motion of a bent face depends on the chosen region and weights.

---

## 3. Synthesis

### 3.1 Approaches
| Approach | Good for | Weak point |
|---|---|---|
| Full STOP per thermal state (HWO, HabEx, JANUS) | Accuracy, figure errors | One FEM solve per state, commercial tools |
| Zone influence matrix (delicata-2019) | Many load histories, ranking contributors | Zone choice, no gradient inside a zone |
| Projection-based reduction (hernandez-becerro-2020) | Transients, varying convection, error bound | Needs the FEM matrices |
| Law fitted to measurements (herceg-2017, turella-2019) | Runtime compensation | Valid only for temperature shapes it has seen |

### 3.2 Is the influence matrix sound?
Yes, as a method. It is established practice, and follows exactly from `K u = K_th T` when three conditions hold: one-way coupling, constant properties, and fixed contact state. The first is argued for machine tools (hernandez-becerro-2020; naumann-2016) and by inference holds for cameras, which deform as slowly. The other two are where published evidence argues against it:
1. **Contact state.** adamczyk-2024: 54-72% of the drift range of an industrial camera under ambient cycling is not repeatable, attributed to slip of the bolted board. No linear map can represent this. eliot-2010: merged or sliding washers give materially different answers.
2. **Constant properties.** Polymers can cross Tg inside the operating range (encapsulant Tg 48 degC, die attach -15 degC); the die attach modulus falls tenfold from -65 to 25 degC, and the encapsulant modulus about 300-fold from 25 to 150 degC (liu-2025 Table 1). In a statically determinate chain modulus does not matter, only CTE. In a bonded or over-constrained loop it does.
3. **Load definition.** A column per "zone at +1 K" has no gradient inside a zone (2.3), and results are sensitive to thermal-model resolution and zone assignment by tens to hundreds of urad on satellite platforms (delicata-2019).

### 3.3 What thermo-vision should adopt
1. Define columns by **temperature basis fields**, not by zones: `M = C K^-1 K_th V`, with V the fields the thermal network can produce. Include through-thickness gradients as separate loads. A zone at +1 K is one possible basis field. If V consists of nodal interpolation fields they must sum to 1, so that together they reproduce uniform heating; gradient loads come in addition.
2. Build V from network node temperatures by a conduction solve on the structural mesh, as in HWO practice, rather than nearest-node assignment.
3. State the validity domain with each matrix: reference temperature, range, contact assumptions, preload. Refuse or warn outside it. For polymers use several matrices at several reference temperatures.
4. Add a **slip margin** per bolted interface (2.8) and a **hysteresis term** in the uncertainty budget. Report repeatable drift and non-repeatable drift separately.
5. Bound joints: solve with bonded and with sliding contact, and report the interval.
6. Reduce faces by the *area-weighted linear* least-squares fit (horn-1987 App. A2; klimchik-2013 Eq. 18), with exact element quadrature. Use Umeyama with Eq. 43 only for finite rotations. Report residual RMS, mean in-plane strain and curvature with every frame. Do not present Eq. 23 as the uncertainty when the residual is systematic.
7. Document the frame definition: face region, weights, evaluation point.
8. For image sensors, keep the sag as a separate output: it acts as field curvature, not as a pose change.
9. Accept only quadratic elements for bending-dominated imports; warn on linear tets (2.2; klimchik-2013 Table 5).
10. Self-check on every matrix: uniform dT on a one-material free body must give pure scaling with zero rotation. In a real assembly, the row sums must equal the uniform-heating solution.

### 3.4 When a tree or network model is not valid and FEM is needed
- Closed structural loops between lens and sensor or between cameras (housing in parallel with board, two screws and glue): force sharing needs stiffness.
- Over-constrained mounts, more than six constraints between two parts.
- Bonded dissimilar layers with comparable stiffness-thickness products (sensor package, bonded board): a bimetal element (2.4) is the minimum, FEM if the outline is not simple.
- Plates and boards with in-plane temperature variation or local heat sources: the temperature field is not linear in the coordinates, so in general the free body is no longer stress-free and 2.2 does not apply.
- Parts whose thickness carries fewer than two thermal nodes while bending matters (2.3).
- Mounting faces with a rigid-fit residual comparable to the displacement of interest.
The tree is valid for statically determinate chains with uniform or linear temperature in each part. There it is exact (2.1, 2.2), not approximate. The two tiers should agree on such cases to solver precision; this is the cross-check between them.

### 3.5 Contested or open
- **Repeatability.** Swarm shows a linear law working for years on a stable bench; Adamczyk shows an ordinary industrial camera failing within eight 3-hour temperature steps. Both can be right: the difference is the joints. Repeated warm-up in Adamczyk's own test was repeatable, so the thermal history matters.
- **Achievable accuracy.** Better than 10% on simple joint samples with known materials (eliot-2010) and about 0.3 um on an instrument (eliot-2012), against a reported factor 1.6 margin for JWST (secondary). For off-the-shelf cameras with unknown internals, no published value was found.
- **Interpolation.** Delicata finds the interpolation formula almost irrelevant; other authors devote papers to it. The common ground is that the resolution of the thermal model dominates.
- **Weights in the rigid fit.** No publication read here states a rule. RBE3 leaves weights to the user, Klimchik weights all nodes equally, Jiang does not say.

### 3.6 Gaps in the literature found
No open end-to-end STOP tool. No STOP study of a lidar. No measured image-sensor warpage against temperature in a paper (a search summary attributed about +20 um at -40 degC, +10 um at room temperature and 0 um at 60 degC to an unidentified patent example; not opened, do not cite). No published influence matrix for a machine-vision camera to validate against.

---

## 4. Worth having, not read
| Work | Why | Obstacle |
|---|---|---|
| doyle-2002 (or later edition) | Standard reference: rigid-body and Zernike fits, optical sensitivities | Book |
| appel-wijker-2021, Ch. 8 | PAT mapping equations | Book |
| yoder-vukobratovich-2015 | Mounts, bonds, hysteresis data | Book |
| garcia-perez-2024 | Quantified mapping comparison | Bot check at both repositories; open access at the publisher or by hand |
| turella-2019 | Camera LoS law and its uncertainty | Bot check |
| Blaurock et al. 2005, STOP sensitivity analysis for JWST, 10.1117/12.618697 | Chain-rule sensitivities through all three disciplines | Bot check (abstract via search summary) |
| johnston-cofie-2011 | Measured against predicted, factor 1.6 | NTRS timed out; retry |
| Gracey et al. 2016, JWST ISIM STOP, 10.1117/12.2233641 | Complete STOP with linear optical model | NTRS timed out; retry (20170003434) |
| NASA ICES 2026 mapping paper, NTRS 20260003928 | Mapping factors for Roman | NTRS timed out; retry |
| timoshenko-1925, kabsch-1976, arun-1987, eggert-1997 | Primary sources for formulas used | Paywall or access denied |
| jacobs-1992, jacobs-1984, edeson-2010, hale-slocum-2001 | Hysteresis, long-term stability, kinematic mounts | Paywall |
| Kim, thermal creak thesis, MIT, hdl 1721.1/50524 | Thermally driven joint slip, model and test | Human-verification page |
| pandey-2023 | Automotive camera, validated | Paywall |
| J. F. J. Veldhuijzen van Zanten et al., J. Mater. Sci.: Mater. Electron. 29(6), 4900-4914 (2018), 10.1007/s10854-017-8449-2 | Measured E (11-31 GPa) and CTE (10-28 ppm/K) of board layers, per search summary | Client challenge |
| NAFEMS TNSB Rev. 3 | LE11 geometry | Members' publication |
