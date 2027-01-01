/*! Lunar Dynamics

Contains one main type, `Moon`, with methods for:

* Location
* Distance
* Illuminated Fraction
* Phase Angle
* Angular Diameter
* Magnitude
* Parallax
*/

use crate::{
    celobj::CelestialObject,
    coord::{self, Observation},
    kepler,
    sol::{self, EARTH},
    time, VisibleObject,
};

#[cfg(feature = "libm")]
#[allow(unused_imports)]
use core_maths::*;

/// Structure for the moons orbital properties at an epoch.
///
/// There's only one moon, but having the data and routines all in one type is cleaner.
/// The data contained in this is floating point instead of the Time/Coordinate types provided because static
/// Time/Angle/Coordinate data using those types is unpleasant to construct. And because the code I've written before
/// works with floats.
#[derive(Copy, Clone)]
pub struct Moon {
    /// The epoch on which this data is based off
    pub epoch: f64,
    /// Mean Longitude
    pub l0: f64,
    /// Mean Longitude of the node
    pub n0: f64,
    /// Inclination
    pub i: time::Angle,
    /// Eccentricity
    pub e: f64,
    /// Semi-major axis
    pub a: f64,
    /// Angular size at 1AU
    pub theta0: time::Angle,
    /// Parallax at 1AU
    pub pi0: time::Angle,
}

/// The moon at epoch January 1980 0.0
pub const MOON: Moon = Moon {
    epoch: 2444238.5, // January 1980 0.0
    l0: 64.975464,
    n0: 151.950429,
    i: time::Angle::from_degrees(5.145396),
    e: 0.054900,
    a: 0.002569562, // AU
    theta0: time::Angle::from_degrees(0.0013312900722),
    pi0: time::Angle::from_degrees(0.0024428825934),
};

impl CelestialObject for Moon {
    fn position(&self, d: time::Date) -> coord::Position {
        self.mooninfo(d).1.centered_on(EARTH.position(d))
    }

    fn speed(&self, d: time::Date) -> Option<f64> {
        Some(kepler::vis_viva(
            self.a.recip(),
            self.distance_from_earth(d),
            5.9722E+24,
        ))
    }

    fn distance_from_earth(&self, d: time::Date) -> f64 {
        self.mooninfo(d).1.distance_from_observer()
    }
}

impl VisibleObject for Moon {
    fn brightness_from_earth(&self, d: time::Date) -> f64 {
        5.0 * (self.distance_from_earth(d) / self.illuminated_fraction_from_earth(d).sqrt()).log10()
            + 0.21
    }

    fn emits_own_light(&self) -> bool {
        false
    }

    fn angular_diameter_from_earth(&self, d: time::Date) -> time::Angle {
        self.theta0 / self.distance_from_earth(d)
    }

    fn phase_angle_from_earth(&self, d: time::Date) -> time::Angle {
        self.mooninfo(d).0
    }
}

impl Moon {
    /// Gets a ton of information about the moon that is used by other functions
    ///
    /// From moontool.c by John Walker
    fn mooninfo(self, d: time::Date) -> (time::Angle, coord::Observation) {
        /* Calculation of the Sun's position */
        let day = d.julian() - self.epoch; /* Date within epoch */
        let m = time::Angle::from_degrees(((360.0 / 365.2422) * day) + 278.833540 - 282.596403); /* Convert from perigee co-ordinates to epoch 1980.0 */
        let lambdasun = sol::SUN.location_from_earth(d).ecliptical(d).0;

        // Moon's mean longitude
        let ml = time::Angle::from_degrees(13.1763966 * day + self.l0);

        // Moon's mean anomaly
        let mm = time::Angle::from_degrees(ml.degrees() - 0.1114041 * day - 349.383063); /* 349:  Mean longitude of the perigee at the epoch */

        // Evection
        let ev = 1.2739 * ((ml - lambdasun) * 2.0 - mm).sin();

        // Annual equation
        let ae = 0.1858 * m.sin();

        // Corrected anomaly
        let mmp = time::Angle::from_degrees(mm.degrees() + ev - ae - (0.37 * m.sin()));

        // Correction for the equation of the centre
        let mec = time::Angle::from_degrees(6.2886 * mmp.sin());

        // Corrected longitude
        let lp = time::Angle::from_degrees(
            ml.degrees() + ev + (6.2886 * mmp.sin()) - ae + (0.214 * (mmp * 2.0).sin()),
        );

        // Variation
        let v = 0.6583 * (2.0 * (lp - lambdasun).degrees()).to_radians().sin();

        // True longitude
        let lpp = time::Angle::from_degrees(lp.degrees() + v);

        // Corrected longitude of the node
        let np = time::Angle::from_degrees(
            time::Angle::from_degrees(self.n0 - 0.0529539 * day).degrees() - 0.16 * m.sin(),
        );

        let lambdamoon =
            time::Angle::from_radians(((lpp - np).sin() * self.i.cos()).atan2((lpp - np).cos()))
                + np;
        let betamoon = time::Angle::asin((lpp - np).sin() * self.i.sin());

        let dist = (self.a * (1.0 - self.e * self.e)) / (1.0 + self.e * (mmp + mec).cos());

        (
            // Age of the Moon in degrees
            lpp - lambdasun,
            // Coordinates of the moon
            coord::Observation::from_ecliptical(lambdamoon, betamoon, dist, d),
        )
    }

    /// Gets the cartesian coordinates of the moon in AU
    pub fn earth_observation(self, d: time::Date) -> Observation {
        self.mooninfo(d).1
    }

    /// Returns age of phase in Days
    pub fn phaseage(self, d: time::Date) -> f64 {
        29.53058868 * self.mooninfo(d).0.turns()
    }

    /// Calculates the moons horizontal parallax
    pub fn parallax(self, d: time::Date) -> time::Angle {
        self.pi0 / self.distance_from_earth(d)
    }
}

#[cfg(test)]
mod tests {
    use crate::time::Angle;

    use super::*;

    #[test]
    fn test_moonlocation() {
        assert_eq!(
            MOON.earth_observation(time::Date::from_julian(2460748.554861)),
            coord::Observation::from_polar(
                time::Angle::from_degminsec(172, 5, 53.7),
                time::Angle::from_degminsec(4, 2, 1.73),
                0.002678270462085758,
            )
        );
    }

    #[test]
    fn test_moonphase() {
        assert_eq!(
            MOON.illuminated_fraction_from_earth(time::Date::from_calendar(
                2025,
                03,
                29,
                time::Angle::default()
            )),
            0.002798391697423741
        );
        assert_eq!(
            MOON.illuminated_fraction_from_earth(time::Date::from_calendar(
                2025,
                04,
                09,
                time::Angle::default()
            )),
            0.860185142303757
        );
        assert_eq!(
            MOON.brightness_from_earth(time::Date::from_calendar(
                2024,
                12,
                25,
                time::Angle::default()
            )),
            -11.345717451467952
        );
        assert_eq!(
            MOON.speed(time::Date::from_calendar(2026, 12, 30, Angle::ZERO)),
            Some(1034.3810541970117)
        );
    }

    #[test]
    fn test_moondist() {
        assert_eq!(
            MOON.distance_from_earth(time::Date::from_julian(2460748.467894)),
            0.002676570928057591
        );
        assert_eq!(
            MOON.angular_diameter_from_earth(time::Date::from_julian(2460748.467894)),
            time::Angle::from_degrees(0.499999999)
        );
    }
}
