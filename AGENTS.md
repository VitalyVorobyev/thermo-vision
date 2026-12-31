# thermo-vision: working rules

thermo-vision predicts how temperature changes the measurements of a camera system: heat → deformation → camera
model → measurement error. Rust library and CLI first, a browser studio later.

## Start of a session

Read this file, [`docs/status.md`](docs/status.md), the current phase in [`docs/ROADMAP.md`](docs/ROADMAP.md) and the
first tasks in [`docs/backlog.md`](docs/backlog.md). `/continue-roadmap` runs the whole loop. Read the rest when the task needs it:

| When you | Read |
|---|---|
| touch a crate boundary, a shared type or a convention | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and the [decision](docs/decisions/README.md) it names |
| add or change a physical or optical model | skill `verify-physics`, [`docs/literature/`](docs/literature/README.md), the book chapter |
| miss a function that a sibling repository should have | skill `upstream-change`, [`docs/upstream.md`](docs/upstream.md) |
| use or cite a publication | skill `literature` |

## Principles

- **Predict sensitivity, not truth.** The tool ranks causes and sizes them. It never claims absolute micrometres for a
  device nobody measured.
- **Reuse before writing.** Camera models, triangulation, solvers, lens and blur formulas, and UI components exist in the
  sibling repositories. A second copy is a defect. What is missing and generic goes upstream first.
- **Every input has a source.** A material value or a conductance carries its provenance and a range. A result carries the
  uncertainty that follows.
- **Fail visibly.** Validate and return a typed error. Never clamp, guess or fill in a value that changes the meaning of a
  result.
- **Push back.** A request that duplicates a concept or widens the API without need deserves a simpler proposal.

## Evidence

Label each result by what supports it: **A** closed form, **F** cross-check with an independent FEM solver, **P** published
measurement, **H** our own hardware. **There is no H evidence**: never write text that suggests it. Mark statements in
reports as *measured* or *hypothesis*. Never loosen a tolerance to pass; explain why a number moved.

## Conventions

- SI units and `f64` inside the library: metres, kelvin, watts, radians. Other units only at the edge, in the field name.
- Poses are `a_se3_b`: they map coordinates of frame b into frame a, as in calibration-rs. Small motions are
  `[rx, ry, rz, tx, ty, tz]`, applied on the right.
- Temperatures are absolute inputs; responses are differences from the **reference state**, the thermal state in which the
  device was calibrated.
- Same input and seed, same output, native and wasm. No `HashMap` order, clock or entropy in results.
- Library crates return errors; `unwrap` and `panic!` are for tests, `expect` states why it cannot fail.
- One `nalgebra` (0.34) in the lock file. Of etendue, only the leaf crate `etendue-optics` ([D-005](docs/decisions/005-dependencies.md)).

## Gates

`scripts/gates.sh` runs all of them, `scripts/gates.sh fmt test` some. CI runs the same script. A pull request merges only
when the job `CI passed` is read back as `success`.

## Text

- **Developer docs** (`docs/`, this file) say what is true now, briefly. No history, unless it stops a future mistake.
  Rewrite in place, delete what is done. `cargo xtask check-docs` enforces size limits.
- **User-facing text** (README, book, rustdoc, code comments, schemas, CLI and UI strings) never mentions work items,
  the roadmap, decision records, `docs/` or agent files, and does not narrate changes.
- Comments explain a unit, a constraint or a reason, not the next line.
- A new model arrives with its book section in the same pull request: the alternatives, why this one, its limits.

## Team

The main session is the architect: it owns the roadmap, decisions, briefs, merges and releases. Roles are in
`.claude/agents/`:

| Role | Owns |
|---|---|
| `physics-engineer` | device manifest, thermal network, mechanics, FEM fields |
| `vision-engineer` | camera drift, measurement error, error budget, compensation, CLI |
| `docs-editor` | README, book, bibliography, `docs/` |
| `ecosystem-maintainer` | sibling repositories, dependency pins |
| `evidence-reviewer` | independent read-only review |

- Delegate a bounded task with a clear brief; do small ones yourself. Parallel implementers work in separate worktrees with
  separate target folders and `CARGO_INCREMENTAL=0`; at most two Rust builds at a time.
- A new model, a changed result or a public API change needs an `evidence-reviewer` pass. Give the reviewer the diff and
  the claim, not your reasoning.
- One topic per pull request, squash-merged. Implementers report lines for `docs/status.md`, `docs/ROADMAP.md` and
  `docs/backlog.md`; the architect edits those files.

## Autonomy

The owner allows agents to push, open and merge pull requests on green CI, here and in the sibling repositories, and to
publish releases there. Ask the owner before:

- a breaking release of a package at 1.0 or later,
- the first publication of any new package name,
- anything that costs money or changes repository settings or visibility.

Siblings are checked out in `~/vision` (calibration-rs, etendue, lab-ui, vision-metrology and others) and `../thermo-fem`.
`../thermo-fem` belongs to its own session: open issues or small pull requests from a separate clone, and never edit that
checkout. In every sibling, assume that someone else is working: use a new worktree from a fresh `origin/main`.
