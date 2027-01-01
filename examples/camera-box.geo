// The box assembly of NIST (doi:10.18434/M32146: Box.STP, Plate.STP and Cover.STP) as one STEP file. NIST's terms are in
// camera-box-notice.txt. Changed on 1 January 2027:
// the three parts at their places in the assembly, engraved texts and round holes for screws and pins filled, two blocks for cameras added.
//
//   gmsh -parse_and_exit camera-box.geo -setstring parts folder/of/the/files
//   gmsh -3 mesh-step.geo -setstring step camera-box.step -setnumber size 0.03 -setnumber curved 0 -o camera-box.msh
//
// The folder is relative to this script, or absolute.
SetFactory("OpenCASCADE");
DefineConstant[ parts = {".", Name "parts"} ];
Geometry.OCCTargetUnit = "M"; // joining fails with millimetres
mm = 0.001;
grow = 0.1; // mm: a plug is wider than its hole, so that no two faces coincide

Macro Plug // at x, y from z0 to z1 with the diameter d, in millimetres
  plug = newv;
  Cylinder(plug) = {x * mm, y * mm, z0 * mm, 0, 0, (z1 - z0) * mm, (d / 2 + grow) * mm};
  plugs() += plug;
Return

box() = ShapeFromFile(StrCat(parts, "/Box.STP"));
plugs() = {};
For i In {0:1}
  For j In {0:1}
    x = 5.5 + 141.4 * i; y = 5.5 + 90.6 * j; z0 = 62; z1 = 70; d = 3.3; Call Plug;
    x = 34.4708 + 83.4602 * i; y = 20.7192 + 60.16 * j; z0 = 10.4; z1 = 17.4; d = 3.3; Call Plug;
    x = 20.7192 + 110.9618 * i; y = 20.7192 + 60.1616 * j; z0 = -3; z1 = 11.4; d = 6.6; Call Plug;
    z0 = 11.4; z1 = 17.4; d = 11; Call Plug;
  EndFor
EndFor
text = newv; Box(text) = {4 * mm, 13 * mm, 40 * mm, 0.85 * mm, 76 * mm, 8 * mm};
box() = BooleanUnion{ Volume{box()}; Delete; }{ Volume{plugs()}; Delete; };
box() = BooleanUnion{ Volume{box()}; Delete; }{ Volume{text}; Delete; };

plate() = ShapeFromFile(StrCat(parts, "/Plate.STP"));
plugs() = {};
z0 = 0; z1 = 5;
d = 4; For i In {0:2}
x = 5; y = 25.6 + 10 * i; Call Plug;
x = 50 + 10 * i; y = 5; Call Plug;
EndFor
x = 107.5; y = 31.2; Call Plug;
y = 51.2; Call Plug;
d = 9.5; For i In {0:1}
For j In {0:1}
x = 18.27 + 83.46 * i; y = 5.5 + 60.16 * j; Call Plug;
EndFor
EndFor
d = 5; For i In {0:1}
For j In {0:1}
x = 62.5 + 25 * i; y = 43.7 + 15 * j; Call Plug;
EndFor
EndFor
d = 3; x = 24.4; y = 25.6; Call Plug;
x = 35; y = 30; Call Plug;
x = 45.6; y = 25.6; Call Plug;
text = newv; Box(text) = {56 * mm, 16.5 * mm, 4.15 * mm, 48 * mm, 16 * mm, 0.85 * mm};
plate() = BooleanUnion{ Volume{plate()}; Delete; }{ Volume{plugs()}; Delete; };
plate() = BooleanUnion{ Volume{plate()}; Delete; }{ Volume{text}; Delete; };
Translate {16.2008 * mm, 15.2192 * mm, 17.4 * mm} { Volume{plate()}; }

cover() = ShapeFromFile(StrCat(parts, "/Cover.STP"));
text = newv; Box(text) = {145.2 * mm, 22 * mm, 13 * mm, 0.85 * mm, 58 * mm, 6 * mm};
plugs() = {};
z0 = 0; z1 = 6; d = 4.5; For i In {0:1}
For j In {0:1}
x = 5.5 + 141.4 * i; y = 5.5 + 90.6 * j; Call Plug;
EndFor
EndFor
cover() = BooleanUnion{ Volume{cover()}; Delete; }{ Volume{plugs()}; Delete; };
cover() = BooleanUnion{ Volume{cover()}; Delete; }{ Volume{text}; Delete; };
Translate {0, 0, 70 * mm} { Volume{cover()}; }

// The cameras, 52 mm apart, on the plate and under the window: blocks with a bore for sensor and lens.
For i In {0:1}
  block = newv;
  Box(block) = {(24.2 + 52 * i) * mm, 25.2 * mm, 22.4 * mm, 24 * mm, 24 * mm, 20 * mm};
  bore = newv;
  Cylinder(bore) = {(36.2 + 52 * i) * mm, 37.2 * mm, 28.4 * mm, 0, 0, 14 * mm, 7 * mm};
  BooleanDifference{ Volume{block}; Delete; }{ Volume{bore}; Delete; }
EndFor
Save "camera-box.step";
