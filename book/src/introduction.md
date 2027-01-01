# Introduction

A camera is calibrated at one temperature and used at another. Its housing expands, its lens moves, the board behind the
sensor gets warm. The images still look perfect, but the calibration no longer fits them, and every measured length, depth or
position carries an error that no single image reveals.

This book describes how to predict that error. It follows the heat step by step:

```text
heat sources, ambient ─► temperatures ─► deformation ─► camera poses, intrinsics, focus ─► measurement error
```

The whole chain has a name in the design of telescopes and space cameras: **structural-thermal-optical performance**
analysis, or STOP. thermo-vision applies it to industrial cameras and stereo rigs, where the parts are cheaper, the
materials less well known, and the question is usually not "is the image sharp?" but "is the measurement right?".

## How to read this book

Each chapter takes one step. It states the question, compares the approaches found in the literature, says which one we chose
and why, and names the limits. Worked numbers show what matters in a real device. If you want to know quickly what heat
does to a stereo camera, read [What heat does to a camera](mechanisms.md) and [Measurement error](measurement.md).

To try it, open [the page in the browser](https://vitalyvorobyev.github.io/thermo-vision/studio/). It starts with an example, and [its chapter](studio.md) says how to read it.

## State of the project

The library is at an early stage. It computes the temperatures of a device, the motions of its cameras, the drift of each
camera's calibration and that of the pose between two cameras, and the error of a point that two cameras measure. For a
[question about a device](scenario.md) it gives this error over a volume and per cause, and [how sure these numbers
are](uncertainty.md). For the [compensation](compensation.md), it estimates the drift of the cameras from thermometers, and judges the estimate by runs that it does not know. Three things should be clear from the start.

- **The aim is sensitivity, not prophecy.** A model from drawings and datasheets can say which part of a device causes the
  largest error and how that changes with the design. It cannot say how many micrometres one particular device will drift.
- **Some drift is not predictable at all.** Screwed joints slip and do not return. One study found that an ordinary industrial
  camera, brought back to the same temperature five times, placed the same marker up to 1.95 pixels apart
  ([Adamczyk & Nimura, 2024](references.md#adamczyk-2024)). A model of elastic expansion does not contain this.
- **We have made no measurements of our own.** Models are checked against closed-form solutions and against published
  measurements. [Validation](validation.md) lists them.

## Evidence

Results are labelled by what supports them:

| Label | Support |
|---|---|
| A | a closed-form solution |
| F | agreement with an independent finite element solver |
| P | a published measurement |

Formulas marked *derived here* are our own; the derivation is given. The [bibliography](references.md) says for each work
whether we read it in full, in part, or only its abstract.

## Conventions

| Quantity | Convention |
|---|---|
| Units | SI: metres, kelvin, watts, radians. Examples use millimetres, micrometres and pixels where they read better |
| Temperature change | $\Delta T$, relative to the state in which the camera was calibrated |
| Relative change | ppm: 1 ppm = 10⁻⁶. A scale change of 1 ppm looks like a strain of 1 µε |
| Camera axes | $x$ right along the image rows, $y$ down, $z$ forward |
| Pose | ${}^{a}T_{b}$ maps coordinates of frame $b$ into frame $a$ |
