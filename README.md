# thermo-vision

An open-source Structural-Thermal-Optical Performance (STOP) platform built in Rust and React/TypeScript. It bridges mechanical/thermal modeling with Computer Vision metrology, calibration, and realistic optical rendering.

## Vision & Goals
- Predict how temperature changes and internal heat sources degrade optical measurements (stereo triangulation, intrinsics/extrinsics drift, epipolar error) before machining hardware.
- Complement expensive climate-chamber testing with fast sensitivity analysis, design iteration, and thermal compensation model generation.
- Integrate seamlessly with the existing open-source CV ecosystem (calibration, metrology, and optical rendering).

## Core Truths & Boundaries
1. **Simulation complements, never replaces, physical testing.** Real hardware exhibits nonlinearities that cannot be predicted from datasheets alone: bolt micro-slip, adhesive creep, C-mount thread play, and thermal hysteresis. Use this tool for **sensitivity analysis, dominant error identification, and compensation modeling**—not for predicting exact micron-level absolute drift out of the box.
2. **Angles and optics dominate over linear expansion.** Uniform baseline expansion is rarely the main failure mode. Thermal gradients (housing warping, causing 0.01°+ vergence shifts), lens $dn/dT$ (focal length and MTF drift), and orthotropic PCB bending typically dominate stereo error.
3. **Two-tier physics:**
   - **Tier 1 (Fast / WASM):** A lumped-parameter kinematic-thermal graph (URDF-like tree with materials, heat sources, and analytical bending/expansion). Runs in milliseconds in the browser for real-time interactive exploration.
   - **Tier 2 (High-Fidelity / 3D FEM):** Full 3D deformation fields imported from an external solver (CalculiX initially, later native `thermo-fem`), mapped to 6-DoF optical mount poses.
4. **CAD-first, agent-assisted setup.** Real devices come from CAD (`STEP`), not hand-written config files. The workflow converts `STEP` assemblies into web-ready 3D visuals (`glTF`) and meshes (`.msh`), using an AI agent to propose initial material, thermal, and optical assignments that the engineer simply reviews and tweaks.

## Explicit Non-Goals (v1)
- Full sequential ray-tracing replacement for Zemax (lens thermal drift is modeled via parametric/first-order optical sensitivity models: $df/dT$, principal point shift, defocus/blur).
- Writing a FEM solver inside this repository (delegated to CalculiX / `thermo-fem`).
