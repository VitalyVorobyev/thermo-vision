# The page in the browser

[The page](https://vitalyvorobyev.github.io/thermo-vision/studio/) answers the questions of this book for a device and a [scenario](scenario.md) without an installation. It
starts with the example, a stereo rig in a room that is 10 K warmer than during its calibration. The library runs in the browser itself: no file leaves your
computer. The numbers are those of [the program](program.md) for the same two files, and a test compares them.

## Loads

On the left are the loads: the temperature of the room and the power of each heat source, beside the value that they had in the calibration. Each change is calculated at
once. What was before decides if there is an error over time:

| Before that, the device | What the page adds |
|---|---|
| Only the settled error | nothing |
| Was switched off | the error from the moment when the device is switched on, in the new room |
| Was as calibrated | the error from the moment when the loads change |

The curve has a band: at each time, the error of 95 % of the devices that fit the description lies in it. Why a smaller part of them stays in it the whole time, explains [this section](uncertainty.md#over-time). The band takes some seconds, so it appears after the curve. Point at the chart
to read both, or open the table below it, which also names the input that causes most of the width at that time.

## Result

The large number is the error along one axis at one point of the volume: the point where the error in space is largest when everything has settled. Below it is the interval
for 95 % of the devices that fit the description. It comes from the ranges of the inputs, as [Uncertainty and error budget](uncertainty.md) explains. A result is pale while a newer
one is on its way, or if the present inputs have none.

**Causes** shows a bar for each load, split into what the heat does to the cameras: they turn, they move, their focal length, principal point and sensor tilt change. Parts to the left
of zero are negative, parts to the right positive, and a diamond marks their sum. So two large parts can hide behind a small sum. Below are the inputs that cause most of the width of the interval. They are the first
things to measure. A click on one opens it in the description.

**In space** shows the frames and cameras as they were calibrated and as they are now. The movements are micrometres, so they are drawn larger, by a factor that is stated and can be
changed. The points of the volume have the colour of their error. The tables below give the movements and temperatures as numbers, without that factor.

**Correction** asks how much of the error a [correction from a few thermometers](compensation.md) could remove. It takes some seconds, so it waits for a click. Say first in which room and with
which powers the device will work: a correction is only good for what its calibration runs have seen.

## Description of the device

On the right is the [description of the device](manifest.md), an element at a time. Every uncertain value has its range and its source beside it. If the description contradicts itself, each fault
stands at its element and field, and the last result stays in view, pale.

"Save device" and "Save scenario" write the two files that the program reads. The page does not keep them: when it is closed, changes that were not saved are gone.

## Limits

The page shows the result of a model. All limits of the model apply, and the page repeats the most important ones below each result. It has no answer for a device with one camera, because its
error is that of a point that two cameras measure; the program gives the drift of a single camera.
