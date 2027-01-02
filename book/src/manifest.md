# Describing a device

**Question.** What does the library need to know about a device, and in which form?

## One document

A device is described by one JSON file, the **manifest**. It holds the materials, the parts, the paths of heat, the mechanics, the cameras and the thermal state
of the calibration. The repository contains a complete example, a stereo rig of two cameras on an aluminium bar with a warm board behind it
([`examples/stereo-rig.json`](https://github.com/VitalyVorobyev/thermo-vision/blob/main/examples/stereo-rig.json)), and a JSON Schema
([`schemas/device-manifest.json`](https://github.com/VitalyVorobyev/thermo-vision/blob/main/schemas/device-manifest.json)) that lists every field with its unit. An editor that knows the schema
completes and checks the file while it is written.

```text
materials ◄── parts ◄──┬── thermal:   nodes, couplings, sources, ambient      heat may flow in loops
                       └── mechanics: frames, links, joints                   one path from the base to each frame
                                        ▲
                                     cameras
```

All numbers are in SI units and temperatures in kelvin. The library refuses unknown fields: a misspelled name would otherwise be a value that silently has no effect.

The newest `version` is 4, in which a joint can have [`holds`](#how-a-joint-holds). Version 3 is the same without it, version 2 also has no cavities, and version 1 no `poisson_ratio` in its materials. All are still read. A document may say the lowest number that has all its
fields, so that older programs read it too.

## A value is more than a number

```json
{ "value": 167.0, "range": [153.0, 181.0], "distribution": "normal",
  "source": { "kind": "literature", "reference": "lienhard-2024, Tables A.1 and A.2" },
  "valid": [273.15, 323.15] }
```

| Field | Meaning |
|---|---|
| `value` | the median |
| `range` | 2.5 % of the probability lies below the first number, 2.5 % above the second |
| `distribution` | `normal`, `lognormal` or `uniform` |
| `source` | `measured`, `datasheet`, `literature` or `assumed`, with a reference. Only an assumed value may leave the reference empty |
| `valid` | optional: the temperatures for which the value is meant |

The two sides of a range may differ. The value of a handbook is rarely in the middle of what several handbooks say, so each side has its own spread. A joint is known to a *factor*. Its
distribution is `lognormal`, for example 4 W/K between 1.3 and 12.

The whole range must be possible: a conductivity stays positive, an emissivity between 0 and 1. Where the tail of a distribution goes further, it is cut off.

Lengths, areas and poses are plain numbers. Their tolerances are small compared with the uncertainty of the conductances.

## Heat

A **node** has one temperature. It stands for a region of a part, and its heat capacity then follows from volume and material, or for a lump such as a populated board. A region also has a `length`. With it the library checks
whether one temperature [is enough](heat.md#how-many-nodes-does-a-part-need). **Couplings** connect nodes with
each other or with `ambient`:

| Kind | Conductance | Use |
|---|---|---|
| `conduction` | $kA/L$ with the conductivity of a part | along or across a bar or plate |
| `contact` | $h_c A$ | flat joint |
| `conductance` | as given, in W/K | all screws of a joint together, cable, air gap |
| `surface` | air film and radiation | every surface that faces the room, or a [cavity](#cavities) |

The `length` of a region is its longest edge, not its diagonal:

| Region | Length |
|---|---|
| half of a bar | half of the bar's length, or its width if that is more |
| front or back side of a bar | the full length of the bar |
| square of a divided plate | the edge of the square |
| bent bracket | the way along its middle line |
| hollow housing | its outer length, without the end walls |

A `surface` contains both the heat given to the air and the emissivity, and the emissivity has no default. It decides about a third of the
[temperature rise](heat.md#air-and-radiation) of a small camera, and a model in which someone forgot the radiation looks just as complete as one with it. The film coefficient is
either given or computed for natural convection on a vertical wall. In the second case a factor with a range states how far the formula is trusted.

A **source** releases heat in a node.

### Cavities

Air and walls inside of a housing are warmer than the room. A third kind of node stands for such a closed space. It has the `volume` of its air in m³, and the surfaces that face it name it in `to`. A surface without `to` faces
the room.

```json
{ "id": "inside", "body": { "kind": "cavity", "volume": 0.0004 } }
```

```json
{
  "kind": "surface",
  "id": "board_inside",
  "node": "board",
  "to": "inside",
  "area": 0.008,
  "film": {
    "kind": "natural",
    "height": 0.1,
    "factor": { "value": 1.0, "range": [0.6, 1.4], "distribution": "normal", "source": { "kind": "assumed", "reference": "vertical wall" } }
  },
  "emissivity": { "value": 0.9, "range": [0.8, 0.95], "distribution": "normal", "source": { "kind": "assumed", "reference": "solder mask" } }
}
```

- **Describe all surfaces of the cavity**: every wall and everything in it. Their areas decide [how much radiation they exchange](heat.md#cavities). A missing wall is one that takes no heat and that
  nobody sees. A plate between two cavities has a surface for each of them.
- **Pieces of one flat wall** need the same name in `wall`, such as `"wall": "lid"`, because they [do not see each other](heat.md#cavities). That is the case if the wall is divided into several nodes. Without `wall`, a surface is a wall of its own.
- The `volume` must fit between the surfaces: a sphere with the sum of their areas holds the most. Otherwise it has a wrong unit, such as litres, or a wall is missing.
- A cavity needs at least two walls, and only surfaces reach it. Heat sources belong to a body, and a link, a sensor or a lens follows the temperature of bodies. For a
  thermometer in the air, add a lump with a surface of its own.
- In a gap below about 10 mm, the air conducts and the film must be `given`, as [explained here](heat.md#cavities).
- [On a mesh](mesh.md#how-it-is-solved), every wall of the cavity needs a surface there. The cavity itself has no place.

### How a joint holds

A `contact` or a `conductance` between two parts is also a place where one part can force the other. The network knows nothing of that. On a [mesh](mesh.md), the two faces are bonded: they move together as if they were one
piece. The field `holds` says something else:

| `holds` | The two faces | For |
|---|---|---|
| left out | move together | tight screws over the whole face, hard and thin glue, or nothing better known |
| `{ "kind": "sliding" }` | stay together, but slide on each other without friction | a slot, a loose screw |
| `{ "kind": "layer", "normal": …, "tangential": … }` | give way in proportion to the stress, in N/m³ | glue |

```json
{
  "kind": "contact",
  "id": "sensor_glue",
  "a": "sensor",
  "b": "housing",
  "area": 0.0001,
  "coefficient": { "value": 2000.0, "range": [1000.0, 4000.0], "distribution": "lognormal", "source": { "kind": "assumed", "reference": "0.1 mm of epoxy" } },
  "holds": {
    "kind": "layer",
    "normal": { "value": 2.7e13, "range": [1.0e13, 1.2e14], "distribution": "lognormal", "source": { "kind": "assumed", "reference": "epoxy 2216, 0 to 24 °C" } },
    "tangential": { "value": 3.4e12, "range": [1.5e12, 1.5e13], "distribution": "lognormal", "source": { "kind": "assumed", "reference": "epoxy 2216, 0 to 24 °C" } }
  }
}
```

For glue of the thickness $t$ with the moduli $E$ and $G$ and Poisson's ratio $\nu$, the stiffness along the faces is $G/t$. Along the normal it is at least $E/t$, and for a pad much wider than thick

$$k_n = \frac{1-\nu}{(1+\nu)(1-2\nu)}\,\frac{E}{t}$$

because such a layer cannot give way to its sides ([Hesebeck 2015](references.md#hesebeck-2015)). For a hard glue this is a factor of two to three. For silicone with $\nu$ near 0.5 it can be more than a hundred, and the shape of the pad decides. [Typical values](data.md#stiffness-of-joints) are in
the chapter on data.

**What matters more than these numbers** is which part of the face is clamped. A screw presses only near its hole. So describe the clamped ring and the rest of the face as two couplings, each with its own surface in the mesh, and let the rest slide. Do not leave it out: faces that touch in a mesh without a coupling [are bonded](mesh.md#a-wrong-map), and pass heat without resistance. Between clamped metal
faces there is no need for a layer: their stiffness is so high that the result is almost the same as bonded (with 10¹³ N/m³ along the face, 2 % of the difference between bonded and free in an example, *estimated here*). That holds until they slip. Nobody knows which of the two happens in a given device. So compute both, and do not enter a stiffness in between.

**Limits.** A joint pulls as it pushes, so no gap opens, and it has no friction that gives in at some load. A layer has no expansion of its own. For thick glue that is wrong ([Eliot et al. 2010](references.md#eliot-2010)): describe it as a part. A joint holds two different parts. A
lump has no faces, and the surroundings hold nothing. A sliding face has to be flat, and a part needs something that [holds it](mesh.md#joints-that-give-way). **Only a mesh computes this field.** The network ignores it and says so in a warning.

## Mechanics

A **frame** is a coordinate system fixed to a point of a part. A **link** connects two frames of the *same* part and carries the material that expands between them. A **joint** says that two
frames on *different* parts coincide. The pose `a_se3_b` of a link maps coordinates of frame b into frame a.

The temperature of a link is a weighted mean of nodes. A link that can bend also has a **gradient**: two nodes, the direction from one to the other and the `distance` between the points that they stand
for. For a bar divided into a front and a back layer, this is the distance between the centres of the layers. With the full thickness instead, half of the
bending would be lost.

`middle` says where the mean temperature holds, measured from the origin of frame a. It matters: a frame on the *surface* of a plate of 5 mm with 2 K across it follows
material that is 1 K warmer than the middle, and over 60 mm of aluminium this makes 1.4 µm.

**Two bonded layers**, such as a sensor on its substrate, bend at a uniform temperature. Such a link has the kind `bonded`: a `low` and a `high` layer, each with material, thickness and
nodes, the direction from one to the other, and the height of the bond as `interface`. Both materials need an elastic modulus. The [formulas](deformation.md#the-motion-of-a-link) are those of a strip and hold only if the way between the frames
runs along it. For a plate, enter $E/(1-\nu)$; the way may then have any direction. Both frames must lie in the layers. The heat capacity still follows from the one material of the part.

Links and joints must form a tree, for the [reasons given earlier](deformation.md#approaches). A part that is held twice closes a loop, and the library names its parts and joints and stops.
There are two ways out. A joint that carries no load, such as a slot, can be marked as `released`. Its frames must still coincide in the reference state, to 10 µm and 10 µrad. If all joints do carry load, the device needs [finite elements](mesh.md). All frames of one part must be
linked with each other, because otherwise a plate on two posts would look like the ends of two separate branches.

## Cameras

A **camera** is a sensor behind a lens, and each has a frame of its own, because heat moves one against the other:

| Frame | Origin | Axes |
|---|---|---|
| sensor | where the optical axis meets the pixels | z towards the lens, x to the right and y down for someone who stands behind the camera and looks at the scene |
| lens | the rear principal point | z along the optical axis towards the scene, x and y as those of the sensor |

The image on the sensor is upside down. So the column and row of a pixel grow *against* x and y. A drawing of the sensor often shows its axes the other way round.

The rear principal point is rarely marked on a lens, but its place follows from the focal length $f$, the pupil magnification $m_p$ and the distance $D$ from the entrance pupil to the sharp plane. It lies
$v_0 = f(1 + m)$ in front of the sensor, with the magnification $m = c/D$ and the principal distance $c$ of the [lens chapter](lens.md#principal-distance). For $f = 12.5$ mm, $m_p = 2.7$ and $D = 0.6$ m
this is 12.76 mm. A lens is held elsewhere, usually at its flange. A link of the barrel's material then leads from the flange to this point, whether it lies in front of the flange or behind it.

What the optics need:

| Field | Meaning | If it is unknown |
|---|---|---|
| `focal_length` | $f$ of the glass, from the datasheet | from the calibration: $f = c/(1 + m/m_p)$ with $c = f_x\,p$ and $m = c/D$ |
| `f_number` | focal length over the diameter of the entrance pupil | read it off the ring |
| `focus_distance` | from the entrance pupil to the sharp plane | a range |
| `pupil_magnification` | diameter of the exit pupil over that of the entrance pupil | a [wide range](lens.md#principal-distance); do not assume 1 |
| `entrance_pupil` | place of the centre of projection on the z axis of the lens frame | $f(1 - 1/m_p)$, plus or minus the distance between the two principal planes: about 10 mm for a short C-mount lens, much more for a telephoto lens |
| `focal_length_slope` | $\frac{1}{f}\frac{df}{dT}$ | [5 ± 15 ppm/K](lens.md#where-dfdt-comes-from) for a short glass lens |
| `principal_point_slope` | motion of the rear principal point inside the lens towards the scene, per kelvin and divided by $f$ | [0 ± 10 ppm/K](lens.md#where-dfdt-comes-from) for a short glass lens |
| `pupil_magnification_slope` | $\frac{1}{m_p}\frac{dm_p}{dT}$ | 0 ± 10 ppm/K, our assumption; at small magnification it hardly matters |

None of them has a default. An assumed value is written into the file as assumed, so that a result can show its share.

**Why the focus distance and not the image distance?** The image distance decides the focus through the small difference $v_0 - f$. In the example, 0.1 mm more or less in a drawing would put the sharp plane at 0.44 m or 0.97 m.
The focus distance is known much better than that. The place of the lens frame only says between which points the material expands, and there 0.1 mm of 12.8 mm do no harm. The library compares the distance between the two frames with the image distance from the optics and refuses a difference
of more than 5 %, or a sensor frame that lies off the axis by more than 0.5 % of that distance. The message contains the right place.

The entrance pupil belongs to the lens frame. Its distance from the origin has the expansion coefficient of the part that carries the frame and the temperature of the lens. The pixel pitch follows the expansion of the sensor's `material`. For a sensor whose package
dominates, enter a material with the expansion of the package.

## The reference state

A calibrated camera has no error at the temperatures of its calibration. Drift is the difference from there. This **reference state** is not "20 °C everywhere", because a camera is calibrated while it runs. It is the
steady state for an ambient temperature and a power of every source, and these are given as `reference_temperature` and `reference_power`. The temperatures of the nodes follow from them.
Dimensions and poses hold in this state.

## Alternatives

| Approach | Why not |
|---|---|
| Robot formats such as URDF | they describe a tree of joints, without heat paths or uncertainty |
| Names of built-in materials in the file | a correction in the library would change the result of an unchanged file. The library offers [material records](data.md#the-material-records-of-the-library) to copy instead |
| Standard deviations | users know ranges; and a joint known to a factor of 3 has no useful standard deviation |
| Default values for unknown inputs | the result would not show that something is missing |

## Limits

- Materials are isotropic. A circuit board conducts [very differently](data.md#what-the-ranges-mean) along and across, so its paths are entered as conductances.
- There is one ambient temperature, for air and walls together.
- The checks find missing and impossible input, not wrong input. An area that is ten times too large passes.
- A small part may do without a node and take the temperature of its neighbour. The library cannot tell this from a mistake, so it does not complain about a link or a conducting part
  that uses nodes of other parts.
- A part that is held twice is found only if both joints are in the file.
- Lenses that are telecentric on the side of the object have their entrance pupil at infinity and cannot be described.
