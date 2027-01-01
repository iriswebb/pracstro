use crate::ephem_core::catalog;
use pracstro::{coord, sol};

#[derive(Debug, PartialEq, Clone)]
pub enum CelestObj {
    Planet(sol::Planet),
    Moon,
    Sun,
    Star(catalog::Star),
    Crd(coord::Observation),
}
