//! The foot of a wall through a valley round (or over a ridge), rounded up to the valley's own
//! radius, run into a wall across each end instead of stopping at cut ends.

use super::bodies::{RAMP, Valley, valley_foot, valley_radius};
use super::*;

/// The two end walls: a plate 1 thick across the end at x = −10, and one square to the ramp beyond
/// its far end, each from y = −5 to 6 and from the floor's base at z = −10 up to the wall's top
/// at 12. With them, how much of each the floor's and the wall's end faces cover (the round's
/// spandrel aside): at x = −10, the floor 6 wide and 10 deep and the wall 5 wide and 22 high; at
/// the ramp's end, the floor from the base up to the ramp's end and the wall its whole height.
fn end_walls(ridge: bool) -> (Shape, f64, f64, f64) {
    let (p1, t, n) = Valley { rho: 1.0, ridge }.ramp();
    let p2 = [p1[0] + RAMP * t[0], p1[1] + RAMP * t[1]];
    // Along n from p2 to the base and to the top.
    let (low, high) = ((-10.0 - p2[1]) / n[1], (12.0 - p2[1]) / n[1]);
    let tall = high - low;
    let near = axis_box([-11.0, -5.0, -10.0], [-10.0, 6.0, 12.0]);
    let far = Primitive::Box {
        frame: Frame {
            origin: [p2[0] + low * n[0], -5.0, p2[1] + low * n[1]],
            x: [t[0], 0.0, t[1]],
            y: [0.0, 1.0, 0.0],
            z: [n[0], 0.0, n[1]],
        },
        size: [1.0, 11.0, tall],
    };
    let plate = |h: f64| (11.0 * h, 2.0 * (11.0 + h + 11.0 * h));
    let (v1, a1) = plate(22.0);
    let (v2, a2) = plate(tall);
    let contacts = 6.0 * 10.0 + 5.0 * 22.0 + 6.0 * -low + 5.0 * tall;
    (
        Shape::bool(Op::Union, near, far),
        v1 + v2,
        a1 + a2,
        contacts,
    )
}

/// The valley family's foot, run into end walls: at each end the round's chain ends at a vertex
/// of three concave edges, one of them named, so the round runs on and is cut flush by the end
/// wall. The volume is the open-ended case's and the plates'; the area is the open-ended case's
/// and the plates', less each face where they meet, on both sides, and less the round's spandrel
/// at each end, on both sides: `4r²(1 − π/4)`. At r = ρ the ball stands still in the valley, at
/// the limit, as in the open-ended family.
pub(super) fn foot_into_end_walls(r: &mut Rng) -> Drawn {
    let (ridge, rad) = valley_radius(r);
    let at = r.range(-9.0, -1.0);
    valley_into_walls(ridge, rad, at)
}

fn valley_into_walls(ridge: bool, rad: f64, at: f64) -> Drawn {
    let (base, want, mut exact) = valley_foot(ridge, rad, at);
    let (walls, v, a, contacts) = end_walls(ridge);
    exact.result_volume = exact.result_volume.map(|x| x + v);
    let spandrels = 4.0 * rad * rad * (1.0 - FRAC_PI_4);
    exact.result_area = exact
        .result_area
        .map(|x| x + a - 2.0 * contacts - spandrels);
    (
        Shape::bool(Op::Union, base, walls.clone()),
        Shape::bool(Op::Union, want, walls),
        exact,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle;

    /// The spec's worked figures for the valley, from a Python sum of its own.
    #[test]
    fn the_worked_figures() {
        for (rad, v, a) in [
            (1.0, 4122.064591, 2081.828076),
            (0.5, 4119.105154, 2086.152979),
        ] {
            let (_, _, e) = valley_into_walls(false, rad, -5.0);
            let (gv, ga) = (e.result_volume.unwrap(), e.result_area.unwrap());
            assert!(
                (gv - v).abs() < 1e-5 && (ga - a).abs() < 1e-5,
                "{rad}: {gv} {ga}"
            );
        }
    }

    /// What the end walls cover, by a fine grid over the open-ended result's end sections just
    /// inside each end: the floor's and the wall's faces and the round's spandrel, so the area
    /// lost on each side is the contacts and `S(r)` at each end.
    /// A point of an end's section, by its coordinates in it.
    type Place<'a> = dyn Fn(f64, f64) -> Vec3 + 'a;

    #[test]
    fn the_end_sections_are_the_contacts_and_the_spandrel() {
        for (ridge, rad) in [(false, 1.0), (false, 0.5), (true, 1.5), (true, 0.4)] {
            let (_, want, _) = valley_foot(ridge, rad, -5.0);
            let (_, _, _, contacts) = end_walls(ridge);
            let (p1, t, n) = Valley { rho: 1.0, ridge }.ramp();
            let p2 = [p1[0] + RAMP * t[0], p1[1] + RAMP * t[1]];
            let low = (-10.0 - p2[1]) / n[1];
            let high = (12.0 - p2[1]) / n[1];
            // Each end's section in its own coordinates (y, distance along the end's upward
            // direction), and the point it stands for a hair inside the end.
            let near = |y: f64, s: f64| [-10.0 + 1e-9, y, -10.0 + s];
            let far = |y: f64, s: f64| {
                let l = low + s;
                [
                    p2[0] + l * n[0] - 1e-9 * t[0],
                    y,
                    p2[1] + l * n[1] - 1e-9 * t[1],
                ]
            };
            let ends: [(&Place<'_>, f64); 2] = [(&near, 22.0), (&far, high - low)];
            let mut total = 0.0;
            let mut rng = Rng::new(7);
            for (at, tall) in ends {
                let (ny, ns) = (550, (tall * 50.0).ceil() as usize);
                let (dy, ds) = (11.0 / ny as f64, tall / ns as f64);
                for i in 0..ny {
                    for j in 0..ns {
                        let y = -5.0 + (i as f64 + rng.range(0.0, 1.0)) * dy;
                        let s = (j as f64 + rng.range(0.0, 1.0)) * ds;
                        if oracle::contains(&want, at(y, s)) {
                            total += dy * ds;
                        }
                    }
                }
            }
            let expect = contacts + 2.0 * rad * rad * (1.0 - FRAC_PI_4);
            assert!(
                (total - expect).abs() < 0.02,
                "{ridge} {rad}: {total} {expect}"
            );
        }
    }
}
