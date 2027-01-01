//! Radiation between the walls of a cavity.

/// A surface of a cavity: one of its walls, a piece of a wall, or a body inside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CavitySurface<'a> {
    /// Area in m², positive.
    pub area: f64,
    /// Emissivity in the infrared, 0 to 1.
    pub emissivity: f64,
    /// Surfaces with the same name are pieces of one flat wall, which do not see each other. Without a name, the surface is a wall of its own.
    pub wall: Option<&'a str>,
}

/// The pairs of surfaces of a cavity that exchange heat by radiation, each with the area `G` in m² for which the heat is `σ G (T_i⁴ − T_j⁴)`.
/// A pair without exchange may be missing or have the area 0.
///
/// # Between the walls
///
/// Every wall has the resistance `R = ((1 − ε) / ε + 1 / F) / A` to a radiant temperature that all of them share. The first term belongs to the grey
/// surface, and `1 / F` to the way from there to the others, for which only the areas are needed:
///
/// | Areas | `1 / F` |
/// |---|---|
/// | no wall as large as the others together | Carroll's mean radiant temperature, `F = 1 / (1 − A F / Σ A F)` |
/// | one wall as large as the others together, or larger | 0 for this wall, 1 for the others: they see nothing else |
///
/// What one wall gives, the others take, so the radiant temperature can be eliminated. This leaves `1 / G = R_i + R_j + R_i R_j Σ 1 / R_k` over the
/// other walls `k`, which also holds if one of the resistances is zero, as that of a black wall in the last row.
///
/// # Pieces of a wall
///
/// The same radiation arrives everywhere on a wall, so a piece takes part in the exchange with the other walls in proportion to its area times
/// its emissivity. Pieces of one temperature act like the undivided wall. Between themselves, they only exchange what the other walls reflect
/// from one to the other. That is nothing if these are black, unless the divided wall is larger than all others together and so sees itself.
///
/// A surface whose temperature varies can be treated alike: at a point, it gives its mean heat per area and `ε σ` times the difference of `T⁴` there from
/// its mean over the surface.
///
/// # Validity
///
/// All surfaces are grey and diffuse, and there are at least two walls. Two walls of one temperature each, and bodies that see only the wall around
/// them, get exactly the heat of the radiosity method. For the six walls of a box up to 10 : 1 : 1 the heat differs by a few percent, and by about a
/// tenth at most. What hides walls from each other is not known here: with a wide board in the box, radiation between painted walls is off by up to
/// 40 %, while that of a hot board itself is right within a few percent. Nor is known which piece of a wall is nearer to which
/// piece of another: a hot half of a lid warms both halves of a near floor alike.
///
/// ```
/// use thermo_vision_graph::{CavitySurface, cavity_exchange};
///
/// // Two parallel plates: A / (1/ε₁ + 1/ε₂ − 1).
/// let plate = |emissivity| CavitySurface { area: 0.01, emissivity, wall: None };
/// let found = cavity_exchange(&[plate(0.9), plate(0.1)]);
/// assert_eq!((found.len(), found[0].0), (1, [0, 1]));
/// assert!((found[0].1 - 0.01 / (1.0 / 0.9 + 1.0 / 0.1 - 1.0)).abs() < 1e-16);
/// ```
#[must_use]
pub fn cavity_exchange(surfaces: &[CavitySurface<'_>]) -> Vec<([usize; 2], f64)> {
    let walls = walls(surfaces);
    let areas: Vec<f64> = walls.iter().map(|wall| wall.area).collect();
    let resistances: Vec<f64> = walls
        .iter()
        .zip(ways_to_the_others(&areas))
        .map(|(wall, way)| (wall.reflecting / wall.absorbing + way) / wall.area)
        .collect();
    // A mirror has an infinite resistance and takes no part.
    let active: Vec<usize> = (0..walls.len())
        .filter(|&wall| resistances[wall].is_finite())
        .collect();
    let between = |a: usize, b: usize| {
        let others = active.iter().filter(|&&other| other != a && other != b);
        let others: f64 = others.map(|&other| 1.0 / resistances[other]).sum();
        // In this order, because the product of two very large resistances has no number.
        let resistance =
            resistances[a] + resistances[b] + resistances[a] * (resistances[b] * others);
        1.0 / resistance
    };

    let share = |wall: usize, piece: usize| {
        let CavitySurface {
            area, emissivity, ..
        } = surfaces[piece];
        area * emissivity / walls[wall].absorbing
    };
    let mut pairs = Vec::new();
    for (position, &a) in active.iter().enumerate() {
        let pieces = &walls[a].pieces;
        if pieces.len() > 1 {
            let others = active.iter().filter(|&&other| other != a);
            let given: f64 = others.map(|&other| between(a, other)).sum();
            // The heat that the wall emits and gets back. It is never negative, apart from rounding.
            let returned = (walls[a].absorbing - given).max(0.0);
            for (place, &i) in pieces.iter().enumerate() {
                for &j in &pieces[place + 1..] {
                    pairs.push(([i, j], returned * share(a, i) * share(a, j)));
                }
            }
        }
        for &b in &active[position + 1..] {
            let area = between(a, b);
            for &i in pieces {
                for &j in &walls[b].pieces {
                    pairs.push(([i, j], area * share(a, i) * share(b, j)));
                }
            }
        }
    }
    pairs
}

/// A wall with its pieces.
struct Wall {
    area: f64,
    /// Sum of the areas times the emissivities.
    absorbing: f64,
    /// Sum of the areas times what the emissivities leave of 1.
    reflecting: f64,
    /// Positions of the pieces among the surfaces.
    pieces: Vec<usize>,
}

/// The walls of a cavity, in the order of their first pieces.
fn walls(surfaces: &[CavitySurface<'_>]) -> Vec<Wall> {
    let mut walls: Vec<Wall> = Vec::new();
    for (position, surface) in surfaces.iter().enumerate() {
        let same = |wall: &&mut Wall| {
            surface.wall.is_some() && surfaces[wall.pieces[0]].wall == surface.wall
        };
        let absorbing = surface.area * surface.emissivity;
        let reflecting = surface.area * (1.0 - surface.emissivity);
        if let Some(wall) = walls.iter_mut().find(same) {
            wall.area += surface.area;
            wall.absorbing += absorbing;
            wall.reflecting += reflecting;
            wall.pieces.push(position);
        } else {
            walls.push(Wall {
                area: surface.area,
                absorbing,
                reflecting,
                pieces: vec![position],
            });
        }
    }
    walls
}

/// `1 / F` of every wall.
///
/// With `p = A F / S` and `S = Σ A F`, Carroll's equation is `p (1 − p) = A / S`, and `1 / F = 1 − p`. So `p` is one of the two roots
/// `(1 ∓ √(1 − 4 A / S)) / 2`, and `Σ p = 1` is one equation for `1 / S`. Only the largest wall can have the larger root.
fn ways_to_the_others(walls: &[f64]) -> Vec<f64> {
    let areas = || walls.iter().copied();
    let largest = areas().fold(0.0, f64::max);
    let Some(big) = areas().position(|area| area == largest) else {
        return Vec::new();
    };
    let others = || areas().enumerate().filter(|(wall, _)| *wall != big);
    if largest >= others().map(|(_, area)| area).sum() {
        return (0..walls.len())
            .map(|wall| if wall == big { 0.0 } else { 1.0 })
            .collect();
    }

    // The smaller root, without a difference of two numbers near 1. `inverse` is the largest area over S.
    let small = |area: f64, inverse: f64| {
        let x = area / largest * inverse;
        2.0 * x / (1.0 + (1.0 - 4.0 * x).max(0.0).sqrt())
    };
    let sum = |inverse: f64| others().map(|(_, area)| small(area, inverse)).sum::<f64>();
    // At a quarter, both roots of the largest wall are 1/2.
    let (mut low, mut high) = (0.0, 0.25);
    let has_larger_root = sum(high) < 0.5;
    loop {
        let middle = 0.5 * (low + high);
        if middle <= low || middle >= high {
            break;
        }
        let of_big = small(largest, middle);
        // `Σ p − 1` rises with the inverse if all roots are the smaller ones, and falls in the other case.
        let is_low = if has_larger_root {
            sum(middle) > of_big
        } else {
            sum(middle) + of_big < 1.0
        };
        if is_low {
            low = middle;
        } else {
            high = middle;
        }
    }
    areas()
        .enumerate()
        .map(|(wall, area)| {
            let root = small(area, high);
            if wall == big && has_larger_root {
                root
            } else {
                1.0 - root
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The definition, `F = 1 / (1 − A F / Σ A F)`, for walls of any order and size.
    #[test]
    fn the_factors_fulfil_their_definition() {
        for areas in [
            &[1.0; 6][..],
            &[1.0; 3],
            &[3.0, 2.0, 2.0],
            &[2.0, 3.0, 2.0],
            &[4.0, 1.0, 2.0, 2.0],
            &[0.024, 0.024, 0.006, 0.006, 0.004, 0.004],
            &[1e-9, 2e-9, 1.5e-9],
            &[1.0, 1.0, 1e-6],
            &[1.999_999, 1.0, 1.0],
        ] {
            let factors: Vec<f64> = ways_to_the_others(areas)
                .iter()
                .map(|way| 1.0 / way)
                .collect();
            let sum: f64 = areas.iter().zip(&factors).map(|(a, f)| a * f).sum();
            for (area, factor) in areas.iter().zip(&factors) {
                let expected = 1.0 / (1.0 - area * factor / sum);
                // The last case divides by 1e-6.
                assert!(
                    (factor / expected - 1.0).abs() < 1e-8,
                    "{areas:?}: {factor} {expected}"
                );
            }
        }
    }

    /// Evidence A: in a cube, symmetry gives `p = 1/6` by hand. For three equal walls it is 1/3.
    #[test]
    fn equal_walls() {
        for way in ways_to_the_others(&[0.01; 6]) {
            assert!((way - 5.0 / 6.0).abs() < 1e-14, "{way}");
        }
        for way in ways_to_the_others(&[7.0; 3]) {
            assert!((way - 2.0 / 3.0).abs() < 1e-14, "{way}");
        }
    }

    #[test]
    fn a_wall_around_the_others() {
        assert_eq!(ways_to_the_others(&[0.1, 5.0, 0.2]), [1.0, 0.0, 1.0]);
        assert_eq!(ways_to_the_others(&[2.0, 1.0, 1.0]), [0.0, 1.0, 1.0]);
        // The limit from the other side: no jump for three or more walls.
        let near = ways_to_the_others(&[2.0 - 1e-6, 1.0, 1.0]);
        assert!(near[0] < 1e-5 && near[1] > 1.0 - 1e-5, "{near:?}");
    }

    fn wall(area: f64, emissivity: f64) -> CavitySurface<'static> {
        CavitySurface {
            area,
            emissivity,
            wall: None,
        }
    }

    fn piece(name: &str, area: f64, emissivity: f64) -> CavitySurface<'_> {
        CavitySurface {
            area,
            emissivity,
            wall: Some(name),
        }
    }

    /// The heat that each surface gives, for `σ T⁴` of each.
    fn heat(surfaces: &[CavitySurface<'_>], powers: &[f64]) -> Vec<f64> {
        let mut heat = vec![0.0; surfaces.len()];
        for ([i, j], area) in cavity_exchange(surfaces) {
            heat[i] += area * (powers[i] - powers[j]);
            heat[j] -= area * (powers[i] - powers[j]);
        }
        heat
    }

    /// Evidence A: two walls exchange `σ (T₁⁴ − T₂⁴) / ((1 − ε₁) / (ε₁ A₁) + 1 / A + (1 − ε₂) / (ε₂ A₂))`, where `A` is the smaller area.
    #[test]
    fn two_walls() {
        for [one, other] in [
            [wall(1.0, 0.9), wall(1.0, 0.1)],
            [wall(0.01, 0.9), wall(0.1 * 0.1, 0.9)],
            [wall(3.0, 1.0), wall(0.2, 1.0)],
            [wall(1e-4, 0.3), wall(7.0, 0.8)],
        ] {
            let surface = |wall: CavitySurface| (1.0 / wall.emissivity - 1.0) / wall.area;
            let expected = surface(one) + 1.0 / one.area.min(other.area) + surface(other);
            let found = cavity_exchange(&[one, other]);
            assert_eq!((found.len(), found[0].0), (1, [0, 1]));
            assert!((found[0].1 * expected - 1.0).abs() < 1e-14);
        }
        // Nothing jumps where the other wall becomes the larger one.
        let at = |ratio: f64| cavity_exchange(&[wall(1.0, 0.9), wall(ratio, 0.3)])[0].1;
        for near in [1.0 - 1e-9, 1.0 + 1e-9] {
            assert!((at(near) / at(1.0) - 1.0).abs() < 2e-9);
        }
    }

    /// The radiosity method with the same radiation arriving everywhere on a wall, solved by iteration: the network of the equations in the book, without
    /// eliminating anything. Without reflection, wall `a` sends `S p_a p_b` to wall `b`, with `p = A F / S` from the areas.
    fn by_reflections(walls: &[&[CavitySurface<'_>]], powers: &[f64]) -> Vec<f64> {
        let areas: Vec<f64> = walls
            .iter()
            .map(|pieces| pieces.iter().map(|piece| piece.area).sum())
            .collect();
        let parts: Vec<f64> = ways_to_the_others(&areas)
            .iter()
            .map(|way| 1.0 - way)
            .collect();
        // `p (1 − p) = A / S` for any of them.
        let sum = areas[0] / (parts[0] * (1.0 - parts[0]));
        let mut arriving = vec![0.0; walls.len()];
        let mut heat = Vec::new();
        for _ in 0..3000 {
            heat.clear();
            let mut leaving = vec![0.0; walls.len()];
            let mut powers = powers.iter();
            for (wall, pieces) in walls.iter().enumerate() {
                for (piece, power) in pieces.iter().zip(&mut powers) {
                    let sent = piece.emissivity * power + (1.0 - piece.emissivity) * arriving[wall];
                    leaving[wall] += piece.area / areas[wall] * sent;
                    heat.push(piece.area * (sent - arriving[wall]));
                }
            }
            for (wall, arriving) in arriving.iter_mut().enumerate() {
                let others = (0..walls.len()).filter(|other| *other != wall);
                *arriving = others
                    .map(|other| sum * parts[wall] * parts[other] * leaving[other] / areas[wall])
                    .sum();
            }
        }
        heat
    }

    /// Evidence A: what remains after the elimination is the solution of the equations, for pieces of any temperature and finish.
    #[test]
    fn the_pairs_solve_the_equations() {
        let floor = [
            piece("floor", 1.0, 0.9),
            piece("floor", 0.5, 0.2),
            piece("floor", 1.5, 1.0),
        ];
        let lid = [piece("lid", 2.0, 0.6), piece("lid", 0.5, 0.0)];
        let rest = [wall(2.0, 0.05)];
        let surfaces = [&floor[..], &lid, &rest].concat();
        let powers = [4.0, 1.0, 2.0, 7.0, 3.0, 0.5];
        let expected = by_reflections(&[&floor, &lid, &rest], &powers);
        for (found, expected) in heat(&surfaces, &powers).iter().zip(&expected) {
            assert!((found - expected).abs() < 1e-13, "{found} {expected}");
        }
        assert!(expected[4].abs() < 1e-13, "a mirror takes nothing");
    }

    /// Evidence A: a wall gives the same heat in pieces of one temperature as undivided, wherever it is in the list and also if its area decides which
    /// one is the largest.
    #[test]
    fn pieces_act_like_the_undivided_wall() {
        for (one, other) in [(0.9, 0.9), (1.0, 1.0), (0.9, 0.1), (1.0, 0.3)] {
            let whole = heat(&[wall(1.0, one), wall(1.0, other)], &[1.0, 0.0])[0];
            for count in [1, 2, 4, 8] {
                let area = 1.0 / f64::from(count);
                let mut surfaces = vec![piece("a", area, one); count as usize];
                surfaces.extend(vec![piece("b", area, other); count as usize]);
                let mut powers = vec![1.0; count as usize];
                powers.resize(2 * count as usize, 0.0);
                let found: f64 = heat(&surfaces, &powers)[..count as usize].iter().sum();
                assert!(
                    (found / whole - 1.0).abs() < 1e-14,
                    "{count}: {found} {whole}"
                );
                // Cold pieces that give and hot ones that take: the order of the walls is nothing that counts.
                surfaces.reverse();
                let found: f64 = heat(&surfaces, &powers)[..count as usize].iter().sum();
                let back = heat(&[wall(1.0, other), wall(1.0, one)], &[1.0, 0.0])[0];
                assert!((found / back - 1.0).abs() < 1e-14);
            }
        }
    }

    /// Evidence A: black pieces opposite a black wall exchange nothing with each other, whatever the areas.
    #[test]
    fn pieces_do_not_see_each_other() {
        for other in [0.5, 1.0, 3.0] {
            let surfaces = [piece("a", 0.5, 1.0), piece("a", 0.5, 1.0), wall(other, 1.0)];
            let found = cavity_exchange(&surfaces);
            assert_eq!(found[0].0, [0, 1]);
            // A smaller wall opposite sees only a part of the larger one, and the rest of it has to see something: itself.
            let expected = if other < 1.0 {
                (1.0 - other) / 4.0
            } else {
                0.0
            };
            assert!((found[0].1 - expected).abs() < 1e-15, "{}", found[0].1);
        }
    }

    #[test]
    fn finishes_at_their_limits() {
        // A black wall around others: each of them sees only this wall, with its own emissivity.
        let black = [wall(5.0, 1.0), wall(1.0, 0.3), wall(2.0, 0.5)];
        let found = cavity_exchange(&black);
        for (pair, expected) in [([0, 1], 0.3), ([0, 2], 1.0), ([1, 2], 0.0)] {
            let area = found.iter().find(|(walls, _)| *walls == pair).unwrap().1;
            assert!((area - expected).abs() < 1e-15, "{pair:?} {area}");
        }
        // The limit of nearly black ones.
        let nearly = cavity_exchange(&[wall(5.0, 1.0 - 1e-9), black[1], black[2]]);
        for (near, limit) in nearly.iter().zip(&found) {
            assert!((near.1 - limit.1).abs() < 1e-9);
        }

        // A mirror takes no part, the others still exchange heat.
        let mirror = [wall(5.0, 0.0), wall(1.0, 1.0), wall(1.0, 0.5)];
        assert_eq!(cavity_exchange(&mirror), [([1, 2], 1.0 / 3.0)]);
        assert!(cavity_exchange(&[wall(1.0, 0.0); 3]).is_empty());
        // Nor does one whose resistance is beyond all numbers, and none of these is NaN.
        for emissivity in [1e-320, 1e-300, 1e-160] {
            for wall in [wall(1.0, emissivity), piece("a", 1.0, emissivity)] {
                for (_, area) in cavity_exchange(&[wall; 3]) {
                    assert!((0.0..1e-100).contains(&area), "{area}");
                }
            }
        }
        assert!(cavity_exchange(&[]).is_empty() && cavity_exchange(&black[..1]).is_empty());
    }
}
