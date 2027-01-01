//! Radiation between the walls of a cavity, through one temperature that all of them see.

/// A wall of a cavity, or a body inside of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CavityWall {
    /// Area in m², positive.
    pub area: f64,
    /// Emissivity in the infrared, 0 to 1.
    pub emissivity: f64,
}

/// The emissivity with which each wall of a cavity radiates towards the common temperature `T_c` of the cavity: its net heat is
/// `area × emissivity × σ (T⁴ − T_c⁴)`. It can exceed 1, because `T_c` is not that of another surface.
///
/// **Two walls** exchange `σ (T₁⁴ − T₂⁴) / R` with `R = (1 − ε₁) / (ε₁ A₁) + 1 / A + (1 − ε₂) / (ε₂ A₂)`, where `A` is the smaller area. Any
/// division of `R` at the centre gives this heat. Here both walls get the same emissivity, `(1 / A₁ + 1 / A₂) / R`. Then the radiation goes
/// from wall to wall without a change of the temperature that equal films give to the air.
///
/// **Three or more walls** have `1 / ((1 − ε) / ε + 1 / F)`. The first term is the resistance of the grey surface, and `1 / F` the way from
/// there to the centre, for which only the areas are needed:
///
/// | Areas | `1 / F` |
/// |---|---|
/// | no wall as large as the others together | Carroll's mean radiant temperature, `F = 1 / (1 − A F / Σ A F)` |
/// | one wall as large as the others together, or larger | 0 for this wall, 1 for the others: they see nothing else |
///
/// Two walls with one temperature each, and bodies in a cavity that see only its wall, get exactly the heat of the radiosity method. For the
/// six walls of a box it differs by a few percent, at most by a tenth for an emissivity of 0.85 and edges up to 10 : 1 : 1.
/// All walls are grey and diffuse, and what lies between them does not absorb. If the air shares `T_c`, it takes part of the
/// radiation between three or more walls, and too much heat flows: 30 % for a painted board in a box of bare metal, 0 to 17 % between
/// painted walls.
///
/// The result is infinite for a black wall in the last row. A valid [`Device`](thermo_vision_device::Device) has none.
///
/// ```
/// use thermo_vision_graph::{CavityWall, cavity_emissivities};
///
/// // Two parallel plates: both resistances in a row give 1 / (1/ε₁ + 1/ε₂ − 1).
/// let plates = [0.9, 0.1].map(|emissivity| CavityWall { area: 0.01, emissivity });
/// let found = cavity_emissivities(&plates);
/// let both = 1.0 / (1.0 / found[0] + 1.0 / found[1]);
/// assert!((both - 1.0 / (1.0 / 0.9 + 1.0 / 0.1 - 1.0)).abs() < 1e-15);
/// ```
#[must_use]
pub fn cavity_emissivities(walls: &[CavityWall]) -> Vec<f64> {
    if let [one, other] = walls {
        // Both divided by 1 / A of the smaller wall.
        let smaller = one.area.min(other.area);
        let surface =
            |wall: &CavityWall| smaller / wall.area * (1.0 - wall.emissivity) / wall.emissivity;
        let both = smaller / one.area + smaller / other.area;
        return vec![both / (surface(one) + 1.0 + surface(other)); 2];
    }
    walls
        .iter()
        .zip(ways_to_the_centre(walls))
        // Without a division by ε, which may be zero.
        .map(|(wall, way)| match wall.emissivity {
            0.0 => 0.0,
            emissivity => emissivity / ((1.0 - emissivity) + emissivity * way),
        })
        .collect()
}

/// `1 / F` of every wall, if there are three or more.
///
/// With `p = A F / S` and `S = Σ A F`, Carroll's equation is `p (1 − p) = A / S`, and `1 / F = 1 − p`. So `p` is one of the two roots
/// `(1 ∓ √(1 − 4 A / S)) / 2`, and `Σ p = 1` is one equation for `1 / S`. Only the largest wall can have the larger root.
fn ways_to_the_centre(walls: &[CavityWall]) -> Vec<f64> {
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
        ways_to_the_centre(&areas.iter().map(wall).collect::<Vec<_>>())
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

    /// Evidence A: the two-surface enclosure. A rounding error in the areas does not matter.
    #[test]
    fn two_walls() {
        let wall = |area, emissivity| CavityWall { area, emissivity };
        for [one, other] in [
            [wall(1.0, 0.9), wall(1.0, 0.1)],
            [wall(0.01, 0.9), wall(0.1 * 0.1, 0.9)],
            [wall(3.0, 1.0), wall(0.2, 1.0)],
            [wall(1e-4, 0.3), wall(7.0, 0.8)],
        ] {
            let found = cavity_emissivities(&[one, other]);
            assert_eq!(found[0], found[1]);
            let resistance = 1.0 / (found[0] * one.area) + 1.0 / (found[1] * other.area);
            let surface = |wall: CavityWall| (1.0 / wall.emissivity - 1.0) / wall.area;
            let expected = surface(one) + 1.0 / one.area.min(other.area) + surface(other);
            assert!((resistance / expected - 1.0).abs() < 1e-14);
        }
        // What a mirror gets, it sends back.
        let mirror = [wall(1.0, 0.0), wall(2.0, 0.9)];
        assert_eq!(cavity_emissivities(&mirror), [0.0, 0.0]);
        assert_eq!(cavity_emissivities(&[wall(1.0, 0.0); 2]), [0.0, 0.0]);
    }

    #[test]
    fn finishes_at_their_limits() {
        let wall = |area, emissivity| CavityWall { area, emissivity };
        assert_eq!(
            cavity_emissivities(&[wall(5.0, 0.0), wall(1.0, 1.0), wall(1.0, 0.5)]),
            [0.0, 1.0, 0.5]
        );
        let all = cavity_emissivities(&[wall(1.0, 1.0); 2]);
        assert_eq!(all, [2.0, 2.0]);
        assert!(cavity_emissivities(&[]).is_empty());
    }
}
