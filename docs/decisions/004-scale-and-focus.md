# D-004: Image scale and focus are separate

**Decision.** A lens gives two outputs: the change of the calibrated intrinsics and the change of focus. Both come from the
same four inputs through `etendue-optics`, never from one "focal length drift".

**Why.** Calibration sees the principal distance `c = fx · pitch`. With `v0` the distance from the rear principal plane to the
sensor and `m_p` the pupil magnification:

```text
c  = v0 / m_p + f (1 − 1/m_p)
dc = dv0 / m_p + (1 − 1/m_p) df + (v0 − f) d(1/m_p)
d(defocus) = dv0 − (1 + m)² df + m² du        m = v0/f − 1, u = object distance
```

- `m_p = 1`: a change of `f` alone blurs the image and leaves `fx` as it is.
- `m_p = 2.7`, measured on real C-mount lenses: 63 % of `df` and only 37 % of `dv0` reach `fx`.
- A lens that is athermal in focus still drifts in scale.

**Rejected.** The lens frame at the flange or at the pupil: the way to the principal point then needs an expansion that no part has. The calibrated `fx` as an input beside `f`: two
inputs for one quantity; the book gives the conversion.

**Consequences.**

- Inputs are `df/dT`, `dv0/dT`, `d(m_p)/dT` and the expansion of the pixel pitch, each with a range. Vendors do not publish `df/dT`, so
  the usual case is a prior, and the budget must show its share.
- `m_p` is a required input. An unknown one gets a range, not the value 1.
- The centre of projection is the entrance pupil. Its motion goes into the camera pose, not into the intrinsics.
- A camera has two frames. Sensor: origin where the optical axis meets the pixels. Lens: origin at the rear principal point, so that the motion of one against
  the other is `dv0`, the shift of the principal point and the tilt. The parts between them carry the expansion.
- Air gaps in the lens expand too: they change `f` and shift the rear principal point against the frame, for a wide-angle lens by 40 % of what the mount does. Both are inputs with a
  prior; `principal_point_slope` adds to `dv0`.
- `v0` follows from focal length and focus distance (`etendue-optics`), not from the tree: `v0 − f` is too small a difference to read off a drawing, and a sampled `f` would pass `v0`.
  The tree gives the *change* of `v0`. The crate `optics` refuses a tree whose nominal distance disagrees with `v0`.
- The entrance pupil is an uncertain distance on the lens axis, not a frame. It expands with the part that carries the lens, otherwise a uniform expansion would not be a similarity.
- Distortion stays constant by default, and the documentation says so.
- The derivation and its numerical check are in the book's lens chapter.
