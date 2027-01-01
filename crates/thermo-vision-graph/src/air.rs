//! Heat transfer from a surface to still air and by radiation, and the heat that air stores.

use thermo_vision_device::Film;

/// Stefan-Boltzmann constant in W/(m² K⁴), exact in the SI to the digits given.
const STEFAN_BOLTZMANN: f64 = 5.670_374_419e-8;

/// Standard gravity in m/s².
const GRAVITY: f64 = 9.806_65;

/// Up to this Rayleigh number, the flow along a vertical wall is laminar and the correlation holds.
pub(crate) const LARGEST_RAYLEIGH: f64 = 1e9;

/// A coefficient `h` in W/(m² K), such that the heat flux from the surface is `h (T − T_ambient)`, and
/// the derivatives of that flux with respect to the two temperatures.
///
/// They agree only for a constant coefficient. The first describes the state, the others how the state
/// reacts to a small change. Radiation is not included. For a surface in a cavity, `T_ambient` is the temperature of its air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficient {
    /// Describes the state.
    pub secant: f64,
    /// Derivative with respect to the surface temperature.
    pub tangent: f64,
    /// Derivative with respect to the ambient temperature, with the opposite sign.
    pub ambient_tangent: f64,
}

impl Coefficient {
    /// The coefficient of a film between a surface and the surroundings at the given temperatures in kelvin.
    ///
    /// The film must come from a valid [`Device`](thermo_vision_device::Device). Natural convection uses the formula of Churchill and
    /// Chu for laminar flow along a wall, up to a Rayleigh number of 1e9, with the properties of air. Outside of these limits
    /// the value is not reliable, which is not reported here; [`ThermalNetwork`](crate::ThermalNetwork) warns.
    #[must_use]
    pub fn of_film(film: &Film, surface: f64, ambient: f64) -> Self {
        Self::of_difference(film, surface - ambient, 0.5 * (surface + ambient))
    }

    /// The same for the difference `surface − ambient` and the mean of both temperatures.
    ///
    /// Near zero, the coefficient grows with the fourth root of the difference. So a difference of two temperatures near 300 K, which has an
    /// error of 1e-13 K, gives a coefficient with a relative error of up to a thousandth. Whoever knows the difference itself avoids it.
    #[must_use]
    pub fn of_difference(film: &Film, difference: f64, mean: f64) -> Self {
        match film {
            Film::Given { coefficient } => Self::constant(coefficient.value),
            Film::Natural { height, factor } => {
                let wall = natural_convection_at(*height, difference, mean);
                Self {
                    secant: factor.value * wall.secant,
                    tangent: factor.value * wall.tangent,
                    ambient_tangent: factor.value * wall.ambient_tangent,
                }
            }
        }
    }

    pub(crate) fn constant(value: f64) -> Self {
        Self {
            secant: value,
            tangent: value,
            ambient_tangent: value,
        }
    }
}

/// Radiation of a grey surface to large surroundings at the ambient temperature. With an area in m² in place of the emissivity, the
/// conductance in W/K between two walls that exchange `σ area (T_i⁴ − T_j⁴)`.
pub(crate) fn radiation(emissivity: f64, surface: f64, ambient: f64) -> Coefficient {
    let factor = emissivity * STEFAN_BOLTZMANN;
    Coefficient {
        secant: factor * (surface * surface + ambient * ambient) * (surface + ambient),
        tangent: 4.0 * factor * surface * surface * surface,
        ambient_tangent: 4.0 * factor * ambient * ambient * ambient,
    }
}

/// Film temperatures in kelvin for which the air data are used without a warning. The source says only that
/// its formulas fail at "very high and very low temperatures"; these limits are our judgement.
pub(crate) const AIR_RANGE: std::ops::RangeInclusive<f64> = 200.0..=400.0;

/// Dry air at 1 atm: properties at one temperature, and the relative change of two of them per kelvin.
///
/// Viscosity and conductivity are Eqs. 51 and 53 of the U.S. Standard Atmosphere, 1976.
struct Air {
    conductivity: f64,
    conductivity_slope: f64,
    /// Dynamic viscosity.
    viscosity: f64,
    viscosity_slope: f64,
    density: f64,
}

impl Air {
    const GAS_CONSTANT: f64 = 287.053;

    /// Of an ideal gas of two-atomic molecules.
    const SPECIFIC_HEAT: f64 = 3.5 * Self::GAS_CONSTANT;

    fn at(t: f64) -> Self {
        let root = t * t.sqrt();
        let s = 245.4 * libm::exp10(-12.0 / t);
        let s_slope = s * std::f64::consts::LN_10 * 12.0 / (t * t);
        Self {
            conductivity: 2.646_38e-3 * root / (t + s),
            conductivity_slope: 1.5 / t - (1.0 + s_slope) / (t + s),
            viscosity: 1.458e-6 * root / (t + 110.4),
            viscosity_slope: 1.5 / t - 1.0 / (t + 110.4),
            density: 101_325.0 / (Self::GAS_CONSTANT * t),
        }
    }
}

/// Heat capacity of dry air at 1 atm in J/(m³ K), at constant pressure, at a temperature in kelvin.
#[must_use]
pub fn air_capacity(temperature: f64) -> f64 {
    Air::at(temperature).density * Air::SPECIFIC_HEAT
}

/// Rayleigh number of a vertical wall of the given height.
pub(crate) fn rayleigh(height: f64, surface: f64, ambient: f64) -> f64 {
    rayleigh_at(height, surface - ambient, 0.5 * (surface + ambient))
}

fn rayleigh_at(height: f64, difference: f64, film: f64) -> f64 {
    let air = Air::at(film);
    GRAVITY / film
        * difference.abs()
        * height.powi(3)
        * air.density
        * air.density
        * Air::SPECIFIC_HEAT
        / (air.viscosity * air.conductivity)
}

#[cfg(test)]
pub(crate) fn natural_convection(height: f64, surface: f64, ambient: f64) -> Coefficient {
    natural_convection_at(height, surface - ambient, 0.5 * (surface + ambient))
}

/// Natural convection on a vertical wall in air at 1 atm: the laminar correlation of Churchill and Chu,
/// with properties at the mean `film` of the two temperatures. Holds for a warmer and for a colder wall.
fn natural_convection_at(height: f64, difference: f64, film: f64) -> Coefficient {
    let air = Air::at(film);
    let prandtl = air.viscosity * Air::SPECIFIC_HEAT / air.conductivity;
    let s = libm::pow(0.492 / prandtl, 9.0 / 16.0);
    let shape = libm::pow(1.0 + s, -4.0 / 9.0);
    // The fourth root through square roots, which are exact to rounding everywhere.
    let root = rayleigh_at(height, difference, film).sqrt().sqrt();
    let flow = 0.670 * shape * root;
    let scale = air.conductivity / height;
    let secant = scale * (0.68 + flow);

    // Relative change of `flow` with the film temperature, at a fixed temperature difference.
    let shape_slope = 0.25 * s / (1.0 + s) * (air.viscosity_slope - air.conductivity_slope);
    let root_slope = 0.25 * (-3.0 / film - air.viscosity_slope - air.conductivity_slope);
    let film_slope = secant * air.conductivity_slope + scale * flow * (shape_slope + root_slope);
    // `flow` grows with the fourth root of the difference. The film warms by half of the change of the
    // surface or of the surroundings.
    let difference_slope = secant + 0.25 * scale * flow;
    let film_part = 0.5 * difference * film_slope;
    Coefficient {
        secant,
        tangent: difference_slope + film_part,
        ambient_tangent: difference_slope - film_part,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sea level values printed in Table 10 of the U.S. Standard Atmosphere, 1976.
    #[test]
    fn air_at_sea_level() {
        let air = Air::at(288.15);
        for (found, printed) in [
            (air.conductivity, 2.5326e-2),
            (air.viscosity, 1.7894e-5),
            (air.density, 1.2250),
            (air.viscosity / air.density, 1.4607e-5),
        ] {
            assert!((found / printed - 1.0).abs() < 3e-5, "{found} {printed}");
        }
    }

    /// Evidence A: for an ideal gas of two-atomic molecules, `ρ c` is 7/2 of the pressure over the temperature, whatever the gas.
    #[test]
    fn stored_heat_of_air() {
        let found = air_capacity(296.15);
        assert!(
            (found / (3.5 * 101_325.0 / 296.15) - 1.0).abs() < 1e-14,
            "{found}"
        );
    }

    /// Evidence A: Example 8.1 of Lienhard & Lienhard (2024), p. 421, a wall of 0.3 m at 50 °C in air at
    /// 20 °C. The book prints 4.22 W/(m² K) and takes the air data from its own table, hence 0.5 %.
    #[test]
    fn textbook_wall() {
        let h = natural_convection(0.3, 323.15, 293.15).secant;
        assert!((h / 4.22 - 1.0).abs() < 5e-3, "{h}");
    }

    /// Without a temperature difference only conduction remains, Nu = 0.68. The flux has a finite slope
    /// there although the coefficient has none.
    #[test]
    fn no_difference() {
        let h = natural_convection(0.03, 300.0, 300.0);
        assert!((h.secant - 0.68 * Air::at(300.0).conductivity / 0.03).abs() < 1e-12);
        assert_eq!(h.secant, h.tangent);
        assert_eq!(h.secant, h.ambient_tangent);
    }

    /// Air rising along a warm wall and sinking along a cold one are mirror images at the same film
    /// temperature.
    #[test]
    fn a_cold_wall_mirrors_a_warm_one() {
        let warm = natural_convection(0.03, 310.0, 290.0).secant;
        let cold = natural_convection(0.03, 290.0, 310.0).secant;
        assert_eq!(warm, cold);
    }

    /// The error of a central difference falls with the square of the step until rounding takes over, so
    /// the smallest error over several steps is the one that counts.
    #[test]
    fn tangents_agree_with_central_differences() {
        let ambient = 296.15;
        for surface in [250.0, 290.0, 296.65, 300.0, 320.0, 380.0] {
            type Law = fn(f64, f64) -> Coefficient;
            let laws: [Law; 2] = [
                |t, a| natural_convection(0.03, t, a),
                |t, a| radiation(0.9, t, a),
            ];
            for law in laws {
                let flux = |t: f64, a: f64| law(t, a).secant * (t - a);
                let found = law(surface, ambient);
                let error = |tangent: f64, flux: &dyn Fn(f64) -> f64| {
                    [1e-1, 1e-2, 1e-3, 1e-4]
                        .map(|d| {
                            let slope = (flux(d) - flux(-d)) / (2.0 * d);
                            (slope / tangent - 1.0).abs()
                        })
                        .into_iter()
                        .fold(f64::INFINITY, f64::min)
                };
                let of_surface = error(found.tangent, &|d| flux(surface + d, ambient));
                let of_ambient = error(-found.ambient_tangent, &|d| flux(surface, ambient + d));
                assert!(of_surface < 1e-8, "{surface}: {of_surface:e}");
                assert!(of_ambient < 1e-8, "{surface}: {of_ambient:e}");
            }
        }
    }
}
