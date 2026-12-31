# The program

`thermo-vision` runs the library on files. It reads the [description of a device](manifest.md) and a [scenario](scenario.md), and prints a table, or JSON with `--json`.
It does no calculation of its own: the JSON has the numbers of the library.

| Command | Answers |
|---|---|
| `thermo-vision check device.json [scenario.json]` | Is the file valid? It lists every broken rule with its place |
| `thermo-vision response device.json` | What do 1 K of ambient temperature and 1 W of each heat source do to each camera? |
| `thermo-vision budget device.json scenario.json` | How wrong is a measurement in this scenario, and what causes it? |
| `thermo-vision warm-up device.json scenario.json` | How does the error change until the device has settled? The scenario needs a `history` |

| Option | For | Meaning |
|---|---|---|
| `--json` | all but `check` | SI units, with focal length, principal point and epipolar error in pixels. For a scenario, all points, axes and causes. That of `budget` has two parts, `budget` and `uncertainty`; for `response`, all nodes, frames and the change of focus |
| `--axis x`, `y` or `z` | `budget`, `warm-up` | the axis of the frame along which the table shows the error. `z`, the default, is the depth if the frame is `first_camera` |
| `--samples 1000` | `budget` | number of random devices for the [interval](uncertainty.md), from 146 to 1 000 000; `0` leaves it out |
| `--datum FRAME` | `response` | the frame against which motions are measured; without it, the base of the device |
| `--times 60,600` | `response` | also these times in seconds after a sudden change |

An error goes to the error output with the names of the files, and the program ends with the code 1. A wrong command line gives the code 2.

**Only the budget has an interval.** The numbers of the other tables, and all others of the budget, are for the nominal values of the description. The ranges of the inputs are not in them, so a digit after the decimal point says nothing about a real device.

**How to read the response.** Changes are per kelvin of the ambient temperature and per watt of a heat source. `f` is the relative change of $f_x$ and $f_y$. The tilt is that of the image plane. The last six columns are the small motion of the camera against the datum, about and along the axes of the camera, with the
origin at its [entrance pupil](lens.md#the-drift-of-a-camera-in-the-library).

**How to read the budget.** All numbers of the first table belong to one point: where the measured position is farthest from the true one in the full model. The distance counts, not the error along the chosen axis. Because it is one point, the rows add up to the linear total, and the columns to the sum. The worst point of a single load can be
another one; the JSON has it. The interval holds the true value with 95 % probability, as far as the ranges and the model are right. The second table names the inputs that cause it: this is the list of what to measure. The third table has all three axes: the error at the same point, and the root mean square over the volume.

**How to read the warm-up.** Again all rows belong to one point: where the distance is largest over all times and the settled state. Only the epipolar error is the largest in the volume at each time.

**Warnings are part of the result.** They name the assumption of the model that this device or this scenario strains.
