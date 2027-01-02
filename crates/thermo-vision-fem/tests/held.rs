//! Which devices with joints that give way have a result, and what is said about the others.

mod common;

use common::bodies::{
    Body, Case, Contact, NEAR, STEEL, assembly, between_walls, centre, contact, on_a_flexure,
};
use common::pocket::{layer, sliding};
use common::*;
use serde_json::Value;
use thermo_fem::mesh::{Elements, Mesh, Triangles};
use thermo_vision_fem::{FemError, MeshedDevice};

/// The same for all parts, unless a test says otherwise.
const EXPANSION: f64 = 11e-6;

fn body(id: &'static str, modulus: f64, boxes: &[([f64; 3], [f64; 3])]) -> Body {
    Body {
        id,
        modulus,
        expansion: EXPANSION,
        boxes: boxes.to_vec(),
    }
}

/// An aluminium bar of 2 mm x 2 mm x 100 mm with a steel strip glued to each long side. One element reaches across the bar, so its nodes off the glue are on one line.
fn in_strips(across: usize) -> Case {
    let (wide, thin) = (0.002, 0.0002);
    let y = [vec![-thin], steps(0.0, wide, across), vec![wide + thin]].concat();
    let glued = |strip, name, axis: usize, at| {
        let (mut low, mut high) = ([-NEAR; 3], [wide + NEAR; 3]);
        (low[0], high[0]) = (-1.0, 1.0);
        (low[axis], high[axis]) = (-1.0, 1.0);
        contact(
            ["bar", strip],
            Plane(name, axis, at, low, high),
            Some(layer(1e13, 1e12)),
        )
    };
    let strip = |id, low, high| body(id, STEEL, &[(low, high)]);
    assembly(
        [&steps(0.0, 0.1, 20), &y, &y],
        &[
            body("bar", 70e9, &[([-1.0, 0.0, 0.0], [1.0, wide, wide])]),
            strip("left", [-1.0, -1.0, 0.0], [1.0, 0.0, wide]),
            strip("right", [-1.0, wide, 0.0], [1.0, 1.0, wide]),
            strip("below", [-1.0, 0.0, -1.0], [1.0, wide, 0.0]),
            strip("above", [-1.0, 0.0, wide], [1.0, wide, 1.0]),
        ],
        &[
            glued("left", "at_left", 1, 0.0),
            glued("right", "at_right", 1, wide),
            glued("below", "at_below", 2, 0.0),
            glued("above", "at_above", 2, wide),
        ],
        &[
            ("bar", Plane("near", 0, 0.0, [-NEAR; 3], [wide + NEAR; 3])),
            (
                "bar",
                Plane(
                    "far",
                    0,
                    0.1,
                    [-1.0, -NEAR, -NEAR],
                    [1.0, wide + NEAR, wide + NEAR],
                ),
            ),
        ],
    )
}

/// Evidence A: a device whose parts all expand by the same `α` has no stress at any one temperature, whatever its shape and stiffness. Every length grows by `α` per kelvin, and
/// nothing turns. What is left is the rounding of the solver, which grows with the difference in stiffness between the joints and the softest part. In the elements, each part is
/// under a load of `E α`, and only the sum is nothing.
#[test]
fn free_expansion_of_slender_and_soft_devices() {
    for (name, case, limit) in [
        (
            "flexure of 0.5 mm",
            on_a_flexure(0.5e-3, [EXPANSION; 2]),
            1e-5,
        ),
        (
            "flexure of 0.15 mm",
            on_a_flexure(0.15e-3, [EXPANSION; 2]),
            1e-4,
        ),
        (
            "flexure of 0.1 mm",
            on_a_flexure(0.1e-3, [EXPANSION; 2]),
            5e-4,
        ),
        ("walls of 1 MPa", between_walls(1e6, [EXPANSION; 2]), 1e-5),
        ("walls of 0.1 MPa", between_walls(1e5, [EXPANSION; 2]), 1e-4),
        ("one element across", in_strips(1), 1e-5),
        ("two elements across", in_strips(2), 1e-5),
    ] {
        let mesh = case.mesh();
        let faces = [0, 1].map(|i| centre(&mesh, &case.map.frames[i].surface));
        let way: [f64; 3] = std::array::from_fn(|i| faces[1][i] - faces[0][i]);
        let size = way.iter().map(|way| way * way).sum::<f64>().sqrt();
        let found = case
            .motions()
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let turns = found[6..9].iter().map(|turn| turn.abs() / EXPANSION);
        let ways = found[9..].iter().zip(way);
        let ways = ways.map(|(found, way)| (found / EXPANSION - way).abs() / size);
        let off = turns.chain(ways).fold(0.0, f64::max);
        println!("{name}: {off:.1e}");
        assert!(off < limit);
    }
}

/// Two blocks of 20 mm on each other in the directions of x and y, at heights of `low`, and maybe a third one on top.
fn stack(holds: [Option<Value>; 2], bodies: [&'static str; 3]) -> Case {
    let on = |place, parts, holds| contact(parts, place, holds);
    let [one, two] = holds;
    let [a, b, c] = bodies;
    assembly(
        [
            &steps(0.0, 0.02, 2),
            &steps(0.0, 0.02, 2),
            &[0.0, 0.01, 0.014, 0.018],
        ],
        &[
            body(a, STEEL, &[(LOW, [1.0, 1.0, 0.01])]),
            body(b, 70e9, &[(LOW, [1.0, 1.0, 0.014])]),
            body(c, 70e9, &[(LOW, HIGH)]),
        ],
        &[
            on(Plane("lower", 2, 0.01, LOW, HIGH), [a, b], one),
            on(Plane("upper", 2, 0.014, LOW, HIGH), [b, c], two),
        ],
        &[
            (a, Plane("below", 2, 0.0, LOW, HIGH)),
            (c, Plane("top", 2, 0.018, LOW, HIGH)),
        ],
    )
}

/// The parts that can move and the joints that let them go. A layer or a bond takes its parts along, and is not to blame.
#[test]
fn what_lets_a_part_go() {
    let glue = || Some(layer(1e13, 1e12));
    let slides = || Some(sliding());
    let check = |case: &Case, parts: &[&str], joints: &[&str]| match case.motions() {
        Err(FemError::LoosePart {
            parts: loose,
            joints: letting,
            motions,
        }) => {
            assert_eq!(loose, parts);
            assert_eq!(letting, joints);
            assert_eq!(motions.len(), 3, "{motions:?}");
        }
        other => panic!("{other:?}"),
    };
    // In both orders of the names, so that no order of the parts can hide a mistake.
    for names in [["a", "b", "c"], ["z", "y", "x"]] {
        let [_, b, c] = names;
        let mut both = [b, c];
        both.sort_unstable();
        check(&stack([slides(), glue()], names), &both, &["lower"]);
        check(&stack([slides(), None], names), &both, &["lower"]);
        check(&stack([glue(), slides()], names), &[c], &["upper"]);
        check(&stack([None, slides()], names), &[c], &["upper"]);
        check(
            &stack([slides(), slides()], names),
            &[b],
            &["lower", "upper"],
        );
    }
    // Without the upper joint in the map, both are one piece of metal there.
    let mut case = stack([slides(), None], ["a", "b", "c"]);
    let mut map = serde_json::to_value(&case.map).unwrap();
    let couplings = map["couplings"].as_array_mut().unwrap();
    couplings.retain(|entry| entry["coupling"] != "upper");
    map["left_out"]["couplings"] = serde_json::json!(["upper"]);
    case.map = common::map(&map);
    check(&case, &["b", "c"], &["lower"]);
}

/// An aluminium block in a steel groove whose flanks slope by `slope` radians to both sides, against a wall at its end. All three faces are flat, slide and go through one point.
fn in_a_groove(slope: f64) -> Case {
    let middle = 0.01;
    let y = [vec![-0.004], steps(0.0, 0.02, 4)].concat();
    let slides = |name, axis, at, low, high| {
        contact(
            ["base", "block"],
            Plane(name, axis, at, low, high),
            Some(sliding()),
        )
    };
    let inside = [-1.0, -NEAR, -1.0];
    let mut block = body("block", 70e9, &[([-1.0, 0.0, 0.0], HIGH)]);
    block.expansion = 2.0 * EXPANSION;
    let mut case = assembly(
        [&steps(0.0, 0.02, 4), &y, &[-0.005, 0.0, 0.005, 0.01]],
        &[block, body("base", STEEL, &[(LOW, HIGH)])],
        &[
            slides("left", 2, 0.0, inside, [middle + NEAR, 1.0, 1.0]),
            slides("right", 2, 0.0, [middle - NEAR, -NEAR, -1.0], HIGH),
            slides("end", 1, 0.0, [-1.0, -1.0, -NEAR], HIGH),
        ],
        &[
            ("base", Plane("below", 2, -0.005, LOW, HIGH)),
            ("block", Plane("top", 2, 0.01, inside, HIGH)),
        ],
    );
    for [x, _, z] in &mut case.data.nodes {
        *z += (*x - middle).abs() * slope.tan();
    }
    case
}

/// Evidence A: both parts expand from the point that their three faces have in common, as if the other one were not there. At a small angle, the solver cannot tell the flanks from the
/// facets of a round seat and refuses the device. That is said in words of the description.
#[test]
fn a_block_in_a_groove() {
    let steep = in_a_groove(40_f64.to_radians());
    let mesh = steep.mesh();
    let [below, top] = ["below", "top"].map(|name| centre(&mesh, name));
    let from = [0.01, 0.0, 0.0];
    let found = steep.motions().unwrap();
    for i in 0..3 {
        let way = EXPANSION * (2.0 * (top[i] - from[i]) - (below[i] - from[i]));
        assert!((found[9 + i] - way).abs() < 1e-7 * 0.02 * EXPANSION);
        assert!(found[6 + i].abs() < 1e-7 * EXPANSION);
    }
    match in_a_groove(15_f64.to_radians()).motions() {
        Err(FemError::DoubtfulSeat { joints, parts, .. }) => {
            assert_eq!(joints, ["left", "right"]);
            assert_eq!(parts, ["block"]);
        }
        other => panic!("{other:?}"),
    }
}

/// Five plates on each other. The first two are bonded on one half of their face and slide on the other, the third one slides on the second, a layer holds the fourth on it, and the
/// last one is bonded to that, with a coupling or without one. The regions come in this order or in the opposite one.
fn tower(last_in_map: bool, upwards: bool) -> Case {
    let names = ["a", "b", "c", "d", "e"];
    let high = |i: usize| 0.002 * i as f64;
    let z: Vec<f64> = (0..=5).map(high).collect();
    let mut bodies: Vec<Body> = (0..5)
        .map(|i| {
            let (low, top) = ([-1.0, -1.0, high(i)], [1.0, 1.0, high(i + 1)]);
            body(names[i], STEEL, &[(low, top)])
        })
        .collect();
    if !upwards {
        bodies.reverse();
    }
    let half = 0.01;
    let on = |name, level: usize, holds| {
        let parts = [names[level - 1], names[level]];
        contact(parts, Plane(name, 2, high(level), LOW, HIGH), holds)
    };
    let contacts = [
        contact(
            ["a", "b"],
            Plane("held", 2, high(1), LOW, [half + NEAR, 1.0, 1.0]),
            None,
        ),
        contact(
            ["a", "b"],
            Plane("beside", 2, high(1), [half - NEAR, -1.0, -1.0], HIGH),
            Some(sliding()),
        ),
        on("slides", 2, Some(sliding())),
        on("glued", 3, Some(layer(1e13, 1e12))),
        Contact {
            left_out: !last_in_map,
            ..on("bonded", 4, None)
        },
    ];
    assembly(
        [&steps(0.0, 0.02, 2), &steps(0.0, 0.02, 2), &z],
        &bodies,
        &contacts,
        &[
            ("a", Plane("below", 2, 0.0, LOW, HIGH)),
            ("e", Plane("top", 2, high(5), LOW, HIGH)),
        ],
    )
}

/// Everything that is fixed to a loose part goes with it, also over several joints. A joint that slides elsewhere has no part in it.
#[test]
fn a_chain_of_loose_parts() {
    for (last_in_map, upwards) in [(true, true), (true, false), (false, true), (false, false)] {
        match tower(last_in_map, upwards).motions() {
            Err(FemError::LoosePart { parts, joints, .. }) => {
                assert!(parts == ["c", "d", "e"] || parts == ["a", "b"], "{parts:?}");
                assert_eq!(joints, ["slides"]);
            }
            other => panic!("{other:?}"),
        }
    }
}

/// A part is loose against the large one that the others lie on, whichever comes first in the mesh.
#[test]
fn the_small_part_is_loose() {
    for table_first in [true, false] {
        let table = || body("table", STEEL, &[(LOW, [1.0, 1.0, 0.01])]);
        let block = || body("block", STEEL, &[([0.0, 0.0, 0.01], [0.01, 0.01, 1.0])]);
        let bodies = if table_first {
            [table(), block()]
        } else {
            [block(), table()]
        };
        let case = assembly(
            [
                &steps(0.0, 0.1, 10),
                &steps(0.0, 0.1, 10),
                &[0.0, 0.01, 0.02],
            ],
            &bodies,
            &[contact(
                ["table", "block"],
                Plane("slides", 2, 0.01, LOW, [0.01 + NEAR, 0.01 + NEAR, 1.0]),
                Some(sliding()),
            )],
            &[
                ("table", Plane("below", 2, 0.0, LOW, HIGH)),
                ("block", Plane("top", 2, 0.02, LOW, HIGH)),
            ],
        );
        match case.motions() {
            Err(FemError::LoosePart { parts, .. }) => assert_eq!(parts, ["block"]),
            other => panic!("{other:?}"),
        }
    }
}

/// A cube of 10 mm on a floor, and two posts of the floor that it touches along two of its edges only.
fn between_posts(holds: Option<Value>) -> Case {
    let edge = 0.01;
    let x = [vec![-0.005], steps(0.0, edge, 2), vec![0.015]].concat();
    let z = [vec![-0.005], steps(0.0, edge, 2)].concat();
    let (low, high) = ([-NEAR; 3], [edge + NEAR; 3]);
    assembly(
        [&x, &x, &z],
        &[
            body("cube", 70e9, &[([0.0; 3], [edge; 3])]),
            body(
                "floor",
                STEEL,
                &[
                    (LOW, [1.0, 1.0, 0.0]),
                    ([-1.0; 3], [0.0, 0.0, 1.0]),
                    ([edge, edge, -1.0], HIGH),
                ],
            ),
        ],
        &[contact(
            ["floor", "cube"],
            Plane("on_floor", 2, 0.0, low, high),
            holds,
        )],
        &[
            ("floor", Plane("below", 2, -0.005, LOW, HIGH)),
            ("cube", Plane("top", 2, edge, low, high)),
        ],
    )
}

/// An edge without a joint would hold a part like a hinge, the less the smaller the elements are. So it is refused if a joint of the device gives way. Without such a joint,
/// nothing changes: such edges are bonded.
#[test]
fn a_common_edge_outside_of_the_joints() {
    match between_posts(Some(sliding())).motions() {
        Err(FemError::CommonEdge { parts, at }) => {
            assert_eq!(parts, ["cube", "floor"]);
            assert!(at[0] == at[1] && (at[0] == 0.0 || at[0] == 0.01) && at[2] > 0.0);
        }
        other => panic!("{other:?}"),
    }
    assert!(between_posts(Some(layer(1e13, 1e12))).motions().is_err());
    assert!(between_posts(None).motions().is_ok());
}

/// Two blocks that touch only along a line, both on faces of a third one that fills the angle between them, `a` beside it and `b` below it. The coupling `line` is between them.
/// A layer holds a lid on the third one.
fn around_a_corner(holds: Option<Value>, left_out: bool) -> Case {
    let on_c = |part, place, holds| Contact {
        left_out,
        ..contact([part, "c"], place, holds)
    };
    let x = [-0.01, 0.0, 0.01];
    let outside = [0.0, -1.0, 0.01];
    assembly(
        [&x, &steps(0.0, 0.01, 2), &[-0.01, 0.0, 0.01, 0.015]],
        &[
            body("a", 70e9, &[([-1.0, -1.0, 0.0], [0.0, 1.0, 0.01])]),
            body("b", 70e9, &[([0.0, -1.0, -1.0], [1.0, 1.0, 0.0])]),
            body("c", STEEL, &[([0.0, -1.0, 0.0], [1.0, 1.0, 0.01])]),
            body("lid", STEEL, &[(outside, HIGH)]),
        ],
        &[
            on_c(
                "a",
                Plane("beside", 0, 0.0, [-1.0, -1.0, 0.0], [1.0, 1.0, 0.01]),
                holds.clone(),
            ),
            on_c("b", Plane("below", 2, 0.0, [0.0, -1.0, -1.0], HIGH), holds),
            contact(
                ["lid", "c"],
                Plane("lid", 2, 0.01, outside, HIGH),
                Some(layer(1e13, 1e12)),
            ),
            Contact {
                left_out: true,
                ..contact(
                    ["a", "b"],
                    Plane("line", 1, 0.0, LOW, HIGH),
                    Some(sliding()),
                )
            },
        ],
        &[
            ("lid", Plane("top", 2, 0.015, LOW, HIGH)),
            ("a", Plane("end", 0, -0.01, LOW, HIGH)),
        ],
    )
}

/// Parts that meet at the end of a joint do not hold each other there, because each has nodes of its own, whether the joint gives way or not. And where a third part links both
/// without a coupling, all are one piece of metal. Neither is a hinge, and no joint is missing.
#[test]
fn parts_that_meet_at_a_joint() {
    for holds in [Some(layer(1e13, 1e12)), None] {
        // The coupling between `a` and `b` slides, but they have no common face, so it can be left out.
        around_a_corner(holds, false).motions().unwrap();
    }
    let case = around_a_corner(None, true);
    let mesh = case.mesh();
    let meshed = MeshedDevice::new(&case.device, &case.map, &mesh).unwrap();
    assert_eq!(meshed.seamless().len(), 2);
}

/// A table with two posts under a plate. The left post is one joint, and the right one, which touches the plate or ends 0.1 mm below it, is another that the map leaves out.
fn on_two_posts(left: Option<Value>, touches: bool) -> Case {
    let right = if touches { 0.0101 } else { 0.01 };
    assembly(
        [
            &[0.0, 0.005, 0.015, 0.02],
            &steps(0.0, 0.02, 2),
            &[-0.005, 0.0, 0.01, 0.0101, 0.015],
        ],
        &[
            body(
                "table",
                STEEL,
                &[
                    (LOW, [1.0, 1.0, 0.0]),
                    (LOW, [0.005, 1.0, 0.0101]),
                    ([0.015, 0.0, 0.0], [1.0, 1.0, right]),
                ],
            ),
            body("plate", 70e9, &[([0.0, 0.0, 0.0101], HIGH)]),
        ],
        &[
            contact(
                ["table", "plate"],
                Plane("left", 2, 0.0101, LOW, [0.005 + NEAR, 1.0, 1.0]),
                left,
            ),
            Contact {
                left_out: true,
                ..contact(
                    ["plate", "table"],
                    Plane("right", 2, 0.0101, [0.015 - NEAR, -1.0, -1.0], HIGH),
                    Some(layer(1e12, 1e11)),
                )
            },
        ],
        &[
            ("table", Plane("below", 2, -0.005, LOW, HIGH)),
            ("plate", Plane("top", 2, 0.015, LOW, HIGH)),
        ],
    )
}

/// A joint between the same two parts as another one is left out. It counts only where the parts touch without a joint.
#[test]
fn a_second_joint_that_was_left_out() {
    for left in [None, Some(layer(1e13, 1e12))] {
        on_two_posts(left.clone(), false).motions().unwrap();
        assert_eq!(
            on_two_posts(left, true).motions().unwrap_err(),
            FemError::JointLeftOut {
                coupling: "right".to_owned()
            }
        );
    }
}

/// Two parallel faces at different heights that look the same way can slide, but not as one joint: no plane goes through both.
#[test]
fn two_heights_are_no_flat_face() {
    let with_right_post = |height: f64| {
        let posts = [
            ([0.0; 3], [0.005, 1.0, 0.01]),
            ([0.015, 0.0, 0.0], [1.0, 1.0, height]),
            (LOW, [1.0, 1.0, 0.0]),
        ];
        let right = [0.015 - NEAR, -1.0, -1.0];
        let mut case = assembly(
            [
                &[0.0, 0.005, 0.015, 0.02],
                &steps(0.0, 0.02, 2),
                &[-0.005, 0.0, 0.006, 0.01, 0.015],
            ],
            &[
                body("table", STEEL, &posts),
                body(
                    "plate",
                    70e9,
                    &[([0.0, 0.0, 0.01], HIGH), ([0.015, 0.0, height], HIGH)],
                ),
            ],
            &[contact(
                ["table", "plate"],
                Plane("left", 2, 0.01, LOW, [0.005 + NEAR, 1.0, 1.0]),
                Some(sliding()),
            )],
            &[
                ("table", Plane("below", 2, -0.005, LOW, HIGH)),
                ("plate", Plane("top", 2, 0.015, LOW, HIGH)),
                // Only to get its faces.
                ("table", Plane("right", 2, height, right, HIGH)),
            ],
        );
        let (_, more) = case.data.surfaces.pop().unwrap();
        let mut surfaces = case.data.surfaces.iter_mut();
        let (_, joint) = surfaces.find(|(name, _)| name == "left").unwrap();
        if let (Triangles::Tri6(joint), Triangles::Tri6(more)) = (joint, more) {
            joint.extend(more);
        }
        let mut map = serde_json::to_value(&case.map).unwrap();
        map["frames"].as_array_mut().unwrap().pop();
        map["left_out"]["frames"]
            .as_array_mut()
            .unwrap()
            .push("right".into());
        case.map = common::map(&map);
        case.motions().unwrap_err()
    };
    // Flat, and only loose.
    let flat = with_right_post(0.01);
    assert!(matches!(flat, FemError::LoosePart { .. }), "{flat}");
    match with_right_post(0.006) {
        FemError::SlidesOnCurve {
            angle, distance, ..
        } => {
            assert!(angle < 1e-12);
            // The plane is in the middle of both heights.
            assert!((distance - 0.002).abs() < 1e-9, "{distance}");
        }
        other => panic!("{other}"),
    }
}

/// A steel block that slides on a floor, and that the softest glue of any table holds at one side, or nothing.
fn on_a_floor(at_side: bool) -> Case {
    let edge = 0.02;
    let grid = [vec![-0.005], steps(0.0, edge, 6)].concat();
    let mut contacts = vec![contact(
        ["walls", "block"],
        Plane("floor", 2, 0.0, [-NEAR, -1.0, -1.0], HIGH),
        Some(sliding()),
    )];
    let mut walls = vec![(LOW, [1.0, 1.0, 0.0])];
    if at_side {
        walls.push((LOW, [0.0, 1.0, 1.0]));
        contacts.push(contact(
            ["walls", "block"],
            Plane("side", 0, 0.0, [-1.0, -1.0, -NEAR], HIGH),
            Some(layer(1.4e9, 1.4e9)),
        ));
    }
    let mut block = body("block", 70e9, &[([0.0; 3], HIGH)]);
    block.expansion = 23e-6;
    assembly(
        [&grid, &steps(0.0, edge, 6), &grid],
        &[body("walls", STEEL, &walls), block],
        &contacts,
        &[
            ("walls", Plane("below", 2, -0.005, LOW, HIGH)),
            ("block", Plane("top", 2, edge, [-NEAR, -1.0, -1.0], HIGH)),
        ],
    )
}

/// A mesh file with few digits has faces that are not quite flat. They must hold neither a part that is loose, nor one that only soft glue holds. An error of 10⁻⁸ m on edges of
/// 3.3 mm is the same as that of single precision, 4 · 10⁻⁹ m at 0.1 m from the origin, on edges of 1.2 mm.
#[test]
fn a_mesh_with_few_digits() {
    let off = 1e-8;
    let loose = on_a_floor(false).shaken(off).motions().unwrap_err();
    assert!(matches!(loose, FemError::LoosePart { .. }), "{loose}");
    let exact = on_a_floor(true).motions().unwrap();
    let found = on_a_floor(true).shaken(off).motions().unwrap();
    let size = exact[9..]
        .iter()
        .fold(0.0_f64, |size, way| size.max(way.abs()));
    let apart = (6..12).map(|i| (found[i] - exact[i]).abs() * if i < 9 { 0.02 } else { 1.0 });
    let apart = apart.fold(0.0, f64::max) / size;
    println!("{apart:.1e}");
    // Without putting the nodes on the plane, it is a thousand times more.
    assert!(apart < 1e-5);
    // Ten times worse is no flat face any more.
    let bent = on_a_floor(true).shaken(10.0 * off).motions().unwrap_err();
    assert!(matches!(bent, FemError::SlidesOnCurve { .. }), "{bent}");
}

/// The same in single precision, as some programs write it, for a device of 0.1 m that lies askew. Edges of 1 mm are the shortest that it can have.
#[test]
fn single_precision() {
    let mut case = on_a_flat_plate(20);
    let turn = nalgebra::Rotation3::from_euler_angles(0.3, 0.7, 1.1);
    for node in &mut case.data.nodes {
        let moved = turn * nalgebra::Vector3::from(*node) + nalgebra::Vector3::new(0.05, 0.1, 0.02);
        *node = moved.map(|x| f64::from(x as f32)).into();
    }
    let mesh = Mesh::new(case.data).unwrap();
    MeshedDevice::new(&case.device, &case.map, &mesh).unwrap();
}

/// Two plates of 20 mm x 20 mm x 1 mm that slide on each other.
fn on_a_flat_plate(count: usize) -> Case {
    assembly(
        [
            &steps(0.0, 0.02, count),
            &steps(0.0, 0.02, count),
            &[0.0, 0.001, 0.002],
        ],
        &[
            body("low", STEEL, &[(LOW, [1.0, 1.0, 0.001])]),
            body("high", 70e9, &[(LOW, HIGH)]),
        ],
        &[contact(
            ["low", "high"],
            Plane("slides", 2, 0.001, LOW, HIGH),
            Some(sliding()),
        )],
        &[("low", Plane("below", 2, 0.0, LOW, HIGH))],
    )
}

/// A cap is bonded to one of two arms of a part, and both arms touch along a vertical edge. That the cap also has this edge in common with the other arm says nothing, whatever
/// element comes first in the file.
#[test]
fn a_cap_at_an_edge_of_one_part() {
    let x = steps(0.0, 0.02, 2);
    let high = [0.01 + NEAR, 0.01 + NEAR, 1.0];
    let build = || {
        let under = Plane("under", 2, 0.0, [0.01 - NEAR, 0.01 - NEAR, -1.0], HIGH);
        assembly(
            [&x, &x, &[-0.01, -0.005, 0.0, 0.01]],
            &[
                body("lid", 70e9, &[(LOW, [1.0, 1.0, -0.005])]),
                body(
                    "arm",
                    STEEL,
                    &[
                        (LOW, [1.0, 1.0, 0.0]),
                        ([-1.0, -1.0, 0.0], [0.01, 0.01, 1.0]),
                    ],
                ),
                body("cap", 70e9, &[([0.01, 0.01, 0.0], HIGH)]),
            ],
            &[
                contact(
                    ["lid", "arm"],
                    Plane("lid", 2, -0.005, LOW, HIGH),
                    Some(layer(1e13, 1e12)),
                ),
                Contact {
                    left_out: true,
                    ..contact(["cap", "arm"], under, None)
                },
            ],
            &[
                ("lid", Plane("below", 2, -0.01, LOW, HIGH)),
                ("arm", Plane("top", 2, 0.01, LOW, high)),
            ],
        )
    };
    for arm_first in [false, true] {
        let mut case = build();
        let Elements::Tet10(all) = &mut case.data.elements else {
            unreachable!()
        };
        let nodes = &case.data.nodes;
        let mean = |element: &[usize; 10], axis: usize| {
            element[..4]
                .iter()
                .map(|&node| nodes[node][axis])
                .sum::<f64>()
                / 4.0
        };
        // Half of the block above the corner belongs to the arm.
        let beside = |element: &[usize; 10]| {
            let [x, y, z] = [0, 1, 2].map(|axis| mean(element, axis));
            x > 0.01 && y > 0.01 && z > 0.0 && x > y
        };
        let (of_arm, others): (Vec<usize>, Vec<usize>) =
            (0..all.len()).partition(|&element| beside(&all[element]));
        let order = if arm_first {
            [of_arm.clone(), others].concat()
        } else {
            [others, of_arm.clone()].concat()
        };
        for (name, elements) in &mut case.data.regions {
            elements.retain(|element| !of_arm.contains(element));
            if name == "arm" {
                elements.extend(&of_arm);
            }
            for element in elements {
                *element = order.iter().position(|old| old == element).unwrap();
            }
        }
        *all = order.iter().map(|&old| all[old]).collect();
        case.motions().unwrap();
    }
}
