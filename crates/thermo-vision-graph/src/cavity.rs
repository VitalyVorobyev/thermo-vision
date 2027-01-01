//! Radiation between the walls of a cavity.

/// A wall of a cavity, or a body inside of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CavityWall {
    /// Area in m², positive.
    pub area: f64,
    /// Emissivity in the infrared, 0 to 1.
    pub emissivity: f64,
}

/// The resistance of each wall of a cavity to radiation, without unit: with the value `r`, a wall gives `σ (T⁴ − T_r⁴) / r` per area.
///
/// All walls share the radiant temperature `T_r`. What one wall gives, the others take, so `T_r⁴` is the mean of all `T⁴` with the weights
/// `area / r`. This is not the temperature of the air, which lets radiation pass.
///
/// `r` is `(1 − ε) / ε + 1 / F`. The first term belongs to the grey surface, and `1 / F` to the way from there to the others, for which only
/// the areas are needed:
///
/// | Areas | `1 / F` |
/// |---|---|
/// | no wall as large as the others together | Carroll's mean radiant temperature, `F = 1 / (1 − A F / Σ A F)` |
/// | one wall as large as the others together, or larger | 0 for this wall, 1 for the others: they see nothing else |
///
/// It is infinite for `ε = 0`, as such a wall takes no part. It is zero for a black wall in the last row, and then `T_r` is the temperature of this
/// wall.
///
/// All walls are grey and diffuse, each with one temperature. Two walls, and bodies that see only the wall around them, get exactly the heat of
/// the radiosity method. For the six walls of a box up to 10 : 1 : 1 the heat differs by a few percent, and by a tenth in the worst case. What hides
/// walls from each other is not known here: with a wide board in the box, radiation between painted walls is off by up to 40 %, while that of a hot
/// board itself is right within a few percent.
///
/// ```
/// use thermo_vision_graph::{CavityWall, cavity_resistances};
///
/// // Two parallel plates: both resistances in a row are 1/ε₁ + 1/ε₂ − 1.
/// let plates = [0.9, 0.1].map(|emissivity| CavityWall { area: 0.01, emissivity });
/// let found = cavity_resistances(&plates);
/// assert!((found[0] + found[1] - (1.0 / 0.9 + 1.0 / 0.1 - 1.0)).abs() < 1e-14);
/// ```
#[must_use]
pub fn cavity_resistances(walls: &[CavityWall]) -> Vec<f64> {
    walls
        .iter()
        .zip(ways_to_the_others(walls))
        .map(|(wall, way)| (1.0 - wall.emissivity) / wall.emissivity + way)
        .collect()
}

/// The pairs of walls that exchange heat by radiation, each with the area `G` in m² for which the heat is `σ G (T_i⁴ − T_j⁴)`.
///
/// The radiant temperature is eliminated. With `g = area / r` this leaves `G = g_i g_j / Σ g`. Written with the resistances `R = 1 / g`, it is
/// `1 / G = R_i + R_j + R_i R_j Σ 1 / R_k` over the other walls `k`, which also holds if one of them is zero.
pub(crate) fn exchange(walls: &[CavityWall]) -> Vec<([usize; 2], f64)> {
    let resistances: Vec<(usize, f64)> = walls
        .iter()
        .zip(cavity_resistances(walls))
        .map(|(wall, resistance)| resistance / wall.area)
        .enumerate()
        .filter(|(_, resistance)| resistance.is_finite())
        .collect();
    let mut pairs = Vec::new();
    for (position, &(i, of_i)) in resistances.iter().enumerate() {
        for &(j, of_j) in &resistances[position + 1..] {
            let others = resistances.iter().filter(|(k, _)| *k != i && *k != j);
            let others: f64 = others.map(|(_, resistance)| 1.0 / resistance).sum();
            // In this order, because the product of two very large resistances has no number.
            let resistance = of_i + of_j + of_i * (of_j * others);
            pairs.push(([i, j], 1.0 / resistance));
        }
    }
    pairs
}

/// `1 / F` of every wall.
///
/// With `p = A F / S` and `S = Σ A F`, Carroll's equation is `p (1 − p) = A / S`, and `1 / F = 1 − p`. So `p` is one of the two roots
/// `(1 ∓ √(1 − 4 A / S)) / 2`, and `Σ p = 1` is one equation for `1 / S`. Only the largest wall can have the larger root.
fn ways_to_the_others(walls: &[CavityWall]) -> Vec<f64> {
    let areas = || walls.iter().map(|wall| wall.area);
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

    fn ways(areas: &[f64]) -> Vec<f64> {
        let wall = |&area: &f64| CavityWall {
            area,
            emissivity: 1.0,
        };
        ways_to_the_others(&areas.iter().map(wall).collect::<Vec<_>>())
    }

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
            let factors: Vec<f64> = ways(areas).iter().map(|way| 1.0 / way).collect();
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
        for way in ways(&[0.01; 6]) {
            assert!((way - 5.0 / 6.0).abs() < 1e-14, "{way}");
        }
        for way in ways(&[7.0; 3]) {
            assert!((way - 2.0 / 3.0).abs() < 1e-14, "{way}");
        }
    }

    #[test]
    fn a_wall_around_the_others() {
        assert_eq!(ways(&[0.1, 5.0, 0.2]), [1.0, 0.0, 1.0]);
        assert_eq!(ways(&[2.0, 1.0, 1.0]), [0.0, 1.0, 1.0]);
        // The limit from the other side: no jump for three or more walls.
        let near = ways(&[2.0 - 1e-6, 1.0, 1.0]);
        assert!(near[0] < 1e-5 && near[1] > 1.0 - 1e-5, "{near:?}");
    }

    fn wall(area: f64, emissivity: f64) -> CavityWall {
        CavityWall { area, emissivity }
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
            let surface = |wall: CavityWall| (1.0 / wall.emissivity - 1.0) / wall.area;
            let expected = surface(one) + 1.0 / one.area.min(other.area) + surface(other);
            let found = exchange(&[one, other]);
            assert_eq!((found.len(), found[0].0), (1, [0, 1]));
            assert!((found[0].1 * expected - 1.0).abs() < 1e-14);
        }
        // Nothing jumps where the other wall becomes the larger one.
        let at = |ratio: f64| exchange(&[wall(1.0, 0.9), wall(ratio, 0.3)])[0].1;
        for near in [1.0 - 1e-9, 1.0 + 1e-9] {
            assert!((at(near) / at(1.0) - 1.0).abs() < 2e-9);
        }
    }

    /// Evidence A: the star of the resistances, solved for its centre by hand, gives the same heat.
    #[test]
    fn pairs_replace_the_star() {
        let walls = [
            wall(3.0, 0.9),
            wall(1.0, 0.05),
            wall(2.5, 0.4),
            wall(2.0, 1.0),
        ];
        let powers = [4.0, 1.0, 2.0, 7.0];
        let weights: Vec<f64> = walls
            .iter()
            .zip(cavity_resistances(&walls))
            .map(|(wall, resistance)| wall.area / resistance)
            .collect();
        let centre = weights.iter().zip(powers).map(|(g, p)| g * p).sum::<f64>()
            / weights.iter().sum::<f64>();
        let mut heat = [0.0; 4];
        for ([i, j], area) in exchange(&walls) {
            heat[i] += area * (powers[i] - powers[j]);
            heat[j] -= area * (powers[i] - powers[j]);
        }
        for i in 0..4 {
            let expected = weights[i] * (powers[i] - centre);
            assert!((heat[i] - expected).abs() < 1e-14, "{} {expected}", heat[i]);
        }
    }

    #[test]
    fn finishes_at_their_limits() {
        // A black wall around others: each of them sees only this wall, with its own emissivity.
        let black = [wall(5.0, 1.0), wall(1.0, 0.3), wall(2.0, 0.5)];
        assert_eq!(cavity_resistances(&black)[0], 0.0);
        let found = exchange(&black);
        for (pair, expected) in [([0, 1], 0.3), ([0, 2], 1.0), ([1, 2], 0.0)] {
            let area = found.iter().find(|(walls, _)| *walls == pair).unwrap().1;
            assert!((area - expected).abs() < 1e-15, "{pair:?} {area}");
        }
        // The limit of nearly black ones.
        let nearly = exchange(&[wall(5.0, 1.0 - 1e-9), black[1], black[2]]);
        for (near, limit) in nearly.iter().zip(&found) {
            assert!((near.1 - limit.1).abs() < 1e-9);
        }

        // A mirror takes no part, the others still exchange heat.
        let mirror = [wall(5.0, 0.0), wall(1.0, 1.0), wall(1.0, 0.5)];
        assert_eq!(exchange(&mirror), [([1, 2], 1.0 / 3.0)]);
        assert!(exchange(&[wall(1.0, 0.0); 3]).is_empty());
        // Nor does one whose resistance is beyond all numbers, and none of these is NaN.
        for emissivity in [1e-320, 1e-300, 1e-160] {
            for (_, area) in exchange(&[wall(1.0, emissivity); 3]) {
                assert!((0.0..1e-100).contains(&area), "{area}");
            }
        }
        assert!(exchange(&[]).is_empty() && exchange(&black[..1]).is_empty());
    }
}
