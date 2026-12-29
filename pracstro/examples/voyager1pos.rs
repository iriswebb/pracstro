use pracstro::{probe::gen_voyager_1, sol::EARTH, time::Angle, *};

fn main() {
    let sd = time::Date::from_calendar(1977, 10, 1, Angle::ZERO);
    let fd = time::Date::from_calendar(2026, 7, 31, Angle::ZERO);
    let voyager1 = gen_voyager_1();

    let mut d = sd.julian();
    loop {
        let date = time::Date::from_julian(d);

        let (ra, de, dist) = voyager1.observe(date, &EARTH).polar();

        let cal = date.calendar();

        println!(
            "{}-{}-{}, {}, {}, {},",
            cal.0,
            cal.1,
            cal.2,
            ra.degrees(),
            de.to_latitude().degrees(),
            dist,
        );

        if date > fd {
            break;
        }
        d += 1.0;
    }
}
