# From CAD to a model

**Question.** A device exists as a CAD assembly. How does it become a thermal model without days of manual work?

## Two targets

The fast model needs a short list: parts, materials, lengths, contact areas, heat sources. A person can write it for a simple rig. The
finite element model needs a volume mesh in which every region and every surface of interest has a name. Both should come from the same source, so
that they describe the same device.

## Exchange format and tools

STEP is the neutral format that every CAD system writes. It carries exact geometry and names of parts, and in general no usable thermal
properties of materials. Reading it needs a CAD kernel. The open one is Open CASCADE. [Gmsh (Geuzaine & Remacle, 2009)](references.md#gmsh-2009) uses it to import
STEP and generates tetrahedral meshes with named groups of surfaces and volumes.

**Our choice.** One tool produces both the display model for the browser and the mesh for the solver from the same faces. A face that the user selects on screen is then the
face on which the solver applies a heat flux. Gmsh runs as a separate program.

## What cannot be read from the drawing

The geometry is the easy part. The model also needs answers that no STEP file contains:

- Which surfaces touch, and how well do they conduct heat? A screwed joint conducts mostly near the screws.
- How much power does each component dissipate?
- Which screws hold a part, and which only secure it?
- How is the device mounted by the customer?

Real assemblies also contain small gaps, overlaps, threads and logos that a mesh does not need and often cannot digest.

These answers can be *proposed*, by rules or by a language model that reads part names and a parts list. A proposal is an assumption, though, and
must stay recognisable as one: every value carries its source, and a result names the assumptions it depends on most. The user then
checks the few that matter instead of all.
