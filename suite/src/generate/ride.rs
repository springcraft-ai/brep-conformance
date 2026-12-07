//! Rounds whose ball rides a rim: a concave root round whose underside ends at a waist, the ball
//! riding the waist's edge, and the convex rim of a step that ends in a cusp, where the ball cannot
//! ride and the round runs straight on.

use super::curved::HoleRim;
use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use std::f64::consts::SQRT_2;

/// The radius of the waists that narrow the plate, and half the length of the edge between them.
const WAIST: f64 = 5.0;
const HALF: f64 = 15.0;

/// A plate `h` thick from `z0`: an end on x in [−30, 0], y in [−20, 20], and a bridge on to x = 40
/// for |y| ≤ 10, its two reflex corners rounded by the waists of radius 5 about (5, ±15). Each
/// waist leaves the end's inner side x = 0 along its tangent at y = ±15, so the bridge is
/// `30 − 2√(x(10 − x))` wide at x in [0, 5]. With `bridge_only`, the bridge alone, from x = 0.
fn waisted_plate(z0: f64, h: f64, bridge_only: bool) -> Primitive {
    let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
    let waist = |cy: f64, start: f64| Seg::Arc {
        center: [WAIST, cy],
        radius: WAIST,
        start,
        sweep: -FRAC_PI_2,
    };
    let mut lp = vec![
        waist(-HALF, PI),
        line([WAIST, -10.0], [40.0, -10.0]),
        line([40.0, -10.0], [40.0, 10.0]),
        line([40.0, 10.0], [WAIST, 10.0]),
        waist(HALF, -FRAC_PI_2),
    ];
    if bridge_only {
        lp.push(line([0.0, HALF], [0.0, -HALF]));
    } else {
        lp.extend([
            line([0.0, HALF], [0.0, 20.0]),
            line([0.0, 20.0], [-30.0, 20.0]),
            line([-30.0, 20.0], [-30.0, -20.0]),
            line([-30.0, -20.0], [0.0, -20.0]),
            line([0.0, -20.0], [0.0, -HALF]),
        ]);
    }
    Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, z0]),
        profile: Profile { loops: vec![lp] },
        height: h,
    }
}

/// `∫₀^r w(x)·L(x) dx`, `w = r − √(x(2r − x))` the height of a plain round's spandrel at `x` from
/// the wall and `L = 30 − 2√(x(10 − x))` the bridge's width there: what a straight round of the
/// edge x = 0 takes or fills before the waists cut it back. With `x = r(1 − cos θ)` both roots are
/// smooth to the ends.
pub(super) fn cut_back_round(r: f64) -> f64 {
    crate::swept::integrate(
        |t| {
            let (s, c) = t.psin_cos();
            let x = r * (1.0 - c);
            let width = 2.0 * HALF - 2.0 * (x * (2.0 * WAIST - x)).sqrt();
            (r - r * s) * width * r * s
        },
        0.0,
        FRAC_PI_2,
    )
}

/// The waist's bottom edge as the rim a ball of radius `r` rides, in the coordinates of
/// [`HoleRim`]: its wall is the plate's underside, its floor the lug's inner side and its hole the
/// waist. `HoleRim`'s (x, y, z) is the plate's (z, y, x).
fn waist_rim(r: f64) -> HoleRim {
    HoleRim {
        wall: 0.0,
        r,
        hole: WAIST,
        tall: WAIST,
        mid: HALF,
        high: WAIST,
    }
}

/// `HoleRim`'s (x, y, z) as the plate's, mirrored in y where `flip`.
fn plate_coords(v: Vec3, flip: bool) -> Vec3 {
    [v[2], if flip { -v[1] } else { v[1] }, v[0]]
}

/// What the lug's root round fills: the plain section along the root where the ball touches the
/// underside, and the tube formula where it rides each waist's bottom edge.
pub(super) fn lug_fill(r: f64) -> f64 {
    waist_rim(r).swept_volume(2.0 * HALF)
}

/// The lug's root round as a truth on `base`: the ball's centre `r` out from the lug's side, and
/// `r` below the underside, or `r` from the waist's bottom edge where the underside has ended
/// under it, from y = −15 to 15.
fn lug_truth(base: Shape, r: f64) -> crate::swept::Truth {
    let rim = waist_rim(r);
    let ride = HALF - rim.half_span();
    let spine = crate::swept::Spine::sample(
        |y| {
            if y.abs() <= ride {
                return (
                    [r, y, -r],
                    [0.0, 1.0, 0.0],
                    [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
                );
            }
            let flip = y < 0.0;
            let (c, d, _, sides) = rim.spine(y.abs());
            let d = plate_coords(d, flip);
            let d = if flip { d.map(|a| -a) } else { d };
            (
                plate_coords(c, flip),
                d,
                sides.map(|s| plate_coords(s, flip)),
            )
        },
        -HALF,
        HALF,
        // 26 a millimetre, so the samples fall on y = ±11, where the ball starts to ride.
        780,
        false,
    );
    crate::swept::Truth {
        base,
        sweeps: vec![crate::swept::Sweep {
            spine,
            section: crate::swept::Section::Round {
                radius: r,
                // The farthest point of a section is the edge, at most r√2 from the centre.
                reach: r * SQRT_2 * 1.01,
            },
            fill: true,
        }],
        cut: vec![],
        join: vec![],
    }
}

/// The draft's lug: a plate z in [0, 10] waisted by cylinders of radius 5 about (5, ±15), with a
/// lug x in [−30, 0], z in [−10, 0] under its end. The lug's side meets the bridge's underside in
/// a concave edge from y = −15 to 15 that runs on tangentially into each waist's convex bottom
/// edge, where the convexity changes at a vertex and the chain stops. Rounded 2: for |y| > 11 the
/// underside under the ball has ended, and the ball, in the air, rides the waist's bottom edge
/// until it reaches the vertex. Before the round the solid holds 32500 − 125π.
pub(super) fn tangent_run_on(r: &mut Rng) -> Drawn {
    let rad = 2.0;
    let base = Shape::bool(
        Op::Union,
        waisted_plate(0.0, 10.0, false),
        axis_box([-30.0, -20.0, -10.0], [0.0, 20.0, 0.0]),
    );
    let volume = 32500.0 - 125.0 * PI + lug_fill(rad);
    let y = r.range(-10.0, 10.0);
    let exact = Exact {
        result_volume: Some(volume),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[0.0, y, 0.0]],
            rad,
            vec![],
        ))]),
        truth: Some(lug_truth(base.clone(), rad)),
        variant: Some("fillets/tangent-run-on-into-other-convexity"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The same plate with its end cut down to z = 5: the step's wall x = 0 meets the bridge's top in a
/// convex rim from y = −15 to 15, which meets each waist's top arc at (0, ±15, 10) in a cusp, so
/// they are not one chain. Rounded 2, the ball is inside the material and cannot reach the waist's
/// convex top edge, so it rides nothing: the round runs straight on and the waists cut it back. The
/// result is the solid less the round's straight spandrel; before the round it holds
/// 14500 − 125π.
pub(super) fn rim_round_ending_at_a_cusp(r: &mut Rng) -> Drawn {
    let rad = 2.0;
    let base = Shape::bool(
        Op::Union,
        waisted_plate(0.0, 5.0, false),
        waisted_plate(5.0, 5.0, true),
    );
    let spandrel = Shape::bool(
        Op::Difference,
        axis_box([-1.0, -21.0, 10.0 - rad], [rad, 21.0, 11.0]),
        rod([rad, -22.0, 10.0 - rad], [rad, 22.0, 10.0 - rad], rad),
    );
    let want = Shape::bool(Op::Difference, base.clone(), spandrel);
    let volume = 14500.0 - 125.0 * PI - cut_back_round(rad);
    let y = r.range(-10.0, 10.0);
    let exact = Exact {
        result_volume: Some(volume),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[0.0, y, 10.0]],
            rad,
            vec![],
        ))]),
        variant: Some("fillets/rim-round-ending-at-a-cusp"),
        ..Default::default()
    };
    (base, want, exact)
}

/// The hole of `rides-a-hole-rim` leaning down through the wall at `lean` in the xz plane: a
/// cylinder of radius 2.5 along `(cos lean, 0, −sin lean)` through (12, 6, high), which meets the
/// wall's face x = 12 in an ellipse 2.5 across and `2.5/cos lean` tall, its lowest point still 0.75
/// above the floor. Leaning down, the hole's side falls away under the ball's cap past the face, so
/// the ball touches the rim alone. The plate and wall lose `3π·2.5²/cos lean` to it (Cavalieri, the
/// ellipse through the wall's thickness); the mirror's rod adds `π·2.5²` times its length past the
/// face, since a cylinder cut slant by a plane through a point of its axis loses on one side what
/// it gains on the other.
pub(super) fn rides_a_leaning_hole_rim(r: &mut Rng) -> Drawn {
    let lean = [5.0f64, 8.0][(r.next_u64() % 2) as usize].to_radians();
    let (s, c) = lean.psin_cos();
    let hole = 2.5;
    let tall = hole / c;
    let rim = HoleRim {
        wall: 12.0,
        r: 1.5,
        hole,
        tall,
        mid: 6.0,
        high: 0.75 + tall,
    };
    let len = 12.0;
    let swept = rim.swept_volume(len);
    let axis = [c, 0.0, -s];
    let at = |x: f64| {
        let k = (x - 12.0) / c;
        [12.0 + k * axis[0], 6.0, rim.high + k * axis[2]]
    };
    let mirror = r.next_u64().is_multiple_of(2);
    let (base, volume) = if mirror {
        let rod = rod(at(9.0), at(17.0), hole);
        let block = axis_box([0.0; 3], [12.0, 12.0, 9.0]);
        let v = 1296.0 + PI * hole * hole * 5.0 / c - swept;
        (Shape::bool(Op::Union, block, rod), v)
    } else {
        // Past the wall on both sides, the end discs clear of its faces and of the plate.
        let rod = rod(at(8.5), at(15.5), hole);
        let plate = axis_box([0.0, 0.0, -4.0], [24.0, 12.0, 0.0]);
        let wall = axis_box([12.0, 0.0, 0.0], [15.0, 12.0, 9.0]);
        let v = 1476.0 - 3.0 * PI * hole * hole / c + swept;
        (
            Shape::bool(Op::Difference, Shape::bool(Op::Union, plate, wall), rod),
            v,
        )
    };
    let truth = rim.truth(base.clone(), len, !mirror);
    let y = if r.next_u64().is_multiple_of(2) {
        r.range(0.5, 3.0)
    } else {
        r.range(9.0, 11.5)
    };
    let exact = Exact {
        result_volume: Some(volume),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[12.0, y, 0.0]],
            rim.r,
            vec![],
        ))]),
        truth: Some(truth),
        variant: Some("fillets/rides-a-hole-rim"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(a: Vec3, b: Vec3) -> Vec3 {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    fn dot(a: Vec3, b: Vec3) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// An ellipse a hair from a circle rides as the circle does, its centre's derivatives meet
    /// differences, and a leaning hole's ball stays inside the hole past the wall's face.
    #[test]
    fn a_leaning_holes_rim_rides_as_worked() {
        let near = HoleRim {
            wall: 12.0,
            r: 1.5,
            hole: 2.5,
            tall: 2.5 * (1.0 + 1e-12),
            mid: 6.0,
            high: 3.25,
        };
        let v = near.swept_volume(12.0);
        assert!((v - 5.385299).abs() < 1e-6, "{v}");
        let lean = 8f64.to_radians();
        let tall = 2.5 / lean.pcos();
        let rim = HoleRim {
            tall,
            high: 0.75 + tall,
            ..near
        };
        let h = 1e-5;
        for y in [5.0, 6.0, 6.9, 7.6] {
            let (_, a1, a2) = rim.centre_x(y);
            let (b, b1, _) = rim.centre_x(y + h);
            let (c, c1, _) = rim.centre_x(y - h);
            assert!(((b - c) / (2.0 * h) - a1).abs() < 1e-8, "{y}");
            assert!(((b1 - c1) / (2.0 * h) - a2).abs() < 1e-6, "{y}");
            // The contact on the rim is r away and square to the spine.
            let (centre, d1, _, [_, to_rim]) = rim.spine(y);
            assert!(dot(to_rim, d1).abs() < 1e-12, "{y}");
            let q = rim.rim_point(y);
            let gap = sub(q, centre);
            assert!((dot(gap, gap) - 2.25).abs() < 1e-12, "{y}");
            // The ball's cap past the face lies in the hole: every point of it within 2.5 of the
            // hole's axis through (12, 6, high) along (cos, 0, −sin).
            let axis = [lean.pcos(), 0.0, -lean.psin()];
            for i in 0..=20 {
                for j in 0..40 {
                    let (st, ct) = (i as f64 * FRAC_PI_2 / 20.0).psin_cos();
                    let (sp, cp) = (j as f64 * TAU / 40.0).psin_cos();
                    let p = [
                        centre[0] + 1.5 * st,
                        centre[1] + 1.5 * ct * cp,
                        centre[2] + 1.5 * ct * sp,
                    ];
                    if p[0] <= 12.0 {
                        continue;
                    }
                    let d = sub(p, [12.0, 6.0, rim.high]);
                    let along = dot(d, axis);
                    let off = sub(d, axis.map(|a| a * along));
                    assert!(dot(off, off).sqrt() < 2.5 + 1e-9, "{y} {p:?}");
                }
            }
        }
    }

    /// The draft's figures: the lug's ride fills 21.269327 (worked there from the balls' upper
    /// envelope, here by the tube formula), the step's round takes 22.582335, and a round run on
    /// past the waists would fill that much under the lug instead.
    #[test]
    fn the_lug_and_the_step_keep_the_worked_figures() {
        let ride = lug_fill(2.0);
        assert!((ride - 21.269327).abs() < 1e-6, "{ride}");
        assert!((32500.0 - 125.0 * PI + ride - 32128.570246).abs() < 1e-6);
        let on = cut_back_round(2.0);
        assert!((on - 22.582335).abs() < 1e-6, "{on}");
        assert!((32500.0 - 125.0 * PI + on - 32129.883253).abs() < 1e-6);
        assert!((14500.0 - 125.0 * PI - on - 14084.718583).abs() < 1e-6);
        // The ride starts at y = 11, where the ball's contact on the underside reaches the waist.
        assert!((HALF - waist_rim(2.0).half_span() - 11.0).abs() < 1e-14);
    }

    /// The waisted plate's volume, and the step's and lug's, from the profile's own area.
    #[test]
    fn the_waisted_plates_hold_their_closed_forms() {
        let full = waisted_plate(0.0, 10.0, false).volume();
        assert!((full - (20500.0 - 125.0 * PI)).abs() < 1e-9, "{full}");
        let bridge = waisted_plate(5.0, 5.0, true).volume();
        let low = waisted_plate(0.0, 5.0, false).volume();
        assert!((bridge + low - (14500.0 - 125.0 * PI)).abs() < 1e-9);
    }

    /// The lug's truth fills what its volume counts, by a sample about the root.
    #[test]
    fn the_lugs_truth_fills_its_volume() {
        let truth = lug_truth(
            Shape::bool(
                Op::Union,
                waisted_plate(0.0, 10.0, false),
                axis_box([-30.0, -20.0, -10.0], [0.0, 20.0, 0.0]),
            ),
            2.0,
        );
        // Points in the air by the root, x in [0, 2], z in [−2, 0], |y| ≤ 16, on a jittered grid:
        // each the base does not hold counts if the truth fills it.
        let mut rng = Rng::new(5);
        let (nx, ny, nz) = (24, 192, 24);
        let cell = (2.0 / nx as f64) * (32.0 / ny as f64) * (2.0 / nz as f64);
        let mut filled = 0.0;
        for i in 0..nx {
            for j in 0..ny {
                for k in 0..nz {
                    let p = [
                        (i as f64 + rng.range(0.0, 1.0)) * 2.0 / nx as f64,
                        -16.0 + (j as f64 + rng.range(0.0, 1.0)) * 32.0 / ny as f64,
                        -2.0 + (k as f64 + rng.range(0.0, 1.0)) * 2.0 / nz as f64,
                    ];
                    if truth.contains(p) {
                        filled += cell;
                    }
                }
            }
        }
        // The base's own part of that box: the bridge's strip of it is all above z = 0, so none.
        let want = lug_fill(2.0);
        assert!((filled - want).abs() < 0.05 * want, "{filled} {want}");
    }
}
