# Roadmap — `thermo-vision`

## Phase 1: Tier 1 MVP (Kinematic-Thermal Graph + Web UI)
- **Scope:** `thermo-graph` (WASM), `optics-drift` (stereo triangulation & epipolar error), and a minimal React UI with temperature/power sliders, 3D schematic view, and Tornado sensitivity chart.
- **Definition of Done:** A user can model a stereo camera rig with 5–10 structural/optical links, vary ambient temperature and internal heat, and see real-time 3D metrology error maps and dominant error contributors in the browser.

## Phase 2: CAD Pipeline & Agent-Assisted Setup
- **Scope:** `cad-prep` (`STEP` → `glTF` + `.msh` + assembly metadata), Device Manifest schema, and an interactive React 3D inspector where parts/faces can be clicked to inspect or override agent-assigned materials, heat sources, and optical axes.
- **Definition of Done:** A real industrial stereo device `STEP` assembly can be imported, auto-annotated by an agent into a valid manifest, and visually verified/edited in the web UI in under 5 minutes.

## Phase 3: Tier 2 FEM Bridge & Lab Validation
- **Scope:** `fem-bridge` with CalculiX backend first, Kabsch 6-DoF mount pose extraction, temperature sweep interpolation, Sim-vs-Lab CSV overlay, and compensation model export.
- **Definition of Done:** End-to-end simulation of a real device `STEP` file through CalculiX into Vision Metrology error maps, with seamless backend switching ready for `thermo-fem` once it passes Phase 2 validation.
