# Decisions

One page per decision that had a real alternative. Edit the page when the decision changes; git keeps the old text.

| Id | Decision |
|---|---|
| [D-001](001-drift-is-a-function-of-state.md) | Drift is a function of the thermal state, not of one temperature |
| [D-002](002-thermal-response.md) | Both tiers produce one linear `ThermalResponse` |
| [D-003](003-network-and-tree.md) | Heat uses a network, mechanics a tree |
| [D-004](004-scale-and-focus.md) | Image scale and focus are separate effects of a lens |
| [D-005](005-dependencies.md) | What may be depended on, and how it is pinned |
| [D-006](006-fem-boundary.md) | thermo-fem owns the field format and solver parity |
| [D-007](007-budget-terms.md) | The budget separates repeatable, uncertain and non-repeatable drift |
| [D-008](008-manifest-semantics.md) | Meaning of ranges, reference state and version in the manifest |
| [D-009](009-mesh-map.md) | A mesh map gives the elements of the manifest their places; it has no values |
| [D-010](010-faces-by-geometry.md) | The mesh map finds regions and faces by geometry; one Gmsh script for any STEP file |
| [D-011](011-cavity.md) | A cavity is a node for its air, and its walls radiate to each other |
| [D-012](012-small-model.md) | The small model is the mesh model on fields from a few linear solutions |
| [D-013](013-joints-that-give-way.md) | A coupling between two parts says how it holds them |
