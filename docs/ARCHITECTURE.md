# Architecture — `thermo-vision`

## Workspace Layout
- `crates/thermo-graph` (Rust + WASM): Tier 1 kinematic-thermal tree. Computes perturbed extrinsics $\Delta R(T), \Delta t(T)$ and intrinsics $\Delta K(T)$ in real time.
- `crates/fem-bridge` (Rust): Tier 2 adapter. Talks to external solvers (CalculiX, `thermo-fem`) via the shared solver-agnostic I/O contract. Extracts rigid 6-DoF pose deltas for camera/lens mounting faces from nodal displacement fields using SVD (Kabsch algorithm) and fits temperature-interpolation curves.
- `crates/optics-drift` (Rust): Connects mechanical/thermal perturbations to the existing Vision Metrology & Calibration libraries (epipolar error, 3D triangulation error maps, compensation LUT/polynomial fitting).
- `crates/cad-prep` (CLI / Python-or-Rust wrapper): Preprocesses `STEP` assemblies (via OpenCASCADE/Gmsh) into:
  1. `glTF/GLB` with preserved part/face IDs for the web UI.
  2. `.msh` with matching physical groups for FEM.
  3. A compact assembly summary JSON for agent-assisted scene setup.
- `web/` (React + TypeScript + Three.js / R3F): Interactive engineering UI.

## Core Data Flow
1. **Import & Setup:** `STEP` → `cad-prep` → `glTF` + `.msh` + assembly JSON → Agent generates draft **Device Manifest** (materials, heat loads, BCs, optical mount faces) → User verifies/edits in React UI.
2. **Simulate:**
   - *Tier 1:* Runs directly in-browser via WASM as the user drags temperature / power sliders.
   - *Tier 2:* Runs headless FEM across a temperature sweep, then `fem-bridge` extracts 6-DoF mount poses and feeds them into the exact same `optics-drift` pipeline.
3. **Analyze & Export:**
   - Interactive 3D deformation & temperature overlay.
   - **Sensitivity (Tornado) Chart:** Ranks which component/effect causes the largest measurement error.
   - **Sim-vs-Lab Overlay:** Import real climate-chamber CSV logs to compare against simulation and calibrate effective parameters.
   - **Compensation Export:** Generate polynomial/LUT models for $\Delta K(T), \Delta R(T), \Delta t(T)$ ready for the calibration library.
