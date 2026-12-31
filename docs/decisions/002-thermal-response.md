# D-002: One linear response for both tiers

**Decision.** Tier 1 and tier 2 both produce `ThermalResponse`: motion of frames and temperature of nodes per unit **physical load**
(ambient, each heat source).

**Why.** With conduction, constant coefficients, linear elasticity and one-way coupling, temperature is linear in the loads
and displacement is linear in temperature. A few unit load cases then contain every steady state. A temperature sweep would
compute the same information again, and interpolating it adds an error for nothing. The error budget reads the
contributions directly from the columns. Influence matrices are established practice for satellites and machine tools.

**Rules that come with it.**

- Never raise thermal zones one by one: results then depend on the zoning, and a zone has no gradient inside.
- A part that can bend carries a gradient. Through its thickness, `N` layers of constant temperature keep only `1 − 1/N²` of the
  curvature; one node gives none. Interpolate linearly between nodes on both faces.
- Every response states its reference state, operating point and contact assumptions. The model that made it knows the range of
  validity: a prediction outside of it carries a warning or is an error.
- Self-check: a uniform change of a body of one material gives pure growth and no rotation.

**Limits.** Natural convection and radiation are nonlinear. The network is solved with them at an operating point, and
the response is the derivative there, so it applies to *changes* of the loads from the reference state, never to the full loads (a painted
camera: 15 % too small). The converged (secant) conductances give the state, not the response. The error of the linearisation is computed by a full solve and reported. Polymers above
their glass transition need another response. A slipping joint is outside the model ([D-007](007-budget-terms.md)).

**Rejected.** Tier-specific outputs joined later (two code paths for everything downstream); a sweep with fitted curves.
