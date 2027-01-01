// A closed housing of our own: a tray with a lid on its back, a circuit board on four spacers from the lid, and two cameras behind the front wall.
//
//   gmsh -3 closed-housing.geo -o closed-housing.msh
//   gmsh -3 closed-housing.geo -setnumber size 0.008 -o finer.msh
//
// The origin is in the middle of the inner side of the front wall. x goes to the right and y down for somebody behind the cameras, z to the scene.
// The mesh has a name for each part, and "face 1", "face 2" and so on for the faces.
SetFactory("OpenCASCADE");
DefineConstant[ size = {0.016, Name "size"} ]; // largest element in metres
mm = 0.001;

wide = 180 * mm; high = 70 * mm; deep = 60 * mm; // the tray, outside
wall = 3 * mm;
inner = deep - wall; // from the front wall to the lid
spacer = 15 * mm;
board = 1.6 * mm;
split = -inner + spacer + board / 2; // the middle plane of the board

// The tray is open at the back. It is cut in the plane of the board, so that the air in front of the board and the air behind it touch different faces.
Box(1) = {-wide / 2, -high / 2, -inner, wide, high, inner + split};
Box(2) = {-wide / 2, -high / 2, split, wide, high, wall - split};
Box(3) = {-wide / 2 + wall, -high / 2 + wall, -inner, wide - 2 * wall, high - 2 * wall, inner + split};
Box(4) = {-wide / 2 + wall, -high / 2 + wall, split, wide - 2 * wall, high - 2 * wall, -split};
// The openings for the cameras, as wide as the bore of the lens.
For i In {0:1}
  Cylinder(5 + i) = {(-60 + 120 * i) * mm, 0, 0, 0, 0, wall, 7 * mm};
EndFor
BooleanDifference(10) = { Volume{1}; Delete; }{ Volume{3}; Delete; };
BooleanDifference(11) = { Volume{2}; Delete; }{ Volume{4, 5, 6}; Delete; };

Box(20) = {-wide / 2, -high / 2, -inner - wall, wide, high, wall}; // the lid

Box(30) = {-75 * mm, -25 * mm, -inner + spacer, 150 * mm, 50 * mm, board};
For i In {0:3} // 6 mm x 6 mm, in the corners of the board
  Box(40 + i) = {(-73 + 140 * (i % 2)) * mm, (i < 2 ? -23 : 17) * mm, -inner, 6 * mm, 6 * mm, spacer};
EndFor

// The cameras are blocks with a bore for the lens and a smaller one with the sensor at its end.
For i In {0:1}
  x = (-60 + 120 * i) * mm;
  Box(50 + i) = {x - 15 * mm, -15 * mm, -22 * mm, 30 * mm, 30 * mm, 22 * mm};
  Cylinder(60 + i) = {x, 0, -12 * mm, 0, 0, 12 * mm, 7 * mm};
  Cylinder(70 + i) = {x, 0, -18.76 * mm, 0, 0, 6.76 * mm, 5 * mm};
  BooleanDifference(80 + i) = { Volume{50 + i}; Delete; }{ Volume{60 + i, 70 + i}; Delete; };
EndFor

// Parts that touch share their faces.
BooleanFragments{ Volume{:}; Delete; }{}
Physical Volume("tray") = {10, 11};
Physical Volume("lid") = {20};
Physical Volume("board") = {30};
Physical Volume("spacers") = {40:43};
Physical Volume("camera left") = {80};
Physical Volume("camera right") = {81};
faces() = Surface{:};
For i In {0:#faces()-1}
  Physical Surface(Sprintf("face %g", faces(i))) = {faces(i)};
EndFor

// Smaller elements in the lid around the feet of the spacers: the board pushes there when it gets longer, and the lid bends.
For i In {0:3}
  x = (-70 + 140 * (i % 2)) * mm; y = (i < 2 ? -20 : 20) * mm;
  Field[1 + i] = Box;
  Field[1 + i].VIn = size / 3;
  Field[1 + i].VOut = size;
  Field[1 + i].XMin = x - 15 * mm; Field[1 + i].XMax = x + 15 * mm;
  Field[1 + i].YMin = y - 15 * mm; Field[1 + i].YMax = y + 15 * mm;
  Field[1 + i].ZMin = -inner - 1.1 * wall; Field[1 + i].ZMax = -inner + 0.1 * wall;
EndFor
Field[5] = Min;
Field[5].FieldsList = {1:4};
Background Field = 5;
Mesh.MeshSizeMax = size;
Mesh.ElementOrder = 2;
Mesh.SecondOrderLinear = 1; // straight edges: next to the small bores, curved elements would fold
Mesh.MshFileVersion = 4.1;
