//! Basic ephemeris query-ing and generalized object representation

use crate::moon::MOON;
use crate::sol::{PLANETS, SUN};
use crate::{CelestialObject, VisibleObject};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;

/// An object that is possible to query ephemeris from
pub enum QueryableObject {
    /// The Sun, Stars, Planets, Moons, etc
    Visible(Box<dyn VisibleObject>),
    /// Fixed points, Space Probes
    Invisible(Box<dyn CelestialObject>),
}

#[derive(Default)]
/// Base Catalog
pub struct BaseCatalog(pub BTreeMap<String, QueryableObject>);

impl BaseCatalog {
    /// Create an empty catalog
    pub fn new() -> Self {
        BaseCatalog::default()
    }

    /// Adds the planets including Pluto
    pub fn add_planets(&mut self) {
        for planet in PLANETS {
            self.0.insert(
                planet.to_string().to_lowercase(),
                QueryableObject::Visible(Box::new(planet.clone())),
            );
        }
    }

    /// Adds the Earths moon
    pub fn add_moon(&mut self) {
        self.0
            .insert("moon".to_string(), QueryableObject::Visible(Box::new(MOON)));
    }

    /// Adds the Sun
    pub fn add_sun(&mut self) {
        self.0
            .insert("sun".to_string(), QueryableObject::Visible(Box::new(SUN)));
    }
}
