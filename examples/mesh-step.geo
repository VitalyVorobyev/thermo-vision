// A mesh of any STEP file: quadratic tetrahedra, lengths in metres, parts that touch share their faces. Each solid and each face is a
// group of its own ("solid 1", "face 12"). The numbers change with the file: a mesh map finds the groups by their place.
//
//   gmsh -3 mesh-step.geo -setstring step device.step -setnumber size 0.01 -o device.msh
SetFactory("OpenCASCADE");
DefineConstant[ step = {"device.step", Name "step"} ];
DefineConstant[ size = {0.01, Name "size"} ]; // largest element in metres
DefineConstant[ curved = {1, Name "curved"} ]; // 0: straight edges. Small fillets can fold curved elements.
Geometry.OCCTargetUnit = "M";
v() = ShapeFromFile(step);
BooleanFragments{ Volume{:}; Delete; }{}

v() = Volume{:};
For i In {0:#v()-1}
  Physical Volume(Sprintf("solid %g", v(i)), v(i)) = {v(i)};
EndFor
s() = Surface{:};
For i In {0:#s()-1}
  Physical Surface(Sprintf("face %g", s(i)), s(i)) = {s(i)};
EndFor

Mesh.MeshSizeMax = size;
Mesh.ElementOrder = 2;
Mesh.SecondOrderLinear = 1 - curved;
Mesh.MshFileVersion = 4.1;
