# Small models from finite elements

Read for the small, fast model of a device on a mesh. Keys, access levels and "derived here" as in [`README.md`](README.md).

**hernandez-becerro-2020.** P. Hernández-Becerro, D. Spescha, K. Wegener, "Model order reduction of thermo-mechanical models with parametric convective boundary conditions: focus on
machine tools", *Computational Mechanics* 67(1), 167-184 (online 2020). DOI 10.1007/s00466-020-01926-x. Access: full, as the preprint arXiv:2004.02586.
- Basis of thermal modes and of linear solves at chosen frequencies (Krylov), projected onto the finite element matrices. Linear conduction with convection; no radiation, no coefficient that depends on temperature.
- Film coefficients stay parameters by treating `h` times temperature as an input (bilinear form). The size is `r_p = r (1 + n_me n_c)` (Eq. 72), so it grows with the number of films.
  Example with 2 films: 4157 thermal degrees of freedom reduced to 496; relative error below 0.01 up to 0.01 rad/s.
- The bound of the error (Eq. 59) holds for a symmetric system, whose outputs are its inputs.
- Mechanics: only `F_th = K_th V` is needed, one right-hand side per field of the basis (Eqs. 73-75).
- For thermo-vision: one set of fields for all films (snapshots and singular values) keeps the size independent of their number; the mechanics are used as they are here.

**haasdonk-2008.** B. Haasdonk, M. Ohlberger, "Reduced basis method for finite volume approximations of parametrized linear evolution equations", *ESAIM: M2AN* 42(2), 277-302 (2008).
DOI 10.1051/m2an:2008001. Access: partial (abstract, Sec. 7, conclusions).
- A basis for a parabolic problem with parameters from the main components of whole solutions over time, one parameter set after the other, chosen by an estimate of the error (greedy).
- The estimate from the residual is rigorous and too large by one to two orders of magnitude (Fig. 5). On random parameters the error was up to two orders larger than on the training set. Linear problems only.
- For thermo-vision: judge a small model only by devices that did not make it.

**hain-2019.** S. Hain, M. Ohlberger, M. Radic, K. Urban, "A hierarchical a posteriori error estimator for the Reduced Basis Method", *Advances in Computational Mathematics* 45(5-6), 2191-2214 (2019).
DOI 10.1007/s10444-019-09675-z. Access: partial, as the preprint arXiv:1802.03298 (abstract, Sec. 3, 4.1, 4.3).
- The difference `Δ` between a reduced model and a larger one estimates the error of the smaller. If the error of the larger is at most `Θ < 1` times that of the smaller, the smaller is off by at most `Δ/(1 − Θ)` (Prop. 3.1).
  That `Θ < 1` is an assumption; the authors estimate it on a small test set.
- Derived here, from the same assumption: the larger model is off by at most `Θ Δ/(1 − Θ)`, so its error is at most `Δ` if `Θ ≤ 1/2`.

**shah-2021.** N. V. Shah et al., "Finite element based Model Order Reduction for parametrized one-way coupled steady state linear thermo-mechanical problems", *Finite Elements in Analysis and Design* 212, 103837 (2022).
DOI 10.1016/j.finel.2022.103837. Access: partial, as the preprint arXiv:2111.08534 (abstract, Sec. 6.3.1, conclusions).
- Snapshots, singular values and projection for temperature and for displacement, with conductivity, Lamé constants and expansion as parameters. Steady and linear.
- Projection was in general more accurate than a neural network that maps the parameters to the coefficients of the same basis.
- For thermo-vision: supports projection against a fitted map.

## Worth having, not read

| Work | Why | Reason |
|---|---|---|
| Benner, Gugercin, Willcox 2015, 10.1137/130932715 | survey of reduction with parameters | no copy could be downloaded |
| Hoang, Kim 2018, 10.1016/j.finel.2017.12.004 | reduced basis for temperature and displacement with parameters | bot check |
