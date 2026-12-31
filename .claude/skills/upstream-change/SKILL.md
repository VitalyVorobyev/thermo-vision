---
name: upstream-change
description: Bring a missing generic function into a sibling repository (calibration-rs, etendue, lab-ui, vision-metrology, thermo-fem) instead of writing it here, and adopt the release. Use when thermo-vision needs something that belongs elsewhere.
---

# Change a sibling repository

**Does it belong upstream?** Yes, if a user who has never heard of thermo-vision would want it. Thermal laws, manifests,
budgets and compensation stay here.

| Kind of function | Home |
|---|---|
| camera models, poses, rigid alignment, epipolar geometry, triangulation, least squares | `calibration-rs` |
| lens, focus, pupil and blur formulas | `etendue`, crate `etendue-optics` |
| meshes, fields, load cases, solver adapters | `thermo-fem` |
| React components, charts, 3D scene | `lab-ui` |

**Steps**

1. Check the current `origin/main` of the sibling: the function may exist or be private, or an issue may be open.
2. Read its agent instructions and contribution guide. calibration-rs wants an issue before a larger change, additive API only,
   Python binding and book text in the same pull request.
3. New worktree from a fresh `origin/main` (thermo-fem: a separate clone). Never use an existing checkout.
4. Implement with tests at that repository's standard. Text there does not mention thermo-vision's plans.
5. Pull request, green CI, merge, release if its rules and our `AGENTS.md` allow it. Ask the owner for a breaking release at
   1.0 or later, or a new package name.
6. Here: move the pin in its own pull request, delete the workaround, update `docs/upstream.md`.

**While waiting**, take a task that does not depend on it. A temporary local version is allowed only if it is private, named
in `docs/upstream.md`, and tested against the upstream one when that arrives.
