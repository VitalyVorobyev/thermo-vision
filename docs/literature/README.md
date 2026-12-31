# Literature notes

What was read, how completely, and what was taken from it. Search these files for a key or a topic instead of reading them whole.

| File | Topic |
|---|---|
| [`drift.md`](drift.md) | measured drift of cameras, compensation, candidates for validation |
| [`lens.md`](lens.md) | thermo-optics, pupils, derivation of scale and focus drift, coefficients |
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
- Handel's papers are described differently by later authors. Only his abstracts were read.
- Values for filled plastics and epoxies in `thermal.md` come from search extracts. Replace them before use.
