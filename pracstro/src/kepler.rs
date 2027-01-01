//! Functions for modeling arbitrary solar keplerian orbits
//!
//! Adapted from XEphem's `libastro`

use crate::celobj::CelestialObject;
use crate::coord::Observation;
use crate::coord::Position;
use crate::sol::EARTH;
use crate::sol::SUN;
use crate::time::Angle;
use crate::time::Date;
use core::f64;

#[cfg(feature = "libm")]
#[allow(unused_imports)]
use core_maths::*;

impl CelestialObject for JPLRawElements {
    fn position(&self, d: Date) -> crate::coord::Position {
        match self.3 {
            ..=0.998 => obj_elliptical(d, *self),
            0.998..=1.002 => obj_parabolic(d, *self),
            _ => obj_hyperbolic(d, *self),
        }
    }

    fn speed(&self, d: Date) -> Option<f64> {
        let inv_sma = match self.1 {
            0.998..=1.002 => 0.0,
            _ => self.10.recip(),
        };
        Some(vis_viva(
            inv_sma,
            self.position(d).distance_from_sun(),
            1.988475E+30,
        ))
    }
}

/// This is a tuple so that CSV data from JPL Horizons can be effortlessly translated into code
///
/// To make one of these, use the JPL Horizons interface @ <https://ssd.jpl.nasa.gov/horizons/app.html#/>,
/// with ephemeris type as Osculating Orbital Elements, CSV format enabled, and reference plane set to ecliptic XY.
/// Any other settings are wrong.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct JPLRawElements(
    /// Epoch of parameters, JDTDB
    pub f64,
    /// * EC     Eccentricity, e
    pub f64,
    /// * QR     Periapsis distance, q (au)
    pub f64,
    /// * IN     Inclination w.r.t X-Y plane, i (degrees)
    pub f64,
    /// * OM     Longitude of Ascending Node, OMEGA, (degrees)
    pub f64,
    /// * W      Argument of Perifocus, w (degrees)
    pub f64,
    /// * Tp     Time of periapsis (Julian Day Number)
    pub f64,
    /// * N      Mean motion, n (degrees/day)
    pub f64,
    /// * MA     Mean anomaly, M (degrees)
    pub f64,
    /// * TA     True anomaly, nu (degrees)
    pub f64,
    /// * A      Semi-major axis, a (au)
    pub f64,
    /// * AD     Apoapsis distance (au)
    pub f64,
    /// * PR     Sidereal orbit period (day)
    pub f64,
);
/// Calculates the instantaneous orbital speed for any keplerian orbit.
///
/// Arguments are AU, Returns meters per second.
///
/// Accepts the inverse of a instead of a because
/// for parabolic orbits a is infinite.
/// (In which case the inverse of is 0)
pub fn vis_viva(inverse_of_a: f64, parent_dist: f64, parent_mass: f64) -> f64 {
    const G: f64 = 6.6743015E-11;
    const AU_TO_M: f64 = 149597870700.0;

    // Convert to M
    let dist = parent_dist * AU_TO_M;
    let inverse_of_a = inverse_of_a * AU_TO_M.recip();

    ((G * parent_mass) * ((2.0 / dist) - inverse_of_a)).sqrt()
}

// For some reason, all the two body formula math uses degrees instead of radians
/// Solve the equation of Kepler
pub fn kepler(m: Angle, ecc: f64) -> f64 {
    let m = m.radians();
    let mut e = m;
    let mut delta: f64;

    delta = e - ecc * e.sin() - m;
    e -= delta / (1.0 - ecc * e.cos());
    while delta.abs() > 1E-6 {
        delta = e - ecc * e.sin() - m;
        e -= delta / (1.0 - ecc * e.cos());
    }
    e.to_degrees()
}

/// Solves True Anomaly and the radius vector:
/// computes: v = true anomaly   (degrees)
///           r = radius vector  (a.u.)
///   from:   m = mean anomaly   (degrees)
///           e = eccentricity
///           a = semimajor axis (a.u.)
///
pub fn vrc(tp: f64, e: f64, q: f64) -> (Angle, f64) {
    if tp == 0.0 {
        let v = Angle::default();
        let r = q;
        return (v, r);
    }

    let lambda = (1.0 - e) / (1.0 + e);

    // Elliptic
    if lambda > 0.0 {
        let a = q / (1.0 - e);
        // Gauss gravitational constant
        let m = Angle::from_degrees(1.720209895E-2f64.to_degrees() * tp / (a * a * a).sqrt());
        let ean = kepler(m, e).to_radians();
        let x = a * (ean.cos() - e);
        let y = a * (1. - e * e).sqrt() * ean.sin();
        let r = x.hypot(y);
        let v = Angle::atan2(y, x);

        (v, r)
    }
    // Hyperbolic
    else {
        let a = q / (e - 1.0); /* Semi-major axis */
        let n = 1.720209895E-2 * tp / (a * a * a).sqrt(); /* "Daily motion" */
        let g = n / e;
        let adgg = 1E+10;

        let mut adgg2 = adgg;
        let mut gs = (g * g + 1.0).sqrt();
        let mut dg = -(e * g - (g + gs).ln() - n) / (e - 1.0 / gs);
        let mut g = g + dg;
        let mut adgg = (dg / g).abs();

        while adgg < adgg2 && adgg > 1E-5 {
            adgg2 = adgg;
            gs = (g * g + 1.0).sqrt();
            dg = -(e * g - (g + gs).ln() - n) / (e - 1.0 / gs);
            g += dg;
            adgg = (dg / g).abs();
        }
        gs = (g * g + 1.0).sqrt();
        let v = Angle::from_degrees(
            2.0 * (((e + 1.0) / (e - 1.0)).sqrt() * g / (gs + 1.0))
                .atan()
                .to_degrees(),
        );
        let r = q * (1.0 + e) / (1.0 + e * v.cos());
        (v, r)
    }
}

fn helio_to_object(psi: f64, lpd: f64, d: Date, r: f64) -> Position {
    use crate::CelestialObject;
    let (lsn, rsn) = (
        SUN.location_from_earth(d).ecliptical(d).0.radians(),
        SUN.distance_from_earth(d),
    );
    /* heliocentric latitude (ecl) */
    let lg = lsn + f64::consts::PI;
    let cpsi = psi.cos();
    let spsi = psi.sin();
    let rpd = r * cpsi;

    /* helio angle between object and earth */
    let ll = lpd - lg;
    let (sll, cll) = ll.sin_cos();

    /* distance from the Earth */
    let rho = (rsn * rsn + r * r - 2.0 * rsn * r * cpsi * ll.cos()).sqrt();

    /* find geocentric ecliptic longitude and latitude */
    let lam = if rpd < rsn {
        ((-rpd * sll) / (rsn - (rpd * cll))).atan() + lg + f64::consts::PI
    } else {
        ((rsn * sll) / (rpd - (rsn * cll))).atan() + lpd
    };

    let lam = Angle::from_radians(lam).radians();
    let bet = ((rpd * spsi * (lam - lpd).sin()) / (cpsi * rsn * sll)).atan();

    Observation::from_ecliptical(Angle::from_radians(lam), Angle::from_radians(bet), rho, d)
        .centered_on(EARTH.position(d))
}

/// Calculates Position for a Parabolic Object
pub fn obj_parabolic(date: Date, op: JPLRawElements) -> Position {
    let errlimit = 0.0001;

    let inc = op.3.to_radians();
    let ap = op.5.to_radians();
    let qp = op.2;
    let om = op.4.to_radians();

    let w = ((date.julian() - op.6) * 3.649116e-02) / (qp * (qp.sqrt()));
    let mut s = w / 3.0;
    let mut s2 = s * s;
    let mut d;
    for _ in 0..100 {
        s2 = s * s;
        d = (s2 + 3.0) * s - w;
        if d.abs() <= errlimit {
            break;
        }
        s = ((2.0 * s * s2) + w) / (3.0 * (s2 + 1.0));
    }
    let nu = 2.0 * s.atan();
    let rp = qp * (1.0 + s2);
    let l = nu + ap;
    let (sl, cl) = l.sin_cos();
    let spsi = sl * inc.sin();
    let psi = spsi.asin();
    let y = sl * inc.cos();
    let mut lpd = (y / cl).atan() + om;
    if cl < 0.0 {
        lpd += f64::consts::PI
    }
    lpd = Angle::from_radians(lpd).radians();

    helio_to_object(psi, lpd, date, rp)
}

/// Calculates Position for an Elliptical Object
pub fn obj_elliptical(d: Date, op: JPLRawElements) -> Position {
    // True anomaly and sun-object distance
    let (v, r) = vrc(d.julian() - op.6, op.1, op.10 * (1.0 - op.1));

    /* angle from ascending node */
    let (slo, clo) = (v + Angle::from_degrees(op.5)).sin_cos();

    let psi = (slo * op.3.to_radians().sin()).asin();
    let y = slo * op.3.to_radians().cos();

    /* heliocentric longitude (ecl) */
    let mut lpd = (y / clo) + op.4.to_radians();
    if clo < 0.0 {
        lpd += f64::consts::PI;
    }

    helio_to_object(psi, lpd, d, r)
}

/// Calculates Position for a Hyperbolic Object
pub fn obj_hyperbolic(d: Date, op: JPLRawElements) -> Position {
    // True anomaly and sun-object distance
    let (v, r) = vrc(d.julian() - op.6, op.1, op.10 * (1.0 - op.1));

    /* angle from ascending node */
    let (slo, clo) = (v + Angle::from_degrees(op.5)).sin_cos();

    let psi = (slo * op.3.to_radians().sin()).asin();
    let y = slo * op.3.to_radians().cos();

    /* heliocentric longitude (ecl) */
    let mut lpd = (y / clo).atan() + op.4.to_radians();
    if clo < 0.0 {
        lpd += f64::consts::PI;
    }

    helio_to_object(psi, lpd, d, r)
}

#[cfg(test)]
mod tests {
    use crate::{sol::EARTH, CelestialObject};

    use super::JPLRawElements;

    // Test Objects (Generated using JPL Horizons, all elements dated 2026-01-01T00:00:00 TBD)
    const VENUS: JPLRawElements = JPLRawElements(
        2461041.500000000,
        6.780942266658413E-03,
        7.184295614530095E-01,
        3.394392156342094E+00,
        7.660714242821713E+01,
        5.487317496286026E+01,
        2.460950913045631E+06,
        1.602123093497366E+00,
        1.451314515634737E+02,
        1.455726079640048E+02,
        7.233344506020272E-01,
        7.282393397510447E-01,
        2.247018356212165E+02,
    );
    const HALEBOP: JPLRawElements = JPLRawElements(
        2461041.500000000,
        9.949126551461109E-01,
        9.165130544288572E-01,
        8.976952938034762E+01,
        2.817372689030623E+02,
        1.306503045023052E+02,
        2.450536543945273E+06,
        4.075987636321965E-04,
        4.281807099917236E+00,
        1.655992632658057E+02,
        1.801554800689909E+02,
        3.593944470835529E+02,
        8.832215210663691E+05,
    );
    const VOYAGER2: JPLRawElements = JPLRawElements(
        2461041.500000000,
        6.283315906824292E+00,
        2.124898323240814E+01,
        7.900274168484320E+01,
        1.018247301091292E+02,
        1.300377591052990E+02,
        2.445451634079524E+06,
        1.221959218909291E-01,
        1.905018038308568E+03,
        8.916028523029459E+01,
        -4.021902836618472E+00,
        9.999999999999998E+99,
        9.999999999999998E+99,
    );

    const THRESHOLD: f64 = 0.3;

    macro_rules! assert_float_eq_loose {
        ($e:expr, $f:expr) => {
            let d = ($e - $f).abs();
            if d > THRESHOLD || d.is_nan() {
                panic!(
                    "FP Approx Expect {} but got {}, not within {}",
                    $f, $e, THRESHOLD
                );
            }
        };
    }

    const STRICT_THRESHOLD: f64 = 1.0;

    macro_rules! assert_float_eq_strict {
        ($e:expr, $f:expr) => {
            let d = ($e - $f).abs();
            if d > STRICT_THRESHOLD || d.is_nan() {
                panic!(
                    "FP Approx Expect {} but got {}, not within {}",
                    $f, $e, THRESHOLD
                );
            }
        };
    }

    #[test]
    fn test_kepl() {
        use crate::time::Angle;
        use crate::time::Date;

        let testdate_vvoyager = Date::from_calendar(2026, 07, 20, Angle::default());
        let testdate_halebopp = Date::from_calendar(1997, 04, 01, Angle::default());

        let coord = VENUS.observe(testdate_vvoyager, &EARTH);
        assert_float_eq_loose!(coord.equatorial().0.degrees(), 162.619893);
        assert_float_eq_loose!(coord.equatorial().1.degrees(), 8.325871295);
        assert_float_eq_strict!(VENUS.distance_from_earth(testdate_vvoyager), 0.9045147);
        assert_float_eq_strict!(VENUS.speed(testdate_vvoyager).unwrap(), 34956.0593699279);

        let coord = HALEBOP.observe(testdate_halebopp, &EARTH);
        assert_float_eq_loose!(coord.equatorial().0.degrees(), 31.0226061);
        assert_float_eq_loose!(coord.equatorial().1.degrees(), 43.0141461);
        assert_float_eq_strict!(HALEBOP.distance_from_earth(testdate_halebopp), 1.35560729);
        assert_float_eq_strict!(HALEBOP.speed(testdate_halebopp).unwrap(), 43906.60333778145);

        let coord = VOYAGER2.observe(testdate_vvoyager, &EARTH);
        assert_float_eq_loose!(coord.equatorial().0.degrees(), 303.15603528);
        assert_float_eq_loose!(coord.equatorial().1.to_latitude().degrees(), -59.79625509);
        assert_float_eq_strict!(VOYAGER2.distance_from_earth(testdate_vvoyager), 142.6615206);
        assert_float_eq_strict!(VOYAGER2.speed(testdate_vvoyager).unwrap(), 15262.7067879);
    }
}
