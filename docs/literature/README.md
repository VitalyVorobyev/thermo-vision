# Literature notes

What was read, how completely, and what was taken from it. Search these files for a key or a topic instead of reading them whole.

| File | Topic |
|---|---|
| [`drift.md`](drift.md) | measured drift of cameras, compensation, candidates for validation |
| [`joints.md`](joints.md) | stiffness per area of clamped, screwed and glued joints, slip, closed forms for tests |
| [`lens.md`](lens.md) | thermo-optics, pupils, derivation of scale and focus drift, coefficients |
| [`reduction.md`](reduction.md) | small models from finite elements: basis, parameters, estimates of their error |
| [`stop.md`](stop.md) | influence matrices, STOP, rigid fits, joints, closed forms, element choice |
| [`thermal.md`](thermal.md) | networks, joints, convection, material data, uncertainty, machine tools; numeric test cases T1 to T8 |
| `checks/` | scripts behind the numbers "computed here" in the book: `uv run --with numpy --with scipy python3 <script>` |

- Keys are those of the book's bibliography, `book/src/references.md`. A work that the book does not cite appears only here.
- Access levels: `full`, `partial`, `abstract`, `secondary`, `not read`. Cite no more than the level supports.
- "Derived here" marks our own result.
- Each file ends with the works that are worth having but could not be read. Local copies go to the git-ignored `papers/`.

## Traps

- Two papers by S. Zhou et al. of 2020: `zhou-network-2020` (*Sensors*, temperatures) and `zhou-2020` (*Applied Sciences*, deformation and strain).
- `yu-2019` has an Author Correction with a changed sign.
- `adamczyk-2024`: flexures reduced the horizontal spread (1.95 to 0.81 px) and not the vertical one (0.84 to 0.99 px), although the
  authors call the result repeatable.
- `burmeister-2018` contains a slope of the opposite sign that its authors cannot explain.
- Handel's papers are described differently by later authors. `handel-2009` was read in full (`papers/handel2009.pdf`): board +15 to 20 K; bi-exponential parameters;
  C-mount lens stays fixed while the sensor moves; five warm-ups over weeks repeat (rotation 0.5 %). The older ones only as abstracts.
- `wei-2023`: the prediction was best with all ten sensors (section 5.2). Regularisation, not few sensors, is its lesson.
- `marsavina-2020` has the FR-4 data; the screw force of 1800 N at 0.7 N m is in Falk et al. 2022 (10.3390/ma15113916).
- `yu-2019` and `pan-2015` share a geometry: their agreement is not independent evidence.
- `wang-chen-2025` was read only through a summarising reader. Read the paper before citing it.
- Values for filled plastics and epoxies in `thermal.md` come from search extracts. Replace them before use.
