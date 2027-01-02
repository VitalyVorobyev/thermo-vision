# The program

`thermo-vision` runs the library on files. It reads the [description of a device](manifest.md) and a [scenario](scenario.md), and prints a table, or JSON with `--json`.
It does no calculation of its own: the JSON has the numbers of the library.

| Command | Answers |
|---|---|
| `thermo-vision check device.json [scenario.json]` | Is the file valid? It lists every broken rule with its place |
| `thermo-vision mesh device.msh` | What is in this mesh? It lists the solids, where they touch, and their faces: what you need to write a [mesh map](mesh.md#names-from-a-cad-file) |
| `thermo-vision response device.json` | What do 1 K of ambient temperature and 1 W of each heat source do to each camera? |
| `thermo-vision budget device.json scenario.json` | How wrong is a measurement in this scenario, and what causes it? |
| `thermo-vision warm-up device.json scenario.json` | How does the error change until the device has settled? The scenario needs a `history` |
| `thermo-vision compensate device.json scenario.json` | How much of the error could a correction from a few thermometers remove, and where should they sit? [More](compensation.md#try-it-on-your-device), also [on a mesh](mesh.md#where-should-the-thermometers-sit) |

| Option | For | Meaning |
|---|---|---|
| `--json` | all but `check` | SI units, with focal length, principal point and epipolar error in pixels. For a scenario, all points, axes and causes. That of `budget` has two parts, `budget` and `uncertainty`, and that of `warm-up` has `warm_up` and `uncertainty`; for `response`, all nodes, frames and the change of focus |
| `--faces REGION` | `mesh` | instead of the list, the faces of this region with area, centre, direction, and the region that they touch. Can be repeated. The JSON has those of all regions |
| `--axis x`, `y` or `z` | `budget`, `warm-up`, `compensate` | the axis of the frame along which the table shows the error. `z`, the default, is the depth if the frame is `first_camera` |
| `--samples 1000` | `budget`, `warm-up` | number of random devices for the [interval](uncertainty.md), from 146 to 1 000 000; `0` leaves it out. On a mesh, a [small model](mesh.md#an-interval-on-a-mesh) computes them, and a few others are computed on the whole mesh to compare. This can take minutes for a `warm-up` |
| `--mesh device.msh`, `--mesh-map map.json` | `check`, `response`, `budget`, `warm-up`, `compensate` | compute the device with [finite elements](mesh.md#try-it-two-cameras-on-a-closed-frame) on this mesh. The result then also says how well the mesh fits, in the JSON as `mesh` |
| `--datum FRAME` | `response` | the frame against which motions are measured; without it, the base of the device. On a mesh where the base has no place, the first frame of the map |
| `--times 60,600` | `response` | also these times in seconds after a sudden change; not with a mesh |
| `--room-celsius 15,35` | `compensate`, required | lowest and highest temperature of the room in use |
| `--power-percent 70,130` | `compensate`, required | smallest and largest power of each heat source in use, relative to its reference power |
| `--hours 4` | `compensate`, required | how long the device is watched after each event |
| `--noise-kelvin 0.05` | `compensate`, required | standard deviation of the reading of a thermometer |
| `--nodes a,b,c` | `compensate` | where a thermometer can sit; without it, at every node but cavities. On a mesh, the nodes that have no place in it are left out too, and the output names them |
| `--most 4` | `compensate` | the most thermometers to use on the device; `0` is possible with known loads |
| `--room-noise-kelvin 0.2`, `--power-noise-watts 0.1` | `compensate` | the device [knows its loads](compensation.md#when-does-a-memory-pay) while in use, with this standard deviation |
| `--memory-minutes 5,20,80` | `compensate` | time constants of the slow copies of the known loads |
| `--runs 2` | `compensate` | calibration runs of each device itself, for each kind of event |
| `--model-runs 20` | `compensate` | runs of the nominal model for each kind of event. They choose the places and give the correction without a measurement, and [cost only computing time](compensation.md#try-it-on-your-device) |
| `--devices 40` | `compensate` | number of random devices that play the real one, at least 10 |

An error goes to the error output with the names of the files, and the program ends with the code 1. A wrong command line gives the code 2.

**Only the budget and the warm-up have an interval.** The numbers of the other tables except `compensate`, and all others of these two, are for the nominal values of the description. The ranges of the inputs are not in them, so a digit after the decimal point says nothing about a real device.

**How to read the response.** Changes are per kelvin of the ambient temperature and per watt of a heat source. `f` is the relative change of $f_x$ and $f_y$. The tilt is that of the image plane. The last six columns are the small motion of the camera against the datum, about and along the axes of the camera, with the
origin at its [entrance pupil](lens.md#the-drift-of-a-camera-in-the-library).

**How to read the budget.** All numbers of the first table belong to one point: where the measured position is farthest from the true one in the full model. The distance counts, not the error along the chosen axis. Because it is one point, the rows add up to the linear total, and the columns to the sum. The worst point of a single load can be
another one; the JSON has it. The interval holds the true value with 95 % probability, as far as the ranges and the model are right. The second table names the inputs that cause it: this is the list of what to measure. The third table has all three axes: the error at the same point, and the root mean square over the volume.

**How to read the warm-up.** Again all rows belong to one point: where the distance is largest over all times and the settled state. Only the epipolar error is the largest in the volume at each time. Each row has the [interval for its time](uncertainty.md#over-time), and below is the one for the largest error on the way. The second table has a column for each time at which the interval has a width, and says which inputs cause it then. With more than ten such times, it shows ten.

**Warnings are part of the result.** They name the assumption of the model that this device or this scenario strains.
