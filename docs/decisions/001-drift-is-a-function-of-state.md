# D-001: Drift is a function of the thermal state

**Decision.** The library computes drift from loads and time, through the temperature of every node. A formula of drift over
one sensor temperature is a *compensation model*: it is fitted, it has a residual, and the residual is part of the result.

**Why.** The same reading of a board sensor occurs during warm-up in a cold room and at steady state in a warm one, with
different gradients and so different drift. A type `drift(temperature)` would hide this error, which is what a user of the
compensation most needs to know.

**Consequences.** No public API takes a single temperature and returns a camera. A compensation is evaluated on load
histories that were not used to fit it.
