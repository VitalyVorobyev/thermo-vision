---
name: verify-physics
description: How to add or change a thermal, mechanical, optical or measurement-error model in thermo-vision so that it is provably right. Use before writing such a model and when reviewing one.
---

# Verify a physical model

Before code, write down in the task or the rustdoc:

1. **Question and equation**, with the symbol, unit and sign of every quantity, and the frame of every vector.
2. **Assumptions and where they end**, as a number that can be computed (Biot number, deflection against thickness,
   linearisation error).
3. **What cannot be observed or is a free choice**: reference state, mechanical root, support condition.

Then test in this order:

| Test | Catches |
|---|---|
| Closed form from a source or a derivation independent of the code | wrong equation |
| Limits: zero load, equal materials, one part, very stiff or very conductive | wrong structure |
| Balance and symmetry: energy, reciprocity, superposition, independence of the root | wrong assembly |
| Derivative against central differences over a range of steps | wrong linearisation |
| Convergence: error against step or node count has the expected order | wrong discretisation |
| Seeded Monte Carlo against the propagated uncertainty | wrong covariance |
| Published measurement, with its conditions and what the paper does not give | wrong physics |

Rules:

- The expected value never comes from the code under test, nor from a copy of its formula.
- A tolerance has a reason: rounding, truncation order or a known neglected term. Write it next to the number.
- Give the label (A, F, P) in the test's name or comment. Agreement of two tiers that share an assumption is not evidence for
  that assumption.
- A published figure that lacks inputs is a plausibility check: state the range of the unknown inputs and whether the
  figure falls inside the predicted band. Never tune an input until it does.
- Known closed forms with worked numbers: `docs/literature/thermal.md` (T1 to T8), `stop.md` (section 2), `lens.md` (section 2). The
  book explains them.
