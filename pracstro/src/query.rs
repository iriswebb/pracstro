//! Basic ephemeris query-ing and generalized object representation

use crate::{CelestialObject, VisibleObject};

/// An object that is possible to query ephemeris from
pub enum QueryableObject<'a> {
    /// The Sun, Stars, Planets, Moons, etc
    Visible(&'a dyn VisibleObject),
    /// Fixed points, Space Probes
    Invisible(&'a dyn CelestialObject),
}
