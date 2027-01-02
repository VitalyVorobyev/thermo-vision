# Finite elements for a closed frame

**Question.** A device holds a camera in two places, or a part has a temperature that a few nodes cannot describe. How does it get a thermal response?

## Two models, one description

The network and the tree of links are fast and need only dimensions. They refuse a [closed loop](deformation.md#approaches), and a node has one temperature. On a mesh, neither matters: heat flows through the real shape, and parts push against each other.

The result has the same form, the [response per load](response.md). Everything after it, from the drift of the cameras to the error budget, does not know which model made it.

| | Network and links | Finite elements |
|---|---|---|
| Needs | dimensions | a mesh, for example from a CAD file |
| Closed loops | refused | computed |
| Temperature in a part | one per node | a field |
| Time for one response | milliseconds | grows with the mesh |
| Change over time | yes | yes, for the loads of one scenario |

Use the first as long as it accepts the device. The second is for the question that the first cannot answer, and for checking it.

## What the user adds: a map

One could write a second input for the solver, with materials, films and powers. Then each value would exist twice, and only one of them with its range and source. So the device keeps its one [description](manifest.md), and a **mesh map** says
where its elements are in the mesh. The map has no physical value.

| Element of the description | Its place in the mesh |
|---|---|
| part | a region, which gets the material |
| coupling with the surroundings or a [cavity](manifest.md#cavities) | a surface of a part, with the film and the emissivity |
| contact or conductance between two nodes | a surface between two regions, where the temperature may jump |
| conduction inside a part | none, the mesh replaces it |
| heat source | a region or surface, over which the power is spread evenly |
| node | a region or surface, whose mean temperature it stands for; none for a cavity, whose air is not in the mesh |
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

## Names from a CAD file

The map needs names for regions and surfaces. Where do they come from? A STEP file has names for solids at best, and a mesher gives each face a number. These numbers change when the drawing changes, and even when the parts are joined, because a contact area cuts a face in two.

| Way | Weakness |
|---|---|
| Name the faces in the program that makes the mesh | a script for each device, by somebody who knows the mesher |
| Use the numbers | wrong after the next change, without a word |
| **Say what a face is, and let the library find it** | needs coordinates |

**Our choice** is the third. The list `groups` of the map has a rule for each name:

```json
"groups": {
  "regions": [{ "name": "base", "at": [0, 0, 0.005] }, { "name": "post", "at": [0.1, 0, 0.04] }],
  "surfaces": [
    { "name": "post foot", "is": { "kind": "between", "regions": ["base", "post"] } },
    { "name": "back", "is": { "kind": "nearest", "region": "base", "to": { "point": [0, 0, 0] } } },
    { "name": "camera face", "is": { "kind": "nearest", "region": "post", "to": { "frame": "camera" } } },
    { "name": "base outside", "is": { "kind": "outside", "region": "base", "without": ["back"] } }
  ]
}
```

| Rule | What it finds |
|---|---|
| `at` | the region around a point |
| `between` | all faces that two regions share: a joint |
| `outside` | all faces of a region towards the air, except for those of other surfaces: a film |
| `within` | the faces of a region towards the air that lie in a box: the walls of a cavity, so that `outside` can leave them out |
| `nearest` | of the faces that the mesh itself has on a region, the one whose centre is nearest to a point or to a frame |

Most surfaces of a device are joints or films, and need no coordinates. For the face of a frame, name the frame: its place is in the description already. The centre counts, not the nearest point, because a lens often sits in the middle of a ring. The library does not guess: a point in no region or in two, two names for one region, two faces that are nearly as near, a place farther away than the mesh is large, and a rule that finds
nothing or has nothing to leave out are errors.

[Gmsh](https://gmsh.info) makes the mesh. One script serves for all files, `examples/mesh-step.geo`. It converts the lengths to metres, lets parts that touch share their faces, and gives each solid and each face a name of its own:

```text
gmsh -3 examples/mesh-step.geo -setstring step device.step -setnumber size 0.01 -o device.msh
```

`size` is the largest element in metres. Elements follow curved faces; around a small fillet they can fold, and the library refuses such a mesh. Then add `-setnumber curved 0` for straight edges. The path of the STEP file is relative to the script, or absolute. Parts must touch in the drawing: a gap of 1 µm already separates them, and the rule `between` then finds nothing.

What is in the mesh? The program lists the solids and where they touch. The points inside go into the rule `at`, the volumes and areas into the description:

```console
$ thermo-vision mesh examples/closed-frame.msh
3180 nodes, 1514 tetrahedra. Coordinates are in metres, as a mesh map needs them.

  region       cm³  cm² to air                 a point inside                     low corner                   high corner  faces
  solid 1  180.000      408.00  [-0.06972, -0.01542, 0.00500]  [-0.15000, -0.03000, 0.00000]   [0.15000, 0.03000, 0.01000]      8
  solid 2   72.000       96.00   [-0.14500, 0.00000, 0.04758]  [-0.15000, -0.03000, 0.01000]  [-0.13000, 0.03000, 0.07000]      6
  solid 3   72.000       96.00    [0.14500, 0.00000, 0.03242]   [0.13000, -0.03000, 0.01000]   [0.15000, 0.03000, 0.07000]      6
  solid 4  180.000      390.00   [0.02052, -0.00087, 0.07500]  [-0.15000, -0.03000, 0.07000]   [0.15000, 0.03000, 0.08000]     10
  solid 5   10.708       42.74   [-0.07256, 0.01119, 0.08150]  [-0.09500, -0.01500, 0.08000]  [-0.06500, 0.01500, 0.09876]     11
  solid 6   10.708       42.74   [0.06881, -0.00744, 0.08150]   [0.06500, -0.01500, 0.08000]   [0.09500, 0.01500, 0.09876]     11

Regions that touch

  pair                    cm²                        centre
  solid 1 and solid 2  12.000  [-0.14000, 0.00000, 0.01000]
  solid 1 and solid 3  12.000   [0.14000, 0.00000, 0.01000]
  solid 2 and solid 4  12.000  [-0.14000, 0.00000, 0.07000]
  solid 3 and solid 4  12.000   [0.14000, 0.00000, 0.07000]
  solid 4 and solid 5   9.000  [-0.08000, 0.00000, 0.08000]
  solid 4 and solid 6   9.000   [0.08000, 0.00000, 0.08000]
```

With `--faces "solid 5"`, it lists the faces of this solid with their centres and directions. Names of solids, if the drawing has any, are only in the STEP file. The calculation has more nodes than this list, because parts that meet with a resistance to heat each have their own there.

## A wrong map

A wrong map would give a wrong number that looks like any other. So the library refuses an element that has no place and is not in `left_out`, a place on another part than in the description, a face with two couplings, and a region without a part. It compares the volume of
each part and the area of each coupling in the mesh with the description. And it names the pairs of parts that share a face without a coupling: no resistance to heat is there.

**A closed loop** is still refused in the description. Mark one joint as `released`. The network can then compute the device, as if this joint carried no load. The mesh decides by itself: parts that share a face are bonded there, unless their coupling [says something else](#joints-that-give-way).

**A joint that gives way** cannot be left out if its two parts touch in the mesh, because they would be bonded there. If they do not touch, leaving it out means what it means for every coupling: the mesh has no joint there, neither for heat nor for forces.

## How it is solved

**Heat.** Conduction in the parts, a jump at each joint in proportion to the flow, films and radiation on the surfaces. Radiation follows the temperature at each point. Natural convection belongs to a whole wall. Its coefficient follows from the mean temperature of the
surface, as in the [network](heat.md), and takes heat in proportion to the local difference from the air. Newton's method finds the mean that agrees with the field it leads to.

**Cavities.** The mesh has the walls of a [cavity](heat.md#cavities), but not its air. Three ways are open:

| Way | For | Against |
|---|---|---|
| Mesh the air and compute its flow | needs no film coefficient | a model of its own for each device |
| View factors between all elements | a warm spot heats what is near | a dense matrix of all inner faces, and a test for each pair whether a third part is in between |
| **One temperature for the air, and one arriving radiation per wall** | the same model and data as in the network | a warm spot heats the opposite wall everywhere alike |

**Our choice** is the third, so that both models agree for walls that have one temperature each. The air has the temperature at which it takes as much heat from the walls as it gives to them. Wall $i$ with the area $A_i$ emits $\varepsilon_i \sigma T^4$ at each of its points. The mean over the wall,
$\overline{T_i^4}$, decides what it exchanges with the others. The radiation $H_i$ that arrives on each m² of it follows from

$$A_i\,\varepsilon_i\,(\sigma \overline{T_i^4} - H_i) = \sigma \sum_j G_{ij}\,(\overline{T_i^4} - \overline{T_j^4}) ,$$

with the $G_{ij}$ of the network: $\sigma G_{ij}$ is the factor before $T_i^4 - T_j^4$ in its [formula](heat.md#cavities). The areas are those of the mesh, so what one wall gives, the others take. Newton's method finds the air, the radiation and the coefficients of the films together.

In a housing of bare metal, nearly all heat goes through the air. Without a difference of temperature its natural convection is several times poorer than in use, so the first step of Newton's method goes much too far and may end below 0 K. Each step must therefore bring the temperatures nearer to those that
follow from them, or only a quarter of it counts. If that is not enough, a step follows in which the coefficients stay as they are. This cannot go wrong in the same way, because the coefficient only changes with the fourth root of the difference. This finds the temperatures of 60
random housings with two boards and any finish, up to 180 K above the room (*computed here*). If nothing is found, the result is an error, not a number.

If the map leaves out some walls of a cavity, the device is refused, because the others would exchange their heat as if these were not there. If it leaves out all, the cavity is not computed.

**Ranges of validity.** A node has one temperature, a part on a mesh has many. So the values of its material are checked at its coldest and its warmest place, and a value that is not meant for one of them gives a warning.

**Response.** The equations are linearised in the reference state. Each load, 1 K of the room or 1 W of a source, is then one more solution with the same matrix, and so is the coefficient of each wall with natural convection, because it changes with the load. This part is not
small. For a 30 mm cube heated on one face, the mean temperature per watt would be 12 % too high without it, whether the cube is of plastic or of metal. The side faces turn a little when the room becomes warmer, and this turn would be 21 % too large (*computed here*).

**Deformation.** Linear elasticity with quadratic tetrahedra, because [linear ones are too stiff](deformation.md#finite-elements-use-quadratic-ones). It needs an elastic modulus and a Poisson's ratio for each material. Nothing outside holds the device: three nodes stop
it from floating, in just as many directions as needed, so they cause no force.

### Joints that give way

Without more information, the parts are bonded where they touch. If a coupling has the field [`holds`](manifest.md#how-a-joint-holds), its two faces can move against each other. Side 1 with the normal $n$ then pulls on side 2 with the stress

$$ t = k_n\, n\,(n \cdot \delta) + k_t\,(\delta - n\,(n \cdot \delta)) , \qquad \delta = u_1 - u_2 .$$

Three ways are open:

| Way | For | Against |
|---|---|---|
| Elements for the glue | its own expansion, its edges | a layer of 0.1 mm needs tiny elements, and another thickness another mesh |
| Contact with friction | a screwed joint that slips | not linear, and needs the pressure of the screws, which nobody knows here |
| **A stiffness per area** | the same mesh for any glue, and the equations stay linear | nothing opens or slips, and thick glue does not expand |

**Our choice** is the third. A `layer` gives both stiffnesses. For `sliding`, $k_t = 0$, and the library chooses $k_n = 10^4\, E / \sqrt A$ with the larger modulus $E$ of both parts and the area $A$ of the face. This is a number for the computation, not a property of the joint: a pressure closes the joint by a ten-thousandth of what it shortens a block as high as
the face is wide. The motions are off by less than 10⁻⁴ of their size for blocks between walls, thin plates and shims, a block in walls of rubber, and plates of 50 mm on a flexure 40 mm long and 0.1 mm thick. More would not be better, because rounding counts where a joint is much stiffer than a slender or soft part: with 10⁵, the plates on the flexure are off by 8 · 10⁻⁴, and with 10⁶ the solver finds no
solution. Flexures of 0.1 to 0.15 mm that are 70 to 120 mm long were off by up to 5 · 10⁻⁴, or the solver refused them. This is rounding in the equations of a very slender part, and bonded devices have most of it too (*computed here*).

**Sliding needs a flat face.** A shaft can turn in its bore. In the mesh, the bore is made of small faces that are not quite round, and they hold the shaft, the less the finer they are. The result would be one of the mesh and not of the device. So a sliding joint on a curved face is an error, and so are two faces of a slot in one coupling. Describe each flat face as a coupling
of its own, and a curved one as a layer, where the stiffness along the face is given.

Within a flat face the normal may turn by up to 5 · 10⁻⁵ rad, for the rounding of the mesh file. The library then puts the nodes of the face on its plane, because even this little would hold a loose part. So the coordinates have to be right to about 5 · 10⁻⁶ of the length of an edge. The 16 digits of Gmsh always are. Single precision is enough for edges of 1 mm up to 0.1 m from the
origin, but not for shorter ones, and millimetres with six decimals for edges of 0.2 mm.

Two flat faces that slide and meet at an edge are refused too, if their normals differ by less than about 55° and nothing else prevents the turn, such as the flanks of a shallow groove. They can hold a part, but the solver cannot tell them from the facets of a round seat. Smaller elements do not help. Give one of them a layer with a small stiffness along the face.

**Something must hold each part.** A board that slides on all of its spacers could go anywhere. This is an error that names the part, others that glue or a bond takes along, the joints on which they slide, and the motions that are free. Other parts that slide on it may move along, so not each of these joints has to be a cause. In reality friction or a pin holds it. So give one of the joints a layer with a small stiffness along the face, or bond one of the spacers.

**Parts must not share a mere edge.** Two parts that touch along an edge or at a point have the same nodes there. That is a hinge without a width, and it holds the less the smaller the elements are: for a cube that slides on a floor between two such edges, the tilt fell from 3.7 · 10⁻⁷ to 1.1 · 10⁻⁸ rad/K when its elements got eight times smaller (*computed here*). So this is an error in a device with a joint that gives way. A part that touches itself along an edge is not noticed.
Leave a gap, or let the parts touch in a face with a coupling. An edge at the end of a joint is no problem, since each part has nodes of its own there. In a device without the field `holds`, such an edge bonds the parts, and the library does not report it.

**Motion of a frame.** The [best rigid motion](mount-pose.md) of its face, with what it leaves over as a root mean square. The way from the centre of the face to the origin of the frame turns with the face but does not expand. Over 2 mm of aluminium and 10 K, 0.5 µm are missing. So
choose a face around the origin; the library reports the distance.

## Try it: two cameras on a closed frame

The example has a base plate and a beam, 70 mm apart and joined by a post at each end. Two cameras sit on the beam, electronics behind the base. At calibration they idled at 2 W, now they take 12 W. Four files belong to it, all in `examples/`:

| File | What it is |
|---|---|
| `closed-frame.json` | the device, with one foot `released` for the network |
| `closed-frame.step` | its shape, in millimetres and without names |
| `closed-frame.msh` | the mesh that Gmsh makes of it, with `size` 0.02 |
| `closed-frame-map.json` | the mesh map, with a rule for each name |

`thermo-vision check` with `--mesh` and `--mesh-map` tells whether the three fit together, and with the scenario also whether the mesh has everything that it needs. Look at the distances of the frames from their faces. If a map mixes up left and right, every name fits,
and only the frames tell: the description knows where they are. The program warns when a frame is farther away than its face reaches, and when a frame lies outside of the box around its part and is nearer to another part, by more than 1 % of the size of the device. It cannot notice two parts of equal size that are exchanged and have no frame,
such as two heat sinks, or whose frames lie that close to both. The same two options give the budget:

```console
$ thermo-vision budget examples/closed-frame.json examples/closed-frame-full-power.json \
  --mesh examples/closed-frame.msh --mesh-map examples/closed-frame-map.json --samples 0
Closed frame with its electronics at 12 W instead of 2 W

Error along z in µm, measured minus true, at the point with the largest error, (0.000, -0.100, 1.000) m

  load             change  rotation  translation  focal length  principal point  tilt      sum
  electronics    +10.00 W   +1567.3       -166.7         -79.5            +10.9   0.0  +1331.9
  ambient          0.00 K       0.0          0.0           0.0              0.0   0.0      0.0
  camera_left      0.00 W       0.0          0.0           0.0              0.0   0.0      0.0
  camera_right     0.00 W       0.0          0.0           0.0              0.0   0.0      0.0
  linear total              +1567.3       -166.7         -79.5            +10.9   0.0  +1331.9
  full model                                                                           +1326.6
  linear − full                                                                           +5.4
...
```

**The beam bends.** The base gets 4.4 K warmer than the beam and longer, so the whole frame curves, and the cameras turn against each other by 239 µrad. This alone makes an error of 1.6 mm, and the other causes take a little away from it. Without the mesh, one foot carries nothing, no camera turns, and the same command gives −282 µm:
the wrong sign and a fifth of the size. A released joint is an assumption, and here it is a bad one.

**Is it plausible?** Two equal beams at the distance $d$, joined firmly at their ends, curve by $\alpha\,\Delta T / d$. Over the 160 mm between the cameras this is 229 µrad. A mesh with eight times as many nodes changes the error by 0.1 % (*computed here*).

## How long until the error is there

With `warm-up`, the same two options follow the device through the `history` of a [scenario](scenario.md#the-warm-up). Here the frame was calibrated with its electronics at 2 W. They have been off for a long time, and then take 12 W:

```console
$ thermo-vision warm-up examples/closed-frame.json examples/closed-frame-switched-on.json \
  --mesh examples/closed-frame.msh --mesh-map examples/closed-frame-map.json --samples 0
Closed frame that is switched on, with its electronics at 12 W

Error along z in µm, measured minus true, at the point with the largest error, (0.000, -0.100, 1.000) m

  time       error  still to come  epipolar, px
  0 s       -267.0        +1593.5        +0.004
  1 min     +209.5        +1117.0        +0.002
  5 min    +1044.1         +282.4        -0.013
  10 min   +1269.2          +57.3        -0.016
  30 min   +1317.8           +8.7        -0.018
  1 h      +1324.3           +2.3        -0.019
  2 h      +1326.4           +0.1        -0.019
  settled  +1326.6            0.0        -0.019
...
```

**The error is there long before the device is warm.** After ten minutes, 96 % of the change has happened, but the beam has warmed up by only 27 % of its way. What turns the cameras is the difference between base and beam. Both this difference and the turn have reached 85 % by then. The other causes take a little
away from the error, and they need the whole device to become warm (*computed here*). So a thermometer that still climbs does not show that the error does. The [camera box](#try-it-parts-from-public-files) with the same `history` is slower: 80 % of its change is there after ten minutes, and 98 % after an hour.

**How sure is it?** Without `--samples 0`, the same command also gives [intervals](#an-interval-on-a-mesh) (*computed here*):

| Time | Error along z | 95 % interval | Largest causes of its width |
|---|---|---|---|
| 0 | −267 µm | −381 to −203 µm | power of the electronics 40 %, contacts under the two feet 33 % |
| 1 min | +210 µm | +103 to +272 µm | power 48 %, specific heat of the aluminium 16 % |
| 5 min | +1044 µm | +921 to +1223 µm | contacts 55 %, expansion of the aluminium 18 % |
| 10 min | +1269 µm | +1105 to +1582 µm | contacts 70 %, expansion 12 % |
| settled | +1327 µm | +1096 to +1785 µm | contacts 53 %, film of the base 7 % |

The power decides how fast the error comes, and the contacts under the feet decide where it ends. They are both assumed here.

**How it is solved.** Heat storage is added to the equations above, and the [same method in time](heat.md#warm-up) as in the network steps through them. It keeps the estimated error of each step below $10^{-5}$ K at every node.

The coefficient of natural convection is a difficulty. It follows from the mean temperature of its surface, which changes all the time.

| Way | Price |
|---|---|
| Coefficient of the last step | simple, but the error falls only with the length of the step |
| Solve for it within each step | exact, but couples all nodes of a surface, and each step needs several solutions |
| Coefficients of a piece of the time from a first run through it | two runs per piece, and the error falls with the square of its length |

The library takes the third way. A first run follows a piece of the time with the coefficients of its start. It gives the temperatures after a quarter and after three quarters of the piece, and from these the coefficients for the two halves. The second run uses them, and its result counts. Where
the two runs differ by more than 0.01 K in the middle or at the end, the piece becomes shorter. The second run is much better than this. With limits a hundred times smaller for the pieces and ten times smaller for the steps, the error of the example changes by at most 0.03 µm.

The hardest case is a surface that passes the temperature of the air while the loads change slowly. Its coefficient falls to a minimum and rises again, so two times that are far apart can have the same one. This is why both halves and the middle count. In a model with one temperature and 6000 random histories,
98 % of the results were within 1 mK and the worst was 6.5 mK off. Of 3072 slow ramps, 98 % were within 2.7 mK and the worst 9.5 mK off. A search for the worst case of two bodies on a mesh found 36 mK, and there may be worse (*computed here*). Radiation to the room needs no pieces, because it follows the temperature in each step.

**In a cavity**, the air and the arriving radiation depend on the walls at the same time. So the library takes them as parabolas in time, runs through the piece, looks what follows from the walls in the middle and at the end, and repeats the run with better parabolas. It learns from each run
how much comes back, so two runs are enough as a rule, three for long pieces. Straight lines instead of parabolas are simpler, but in a trial the error was about 15 times larger: 4.6 mK instead of 0.3 mK, for five bodies with two cavities that got up to 69 K warmer (*computed here*).

The air also stores heat, so it follows the walls with a delay. This is about a second in a small gap. A formula with one delay is not enough: between walls of nearly the same temperature, natural convection starts with conduction alone and gets several times better while the air falls behind. So the library solves the balance of the air,
$C\,\dot T = \sum_i A_i h_i\,(\overline{T_i} - T)$, in short steps of its own, with the coefficient that belongs to each difference. Here $C$ is the heat capacity of the air. For two plates in a room that gets 20 K warmer at once, this is within 0.7 mK, whether their outer films are equal or differ by 1, 3 or 10 %. In the
piece itself, each wall has one coefficient. Nevertheless, the walls give the heat that the air takes: in a housing that hardly loses any, 0.2 mJ of 3600 J were missing (*computed here*).

Pieces and steps grow as the device settles, so a week of the closed frame takes only about 14 seconds and half an hour 8. The camera box takes over two minutes for the times above. With a cavity, a warm-up takes two to three times as long: 2.4 times for the camera box with a cavity of five walls, compared with the same films towards the room. A mesh with eight times as many nodes changes the error by 1.3 % after one minute and by 0.1 % at the end (*computed here*).

## An interval on a mesh

An [interval](uncertainty.md#what-the-library-does) needs about 1000 random devices. On a mesh, each of them takes from one second to some minutes. So the program makes a [small model](#a-small-model-made-from-the-mesh) from the mesh, which takes seconds, and computes all random devices with it, each in some
hundredths of a second. Nothing is interpolated between devices, and the shares of the inputs come from the small model too. The nominal numbers are still those of the whole mesh.

The small model is not exact. So the report, in the JSON as `fast_model`, says how far it is off at the point of the interval. Each error is the largest one of all intervals in the report, also of those for each load of a budget and for the largest error of a warm-up:

| Number | What it is |
|---|---|
| `nominal_difference` | small model against whole mesh, for the nominal device. The intervals are shifted by this against the nominal numbers |
| `largest_difference` | the same for random devices that are not among the samples: 8 for a budget, 4 for a warm-up, where each takes longer |
| `estimate` | how far the ends of the intervals move if the rougher answer of the small model is taken for each sample. It also sees an error that only the few devices near an end have. The random devices above would miss that |
| `failed` | random devices for which only one of the two has a result. The reason says `small model` if that is the one without |

**The rule.** The report is `doubtful`, and the program warns, if one of the three errors exceeds 5 % of the width of its interval, along any axis or in the image. Errors below 10 nm or 0.00001 pixels do not count. The program also warns if only one of the two has a result for some device, or if nothing could be compared. Among the times of a warm-up, the widest interval is the measure, because a device that starts
in the state of its calibration has an interval without a width there. The same holds among the loads of a budget. So an interval at a single time or for a single load can be too narrow for the error of the small model without a warning: compare it with the differences, which the program prints in micrometres.

For the examples, along z (*computed here*):

| | Interval of the settled device | Difference at most | Estimate for the ends |
|---|---|---|---|
| Closed frame, budget | +1096 to +1785 µm | 0.01 µm | 0.03 µm |
| The same, warm-up | | 0.05 µm | 0.1 µm |
| [Camera box](#try-it-parts-from-public-files), budget | −2810 to −1154 µm | 0.1 µm | 0.4 µm |
| [Closed housing](#try-it-a-board-in-a-closed-housing), budget | −103 to −22 µm | 0.03 µm | 0.5 µm |
| The same, warm-up | −134 to +58 µm, at another point | 0.1 µm | 1.7 µm |

**Against the whole mesh.** For a direct test, both models computed the same random devices: 159 of the closed frame at eight times of its warm-up, the settled state among them, and 158 of the closed housing when settled. The ends of the intervals from both differ by at most 0.02 % of the width, and the error of a single
device by at most 0.02 % and 0.12 % (*computed here*). For the closed housing over time, there are only the few devices of the table, because each takes minutes.

In the closed frame, the two contacts at the feet cause more than half of the width, because they decide how much warmer the base gets. The focal length, first on the list for [the rig](uncertainty.md#the-example-rig), has a share of 5 % here.

**Time and memory.** On a busy laptop with 12 processors (*computed here*):

| | Processor time without interval | With interval | Until the result |
|---|---|---|---|
| Closed frame, budget | 1 s | 11 s | 4 to 8 s |
| Closed frame, warm-up | 16 s | 110 s | 40 to 70 s |
| Closed housing, budget | 6 s | 80 s | 25 to 45 s |
| Closed housing, warm-up | 140 s | 14 minutes | 8 to 10 minutes |

Most of the time goes into the devices on the whole mesh. `--samples 0` leaves the interval out, and then no small model is made. The program computes several devices at the same time. For the small model it is one per processor. On the whole mesh, it is only as many as fit into 4 GB by an estimate from the first one. The memory depends on the size of the mesh
and on the shape: a cube of 60 000 nodes needs 3.3 GB, a box with thin walls and 66 000 nodes 1.6 GB.

Each device is computed on one thread. Several threads would add the same numbers in another order, and then the last digits of a result would depend on the number of processors. The price is time where only one device is computed, as with `response` or `--samples 0`: a compact part of 60 000 nodes would be almost twice as fast on several threads, the
box with thin walls hardly faster.

## Try it: parts from public files

The closed frame was drawn for this book. This device was not: a box of 152 mm × 102 mm × 98 mm with a cover and an inner plate, machined from aluminium, which [NIST publishes as STEP files](references.md#bernstein-2019). We thank NIST for it. The electronics and the two cameras are our addition, so this is a
study of a device that nobody has built:

- The plate stands on four feet in the box and carries the electronics on its back.
- Two camera blocks stand on the plate, 52 mm apart, and look out of the window in the cover.
- `examples/camera-box.geo` puts the parts at their places, fills engraved texts and round holes for screws and pins, and adds the blocks.

The walls of the box are both inside and outside. The rule `within` finds the inner ones and the groove that the cover closes, and `outside` takes the rest for the film:

```json
{ "name": "box inside", "is": { "kind": "within", "region": "box", "low": [0.0077, 0.0077, 0.0037], "high": [0.1447, 0.0939, 0.075] } },
{ "name": "box groove", "is": { "kind": "within", "region": "box", "low": [0.0025, 0.0025, 0.0669], "high": [0.1499, 0.0991, 0.0701] } },
{ "name": "box air", "is": { "kind": "outside", "region": "box", "without": ["box inside", "box groove"] } }
```

```console
$ thermo-vision budget examples/camera-box.json examples/camera-box-full-power.json \
  --mesh examples/camera-box.msh --mesh-map examples/camera-box-map.json --samples 0
Camera box with its electronics at 12 W instead of 2 W

Error along z in µm, measured minus true, at the point with the largest error, (0.000, -0.100, 1.000) m

  load             change  rotation  translation  focal length  principal point  tilt      sum
  electronics    +10.00 W   -1092.1       -376.8        -180.8            -11.7   0.0  -1661.3
  ambient          0.00 K       0.0          0.0           0.0              0.0   0.0      0.0
  camera_left      0.00 W       0.0          0.0           0.0              0.0   0.0      0.0
  camera_right     0.00 W       0.0          0.0           0.0              0.0   0.0      0.0
  linear total              -1092.1       -376.8        -180.8            -11.7   0.0  -1661.3
  full model                                                                           -1617.9
  linear − full                                                                          -43.4
...
```

**The plate bends.** All heat of the electronics flows through the plate to its four feet, 12 cm² of contact, and into the box. That makes two differences of temperature. Inside the plate, the middle is warmer than the places at the feet. And with the assumed 3000 W/(m² K), 10 W more make a step of
2.7 K at the contact, so the plate is warmer than the box and wants to be longer. Its feet are held, on one side only. So it bends, and the cameras turn against each other. Which difference counts more? Take away one and then both (*computed here*):

| Plate | Error from rotation |
|---|---|
| as described | −1.09 mm |
| perfect contact under the feet, 100 000 W/(m² K) | −0.54 mm |
| perfect conductor, 100 000 W/(m K) | −0.47 mm |
| both | +0.03 mm |

Each makes about one half. Without the mesh, the plate has one temperature and expands freely, nothing turns, and the error is −0.45 mm where it is largest.

**What to do about it?** The interval goes from −2.81 to −1.15 mm, and the contact under the feet alone causes 89 % of its variance. It is a guess, known to a factor of 3. So measure this one value, or make the contact better, for example with thermal paste. That lowers the error, and it also makes the guess matter less:

| Contact under the feet, W/(m² K) | Error along z |
|---|---|
| 1000 | −2.76 mm |
| 3000 | −1.62 mm |
| 9000 | −1.22 mm |
| 100 000 | −1.00 mm |

**How fine must the mesh be?** This one has 29 454 nodes. From 41 000 to 126 000 nodes, the error goes steadily from −1.51 to −1.60 mm and still changes a little. The coarse mesh is nearer to the end of this row than it deserves. Take its result as good to several per cent, far less than the interval
(*computed here*).

**What is missing?** The holes of the box: air can pass through three slots in a wall and a hole in the cover. And the air inside: it would carry a part of the heat from the plate and the cameras to the walls, and radiation another part. A [cavity](heat.md#cavities) describes both, but this example has none; the [next one](#try-it-a-board-in-a-closed-housing) does. Here everything inside gives heat only through its contacts, so the plate is too warm. The polycarbonate of the window is not there either, neither for the heat nor for the light.

## Try it: a board in a closed housing

Many cameras are built like this: a warm circuit board on spacers in a closed housing. Our example is a tray of aluminium, 180 mm × 70 mm × 60 mm with walls of 3 mm. A lid closes its back and carries the board on four
steel spacers, 15 mm away from the lid. Two camera blocks sit behind the front wall, 120 mm apart. `examples/closed-housing.geo` is the drawing, and Gmsh makes the mesh from it:

```text
gmsh -3 examples/closed-housing.geo -o examples/closed-housing.msh
```

The cameras look through two openings in the front wall. Each block closes its opening from inside, so the air inside stays there. Lenses and windows are not in the model: no heat passes through the openings, and no glass bends the light.

The description has one [cavity](manifest.md#cavities) with 15 surfaces: front wall, lid, both sides of the board, spacers, cameras and the four side walls. Each side wall has a warmer and a colder end and therefore two nodes, so its two surfaces share a
`wall`. At calibration the electronics on the board took 2 W. Now they take 6 W:

```console
$ thermo-vision budget examples/closed-housing.json examples/closed-housing-full-power.json \
  --mesh examples/closed-housing.msh --mesh-map examples/closed-housing-map.json --samples 0
Closed housing with its electronics at 6 W instead of 2 W

Error along z in µm, measured minus true, at the point with the largest error, (0.090, 0.100, 0.600) m

  load            change  rotation  translation  focal length  principal point  tilt    sum
  electronics    +4.00 W     +63.2        -87.4         -35.5             -0.2   0.0  -59.8
  ambient         0.00 K       0.0          0.0           0.0              0.0   0.0    0.0
  camera_left     0.00 W       0.0          0.0           0.0              0.0   0.0    0.0
  camera_right    0.00 W       0.0          0.0           0.0              0.0   0.0    0.0
  linear total               +63.2        -87.4         -35.5             -0.2   0.0  -59.8
  full model                                                                          -61.0
  linear − full                                                                        +1.2
...
```

**What does the cavity change?** The same device with other assumptions about the inside. The error is the largest one along z, and the network has the same description without the mesh (*computed here*):

| Inside of the housing | Board above the room | Error on the mesh | Error with the network |
|---|---|---|---|
| One cavity, as in the example | 41.4 K | −61 µm | −143 µm |
| Two cavities, closed by the board | 40.4 K | −43 µm | −96 µm |
| No exchange inside | 139.9 K | +770 µm | +209 µm |
| Inner surfaces face the room | 24.7 K | +151 µm | +50 µm |

To repeat this, change the description. For the second row, replace the node `inside` by one cavity behind the board, with 165 cm³, and one in front of it, with 416 cm³. The surfaces `lid_inside`, `board_back`, `spacers_inside` and the four that end in `_back_inside` face the first one, the other inner surfaces the second one, and no surface needs a
`wall` any more. For the third row, remove the node, its surfaces, and their places in the map. For the fourth, remove the node and every `to` and `wall`.

**Why do they differ?** With a cavity, only about 1.5 of the 6 W leave the board through the spacers. The air and the radiation take the rest to all walls, so lid and front wall get equally warm. The housing gets longer as a whole, and the larger distance between the cameras makes most of the error, which is negative. Without any exchange, all 6 W go through the spacers into the lid. The board
then has 163 °C, which says more about the model than about the device. The lid gets warmer than the front wall, and the housing bends. Surfaces that face the room send the heat past the walls: the housing gets 3 K warmer than the room instead of 13 K, so it hardly gets longer, and the
board stays too cold. Both mistakes even change the sign of the error.

**The board pushes.** When it gets longer, it pushes the spacers apart and bends the lid, and the housing with it. A board that is a thousand times softer cannot do that. The error on the mesh is then −141 µm, and at no point of the volume more than 4 µm
from that of the network, which does not know this push. So with the cavity the push makes up to 101 µm, and without any exchange it makes most of the error. There the model goes too far: the board would push with about 350 N, but a thin board like this one bows aside at 150 to 600 N, depending on how its ends are held, and then pushes less. So read +770 µm as "much too large", not as a number. With the cavity the force is about 60 N (*estimates by hand*). On the mesh, the board is glued to its spacers. Real screws [may slip](deformation.md#how-the-parts-are-held),
and then the truth lies somewhere between the two.

**How much does the weak point of the model matter?** The board hides the front wall from the lid, but the model lets them [radiate to each other](heat.md#cavities). If the board closed the space behind it, there would be two cavities and no such radiation, but also no air that
passes the edges of the board. We expect the real housing between these two (*hypothesis*). The board differs by 1 K only. The error differs by up to 49 µm at one point of the volume. This is nearly as much as the error itself, but at most a quarter or so of what the other two rows change. So this device is good to some ten micrometres at best, and a smaller error is no reason for trust.

**What to measure first?** The interval goes from −103 to −22 µm. The change of the focal length of the left lens with temperature causes 43 % of its variance. It is assumed here, because the design of the lens is unknown. So measure it on the lens. Next come the film on the outer side walls near the cameras and the contact between
lid and tray, with 7 % each. Neither the push of the board nor the choice between one and two cavities is in the interval.

**The largest error comes early.** The scenario has a `history`, so `warm-up` with the same files follows the device from its calibration on. In the corner (0.000, −0.100, 1.000) m, where the error gets largest (*computed here*):

| Time | 1 min | 5 min | 10 min | 30 min | 1 h | settled |
|---|---|---|---|---|---|---|
| Error along z | +70 µm | +148 µm | +96 µm | −12 µm | −37 µm | −39 µm |
| 95 % interval | +43 to +85 | +94 to +219 | +37 to +184 | −96 to +81 | −129 to +60 | −134 to +58 |

What bends the housing is fast: the board gets warm and long within minutes, and the lid gets warm before the front wall. What makes the error negative is slow: the whole housing gets longer, and with it the distance between the cameras. In the network, which has no push, the error along z also
begins positive, with +40 µm after 5 minutes. Who looks at the settled state alone misses the largest error.

The early error is also the one that is sure to come: its sign is the same for nearly all random devices, while in the end even the sign is open in this corner. After five minutes, the contact between lid and tray causes 33 % of the variance, because it holds back the heat of the lid. In the end it is the focal length of the right lens, with 42 %. So what to
measure first depends on when the device is used.

**Do mesh and network agree?** Yes, where both describe the same thing. All temperatures agree to 1 K, the walls to 0.05 K and the air to 0.15 K. The board of the network is 0.6 K too warm, its spacers are 0.9 K and its cameras 0.3 K too cold. Estimates by hand give 0.5, 0.8 and 0.3 K for what one temperature per node
leaves out: how the heat spreads in the board on its way to the corners, in the lid around the spacers, and in the front wall around a camera. The network needs nodes of their own for the corners of the board and for both ends of the spacers.
With a single node for the spacers, it would forget their own resistance, and nothing would warn. It does warn that the walls and the board are long for one node.

**How fine must the mesh be?** This one has 10 000 nodes. With 70 000 nodes the error is −66 µm instead of −61, and without any exchange 706 µm instead of 770. The temperature of the board changes by less than 0.1 K in the first case. So the push of the board
needs the fine mesh, not the heat. With a board that cannot push, both meshes differ by 1 µm.

**What is missing?** The model has one conductivity for the board, that [along it](data.md#what-the-ranges-mean). Across it, the board conducts much worse, so its middle is about 0.6 K warmer than its surfaces. The electronics heat all of the board alike, and a real one has warm and cold places.

### Where should the thermometers sit?

`compensate` [tries a correction](compensation.md#try-it-on-your-device) on the mesh too. The small model computes the nominal device and the random ones, each with its calibration runs. The electronics may take up to three times their reference power, so that the 6 W of the scenario are inside the range:

```console,long
$ thermo-vision compensate examples/closed-housing.json examples/closed-housing-full-power.json \
  --mesh examples/closed-housing.msh --mesh-map examples/closed-housing-map.json \
  --room-celsius 15,35 --power-percent 50,300 --hours 4 --noise-kelvin 0.05
Closed housing with its electronics at 6 W instead of 2 W

Error along z in µm, root of the mean square over the states looked at and the volume of 125 points; 0 more are not in both images
Median of 39 random devices, in brackets what one in ten exceeds

In use: room from 15 to 35 °C, power of a source from 50 to 300 % of its reference, 4 h after each event
Thermometers with 0.05 K of noise, at most 4 at 8 possible places

Best places for each number of thermometers, by the nominal model

  1  housing_left
  2  board, housing_right
  3  spacers, housing_left, housing_right
  4  lid, board, housing_left, housing_right

Another draw of the runs of the model chooses other places:

  1  housing_right

So there the choice depends on the draw. --nodes with the places of one set tells what it leaves.

No place in the mesh, so no thermometer: board_corners, spacer_heads, spacer_feet

Correction fitted to 12 runs of the device itself

  event                        no correction  1 thermometer            2            3           4
  this scenario                  59.0 (73.4)  105.3 (127.6)  18.9 (54.7)   6.3 (10.8)  6.2 (10.0)
  all sources go on            213.1 (373.2)    44.3 (99.9)  27.2 (51.8)  14.0 (26.5)  8.0 (11.9)
  room changes at once         212.6 (418.5)    45.0 (92.4)  28.0 (63.8)   6.4 (25.6)   3.6 (6.9)
  room changes slowly          188.5 (389.3)    33.6 (91.5)  21.3 (48.2)   7.4 (18.3)   2.8 (4.2)
  electronics goes on or off   221.3 (412.4)   77.0 (158.0)  24.2 (65.7)   6.8 (22.7)   4.4 (7.4)
  camera_left goes on or off   128.1 (315.3)   39.2 (109.9)  30.0 (84.3)   7.8 (22.7)   4.8 (6.4)
  camera_right goes on or off  117.3 (332.8)   53.5 (120.7)  16.5 (58.9)   8.0 (16.2)   4.8 (7.1)
  all events                   223.9 (289.0)    64.8 (86.5)  32.4 (56.9)   9.7 (21.9)   5.2 (7.6)

Correction from the nominal model, without any measurement of the device

  event                        no correction  1 thermometer            2            3            4
  this scenario                  59.0 (73.4)  111.6 (138.8)  20.4 (38.3)  31.7 (66.1)  20.7 (36.4)
  all sources go on            213.1 (373.2)   52.2 (111.8)  41.5 (70.4)  33.2 (70.7)  35.3 (59.3)
  room changes at once         212.6 (418.5)   55.1 (118.7)  47.8 (90.1)  44.0 (87.3)  35.4 (73.6)
  room changes slowly          188.5 (389.3)   56.7 (124.6)  43.3 (74.2)  38.1 (99.4)  32.0 (70.1)
  electronics goes on or off   221.3 (412.4)   80.9 (159.9)  41.9 (74.7)  32.6 (63.3)  27.3 (59.7)
  camera_left goes on or off   128.1 (315.3)   50.5 (109.5)  41.3 (88.4)  35.0 (78.9)  24.2 (56.1)
  camera_right goes on or off  117.3 (332.8)   66.5 (135.4)  36.6 (81.0)  23.5 (90.7)  21.5 (60.8)
  all events                   223.9 (289.0)   72.9 (104.8)  47.4 (68.8)  43.7 (65.8)  38.4 (60.6)

A small model made from the mesh computed all devices. By its own estimate, its error moves the numbers of both tables
by up to 2.5 µm, and a reading by up to 0.238 K. For the nominal device and 2 random ones, what is left differs from
the whole mesh by up to 0.1 µm, and a reading by up to 0.006 K. This check is for this scenario, and if it has
no history, also for the first event. For the other events there is only the estimate.
Careful: along some axis, these errors are only rough. By its own estimate, the small model moves one by more than 5 %, or the
whole mesh differs by more than 10 % of what is left:
  - from the nominal model, thermometers: 2, 3, 4. Estimate 10 %, whole mesh 0 %
...
```

A thermometer shows the mean temperature of its node. It can only sit at a node that has a place in the mesh. The others are named in the output, and `--nodes` with one of them is an error. Here these are the corners of the board and both ends of the spacers, which the mesh does not need because it has the temperature everywhere.

Each number of thermometers has the best of [all sets](compensation.md#where-should-the-thermometers-sit) for itself: the best three are not the best two and one more.

**Do network and mesh choose the same places?** The network has the same description, and here it gets the same eight places to choose from. To repeat this, leave out the mesh and add `--nodes lid,sides_back,sides_front,front,board,spacers,housing_left,housing_right`. We did this for eight different draws of all runs and devices, which are others for network and mesh. The network
chose the same sets in all of them, except that a single thermometer can sit on either camera. The table has the median of the depth error over all events in µm, for a correction fitted to each device: the smallest and the largest of the eight draws (*computed here*). Without a correction, it is 241 to 292 µm with the network and 224 to 271 µm with the mesh.

| Thermometers | Best places of the network | As the network sees them | The same places on the mesh | Best places of the mesh, on the mesh |
|---|---|---|---|---|
| 1 | a camera | 56 to 67 | 63 to 74 | a camera: 63 to 74 |
| 2 | front wall, lid | 20 | 45 to 51 | a camera and the board, or front wall and spacers: 32 to 42 |
| 3 | both cameras, lid | 14 to 17 | 55 to 65 | both cameras, spacers: 8 to 12 |
| 4 | both cameras, lid, spacers | 8 to 9 | 5 to 6 | both cameras, lid, board: 5 to 6 |

With four thermometers it does not matter here which model chooses. With two and three it does: whoever buys three on the advice of the network gets about four times the error that it promises, if the mesh is right.

**For the closed frame it matters as soon as there are two.** One thermometer leaves nearly the whole error wherever it sits. The [network of this frame](#try-it-two-cameras-on-a-closed-frame) has to release one joint, and its powers may go up to 600 % here (*computed here*, eight draws). Without a correction, the error is 259 to 301 µm with the network and 399 to 431 µm with the mesh.

| Thermometers | Best places of the network | As the network sees them | The same places on the mesh | Best places of the mesh, on the mesh |
|---|---|---|---|---|
| 1 | beam | 5 to 6 | 380 to 423 | a camera, in a few draws the base: 381 to 430 |
| 2 | beam, a camera | 2 to 4 | 381 to 439 | base, beam: 25 to 30 |
| 3 | beam, both cameras | 1 | 352 to 421 | base, beam, and a post or a camera: 24 to 26 |
| 4 | beam, both cameras, left post | 1 | 71 to 77 | base, beam, both posts: 19 |

Whoever trusts the network here expects 1 µm with three thermometers, and has nearly the whole error if the mesh is right. The network does not put a thermometer on the base. On the mesh, base and beam remove most of the error together, and one of them alone nearly nothing. What the third adds is small, so the draw decides where it sits.

**What to do with this:**

- **If a part carries load in several places, choose on the mesh.** The network only knows the paths that its description has.
- **Ask what a later purchase costs.** The best four need not contain the best three. Here that hardly matters: who has both cameras and the spacers and then adds the lid, gets 0.5 to 0.9 µm more than with the best four, and on the closed frame the best four contain the best three. `--nodes` with a few places tells what each number of them leaves.
- **One thermometer is not enough here.** With one on a camera, the error of this scenario grows from about 60 to more than 100 µm, in all eight draws. It reads the heat of the electronics as if the room had changed (*hypothesis*). On the closed frame, one removes nearly nothing.
- **Calibrate each device.** The correction from the nominal model leaves 34 to 44 µm with three thermometers and 27 to 38 µm with four, instead of 8 to 12 µm and 5 to 6 µm. Without calibration, the best set of three is no better than both cameras and the board, which leave 35 to 41 µm.
- **The push of the board changes the best places.** With a board that is a thousand times softer, one thermometer on a camera leaves 37 to 38 µm instead of 63 to 70 µm. The best two are then lid and front wall, as for the network, and leave 14 µm instead of 32 to 35 µm (four draws). How hard a real board pushes is open, [see above](#try-it-a-board-in-a-closed-housing).

**How good is the small model here?** What a correction leaves is much smaller than the error itself, so the error of the small model weighs more. Two comparisons tell how much. First, the study is repeated with the second, rougher answer of the small model for every device. How far each number of the tables moves is the estimate of its error.
Second, the nominal device and two random ones are computed on the whole mesh, with the same run and the same correction. That takes minutes, so it is done for the scenario only, and if this has no `history`, also for the first event. **The other events are not compared with the whole mesh.** The JSON has both in `fast_model`, without a correction (`before`) and for each number of thermometers:

| Number | What it is |
|---|---|
| `estimate` | the largest move of a number of the study along each axis: median or one in ten, for the scenario, each event or all events |
| `estimate_part` | the largest part that a number moves by |
| `largest_difference` | small model against whole mesh: the difference of what is left of the error of one device, as the root of the mean square over states and points. The largest one of the three devices |
| `difference_part` | the same as a part of the median of what is left |
| `rough_thermometers` | the sets that the rougher answers would choose |
| `reading_estimate`, `reading_difference` | the largest differences of a reading, in kelvin |

**The rule.** The study is `doubtful`, and the program warns, if one of these holds:

- A number moves by more than 5 % of itself.
- For one device, small model and whole mesh differ by more than 10 % of the median of what is left. With the same correction, what is left for this device then changes by up to a tenth of that median. A correction that each model fits for itself can differ by more, and only the estimate contains this.
- The rougher answers choose other places for some number of thermometers.
- Some random device of this comparison has no result, or no random device could be compared.

Differences below 10 nm do not count. The warning names the table and the numbers of thermometers. Here it comes for the correction from the nominal model with two, three and four thermometers, where numbers move by up to 10 %. Both answers choose the same places, and the whole mesh differs by less than 1 %. So read the 44 and 38 µm as "about 40". The correction fitted to each device has no warning. The closed frame gives no warning.

**Against the whole mesh**, for more random devices, each with the best four thermometers of the table above and a correction fitted to its own runs. This is for the whole warm-up of the scenarios, and after each kind of event (*computed here*). The readings have no noise here, so less is left than in the study:

| | Closed frame | Closed housing |
|---|---|---|
| Devices in the scenario, and devices with six events each | 8, 4 | 8, 2 |
| What is left | 1.3 to 27 µm | 0.1 to 7 µm |
| Largest difference between small model and whole mesh | 0.02 µm | 0.3 µm |
| The same as a part of what is left for this device, at most | 2 % | 15 %, of 0.5 µm |
| Cases in which the difference is larger than that between both answers of the small model | 6 of 32 | none of 20 |

So the rougher answer gives no bound. In the six cases, of two devices, the whole mesh differs by 6 to 8 nm and the rougher answer by 1 to 6 nm.

**Time.** The closed frame takes about 45 seconds (100 seconds of processor time), the closed housing four to five minutes (nine minutes of processor time). Most of it goes into the three devices on the whole mesh.

## A small model made from the mesh

An interval, or a comparison of a thousand variants, needs the results of many devices. On the mesh, one warm-up of the [closed housing](#try-it-a-board-in-a-closed-housing) takes more than two minutes of processor time. Four ways are open:

| Way | For | Against |
|---|---|---|
| Linear propagation | two solutions for each input | wrong for a badly known joint: in [a simple example](uncertainty.md#propagating-uncertain-inputs), one end is off by 30 % of the width |
| A parabola over each input, through the results at both ends of its range; the changes of all inputs are added | simple: 119 solutions for the closed housing. The ends of the settled interval were off by 2.4 % of the width for the closed frame, and by 0.7 % for the closed housing | the effects of contacts and films do not add up: over a warm-up, single devices of the closed housing were off by 3.4 % (median) and up to 21 % of their largest error |
| A network of a few nodes, or any other function, fitted to full solutions | fast | needs many full solutions, and its error is known only where it was fitted |
| **The equations of the mesh for a few fields** | needs no full solution, and is made for new powers, films and materials | must be made again for another shape |

**Our choice** is the last. The library has it as `SmallModel`, and the program computes [intervals](#an-interval-on-a-mesh) with it.

**What it is.** The temperatures are a sum of fixed fields on the mesh,

$$T(x, t) = T_0 + \sum_n a_n(t)\,v_n(x) ,$$

and only the amounts $a_n$ are unknown: 80 numbers instead of 10 000. The finite elements ask that each node of the mesh gets as much heat as it stores. Here each field does, which is the same equation, multiplied with $v_n$ and added up over all nodes. Everything that belongs to the shape becomes a small matrix that is
computed once: one for the conduction in each part, one for its heat capacity, one for each joint and each film. The values of a device only multiply these matrices. So another conductivity or film costs no work on the mesh.

**Where the fields come from.** Heat enters at the sources and at the surfaces, and spreads from there. For constant coefficients, one linear solution gives the field of one source or of one film, for one time constant. The library computes them for six time constants from some seconds to infinity, for the device and for seven others, in
which each uncertain value lies at one end of its range. That makes 1056 solutions for the closed housing, in a few seconds. Their main components are the fields. The first field is the same everywhere, so a device that has the temperature of its room is exact. Machine tools are made smaller
[in a related way](references.md#hernandez-becerro-2020).

**The same physics, with two exceptions:**

- **Radiation** is a line through the mean temperature $\bar T$ of each surface, plus $6\,\bar T^2$ times the variance of the temperature, which is what the bend of $T^4$ adds on average. Where on the surface it is added, the model does not know. This error falls with the square of the differences within a surface.
- **Steps in time** have an error of at most $10^{-4}$ K each by their own estimate. The coefficients of the films follow in each step, so the time needs no pieces.

**Motions** are linear in the temperatures. A solution for each field and each part would take thousands of them. The other way round it takes six per frame: a unit load on the face of the frame strains the device, and the work of these stresses on the thermal expansion of a field is the motion of the frame (reciprocity). The result is the same up to rounding.

**Other stiffnesses.** These strained states change with the elastic moduli and with the [stiffness of the joints](#joints-that-give-way). Three ways are open:

| Way | For | Against |
|---|---|---|
| The elastic equations of the whole mesh for each device | exact | a second or more for each device |
| The first derivative of the motions in each value | simple | good for moduli, which are known to some per cent, but not for glue, which is known to a factor. Of 20 random devices with glue at the feet of the closed frame, the worst was 12 % off for one glue (10¹² and 10¹¹ N/m³, known to a factor of 30) and by more than its own size for another (10¹⁴ and 10⁹ N/m³, a factor of 10) |
| **The elastic equations for a few states** | follows a large change too | must have seen devices that are soft and stiff |

**Our choice** is the last, the same idea as for the temperatures. The displacements are a sum of fixed states. The elastic equations are a sum too: one matrix for the bulk modulus and one for the shear modulus of each part, and one for each of the two stiffnesses of each joint. Each is made small once, and the values of a device multiply them.
The states come from the same eight devices as the fields of the temperature: those of the unit loads, and the displacements that the eight most important fields cause. The second kind is not needed for an answer, but the error of the motion is a product of what both kinds leave out. With them it is 8 to 700 times smaller (median of 20 random devices, for both examples with and without glue, *computed here*). For the closed housing, these are about 200 states.

The stiffness of a joint has such a wide range that the states come from one more device for each uncertain stiffness. That is two for a layer, so four for the two glued joints of the table below, and there are about 300 states. With glue in all six joints of the closed frame, four more devices were too few: over 72 random devices with three kinds of glue, the depth was up to 0.4 % off, and the estimate below was too small for 8 of them. With twelve, 72 new ones were off by 0.03 % at most, and it was too small for 2 of them (*computed here*).

**How far is it off?** The model always answers twice. The second answer comes from a model that is worse in everything: half of the fields, ten times the error in time, radiation without the variance, the elastic states of half of the devices. The difference between both answers, for the same device and question, is the estimate of the
error. Here are random devices from the ranges (*computed here*). None of them gave fields or states to the model. In the second and fourth column, two joints are glued, and the stiffness of the glue is known to a factor of four: silicone under the feet of the frame, epoxy at both ends of the spacers in the housing.
Errors are parts of the largest depth error of each device over a warm-up of two hours:

| | Closed frame, 3200 nodes | The same, glued | Closed housing, 10 000 nodes | The same, glued |
|---|---|---|---|---|
| **Settled:** devices | 60 | 60 | 59 | 60 |
| Error of the depth: median, worst | 0.0004 %, 0.002 % | 0.0003 %, 0.001 % | 0.03 %, 0.26 % | 0.03 %, 0.24 % |
| Its estimate: median, worst | 0.002 %, 0.013 % | 0.002 %, 0.008 % | 0.5 %, 2.6 % | 1.1 %, 6.0 % |
| **Devices whose error is larger than its estimate** | 1 | 1 | 1 | 3 |
| **Over the warm-up:** devices | 8 | 8 | 8 | 8 |
| Error of the depth: median, worst | 0.003 %, 0.004 % | 0.003 %, 0.004 % | 0.03 %, 0.13 % | 0.02 %, 0.04 % |
| Worst temperature | 0.4 mK | 0.4 mK | 24 mK | 6 mK |
| Devices whose error is larger than its estimate | none | none | none | none |
| Processor time to make the model, with the first solution of the mesh | 2.4 s | 3.5 s | 17 s | 21 s |
| Time for a warm-up, both answers: small model, mesh | 0.02 s, 16 s | | 0.06 s, 140 s | |

So the estimate shows how large an error is, but it does not cover every device. In the worst of these cases, the error of 0.05 % was 4.4 times its estimate.

This compares two models of this library with each other. It says nothing about what both assume.

**When not to trust it:**

- The estimate is no bound, see the table. It cannot see what both answers lack, so a few random devices have to be solved on the whole mesh as well, as the program does for an interval.
- A value can be as far from the middle as a random draw can ever get, 8 standard deviations. Further away, or for a device that differs in more than its values, the library returns an error. With a single value at such an end, the depth of the closed frame was off by 0.07 % at most (64 cases), and that of the closed housing by 2 % (the 16 of 138 cases with the largest estimates).
- **Glue is another matter.** Its stiffness is known to a factor, and 8 standard deviations of a factor of 4 are a factor of 300, those of a factor of 30 more than a million. The result can then be wrong by more than its own size, and the estimate is no help. Random draws do not get there: the probability is about 10⁻¹⁶ for each value. If you want to know such a device, compute it on the whole mesh. What we found, as parts of the largest settled depth error of each device (*computed here*; conductivities and moduli without a range got one of 5 to 20 % for this):

| Device | At an end | Error of the depth, at most | Estimate too small |
|---|---|---|---|
| Closed frame | all values | 0.4 % | 4 of 32 |
| The same, glue at both feet, known to a factor of 4 | all values | 54 % | 6 of 32 |
| | one value | 0.12 % | 4 of 72 |
| The same, glue in all six joints, factor 4 | all values | 16 % | 2 of 32 |
| | one stiffness | 0.7 % | 3 of 24 |
| The same, glue in all six joints, factor 30 | all values | more than a thousand times its size | 2 of 30 |
| | one stiffness | 68 % | none of 24 |
| Closed housing | all values | 36 % | 1 of 16 |
| The same, glue at both ends of the spacers, factor 4 | all values | 9 % | none of 16 |
| | one value | 6 % | none of 16 |
| A block that glue holds between four walls, factor 30 | one tangential stiffness, upper end | the rotation of the block by 18 % | none of 44 |
| | one normal stiffness, lower end | the rotation of the block by 8 times its size | |

- Temperatures that differ by tens of kelvin within one surface make radiation worse.
- The model has no warnings about films or materials outside of their ranges. Ask the whole mesh once.
- Another shape, mesh, joint or coupling needs a new small model, and so does another way in which a joint holds.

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
| Cube that slides on three walls at right angles, of another metal, in a warmer room | free expansion of both | below 10⁻⁹ |
| Devices of one expansion in a warmer room: plates that slide at the end of a flexure of 0.1 to 0.5 mm, a block in walls of rubber, a bar between glued strips | free expansion | 8 · 10⁻⁵ for the thinnest flexure, 10⁻⁵ for 0.15 mm, below 10⁻⁶ for the others |
| Two cubes with a layer between them, pulled and sheared | the layer opens by $\sigma / k_n$ and shears by $\tau / k_t$ | below 10⁻⁹ |
| Board glued between two plates, 10⁹ and 10¹⁰ N/m³ along the faces | [shear lag](references.md#chen-1979) | 3 · 10⁻⁶ and 10⁻⁴ of the difference between free and bonded; the formula leaves out the shear of the plates, up to 5 · 10⁻⁴ |
| Places by rules in a mesh without names | the same device with names given by hand | rounding |
| Bar in air that gets warmer at once: both ends and the length over time | series of cosines | below 0.1 mK of 10 K |
| Bar that conducts very well, in air that gets warmer steadily and heated later | closed form with one time constant | below 0.1 mK of 15 K |
| Two bodies with a joint, natural convection and radiation, heated and then in a warmer room | the network | 0.3 mK of 23 K |
| Body that lags behind warming air and is then heated above it, natural convection | the network | 1.2 mK of 19 K |
| Warm-up of the closed frame after a long time, and before it starts | budgets of both states | below 10⁻⁹ m of 1.3 mm |
| Two plates with a cavity between them, settled | closed form, with the balance of the air and both plates | below 0.2 mK of 1260 K, 11 µK of 889 K |
| The same plates over time, with a jump of the room | Runge–Kutta steps of 0.1 s for both plates and the air | 0.12 mK of 107 K |
| Five bodies with two cavities, natural convection, a divided lid: settled, response | the network | 17 µK of 227 K, 23 µK/W of 416 K/W |
| The same over time, with a jump of the room and changing powers | the network | 0.3 mK of 69 K |
| The [closed housing](#try-it-a-board-in-a-closed-housing) with one and with two cavities, settled: nodes of the network, each with one temperature | the network | 0.9 K of 41 K, as estimated by hand |
| The same: errors along z, with a board that cannot push on the lid | the network | 3 µm of 143 µm |
| The same: heat of the sources and heat into the room, from the mean temperatures of the outer surfaces | each other | below 10⁻⁴ |
| Two plates of nearly one temperature over time, natural convection, in a room that gets warmer at once or by 10 K/h, or heated alike | Runge–Kutta steps of 0.2 s for both plates and the air | 1.2 mK of 24 K |
| Housing of bare metal with two boards, natural convection, settled | the network | 2 µK of 196 K |
| Cavity in a housing that hardly loses heat, film 10⁻⁵ to 3·10⁻³ W/(m²K), settled | closed form for the outer wall | 0.05 mK of 0.1 K, 6 µK of 20 K; 2 of 45 cases end with an error |
| Wall of a cavity that gets no heat | the temperature of the air | below 10⁻⁸ K |
| Plate heated at one end above a cold one, with a cavity between them | finite differences along the plate | mean 0.7 mK of 108 K; warm end 56 mK of 134 K, because the reference has one temperature across the plate |
| Response of a device with cavities | difference of two full solutions | below 10⁻⁶, from the difference itself |
| Heat of the sources and heat into the room, with cavities | each other | below 10⁻¹² |
| Closed frame of one metal in a warmer room | free expansion | below 10⁻⁷ |
| Closed frame with one warm post | beams with stiff corners | 1.7 % |
| Intervals of budget and warm-up, with the network in place of the small model and of the mesh | each random device computed by the network | none |
| The same with a fast model that displaces both cameras by a known length | closed form: the error and the interval move by this length | 0.2 % of the length |
| Intervals along z from 159 random devices of the closed frame, over a warm-up, and from 158 of the closed housing, settled | the same devices on the whole mesh | 0.02 % of the width |
| Small model: a body of one temperature with a film, heated at once or steadily | closed form with one time constant | 0.02 mK of 218 K |
| Small model: a body with a film that also radiates | closed form | below 10⁻⁷ |
| Small model: two boxes with cavities, over time and settled | the whole mesh | 0.3 mK, 2.6 mK of 74 K |
| Small model: parts of one expansion in a warmer room, other moduli, glue 30 to 100 times softer or stiffer | free expansion | below 10⁻¹¹ |
| Small model: random devices of both examples, also with glued joints | the whole mesh | [table above](#a-small-model-made-from-the-mesh) |

**The closed frame** consists of two beams and two posts of 4 mm × 4 mm, 200 mm apart and 100 mm high. The right post is warmer in its middle and becomes longer by $\delta$. The upper beam tilts, and all four parts bend against it. For beams with stiff corners, with the span $L$ and
the height $H$, the upper left corner turns against the lower left one by

$$\omega = \frac{3 H\, \delta}{L\,(L + 3 H)}$$

(*derived here*). The mesh gives 21.1 µrad per watt, the formula 20.7. The network has one joint released and gives zero. This is the error that one accepts with `released` if the joint does carry load. The face at the corner stays flat to about a thousandth of its motion, so
its pose has a meaning.

**Another program for the joints.** For the closed housing, a second program of 200 lines computed the same mesh with the same joints at the spacers, in a room that is 1 K warmer: elements, joints, solver and fit of the faces were written anew with numpy and scipy. This was done once and is not one of the tests. The translations of the cameras against each other agree to 10⁻¹¹ of the largest one, and the turns to 2 · 10⁻¹⁶ rad of up to 0.7 µrad,
with bonded spacers, with epoxy (2.7 · 10¹³ and 3.4 · 10¹² N/m³), with silicone (10¹¹ and 10¹⁰ N/m³) and with a layer that hardly holds along the face (*computed here*).

**A device that both models accept:** a plate with a heater on its back and a film on its front, and a post on the front. In a warmer room, both give the same motion of the top of the post. With the heater they differ:

| Per watt | Finite elements | Network | Difference |
|---|---|---|---|
| Turn, µrad | −3.309 | −3.234 | 2.3 % |
| Along the plate, µm | 0.919 | 0.944 | −2.7 % |
| Along the post, µm | 0.661 | 0.625 | 5.8 % |

A mesh twice as fine changes less than 0.1 %, so this is the error of the network. No heat leaves the plate under the foot of the post. The post is warmer there than the mean of the front, which explains four fifths of the difference in height.

## Limits

- **Joints are linear.** Parts that share a face are glued to each other over all of it, slide, or give way in proportion to the stress. A screwed joint holds near its screws and [may slip](deformation.md#how-the-parts-are-held) under a larger load. The mesh does not know this. It also does not know that a gap would open: a joint pulls as it pushes.
- **A warm part on a cold one** strains the joint. One side of the cold part is stretched, and it bends there. That is real for a glued joint. A tree of links does not have it, except between [bonded layers](deformation.md#the-motion-of-a-link).
- **Sharp inner corners** have no finite stress. Motions converge nevertheless, and only these are used.
- **What is not in the mesh stores no heat.** A circuit board given as a lump, or a part in `left_out`, does not change the settled state if its heat enters at the right place. A warm-up without it is too fast. The library names each of them, with its heat capacity.
- **A warm-up starts from a settled state**, and only for the loads of one scenario. There is no response per load over time.
- **The first seconds need fine elements.** Heat enters a surface as a thin layer, about $\sqrt{a\,t}$ thick with $a = k/(\rho c)$. This is 2 cm after 5 s in aluminium. Larger elements are less accurate at that time.
- **Cooled devices.** If a surface has warm and cold places whose mean is exactly that of the air, the coefficient of natural convection has a kink there. The response leaves out its change. This takes a heated and a cooled side, or a wall of a cavity that neither radiates nor gets heat. The response to a source on such a wall is only a rough number.
- **Cavities** have the [limits of the network](heat.md#cavities): one temperature for the air, and nobody knows which walls see each other. In addition, the radiation from a warm spot of a wall spreads over the whole opposite wall. Pieces with a common `wall` do not change that. An inner surface without a cavity gives its heat to the room, so the other inner walls get none of it.
- **The mesh is the user's.** The library does not check that it is fine enough. Halve the size of the elements once and compare.
