# Finite elements for a closed frame

**Question.** A device holds a camera in two places, or a part has a temperature that a few nodes cannot describe. How does it get a thermal response?

## Two models, one description

The network and the tree of links are fast and need only dimensions. They refuse a [closed loop](deformation.md#approaches), and a node has one temperature. On a mesh, neither matters: heat flows through the real shape, and parts push against each other.

The result has the same form, the [response per load](response.md). Everything after it, from the drift of the cameras to the error budget, does not know which model made it.

| | Network and links | Finite elements |
|---|---|---|
| Needs | dimensions | a mesh with named regions and surfaces |
| Closed loops | refused | computed |
| Temperature in a part | one per node | a field |
| Time for one response | milliseconds | grows with the mesh |
| Change over time | yes | no |

Use the first as long as it accepts the device. The second is for the question that the first cannot answer, and for checking it.

## What the user adds: a map

One could write a second input for the solver, with materials, films and powers. Then each value would exist twice, and only one of them with its range and source. So the device keeps its one [description](manifest.md), and a **mesh map** says
where its elements are in the mesh. The map has no physical value.

| Element of the description | Its place in the mesh |
|---|---|
| part | a region, which gets the material |
| coupling with the surroundings | a surface on the outside, with the film and the emissivity |
| contact or conductance between two nodes | a surface between two regions, where the temperature may jump |
| conduction inside a part | none, the mesh replaces it |
| heat source | a region or surface, over which the power is spread evenly |
| node | a region or surface, whose mean temperature it stands for |
| frame | a face, whose motion it follows |

```json
{
  "version": 1,
  "mesh_frame": "rig",
  "parts": [{ "part": "base", "region": "base" }, { "part": "post", "region": "post" }],
  "couplings": [{ "coupling": "air", "surface": "base outside" }, { "coupling": "foot", "surface": "post foot" }],
  "sources": [{ "source": "board", "place": { "kind": "surface", "name": "back" } }],
  "nodes": [{ "node": "base", "place": { "kind": "region", "name": "base" } }],
  "frames": [{ "frame": "rig", "surface": "left end" }, { "frame": "camera", "surface": "camera face" }],
  "left_out": { "nodes": ["post"] }
}
```

`mesh_frame` is the frame whose origin and axes are those of the mesh. The mesh has lengths in metres.

A wrong map would give a wrong number that looks like any other. So the library refuses an element that has no place and is not in `left_out`, a place on another part than in the description, a face with two couplings, and a region without a part. It compares the volume of
each part and the area of each coupling in the mesh with the description. And it names the pairs of parts that share a face without a coupling: no resistance to heat is there.

**A closed loop** is still refused in the description. Mark one joint as `released`. The network can then compute the device, as if this joint carried no load. The mesh decides by itself: parts that share a face are bonded there.

## How it is solved

**Heat.** Conduction in the parts, a jump at each joint in proportion to the flow, films and radiation on the surfaces. Radiation follows the temperature at each point. Natural convection belongs to a whole wall. Its coefficient follows from the mean temperature of the
surface, as in the [network](heat.md), and takes heat in proportion to the local difference from the air. Newton's method finds the mean that agrees with the field it leads to.

**Response.** The equations are linearised in the reference state. Each load, 1 K of the room or 1 W of a source, is then one more solution with the same matrix, and so is the coefficient of each wall with natural convection, because it changes with the load. This part is not
small. For a 30 mm cube heated on one face, the mean temperature per watt would be 12 % too high without it, whether the cube is of plastic or of metal. The side faces turn a little when the room becomes warmer, and this turn would be 21 % too large (*computed here*).

**Deformation.** Linear elasticity with quadratic tetrahedra, because [linear ones are too stiff](deformation.md#finite-elements-use-quadratic-ones). It needs an elastic modulus and a Poisson's ratio for each material. Nothing outside holds the device: three nodes stop
it from floating, in just as many directions as needed, so they cause no force.

**Motion of a frame.** The [best rigid motion](mount-pose.md) of its face, with what it leaves over as a root mean square. The way from the centre of the face to the origin of the frame turns with the face but does not expand. Over 2 mm of aluminium and 10 K, 0.5 µm are missing. So
choose a face around the origin; the library reports the distance.

## What supports it

These cases run as tests (*computed here*):

| Case | Reference | Deviation |
|---|---|---|
| Two bars with a joint between them, heated at one end | resistances in series | below 10⁻⁹ |
| Cooling fin | closed form | 0.04 % at the root, 0.2 % at the tip |
| Cube in still air that conducts very well, with radiation | the network | below 10 µK |
| Response of a cube in still air, heated on one face: temperatures and motions | difference of two full solutions | below 4 · 10⁻⁷, from the difference itself |
| Plate with a gradient, frames in any direction, two heaters | closed form | below 10⁻⁹ |
| Two bonded strips | Timoshenko's formula | below 10⁻⁸ |
| Closed frame of one metal in a warmer room | free expansion | below 10⁻⁷ |
| Closed frame with one warm post | beams with stiff corners | 1.7 % |

**The closed frame** consists of two beams and two posts of 4 mm × 4 mm, 200 mm apart and 100 mm high. The right post is warmer in its middle and becomes longer by $\delta$. The upper beam tilts, and all four parts bend against it. For beams with stiff corners, with the span $L$ and
the height $H$, the upper left corner turns against the lower left one by

$$\omega = \frac{3 H\, \delta}{L\,(L + 3 H)}$$

(*derived here*). The mesh gives 21.1 µrad per watt, the formula 20.7. The network has one joint released and gives zero. This is the error that one accepts with `released` if the joint does carry load. The face at the corner stays flat to about a thousandth of its motion, so
its pose has a meaning.

**A device that both models accept:** a plate with a heater on its back and a film on its front, and a post on the front. In a warmer room, both give the same motion of the top of the post. With the heater they differ:

| Per watt | Finite elements | Network | Difference |
|---|---|---|---|
| Turn, µrad | −3.309 | −3.234 | 2.3 % |
| Along the plate, µm | 0.919 | 0.944 | −2.7 % |
| Along the post, µm | 0.661 | 0.625 | 5.8 % |

A mesh twice as fine changes less than 0.1 %, so this is the error of the network. No heat leaves the plate under the foot of the post. The post is warmer there than the mean of the front, which explains four fifths of the difference in height.

## Limits

- **Joints are ideal.** Parts that share a face are glued to each other over all of it. A screwed joint holds near its screws and [may slip](deformation.md#how-the-parts-are-held). The mesh does not know this.
- **A warm part on a cold one** strains the joint. One side of the cold part is stretched, and it bends there. That is real for a glued joint. A tree of links does not have it, except between [bonded layers](deformation.md#the-motion-of-a-link).
- **Sharp inner corners** have no finite stress. Motions converge nevertheless, and only these are used.
- **Ranges of validity** are checked for films and joints, but not for the values of materials.
- **Steady only.** There is no warm-up from a mesh.
- **The mesh is the user's.** The library does not check that it is fine enough. Halve the size of the elements once and compare.
