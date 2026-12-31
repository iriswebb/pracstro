//! Coordinate handling
//!
//! This module contains two types, [`Position`] (Sun-Centric) and [`Observation`] (Arbitrary Center).
//!
//! [`Observation`] has methods to convert two and from several
//! different coordinate systems. Mainly:
//! - Equatorial (Hour Angle, Declination)
//! - Horizon (Azimuth, Altitude)
//! - Ecliptic (Beta, Lambda)
//! - Galactic (Galactic Lat., Galactic Long.)
//!
//! This type also contains algorithms for converting from Cartesian (rectangular) coordinates, rise and set times, distance between angles, etc.

use crate::time::*;
use crate::CelestialObject;
use core::fmt::Debug;
use core::ops::Neg;
use glam::f64::{DMat3, DVec3};

#[cfg(feature = "libm")]
#[allow(unused_imports)]
use core_maths::*;

/// Gets the mean obliquity of the ecliptic at a certain date
pub fn mean_obliquity_ecl(d: Date) -> Angle {
    let t = d.centuries();
    Angle::from_degrees(
        23.439_292 - ((46.815 * t + 0.0006 * (t * t) - 0.00181 * (t * t * t)) / 3600.0),
    )
}

/**
Pair of angles and distance, Representing "How far up" and "How far round"

| Property          | Latitude          | Longitude           | Depends On                      | To Method                      | From Method                        |
|-------------------|-------------------|---------------------|---------------------------------|--------------------------------|------------------------------------|
| Equatorial        | Declination (δ)   | Right Ascension (α) |                                 | [`Observation::equatorial()`]  | [`Observation::from_equatorial()`] |
| Horizontal        | Altitude (a)      | Azimuth (A)         | Date, Time, Latitude, Longitude | [`Observation::horizontal()`]  | [`Observation::from_horizontal()`] |
| Ecliptic          | Ecl. Latitude (β) | Ecl. Longitude (λ)  | Date[^1]                        | [`Observation::ecliptical()`]  | [`Observation::from_ecliptical()`] |
| Galactic          | Gal. Latitude (b) | Gal, Longitude (l)  |                                 | [`Observation::galactic()`]    | [`Observation::from_galactic()`]   |

Also see [`Position`] for 3D coordinates and reference frame transformations

Additional Methods:
* Distance between coordinates: [`Observation::elongation()`]
* Distance from Observer (in AU): [`Observation::distance_from_observer()`]
* Rise and set times of a coordinate in the sky [`Observation::riseset()`]
* Precession [`Observation::precess()`]

[^1]: The plane of the ecliptic varies slightly with perturbations in the orbit and inclination of the earth.
*/
#[derive(Clone, Copy, Default)]
pub struct Observation(DVec3);
impl Observation {
    /// ICRF Equatorial Object Relative (x, y, z), AU
    pub fn from_cartesian(x: f64, y: f64, z: f64) -> Self {
        Self(DVec3::new(x, y, z))
    }

    /// ICRF Equatorial Object Relative (x, y, z), AU
    pub fn cartesian(&self) -> (f64, f64, f64) {
        let [x, y, z] = self.0.to_array();
        (x, y, z)
    }

    /// Decomposes the column vector into (Right Ascension, Declination, Distance)
    pub fn equatorial(&self) -> (Angle, Angle, f64) {
        let [x, y, z] = self.0.to_array();
        let r = self.0.length();
        let lon = Angle::atan2(y, x);
        let lat = Angle::from_radians((z / r).asin());

        (lon, lat, self.distance_from_observer())
    }

    /// Constructs a column vector from (Right Ascension, Declination, Distance)
    pub fn from_equatorial(lon: Angle, lat: Angle, dist: f64) -> Self {
        let x = lat.cos() * lon.cos();
        let y = lat.cos() * lon.sin();
        let z = lat.sin();

        Self(DVec3::new(x, y, z) * dist)
    }

    /// Same as [`Observation::equatorial()`]
    pub fn polar(&self) -> (Angle, Angle, f64) {
        self.equatorial()
    }

    /// Same as [`Observation::from_equatorial()`]
    pub fn from_polar(lon: Angle, lat: Angle, dist: f64) -> Self {
        Self::from_equatorial(lon, lat, dist)
    }

    /// Converts into a position
    pub fn centered_on(&self, center: Position) -> Position {
        Position(self.0 + center.0)
    }

    /// Returns Ecliptical Latitude and Longitude
    pub fn ecliptical(&self, date: Date) -> (Angle, Angle, f64) {
        Self(self.0.rotate_x(mean_obliquity_ecl(date).radians().neg())).equatorial()
    }

    /// From Ecliptical Latitude and Longitude
    pub fn from_ecliptical(lambda: Angle, beta: Angle, dist: f64, date: Date) -> Self {
        Self(
            Self::from_equatorial(lambda, beta, dist)
                .0
                .rotate_x(mean_obliquity_ecl(date).radians()),
        )
    }

    /// Returns Azimuth and Altitude
    #[rustfmt::skip]
    pub fn horizontal(self, date: Date, lati: Angle, longi: Angle) -> (Angle, Angle, f64) {
        let lst = date.time().gst(date) + longi;

        let ha_aa = DMat3::from_rows_array(&[
            -lati.sin(), 0.0, lati.cos(),
            0.0, -1.0, 0.0,
            lati.cos(), 0.0, lati.sin()
        ]);

        let rd_ha = DMat3::from_rows_array(&[
            lst.cos(), lst.sin(), 0.0,
            lst.sin(), -lst.cos(), 0.0,
            0.0, 0.0, 1.0
        ]);

        Self(ha_aa * rd_ha * self.0).equatorial()
    }

    /// From Azimuth and Altitude
    #[rustfmt::skip]
    pub fn from_horizontal(
        azi: Angle,
        alt: Angle,
        dist: f64,
        date: Date,
        lati: Angle,
        longi: Angle,
    ) -> Self {
        let lst = date.time().gst(date) + longi;

        let ha_aa = DMat3::from_rows_array(&[
            -lati.sin(), 0.0, lati.cos(),
            0.0, -1.0, 0.0,
            lati.cos(), 0.0, lati.sin()
        ]);

        let rd_ha = DMat3::from_rows_array(&[
            lst.cos(), lst.sin(), 0.0,
            lst.sin(), -lst.cos(), 0.0,
            0.0, 0.0, 1.0
        ]);

        Self(rd_ha * ha_aa * Self::from_equatorial(azi, alt, dist).0)
    }

    /// Converts coordinates to galactic coordinates
    #[rustfmt::skip]
    pub fn galactic(self) -> (Angle, Angle, f64) {
        let equ_gal = DMat3::from_rows_array(&[
            -0.0669887, -0.8727558, -0.4835389,
            0.4927285, -0.4503470, 0.7445846,
            -0.8676008, -0.1883746, 0.4601998,
        ]);

        Self(equ_gal * self.0).equatorial()
    }

    /// Converts coordinates to galactic coordinates
    #[rustfmt::skip]
    pub fn from_galactic(gallat: Angle, gallong: Angle, dist: f64) -> Self {
        let gal_equ = DMat3::from_rows_array(&[
            -0.0669888, 0.4927285, -0.8676008,
            -0.8727557, -0.4503469, -0.1883746,
            -0.4835389, 0.7445846, 0.4601998,
        ]);

        Self(gal_equ * Self::from_equatorial(gallat, gallong, dist).0)
    }

    /// In AU
    pub fn distance_from_observer(&self) -> f64 {
        self.0.length()
    }

    /// Angular distance between two points
    pub fn elongation(&self, secondary: Observation) -> Angle {
        Angle::from_radians(self.0.angle_between(secondary.0))
    }

    /// (Roughly) Accounts for precession in coordinates.
    pub fn precess(self, epoch: Date, d: Date) -> Self {
        let (ra, de, dist) = self.equatorial();
        let diff = (d.julian() - epoch.julian()) / 365.25;
        let m =
            Angle::from_clock(0, 0, 3.07234) + Angle::from_clock(0, 0, 0.00186) * epoch.centuries();
        let n = Angle::from_degminsec(0, 0, 20.0468)
            + Angle::from_degminsec(0, 0, 0.0085) * epoch.centuries();
        let n = n.to_latitude();
        let deltara = m.degrees() + n.degrees() * ra.sin() * de.tan();
        let deltade = n.to_latitude().degrees() * ra.cos();
        Self::from_equatorial(
            ra + Angle::from_degrees(deltara * diff),
            de + Angle::from_degrees(deltade * diff),
            dist,
        )
    }

    /// Returns (Rise, Set) UT, This function will fail for locations in the sky that never appear over the horizon
    ///
    /// From Practical Astronomy with Your Calculator, Although similar algorithms exist in other sources
    pub fn riseset(self, date: Date, lati: Angle, longi: Angle) -> Option<(Angle, Angle)> {
        let (ra, de, _) = self.polar();
        let ar = Angle::acos(de.sin() / lati.cos());
        let h = Angle::acos(-lati.tan() * de.tan());
        if h.radians().is_nan() || ar.radians().is_nan() {
            return None;
        }
        let lsts = (ra - h - longi).ungst(date);
        let lstr = (ra + h - longi).ungst(date);
        Some((lsts, lstr))
    }
}
impl PartialEq for Observation {
    fn eq(&self, other: &Self) -> bool {
        if self.distance_from_observer() < 63241.07708 {
            // 15_000 km
            self.0.abs_diff_eq(other.0, 1e-4)
        } else {
            self.0.abs_diff_eq(other.0, 1.0)
        }
    }
}
impl Debug for Observation {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:?}", self.polar())
    }
}

/// A point in 3 dimensional space, ICRF, Solar Relative, and in AU.
///
/// Implements [`crate::celobj::CelestialObject`]
///
/// [`Position::observe_from_position()`] can be used to convert this to an [`Observation`]
#[derive(Debug, PartialEq, Clone, Copy, Default)]
pub struct Position(DVec3);
impl Position {
    /// The Origin, Analogous to the position of the Sun
    pub const ZERO: Self = Self(DVec3::ZERO);

    /// ICRF Equatorial Object Relative (x, y, z), AU
    pub fn cartesian(&self) -> (f64, f64, f64) {
        let [x, y, z] = self.0.to_array();
        (x, y, z)
    }

    /// ICRF Equatorial Object Relative (x, y, z), AU
    pub fn from_cartesian(x: f64, y: f64, z: f64) -> Self {
        Self(DVec3::new(x, y, z))
    }

    /// Converts a Position into an Observation, also consider using [`Position::observe()`]
    pub fn observe_from_position(&self, observing_from: Position) -> Observation {
        Observation(self.0 - observing_from.0)
    }

    /// The distance from an object to the reference frame; The magnitude of the vector, in AU.
    pub fn distance_from_sun(self) -> f64 {
        self.0.length()
    }

    /// The euclidean distance between two positions, AU
    pub fn distance_from(self, rhs: Self) -> f64 {
        self.0.distance(rhs.0)
    }
}
impl CelestialObject for Position {
    fn position(&self, _: crate::time::Date) -> Position {
        *self
    }

    fn speed(&self, _: crate::time::Date) -> Option<f64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        moon::{self, MOON},
        query::Star,
        sol::{SATURN, SUN},
        VisibleObject,
    };

    use super::*;

    // Many of these tests do not strictly conform with data you can pull out of stellarium/other tools, they are correct nonetheless.
    // * How do you know?: By personal confirmation of the result data with other resources
    // * Then how can I use these functions?: In conjunction with the functions for correction (procession, nutation, abberation, refraction)
    // Note that even without correction, these tests are almost always within 16' (half the moons diameter).
    #[test]
    fn test_horiz() {
        let arcturus = Observation::from_polar(
            Angle::from_clock(14, 16, 50.0),
            Angle::from_degminsec(19, 2, 50.1),
            1.0,
        );
        let sirius = Observation::from_polar(
            Angle::from_clock(6, 46, 13.1),
            Angle::from_degminsec(-16, 45, 06.8),
            1.0,
        );
        assert_eq!(
            arcturus.horizontal(
                Date::from_calendar(2025, 3, 10, Angle::from_clock(19, 52, 25.0)),
                Angle::from_degrees(55.47885),
                Angle::from_degrees(133.94531)
            ),
            (
                Angle::from_degminsec(220, 39, 16.2),
                Angle::from_degminsec(48, 6, 46.1),
                0.9999999999999999,
            )
        );
        assert_eq!(
            arcturus
                .precess(Date::J2000, Date::from_calendar(2026, 12, 01, Angle::ZERO))
                .horizontal(
                    Date::from_calendar(2025, 3, 10, Angle::from_clock(19, 52, 25.0)),
                    Angle::from_degrees(55.47885),
                    Angle::from_degrees(133.94531)
                ),
            (
                Angle::from_degminsec(220, 14, 17.17),
                Angle::from_degminsec(48, 21, 58.1),
                1.0,
            )
        );
        assert_eq!(
            sirius.horizontal(
                Date::from_calendar(2025, 3, 7, Angle::from_clock(23, 36, 52.0)),
                Angle::from_degrees(5.0),
                Angle::from_degrees(-1.0)
            ),
            (
                Angle::from_degminsec(247, 58, 18.2),
                Angle::from_degminsec(28, 11, 54.8),
                1.0,
            )
        );
        assert_eq!(
            sirius.horizontal(
                Date::from_calendar(2025, 3, 11, Angle::from_clock(2, 0, 0.0)),
                Angle::from_degrees(44.8714),
                Angle::from_degrees(-93.20801)
            ),
            (
                Angle::from_degminsec(184, 41, 2.3),
                Angle::from_degminsec(28, 15, 27.2),
                0.9999999999999998
            )
        );
        assert_eq!(
            Observation::from_horizontal(
                Angle::from_degminsec(184, 41, 2.3),
                Angle::from_degminsec(28, 15, 6.33),
                1.0,
                Date::from_calendar(2025, 3, 11, Angle::from_clock(2, 0, 0.0)),
                Angle::from_degrees(44.8714),
                Angle::from_degrees(-93.20801)
            ),
            sirius
        );
        assert_eq!(
            sirius.elongation(arcturus),
            Angle::from_degminsec(116, 16, 31.26)
        );
    }

    #[test]
    fn test_riseset() {
        let c = Observation::from_polar(
            Angle::from_clock(23, 39, 20.0),
            Angle::from_degminsec(21, 42, 00.0),
            1.0,
        );
        assert_eq!(
            c.riseset(
                Date::from_calendar(1980, 8, 24, Angle::default()),
                Angle::from_degrees(30.0),
                Angle::from_degrees(64.0)
            ),
            Some((Angle::from_clock(14, 18, 9.0), Angle::from_clock(4, 6, 5.0)))
        );
        assert_eq!(
            c.riseset(
                Date::from_calendar(1980, 8, 24, Angle::default()),
                Angle::from_degrees(-85.0),
                Angle::from_degrees(0.0),
            ),
            None
        );
    }

    #[test]
    fn test_ecliptic() {
        let star1 = Observation::from_polar(
            Angle::from_clock(9, 34, 53.6),
            Angle::from_degminsec(19, 32, 14.2),
            1.0,
        );
        assert_eq!(
            star1.ecliptical(Date::from_calendar(1950, 0, 1, Angle::default())),
            (
                Angle::from_degminsec(139, 41, 10.0),
                Angle::from_degminsec(4, 52, 31.0),
                0.9999999999999999
            )
        );
        assert_eq!(
            Observation::from_ecliptical(
                Angle::from_degminsec(139, 41, 10.0),
                Angle::from_degminsec(4, 52, 31.0),
                1.0,
                Date::from_calendar(1950, 0, 1, Angle::default())
            ),
            star1
        );
    }

    #[test]
    fn test_galactic() {
        let star1 = Observation::from_equatorial(
            Angle::from_clock(10, 21, 0.0),
            Angle::from_degminsec(10, 3, 11.0),
            1.0,
        );
        assert_eq!(
            star1.galactic(),
            (
                Angle::from_degminsec(232, 14, 52.0),
                Angle::from_degminsec(51, 07, 20.0),
                1.0000000393560244
            )
        );
        let (l, b, d) = star1.galactic();
        assert_eq!(Observation::from_galactic(l, b, d), star1)
    }

    #[test]
    fn test_cart() {
        let c = moon::MOON.earth_observation(Date::J2000); // test coord: moon on epoch j2k
        let norm = Observation(c.0.normalize());
        let (rac, dec, _) = c.polar();
        let (ran, den, _) = norm.polar();
        assert_eq!((rac, dec), (ran, den));

        let c = Observation::from_polar(Angle::from_degrees(90.0), Angle::from_degrees(0.0), 1.0);
        assert_eq!(c.cartesian(), (6.123233995736766e-17, 1.0, 0.0));
        assert_eq!(
            Position::from_cartesian(0.0, 1.0, 0.0).observe_from_position(Position::ZERO),
            c
        );
        assert_eq!(Observation::from_cartesian(0.0, 1.0, 0.0), c);
    }

    #[test]
    /// Make llvm-cov happy
    fn test_obvious() {
        assert_eq!(Position::ZERO.speed(Date::J2000), None);
        assert_eq!(SUN.speed(Date::ZERO), Some(0.0));
        assert!(
            SUN.emits_own_light()
                && !MOON.emits_own_light()
                && !SATURN.emits_own_light()
                && Star::default().emits_own_light()
                && Star::default().speed(Date::ZERO).is_none()
        );

        let s = Star::default();

        assert_eq!(s.brightness_from_earth(Date::ZERO), 0.0);
        assert_eq!(s.angular_diameter_from_earth(Date::ZERO).radians(), 0.0);

        println!("{:?}", Observation::from_cartesian(0.0, 1.0, 1.0));
    }
}
