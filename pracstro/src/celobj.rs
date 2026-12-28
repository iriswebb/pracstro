//! Celestial object trait for generics

use core::fmt::Display;

use crate::coord::{Coord, Position};
use crate::time::{self, Angle};

#[cfg(feature = "libm")]
#[allow(unused_imports)]
use core_maths::*;

/// A celestial object, defined by the ability to query its position from time
pub trait CelestialObject: Display {
    /// The absolute position of the object, equatorial heliocentric ICRF AU
    fn position(&self, d: time::Date) -> Position;

    /// The speed of the object, in meters per second, sun-relative
    fn speed(&self, d: time::Date) -> Option<f64>;

    /// Coordinates, Earth Relative
    fn location_from_earth(&self, d: time::Date) -> Coord {
        self.position(d).coords_geo(d)
    }

    /// The distance from earth
    fn distance_from_earth(&self, d: time::Date) -> f64 {
        self.position(d).solar_to_geo(d).dist()
    }

    /// The coordinates of the object relative to another object, equatorial ICRF AU
    fn observe(&self, d: time::Date, observing_from: &dyn CelestialObject) -> Coord {
        (self.position(d) - observing_from.position(d)).coords_referenceobject_relative()
    }
}

/// An object with brightness
pub trait VisibleObject: CelestialObject {
    /// The absolute magnitude of the object
    fn brightness(&self, d: time::Date) -> f64;

    /// Does this object emit its own light?
    fn emits_own_light(&self) -> bool;

    /// The Angular Diameter of the object
    fn angular_diameter_from_earth(&self, d: time::Date) -> Angle;

    /// The phase angle of the object
    fn phase_angle_from_earth(&self, d: time::Date) -> Angle;

    /// Returns the illuminated fraction of a object
    fn illuminated_fraction_from_earth(&self, d: time::Date) -> f64 {
        0.5 * (1.0 - self.phase_angle_from_earth(d).cos())
    }
}

/// An object that is possible to query ephemeris from
pub enum QueryableObject<'a> {
    /// The Sun, Stars, Planets, Moons, etc
    Visible(&'a dyn VisibleObject),
    /// Fixed points, Space Probes
    Invisible(&'a dyn CelestialObject),
}
