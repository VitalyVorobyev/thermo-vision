// Two cameras on a beam that two posts carry, on a base plate. Lengths in metres.
// gmsh -3 closed-frame.geo -o closed-frame.msh
SetFactory("OpenCASCADE");

Box(1) = {-0.150, -0.030, 0.000, 0.300, 0.060, 0.010}; // base
Box(2) = {-0.150, -0.030, 0.010, 0.020, 0.060, 0.060}; // left post
Box(3) = { 0.130, -0.030, 0.010, 0.020, 0.060, 0.060}; // right post
Box(4) = {-0.150, -0.030, 0.070, 0.300, 0.060, 0.010}; // beam

// A housing is a cup: the sensor sits on its floor, the lens on its rim.
Box(5) = {-0.095, -0.015, 0.080, 0.030, 0.030, 0.01876};
Box(6) = { 0.065, -0.015, 0.080, 0.030, 0.030, 0.01876};
Box(7) = {-0.091, -0.011, 0.086, 0.022, 0.022, 0.020};
Box(8) = { 0.069, -0.011, 0.086, 0.022, 0.022, 0.020};
BooleanDifference{ Volume{5}; Delete; }{ Volume{7}; Delete; }
BooleanDifference{ Volume{6}; Delete; }{ Volume{8}; Delete; }

// Parts that touch share their faces.
BooleanFragments{ Volume{1:6}; Delete; }{}

e = 1e-5;
foot_left()   = Surface In BoundingBox{-0.150-e, -0.030-e, 0.010-e, -0.130+e, 0.030+e, 0.010+e};
foot_right()  = Surface In BoundingBox{ 0.130-e, -0.030-e, 0.010-e,  0.150+e, 0.030+e, 0.010+e};
head_left()   = Surface In BoundingBox{-0.150-e, -0.030-e, 0.070-e, -0.130+e, 0.030+e, 0.070+e};
head_right()  = Surface In BoundingBox{ 0.130-e, -0.030-e, 0.070-e,  0.150+e, 0.030+e, 0.070+e};
mount_left()  = Surface In BoundingBox{-0.095-e, -0.015-e, 0.080-e, -0.065+e, 0.015+e, 0.080+e};
mount_right() = Surface In BoundingBox{ 0.065-e, -0.015-e, 0.080-e,  0.095+e, 0.015+e, 0.080+e};
joints() = {foot_left(), foot_right(), head_left(), head_right(), mount_left(), mount_right()};
back() = Surface In BoundingBox{-0.150-e, -0.030-e, -e, 0.150+e, 0.030+e, e};

Physical Volume("base") = {1};
Physical Volume("post left") = {2};
Physical Volume("post right") = {3};
Physical Volume("beam") = {4};
Physical Volume("housing left") = {5};
Physical Volume("housing right") = {6};

Physical Surface("foot left") = {foot_left()};
Physical Surface("foot right") = {foot_right()};
Physical Surface("head left") = {head_left()};
Physical Surface("head right") = {head_right()};
Physical Surface("mount left") = {mount_left()};
Physical Surface("mount right") = {mount_right()};
Physical Surface("base back") = {back()};
Physical Surface("sensor left") = Surface In BoundingBox{-0.091-e, -0.011-e, 0.086-e, -0.069+e, 0.011+e, 0.086+e};
Physical Surface("sensor right") = Surface In BoundingBox{ 0.069-e, -0.011-e, 0.086-e,  0.091+e, 0.011+e, 0.086+e};
Physical Surface("rim left") = Surface In BoundingBox{-0.095-e, -0.015-e, 0.09876-e, -0.065+e, 0.015+e, 0.09876+e};
Physical Surface("rim right") = Surface In BoundingBox{ 0.065-e, -0.015-e, 0.09876-e,  0.095+e, 0.015+e, 0.09876+e};

// What is left of the outside of each part touches the air.
s() = Abs(Boundary{ Volume{1}; }); s() -= {joints(), back()}; Physical Surface("base air") = {s()};
s() = Abs(Boundary{ Volume{2}; }); s() -= {joints()}; Physical Surface("post left air") = {s()};
s() = Abs(Boundary{ Volume{3}; }); s() -= {joints()}; Physical Surface("post right air") = {s()};
s() = Abs(Boundary{ Volume{4}; }); s() -= {joints()}; Physical Surface("beam air") = {s()};
s() = Abs(Boundary{ Volume{5}; }); s() -= {joints()}; Physical Surface("housing left air") = {s()};
s() = Abs(Boundary{ Volume{6}; }); s() -= {joints()}; Physical Surface("housing right air") = {s()};

MeshSize{ PointsOf{ Volume{1:4}; } } = 0.020;
MeshSize{ PointsOf{ Volume{5:6}; } } = 0.010;
Mesh.ElementOrder = 2;
Mesh.MshFileVersion = 4.1;
