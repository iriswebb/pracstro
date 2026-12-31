//! Basic ephemeris query-ing and generalized object representation

use crate::coord::{Observation, Position};
use crate::moon::MOON;
use crate::sol::{PLANETS, SUN};
use crate::time::{Angle, Date};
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

/// A Basic Representation of a star, containing position and parallax information
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Star {
    /// Location at J2000
    pub loc_j2k: Position,
    /// Absolute Magnitude
    pub mag: f64,
    /// Parallax
    pub pi: Angle,
    /// Proper Motion, Right Ascension
    pub pm_ra: Angle,
    /// Proper Motion, Declination
    pub pm_dec: Angle,
}

impl CelestialObject for Star {
    fn position(&self, d: crate::time::Date) -> Position {
        let (ra, de, dist) = self.loc_j2k.observe_from_position(Position::ZERO).polar();
        let y = (d - Date::J2000).julian() / 365.25;
        Observation::from_polar(ra - (self.pm_ra * y), de - (self.pm_dec * y), dist)
            .centered_on(Position::ZERO)
    }

    fn speed(&self, _: crate::time::Date) -> Option<f64> {
        None
    }
}

impl VisibleObject for Star {
    fn emits_own_light(&self) -> bool {
        true
    }

    fn brightness_from_earth(&self, _: crate::time::Date) -> f64 {
        self.mag
    }

    fn angular_diameter_from_earth(&self, _: crate::time::Date) -> Angle {
        Angle::ZERO
    }
}

#[derive(Default)]
/// Basic Catalog
pub struct BasicCatalog(pub BTreeMap<String, QueryableObject>);

impl BasicCatalog {
    /// Create an empty catalog
    pub fn new() -> Self {
        BasicCatalog::default()
    }

    /// Create a catalog with all objects
    pub fn with_all() -> Self {
        let mut cat = BasicCatalog::new();
        cat.add_sun();
        cat.add_moon();
        cat.add_planets();
        cat.add_stars();
        cat
    }

    /// Adds the planets including Pluto
    pub fn add_planets(&mut self) {
        for planet in PLANETS {
            self.0.insert(
                planet.name.to_string().to_lowercase(),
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

    /// Adds 97 stars from <https://www.celestialprogramming.com/snippets/CommonStarNames.html>
    pub fn add_stars(&mut self) {
        include_str!("dat/stars.csv")
            .lines()
            .skip(1)
            .map(|star| {
                let p: Vec<&str> = star.split(',').collect();
                (
                    p[0],
                    (Star {
                        loc_j2k: Observation::from_equatorial(
                            Angle::from_degrees(p[1].parse().unwrap()),
                            Angle::from_degrees(p[2].parse().unwrap()),
                            (1.0 / (p[4].parse::<f64>().unwrap() / 1000.0)) * 206_265.0,
                        )
                        .centered_on(Position::ZERO),
                        mag: p[3].parse().unwrap(),
                        pi: Angle::from_degrees(p[4].parse::<f64>().unwrap() / 3_600_000.0),
                        pm_ra: Angle::from_degrees(p[5].parse::<f64>().unwrap() / 3_600_000.0),
                        pm_dec: Angle::from_degrees(p[6].parse::<f64>().unwrap() / 3_600_000.0),
                    }),
                )
            })
            .for_each(|(n, s)| {
                self.0
                    .insert(n.to_string(), QueryableObject::Visible(Box::new(s)));
            });
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        coord::{Observation, Position},
        query::{BasicCatalog, QueryableObject},
        time::{Angle, Date},
    };

    #[test]
    fn test_star_catalog() {
        let catalog = BasicCatalog::with_all();
        let pollux = match &catalog.0.get("pollux").unwrap() {
            &QueryableObject::Visible(s) => s,
            _ => panic!(),
        };
        let date = Date::from_calendar(2026, 12, 30, Angle::ZERO);
        assert_eq!(
            pollux.position(date).observe_from_position(Position::ZERO),
            Observation::from_equatorial(
                Angle::from_degminsec(118, 33, 4.72),
                Angle::from_degminsec(30, 14, 39.13),
                2132158.3626214596
            )
        )
    }
}
