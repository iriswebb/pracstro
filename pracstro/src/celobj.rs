//! Celestial Object traits

use crate::coord::{Observation, Position};
use crate::sol::{EARTH, SUN};
use crate::time::{self, Angle};

#[cfg(feature = "libm")]
#[allow(unused_imports)]
use core_maths::*;

/// A celestial object, defined by the ability to query its position from time
pub trait CelestialObject: Send + Sync {
    /// The absolute position of the object, equatorial heliocentric ICRF AU
    fn position(&self, d: time::Date) -> Position;

    /// The speed of the object, in meters per second, parent-body-relative
    fn speed(&self, d: time::Date) -> Option<f64>;

    /// The coordinates of the object relative to another object, equatorial ICRF AU
    fn observe(&self, d: time::Date, observing_from: &dyn CelestialObject) -> Observation {
        self.position(d)
            .observe_from_position(observing_from.position(d))
    }

    /// Coordinates, Earth Relative
    fn location_from_earth(&self, d: time::Date) -> Observation {
        self.position(d).observe(d, &EARTH)
    }

    /// The distance from earth
    fn distance_from_earth(&self, d: time::Date) -> f64 {
        self.position(d).observe(d, &EARTH).distance_from_observer()
    }
}

/// An object with brightness
pub trait VisibleObject: CelestialObject {
    /// The magnitude of the object as observed from earth
    fn brightness_from_earth(&self, d: time::Date) -> f64;

    /// Does this object emit its own light?
    fn emits_own_light(&self) -> bool;

    /// The Angular Diameter of the object
    fn angular_diameter_from_earth(&self, d: time::Date) -> Angle;

    /// The phase angle of the object
    fn phase_angle_from_earth(&self, d: time::Date) -> Angle {
        let sep = SUN
            .location_from_earth(d)
            .elongation(self.location_from_earth(d));
        let (tx, ty, tz) = self.position(d).cartesian();
        let sp = (tx * tx + ty * ty + tz * tz).sqrt();
        let upa = time::Angle::asin(SUN.distance_from_earth(d) * (sep.sin() / sp));
        if (tx * tx + ty * ty + tz * tz).sqrt() < 1.0 {
            upa
        } else {
            upa + time::Angle::from_degrees(180.0)
        }
    }

    /// Returns the illuminated fraction of a object
    fn illuminated_fraction_from_earth(&self, d: time::Date) -> f64 {
        0.5 * (1.0 - self.phase_angle_from_earth(d).cos())
    }
}
