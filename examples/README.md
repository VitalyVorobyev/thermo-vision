# Examples

| Files | Device |
|---|---|
| `stereo-rig*.json` | two cameras on an aluminium bar with a warm board behind it |
| `closed-frame*` | two cameras on a frame that is held at both ends, with a mesh |
| `camera-box*` | two cameras in a box with a window, with a mesh of public CAD files |
| `closed-housing*` | two cameras and a warm board on spacers in a closed housing, with the air inside, a mesh and its drawing |
| `mesh-step.geo` | makes a mesh of any STEP file with [Gmsh](https://gmsh.info) |

All devices are made up, and nobody has measured them.

The shape of the camera box comes from `Box.STP`, `Plate.STP` and `Cover.STP` of the National Institute of Standards and Technology:
W. Z. Bernstein, *Reference Knowledge Graphs of STEP and QIF Data for a Three-Part Box Assembly*, 2019,
[doi:10.18434/M32146](https://doi.org/10.18434/M32146). `camera-box.geo` changes the parts: it fills engraved texts and holes and adds two camera
blocks (January 2027). NIST does not endorse this use; its [terms](camera-box-notice.txt) come with the files.
