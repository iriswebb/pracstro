use crate::ephem_core::value::CelestObj;
use crate::value::*;
use pracstro::{self, moon, sol, time};
use pracstro::{CelestialObject, VisibleObject};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Property {
    Equatorial,
    Ecliptic,
    Distance,
    Magnitude,
    PhaseDefault,
    PhaseName,
    PhaseEmoji,
    PhaseAngle,
    AngDia,
    IllumFrac,
    Rise,
    Set,
    AngBet(CelestObj),
}
impl fmt::Display for Property {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Property::Equatorial => "Coordinates (RA/De)",
                Property::Ecliptic => "Coordinates (Ecliptic)",
                Property::Distance => "Distance",
                Property::Magnitude => "Magnitude",
                Property::PhaseDefault => "Phase",
                Property::PhaseEmoji => "Phase Emoji",
                Property::PhaseName => "Phase Name",
                Property::PhaseAngle => "Phase Angle",
                Property::IllumFrac => "Illuminated Frac.",
                Property::AngDia => "Angular Diameter",
                Property::Rise => "Rise Time",
                Property::Set => "Set Time",
                Property::AngBet(_) => "Angle Between Object",
            }
        )
    }
}

pub fn property_of(obj: &CelestObj, q: Property, rf: &RefFrame) -> Result<Value, &'static str> {
    fn hemisphere(ll: Option<(pracstro::time::Angle, pracstro::time::Angle)>) -> bool {
        if let Some((lat, _)) = ll {
            lat.to_latitude().degrees() <= 0.0
        } else {
            false
        }
    }
    match (q, obj.clone()) {
        (Property::Equatorial, CelestObj::Planet(p)) => Ok(Value::Crd(
            p.location_from_earth(rf.date),
            CrdView::Equatorial,
        )),
        (Property::Equatorial, CelestObj::Sun) => Ok(Value::Crd(
            sol::SUN
                .location_from_earth(rf.date)
                .precess(time::Date::from_julian(2451545.0), rf.date),
            CrdView::Equatorial,
        )),
        (Property::Equatorial, CelestObj::Moon) => Ok(Value::Crd(
            moon::MOON.location_from_earth(rf.date),
            CrdView::Equatorial,
        )),
        (Property::Equatorial, CelestObj::Star(s)) => Ok(Value::Crd(
            s.loc_j2k.location_from_earth(rf.date),
            CrdView::Equatorial,
        )),
        (Property::Equatorial, CelestObj::Crd(s)) => Ok(Value::Crd(s, CrdView::Equatorial)),
        (Property::Ecliptic, _) => {
            let Value::Crd(p, _) = property_of(obj, Property::Equatorial, rf)? else {
                unreachable!();
            };
            Ok(Value::Crd(p, CrdView::Ecliptic(rf.date)))
        }
        (Property::Rise, _) => {
            if rf.latlong.is_none() {
                return Err("Need to specify a lat/long with -l");
            };
            let Value::Crd(p, _) = property_of(obj, Property::Equatorial, rf)? else {
                unreachable!();
            };
            match p.riseset(rf.date, rf.latlong.unwrap().0, rf.latlong.unwrap().1) {
                Some((x, _)) => Ok(Value::RsTime(Some(time::Date::from_time(rf.date, x)))),
                None => Ok(Value::RsTime(None)),
            }
        }
        (Property::Set, _) => {
            if rf.latlong.is_none() {
                return Err("Need to specify a lat/long with -l");
            };
            let Value::Crd(p, _) = property_of(obj, Property::Equatorial, rf)? else {
                unreachable!();
            };
            match p.riseset(rf.date, rf.latlong.unwrap().0, rf.latlong.unwrap().1) {
                Some((_, y)) => Ok(Value::RsTime(Some(time::Date::from_time(rf.date, y)))),
                None => Ok(Value::RsTime(None)),
            }
        }
        (Property::AngBet(c), _) => {
            let Value::Crd(p, _) = property_of(obj, Property::Equatorial, rf)? else {
                unreachable!();
            };
            let Value::Crd(o, _) = property_of(&c, Property::Equatorial, rf)? else {
                unreachable!();
            };
            Ok(Value::Ang(p.elongation(o), AngView::Angle))
        }
        (Property::Distance, CelestObj::Planet(p)) => {
            Ok(Value::Dist(p.distance_from_earth(rf.date)))
        }
        (Property::Distance, CelestObj::Sun) => {
            Ok(Value::Dist(sol::SUN.distance_from_earth(rf.date)))
        }
        (Property::Distance, CelestObj::Moon) => {
            Ok(Value::Dist(moon::MOON.distance_from_earth(rf.date)))
        }
        (Property::Distance, CelestObj::Star(s)) => {
            Ok(Value::Dist((1.0 / (s.pi.degrees() * 3600.0)) * 206_265.0))
        }
        (Property::Magnitude, CelestObj::Planet(p)) => {
            Ok(Value::Num(p.brightness_from_earth(rf.date)))
        }
        (Property::Magnitude, CelestObj::Star(s)) => Ok(Value::Num(s.mag)),
        (Property::Magnitude, CelestObj::Sun) => {
            Ok(Value::Num(sol::SUN.brightness_from_earth(rf.date)))
        }
        (Property::Magnitude, CelestObj::Moon) => {
            Ok(Value::Num(moon::MOON.brightness_from_earth(rf.date)))
        }
        (Property::PhaseDefault, CelestObj::Planet(p)) => Ok(Value::Phase(
            p.phase_angle_from_earth(rf.date),
            PhaseView::Default(hemisphere(rf.latlong)),
        )),
        (Property::PhaseDefault, CelestObj::Moon) => Ok(Value::Phase(
            moon::MOON.phase_angle_from_earth(rf.date),
            PhaseView::Default(hemisphere(rf.latlong)),
        )),
        (Property::PhaseEmoji, _) => {
            let Value::Phase(p, _) = property_of(obj, Property::PhaseDefault, rf)? else {
                unreachable!();
            };
            // The default emojis for people who don't specify a latitude are the northern ones
            if hemisphere(rf.latlong) {
                Ok(Value::Phase(p, PhaseView::Emoji(true)))
            } else {
                Ok(Value::Phase(p, PhaseView::Emoji(false)))
            }
        }
        (Property::PhaseName, _) => {
            let Value::Phase(p, _) = property_of(obj, Property::PhaseDefault, rf)? else {
                unreachable!();
            };
            Ok(Value::Phase(p, PhaseView::PhaseName))
        }
        (Property::PhaseAngle, _) => {
            let Value::Phase(p, _) = property_of(obj, Property::PhaseDefault, rf)? else {
                unreachable!();
            };
            Ok(Value::Phase(p, PhaseView::PhaseAngle))
        }
        (Property::IllumFrac, _) => {
            let Value::Phase(p, _) = property_of(obj, Property::PhaseDefault, rf)? else {
                unreachable!();
            };
            Ok(Value::Phase(p, PhaseView::Illumfrac))
        }
        (Property::AngDia, CelestObj::Planet(p)) => Ok(Value::Ang(
            p.angular_diameter_from_earth(rf.date),
            AngView::Angle,
        )),
        (Property::AngDia, CelestObj::Sun) => Ok(Value::Ang(
            sol::SUN.angular_diameter_from_earth(rf.date),
            AngView::Angle,
        )),
        (Property::AngDia, CelestObj::Moon) => Ok(Value::Ang(
            moon::MOON.angular_diameter_from_earth(rf.date),
            AngView::Angle,
        )),
        (Property::PhaseDefault, _) => Err("Can't get phase of a star"),
        (_, CelestObj::Crd(_)) => Err("Can't get that property for a raw coordinate"),
        (Property::AngDia, CelestObj::Star(_)) => Err("Angular diameter of star not known"),
    }
}

/// An object and a CSV list of properties. The return stack is these properties.
pub fn run(
    object: &CelestObj,
    proplist: &[Property],
    latlong: Location,
    date: time::Date,
) -> Result<Vec<Value>, &'static str> {
    Ok(proplist
        .iter()
        .map(|prop| {
            property_of(object, prop.clone(), &RefFrame { latlong, date })
                .unwrap_or_else(|e| panic!("Error on property {prop}: {e}"))
        })
        .collect())
}

/// All the data needed for the CGI Display
#[derive(Default, Clone, Copy)]
pub struct CGIData {
    pub dist: f64,
    pub brightness: f64,
    pub location: pracstro::coord::Observation,
    pub angdia: Option<time::Angle>,
    pub phaseangle: Option<f64>,
}

/// Generate all the data CGI needs
pub fn generate_cgi_data(object: &CelestObj, date: time::Date) -> CGIData {
    let mut data: CGIData = CGIData::default();
    let rf = RefFrame {
        date,
        latlong: None,
    };
    if let Ok(Value::Dist(dist)) = property_of(object, Property::Distance, &rf) {
        data.dist = dist;
    } else {
        unreachable!()
    }
    if let Ok(Value::Num(brightness)) = property_of(object, Property::Magnitude, &rf) {
        data.brightness = brightness;
    } else {
        unreachable!()
    }
    if let Ok(Value::Ang(angdia, _)) = property_of(object, Property::AngDia, &rf) {
        data.angdia = Some(angdia);
    } else {
        data.angdia = None;
    }
    if let Ok(Value::Crd(location, _)) = property_of(object, Property::Equatorial, &rf) {
        data.location = location;
    } else {
        unreachable!()
    }
    if let Ok(Value::Phase(phaseangle, _)) = property_of(object, Property::PhaseAngle, &rf) {
        data.phaseangle = Some(phaseangle.radians())
    } else {
        data.phaseangle = None
    }

    data
}
