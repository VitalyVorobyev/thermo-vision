# D-008: What a value, a reference state and a version mean in the manifest

**Physical value.** `{ value, range: [low, high], distribution, source: { kind, reference }, valid: [T_low, T_high] }`.

- `range` holds the true value with 95 % probability, `value` is the median: 2.5 % lie below `low`, 2.5 % above `high`. The sides may differ, each has its
  own spread (a two-piece distribution, for `lognormal` in the logarithm). A side of zero width has no spread. `distribution` is `normal`, `lognormal` or `uniform` and is always written:
  joint conductances and film coefficients are lognormal (a factor of 3 in both directions, not ±), most others normal.
- `kind` is `measured`, `datasheet`, `literature` or `assumed`. `reference` is free text: bibliography key, part number, date. It may be
  empty only for `assumed`.
- `valid` is the temperature range of the value, optional. A result outside of it carries a warning.
- `value` must lie inside `range`, and the whole range must be physical. A tail beyond a physical limit is truncated and the rest renormalised.
  A violation is an error that names the element.

Dimensions, areas and poses are plain nominal numbers. One value written once is one uncertain input: parts that share a material share its error.

**Self-contained.** The manifest holds every number its result depends on. Built-in materials are records to copy; the file cannot refer to them, or a
correction in the library would change the result of an unchanged file.

**Reference state.** The steady state under a given load vector (ambient temperature and power of every source), because
calibration happens with the camera running. A drift is the difference of two states of the same model. Node temperatures are computed,
not entered.

**Version.** One integer. Fields may join version 1 until release 0.1, when the first manifests exist outside this repository. From then on, every added field raises it. A reader accepts all versions up to its own and refuses newer ones; a
writer writes its own version;
unknown fields are errors, so an old reader never ignores a field that changes the result.

**Required, no default.** Emissivity of each surface that faces ambient, which is why convection and radiation are one coupling (paint against bare metal changes the temperature rise of a
small camera by about half) and the material of each part. The library never fills these in.

**Rejected.** JSON maps from id to element (a repeated key disappears silently, and the order of the loads is lost). Standard uncertainty alone (users know ranges); the reference as a uniform temperature (a running camera never has one).
