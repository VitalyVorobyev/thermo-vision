# D-008: What a value, a reference state and a version mean in the manifest

**Physical value.** `{ value, range: [low, high], distribution, source: { kind, reference }, valid: [T_low, T_high] }`.

- `range` holds the true value with 95 % probability. `distribution` is `normal`, `lognormal` or `uniform` and is always written:
  joint conductances and film coefficients are lognormal (a factor of 3 in both directions, not ±), most others normal.
- `kind` is `measured`, `datasheet`, `literature` or `assumed`. `reference` is free text: bibliography key, part number, date. It may be
  empty only for `assumed`.
- `valid` is the temperature range of the value, optional. A result outside of it carries a warning.
- `value` must lie inside `range`, all numbers finite. A violation is an error that names the element.

**Reference state.** The steady state under a given load vector (ambient temperature and power of every source), because
calibration happens with the camera running. A drift is the difference of two states of the same model. Node temperatures are computed,
not entered.

**Version.** One integer. Every added field raises it. A reader accepts all versions up to its own and refuses newer ones;
unknown fields are errors, so an old reader never ignores a field that changes the result.

**Required, no default.** Emissivity of each surface that faces ambient (paint against bare metal changes the temperature rise of a
small camera by about half) and the material of each part. The library never fills these in.

**Rejected.** Standard uncertainty alone (users know ranges); the reference as a uniform temperature (a running camera never has one).
