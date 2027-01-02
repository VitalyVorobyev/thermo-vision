# Stiffness of joints

Read for a joint with a stiffness per area, normal `k_n` and tangential `k_t`, in N/m³ (Pa/m). Keys, access levels and "derived here" as in [`README.md`](README.md).
1 kN/mm³ = 1e12 N/m³; 1 GPa/µm = 1 MPa/nm = 1e15 N/m³. "Read from the plot" means by eye, about ±10 %. Numbers marked *script* come from `checks/joint_layer.py`.

## Findings

1. A dry metal face under clamping pressure has `k_t` of about 1e13 to 1e14 N/m³. That is **almost the same as bonded**: in the example of section 3.1 a joint of 1e13 N/m³ moves the end of the board by 0.2 µm,
   while bonded and free differ by 9.6 µm. So a range of stiffness over the whole touching face should not cover that difference. Estimated on that example, not on a housing.
2. What can cover it is **which part of the face is clamped, and whether it slips**. Away from the screw the pressure falls. Slip sets in at a relative motion of about 0.1 to 3 µm (`µ p/k_t` from section 1.1, and
   mulvihill-2013), inside the range of motions of interest (0.1 to 20 µm). A linear spring is right only below that.
3. In glued joints the stiffness matters: silicone at 1e9 to 1e10 N/m³ lies between bonded and free; stiff epoxy and UV acrylate at 1e12 to 1e13 N/m³ are close to bonded; a flexible epoxy moves from one to the other when it warms. Glue also expands itself, and a
   spring without thickness misses that (eliot-2010).
4. No published stiffness of an M2 to M5 screw joint was found, and none for a circuit board on metal.

## 1. Works

### 1.1 Metal on metal

**mulvihill-2013.** D. M. Mulvihill, H. Brunskill, M. E. Kartal, R. S. Dwyer-Joyce, D. Nowell, "A Comparison of Contact Stiffness Measurements Obtained by the Digital Image Correlation and Ultrasound
Techniques", *Experimental Mechanics* 53(7), 1245-1263 (2013). DOI 10.1007/s11340-013-9718-5. Access: full, as the submitted manuscript (White Rose 94621).
- Ti-6Al-4V, ground, Sq 2.3 µm, dry, 80 and 50 mm². At 70 MPa and no shear: `k_t` 35 to 45 (image correlation, 4 tests) and 42 to 224 kN/mm³ (ultrasound, 10 tests) (Table 3);
  `k_n` 56 to 101 (4 tests) and 140 to 448 kN/mm³ (10 tests) (Table 4).
- Ultrasound is stiffer by 2.7 (tangential) and 3.5 (normal): it sees elastic unloading at the interface, image correlation sees loading, with 0.10 to 0.15 mm of bulk metal (Sec. 6).
- Almost linear in pressure, no effect of the area. Ultrasound at 7 MPa: `k_t` about 30 to 90 kN/mm³ (Fig. 13, read from the plot).
- **The force bends over before slip**, with 2 to 3 µm of relative motion near slip; static friction 0.24 when new (Sec. 6, Fig. 7).
- Quoted there, not read: Kartal et al. 2011, 8 to 12 kN/mm³ and Proprentner 12 to 20 kN/mm³, tangential, same alloy and pressure, worn by fretting.

**taghizadeh-2021.** S. Taghizadeh, R. S. Dwyer-Joyce, "Linear and Nonlinear Normal Interface Stiffness in Dry Rough Surface Contact Measured Using Longitudinal Ultrasonic Waves", *Applied Sciences* 11(12),
5720 (2021). DOI 10.3390/app11125720 (open). Access: partial (Sec. 4, 5, Table 1, Fig. 8).
- **Aluminium 6082-T6 at the pressures of a housing.** Lapped, Ra 0.45 µm, dry, after 10 load cycles. `k_n` = 0.042 MPa/nm at 1 MPa and 0.075 MPa/nm at 5 MPa (Fig. 8b, read from the plot), that is 4.2e13 and
  7.5e13 N/m³. The faces approach by about 0.1 µm up to 5 MPa (Fig. 8c). Elastic unloading stiffness, normal direction only.

**starzynski-2014.** G. Starzynski, R. Buczkowski, "Ultrasonic Measurements of Contact Stiffness Between Rough Surfaces", *Journal of Tribology* 136(3), 034503 (2014). DOI 10.1115/1.4027132. Access: full.
- Steel S45 against a smooth head, 0 to 800 MPa. At 40 MPa, first loading, read from the plots: sandblasted Sa 0.83 µm `k_n` 0.6 and `k_t` 0.3 GPa/µm (Fig. 5); spark-eroded Sa 8.9 µm 0.16 and 0.05 GPa/µm (Fig. 7).
- **`k_t/k_n` = 0.33 to 0.6 below 100 MPa**, lowest for the roughest face (Fig. 8). Theories give 0.29 to 0.82 (Sec. 3). Ten times the roughness gives an eighth of the stiffness (Sec. 4).

**marshall-2006.** M. B. Marshall, R. Lewis, R. S. Dwyer-Joyce, "Characterisation of Contact Pressure Distribution in Bolted Joints", *Strain* 42(1), 31-43 (2006). DOI 10.1111/j.1475-1305.2006.00247.x. Access:
partial, author's version (Sec. 3, 4, Fig. 9, 10).
- Steel, normal, ultrasound: `p = m K` with m = 53.5 MPa/(GPa/µm) ground on ground and 62.3 turned on ground (Sec. 3.5, fit up to 400 MPa), so 1.9e14 N/m³ at 10 MPa if the line holds that low.
- Under an M12 bolt the pressure is highest around the hole and falls outward (Fig. 10).

**pennisi-2019.** C. Pennisi, "Experimental measurements to extract friction contact parameters for aero-engine applications", Master's thesis, Politecnico di Torino (2019), webthesis.biblio.polito.it/13360. Access: partial (Ch. 5).
- Steel 304, 87 N on 10 mm² (8.7 MPa), stick at 1 µm stroke: `k_t` rises from about 120 to between 250 and 600 N/µm in 50 minutes of cycling; the two sides of the loop differ by 2 (Fig. 37, read from the plot).
  Per area: 1.2e13 to 6e13 N/m³. With the same load on 40 mm² the stiffness is half of that on 10 mm² (Fig. 33); the author explains it by worn spots scattered over the larger face.

**fantetti-2019.** A. Fantetti et al., "The impact of fretting wear on structural dynamics: Experiment and Simulation", *Tribology International* 138, 111-124 (2019). DOI 10.1016/j.triboint.2019.05.023. Access: partial (Sec. 3).
- Steel 304, polished, 1 mm², 60 MPa: `k_t` 46 to 67 N/µm in the worn steady state (Table 1), that is 4.6e13 to 6.7e13 N/m³. Friction 0.11 when new, 0.9 when worn (Sec. 3.3.1).

**bureau-2003.** L. Bureau, C. Caroli, T. Baumberger, "Elasticity and onset of frictional dissipation at a non-sliding multi-contact interface", *Proc. R. Soc. Lond. A* 459(2039), 2787-2805 (2003).
DOI 10.1098/rspa.2003.1146. Access: partial, as arXiv:cond-mat/0210314 (Sec. 3, 4, Appendix).
- Shear stiffness of a rough contact is `W/λ`, load over an elastic length of the order of the roughness; measured 0.26 µm for PMMA with Rq 1.3 µm (Sec. 3). It stiffens slowly with time at rest (Fig. 7).
- **A law with slip and only two numbers**: `F = µW (1 − exp(−x/(µλ)))` (Eq. A 10). Its initial slope is `W/λ`, its limit is `µW`. It fits the elastic part, not the energy loss.

**parel-2020.** K. S. Parel, R. J. Paynter, D. Nowell, "Linear relationship of normal and tangential contact stiffness with load", *Proc. R. Soc. A* (2020), DOI 10.1098/rspa.2020.0329. Access: abstract. Ti-6Al-4V: `k_n` linear in load and inverse to roughness, `k_t/k_n` at the start near Mindlin's ratio.

### 1.2 Screws and boards

**murai-2023.** A. Murai, T. Watanabe, M. Fukuda, S. Hashimura, "Influences of various parameters on shear stiffness of bolted joints subjected to shear load", *Int. J. Adv. Manuf. Technol.* 127, 5139-5154
(2023). DOI 10.1007/s00170-023-11783-6 (open). Access: full.
- **The smallest screw with a measured shear stiffness that was found: M8**, two steel plates of 2 mm, clamped with 3 to 6 kN. About 150 N/µm over a length of 50 mm; the plate alone would have 206 N/µm (Sec. 4.2, Eq. 7).
  This is mostly the stretching and bending of the plates, not the face.
- Slip starts at 1.35 to 1.55 kN on average and scatters widely at low clamping force (Fig. 9b). After the first slip the parts do not return; later cycles are linear (Sec. 4.1, 4.2).

**lorenz-2015.** H. Lorenz, E. Beckert, R. Schödel, "Phase topography-based characterization of thermal effects on materials and joining techniques", *Applied Optics* 54(8), 2046-2056 (2015).
DOI 10.1364/AO.54.002046. Access: abstract.
- Interferometry, about 1 nm. Screwed connections: no significant drift in a year and no response to ±10 °C. Glued ones: changes of up to 100 nm. Screw size not in the abstract. The joined parts are gauge blocks or
  prisms; whether their expansion differs is not said.

**wang-pcb.** B.-T. Wang, H.-Y. Lin, Y.-C. Li, Y.-S. Lai, C.-L. Yeh, "Model Verification of Printed Circuit Boards for Environmental Vibration Testing in Mounted Condition", National Pingtung University
(val.npust.edu.tw; venue and year not known). Access: full.
- Board screwed at four corners, each modelled by 9 springs. The spring constant fitted to measured natural frequencies is 2.78e6 N/m (Sec. 3); as we read it, per spring. Vibration, so mostly out of plane. Screw size not given.

**serebreni-ipc.** M. Serebreni et al., "Enhancing Printed Circuit Board Layout Using Thermo-Mechanical Analysis", DfR Solutions, IPC paper E41 S32-02 (year not known). Access: partial. Vendor paper, simulation only.
- Takes each mounting hole as either fixed or free in the plane (Fig. 9). Advice: fix one hole, give the others shoulder screws thinner than the hole (Introduction). No slip or clearance measured.

Also: **brown-2008**, Sandia guideline SAND2008-0371: axial stiffness of the screw `E A / L`, clamped parts as springs in series (partial). **gregory-2003**, SAND2003-1193: titanium on steel, 85 in·lb, about 1700 lb clamping force;
gives energy loss and frequencies, **no joint stiffness and no slip force** (partial). **brake-pinning**, M. R. W. Brake, OSTI 1328414 (year not checked): example for a steel 304 lap joint with 1.5e7 N/m and slip at 4 kN (Table 1); screw not given (partial).

### 1.3 Glue

| Glue | Value | Place | Access |
|---|---|---|---|
| 3M 2216 B/A grey, epoxy | G = 2199 MPa at −60 °C, 1947 at −40, 1500 at 0, **342 at 24 °C** | 3M data sheet, August 2005, torsion pendulum | full |
| Milbond, epoxy | E = 592 MPa at −50 °C, **159 at 20, 7.4 at 70 °C** (85 900, 23 000, 1070 psi); layer 0.38 mm | data sheet in Su, student report, University of Arizona, appendix | secondary |
| Norland NOA 61, UV-cured | E = 1.03 GPa (150 000 psi; 0.93 to 1.10 elsewhere in the sheet), temperature not stated | data sheet, Norland | full |
| RTV 566, silicone | E = 4.2 MPa, ν = 0.45 (Su); ν = 0.499 (frater-2012, [`stop.md`](stop.md)) | as above | secondary |
| A silicone adhesive | E = 3.7 to 4.6 MPa from −40 to 120 °C, 5.8 MPa at −60 °C (read from the plot) | K. Larson, Dow Corning, IPC paper E14 S05-04, Fig. 3 | partial |
| Rubber and RTV, typical | G about 1 MPa, E 3 MPa, bulk modulus 1000 MPa | J. H. Burge, lecture notes, University of Arizona, p. 2 | full |

Flexible two-part epoxies soften strongly inside the temperature range of a camera: 2216 loses a factor 4 between 0 and 24 °C, Milbond a factor 21 between 20 and 70 °C. Silicone stays constant. These are
short-time values; slow thermal loads see a softer glue (assumed, no value found).

**hesebeck-2015.** O. Hesebeck, "Consideration of the restriction of lateral contraction in the elastic behaviour of cohesive zone models", *Int. J. Adhesion and Adhesives* 62, 165-171 (2015).
DOI 10.1016/j.ijadhadh.2015.07.003. Access: partial, as arXiv:1511.02061 (Sec. 1-3).
- `k_t = G/t`. `k_n = Ē/t`, where Ē lies between E and the constrained modulus `M = E (1 − ν)/((1 + ν)(1 − 2ν))` (Eq. 1), which is an upper bound. Tsai's series gives Ē for a rectangular pad (Eqs. 2-8).
- **Misprints in the preprint**: Eq. 8 has `(1 + ν)(1 − ν)` where Eqs. 2 and 3 give `(1 + ν)(1 − 2ν)`, needed to reach M for a wide pad; Eq. 11 has `G = E/(2(1 − ν))`. The script uses the corrected form.
- Same formulas for `k_n = M/t`, `k_t = G/t`: V. Mantič et al., arXiv:1311.4596, Eqs. 4, 5 (partial).

**Nearly incompressible glue** (*script*): for ν = 0.499 a square pad with side/thickness of 10, 50 and 200 has Ē/E = 14, 96 and 147, and M/E = 167. For ν = 0.45 the ratios are 2.9, 3.6, 3.7 and 3.8. So with a soft
glue ν and the shape of the pad decide `k_n` by a factor of up to 40, while `k_t` is safe. Hatheway (Proc. SPIE 1998, read as a synopsis by Parris) agrees: thin bonds approach the bulk modulus; use the apparent normal
stiffness together with the published shear modulus.

### 1.4 Joints in finite elements

**eliot-2010** (entry in [`stop.md`](stop.md); Sec. III, V-VII read for this page). The only comparison with a measurement that was found: SiC and titanium discs, glued (0.1 and 0.3 mm) or with M6 screws, ΔT of 5 to 20 K, 20 nm to 20 µm.
- Bolted SiC on titanium: **faces merged agreed with the measurement; sliding faces did not** (Sec. V.6, Fig. 36). Bolted SiC on SiC: the lubricated washer (friction about 0.1) slid, and merging it overestimated the motion (Sec. V.5).
- Glue as springs without thickness: in-plane motion right, but the motion normal to the layer and the bending from the glue's own contraction are lost (Sec. V.1.2, Fig. 20). One solid element through the glue was enough.
- Glue that is thicker is softer, but its expansion dominates (Sec. VII).

**chen-1979.** W. T. Chen, C. W. Nelson, "Thermal Stress in Bonded Joints", *IBM J. Res. Dev.* 23(2), 179-188 (1979). DOI 10.1147/rd.232.0179. Access: partial (pp. 179-183). Volkersen's model with thermal expansion: three layers
(Eqs. 1-11), two layers without bending (Eqs. 12-16), discs (Eqs. 17-20), two layers with bending and a normal stiffness, after Goland and Reissner (Eqs. 21-36).

**suhir-2009.** E. Suhir, *J. Solid Mech. Mater. Eng.* 3(8), 990-997 (2009). DOI 10.1299/jmmp.3.990 (open). Access: partial (Sec. 2). Same solution as chen-1979 in compliances (Eqs. 9-13), with `(1 − ν)/(E h)` for wide plates. The shear
compliance of the plates adds to that of the joint (Eq. 5).

## 2. Values for a device file

Stiffness per area of the **clamped or glued** part of the face. The central values for metal are our choice; the ranges span the values of section 1.1.

| Joint | Tangential N/m³ | Normal N/m³ | Condition | Source and support |
|---|---|---|---|---|
| Metal on metal, machined, dry | 3e13 (8e12 to 3e14) | 1e14 (3e13 to 1.3e15) | 1 to 70 MPa, no slip | measured: titanium and steel tangential, aluminium, titanium and steel normal. **Aluminium tangential not measured**: `k_t/k_n` of 0.33 to 0.8 gives 1.4e13 to 6e13 at 1 to 5 MPa. Lowest normal value: mulvihill-2013, Fig. 12a, 38 MPa, read from the plot |
| Same, slip limit | shear stress `µ p`, µ 0.1 to 0.25 when new | | reached at 0.1 to 3 µm | mulvihill-2013, fantetti-2019 (0.11), eliot-2010 (lubricated, 0.1) |
| Epoxy 2216, 0.1 mm | 3.4e12 (1.5e13 at 0 °C) | 2.7e13 (1.2e14 at 0 °C) | 24 °C; ν = 0.43 (frater-2012) | data sheet, G/t; normal for a 5 mm pad |
| Milbond, 0.38 mm | 1.4e11 (6.5e9 at 70 °C, 5.2e11 at −50 °C) | 3.8e12 (1.8e11; 1.4e13) | 20 °C; ν = 0.49 assumed | secondary |
| UV acrylate NOA 61, 0.1 mm | 3.7e12 | 2.2e13 | ν = 0.4 assumed | data sheet, no temperature dependence found |
| Silicone, 0.1 to 1 mm | 1.4e10 to 1.4e9 | 1e10 to 7e12 | −40 to 120 °C | data sheets; the normal value depends on ν and shape |
| Board under a screw head | not known | not known | | no source |
| Touching, not clamped | 0 | contact only | | assumed |

For one screw: M3 with a ring of 5.5/3.2 mm diameter (assumed) has 16 mm²; 1000 N gives 64 MPa, and 1e13 to 1e14 N/m³ give 160 to 1600 N/µm in shear. The screw itself has `E A / L` = 170 N/µm axially for a grip of 6 mm (*script*; steel,
200 GPa). Values of whole joints, such as 150 N/µm for M8, include the bending of the parts. A mesh already has that: do not use them as the stiffness of the face.

## 3. Closed forms for tests

### 3.1 Two plates with a compliant joint (chen-1979, Eqs. 12-14)

Plates i = 1, 2 with Young's modulus `E_i`, thickness `t_i`, expansion `α_i`, half length `ℓ`, no bending; `k_t = G/η` with the glue thickness η; ΔT uniform; x from the centre:

`β² = k_t (1/(E₁t₁) + 1/(E₂t₂))`, slip `δ(x) = (α₂ − α₁) ΔT sinh(βx) / (β cosh(βℓ))`, shear stress `τ = k_t δ`.

Derived here, from the balance of forces with `S_i = E_i t_i`: `u₁(x) = ΔT x (S₁α₁ + S₂α₂)/(S₁ + S₂) − δ(x) S₂/(S₁ + S₂)`. Limits: bonded for βℓ ≫ 1, free for βℓ ≪ 1.

Example (*script*): half of a 1.6 mm board (16.9 GPa, 13.5 ppm/K, t₁ = 0.8 mm) on 2 mm of aluminium (70 GPa, 24 ppm/K), ℓ = 50 mm, ΔT = 20 K. The board end moves 13.50 µm free and 23.08 µm bonded.

| k_t, N/m³ | 1/β, mm | slip at the end, µm | board end, µm | shear stress at the end, MPa | slip in 2-D finite elements, µm |
|---|---|---|---|---|---|
| 1e9 | 111 | 9.844 | 14.10 | 0.010 | 9.842 |
| 1e10 | 35.1 | 6.566 | 17.09 | 0.066 | 6.559 |
| 1e11 | 11.1 | 2.331 | 20.95 | 0.233 | 2.312 |
| 1e12 | 3.51 | 0.737 | 22.40 | 0.737 | 0.69 |
| 1e13 | 1.11 | 0.233 | 22.86 | 2.33 | 0.16 |

The finite elements have ν = 0 and rollers on the two outer faces, which are symmetry planes, so nothing bends. The closed form leaves out the shear of the plates; its slip is right to 0.1 % at 1e10, 1 % at 1e11 and 7 % at 1e12.
**Use it as a test at 1e10 and below.** At 1e13 the stress at the end exceeds `µ p` for a pressure of 5 MPa and µ = 0.2, so a dry joint would slip there.

### 3.2 Exact in three dimensions (derived here)

- **Tangential: torsion.** Two round bars of any length, joined end to end, torque T, `J = πr⁴/2`: the twist jumps by `T/(k_t J)`. Shear stress and slip both grow with the radius, so the solution is exact.
  r = 5 mm, T = 0.1 N m, k_t = 1e12: jump 101.9 µrad, slip 0.509 µm at the rim.
- **Normal, thermal: ball in a shell.** Ball of radius a, shell to radius b, joint `k_n`, uniform ΔT. Pressure
  `p = (α_b − α_s) ΔT a / (C_b + C_s + 1/k_n)`, `C_b = (1 − 2ν_b) a/E_b`, `C_s = a [(1 − 2ν_s) a³ + (1 + ν_s) b³/2] / (E_s (b³ − a³))`.
  Steel (210 GPa, 0.3, 12 ppm/K) in aluminium (70 GPa, 0.33, 24 ppm/K), a = 5 mm, b = 10 mm, ΔT = −20 K: 1.124 MPa for 1e12, 7.174 MPa for 1e13, 17.836 MPa bonded.
- **Normal, simplest: two blocks pressed together**, ν = 0: compliances add, `h₁/E₁ + 1/k_n + h₂/E₂`.

**Recommended**: torsion and the ball as exact tests of the two stiffnesses, 3.1 at 1e10 N/m³ as the published thermal case. Bending with a compliant joint (chen-1979, Eqs. 21-36) is a later step; the bonded limit is Timoshenko's strip in [`stop.md`](stop.md).

## 4. Gaps

- Screws M2 to M5: no stiffness, no slip force, no slip motion. Nearest: M6 (data set below), M8 (murai-2023).
- Board on metal or on a spacer: no stiffness in the plane, no slip, no clearance measured. That the board slips is inferred in adamczyk-2024, not observed.
- Aluminium on aluminium, tangential, at 1 to 10 MPa. Any anodised or painted face.
- UV acrylate against temperature; the thickness of glue in real camera modules; creep of glue under slow thermal load.
- A thermo-elastic measurement of a device with both limits computed, other than eliot-2010.

Worth having, not read (the site refused automated access, or only the abstract is open):
- D. Li, C. Xu et al., "A fretting test apparatus for measuring friction hysteresis of bolted joints", *Tribology International* 151, 106431 (2020), 10.1016/j.triboint.2020.106431, and the data set 10.17632/tg5p3zjd4p
  (M6, steel 304, CC BY 4.0): **a person can download it, and the stiffness and slip force follow from the loops.**
- M. Eriten, A. A. Polycarpou, L. A. Bergman, *Wear* 271, 2928-2939 (2011), 10.1016/j.wear.2011.06.011: aluminium and steel lap joints.
- P. Berthoud, T. Baumberger, *Proc. R. Soc. Lond. A* 454, 1615-1634 (1998), 10.1098/rspa.1998.0223: shear stiffness of an aluminium alloy.
- M. E. Kartal et al., *Tribology International* 44, 1188-1198 (2011), 10.1016/j.triboint.2011.05.025.
- A. Schmidt, S. Bograd, L. Gaul, *Shock and Vibration* (2012), 10.1155/2012/651262: measured joint stiffness put into thin-layer elements.
- K. B. Doyle, G. J. Michels, V. L. Genberg, "Athermal design of nearly incompressible bonds", Proc. SPIE 4771, 296 (2002), 10.1117/12.482171.
- H. Lorenz et al. 2015 in full (see 1.2): screw size, clamping force, lateral results.
