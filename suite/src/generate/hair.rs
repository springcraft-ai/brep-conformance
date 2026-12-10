//! Booleans a hair from degenerate: a key in its own pocket moved across by a few tolerances, and
//! a plane along a hole tilted a fraction of a nanoradian; and prisms on periodic splines of
//! degree one and two, whose sides a kernel that takes every spline for a smooth cubic gets wrong.

use super::cuts::{beyond, frame_box};
use super::*;

fn any_origin(r: &mut Rng) -> Vec3 {
    [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)]
}

/// The suite's tolerance, which the slivers are measured in.
const EPS: f64 = 1e-7;

/// The key's moves across its pocket's side, in tolerances: the first four inside the band where
/// the sliver may be kept or dropped, the last two past it, where it must be kept.
const KEY_MOVES: [f64; 6] = [0.0, 1.0, 1.6, 5.0, 20.0, 500.0];

/// A 4 × 4 key 3 deep in its own pocket, turned 30° in a 12 × 12 × 6 block, moved across a side
/// by s, each of [`KEY_MOVES`] in turn: it shares the sliver `s × 4 × 3` with the block. Past the
/// band the sliver is asked for by points of its top and sides; at 500ε its volume is also held to
/// its own size, `10·ε` times its area, and points midway through it are asked.
pub(super) fn key_in_pocket(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let s = EPS * KEY_MOVES[r.turn(KEY_MOVES.len())];
    let (sn, cs) = (PI / 6.0).psin_cos();
    let g = Frame {
        origin: at_frame(&f, [0.0, 0.0, 0.0]),
        x: [0, 1, 2].map(|k| cs * f.x[k] + sn * f.y[k]),
        y: [0, 1, 2].map(|k| -sn * f.x[k] + cs * f.y[k]),
        z: f.z,
    };
    let block = frame_box(&f, [-6.0, -6.0, 0.0], [6.0, 6.0, 6.0]);
    let pocket = frame_box(&g, [-2.0, -2.0, 3.0], [2.0, 2.0, 6.0]);
    let key = frame_box(&g, [-2.0 + s, -2.0, 3.0], [2.0 + s, 2.0, 6.0]);
    let (volume, area) = (12.0 * s, 24.0 + 14.0 * s);
    let kept = s > 0.0 && !inside_the_band(s);
    let x = 2.0 + s / 2.0;
    let mut marked = Vec::new();
    if kept {
        let faces = [
            ([x, 0.0, 6.0], g.z),
            ([x, -2.0, 4.5], g.y.map(|v| -v)),
            ([x, 2.0, 4.5], g.y),
        ];
        marked.extend(faces.map(|(p, out)| Marked {
            op: Op::Intersection,
            swap: false,
            at: at_frame(&g, p),
            across: Some(out),
        }));
    }
    if kept_across(s) {
        marked.extend(
            [[x, -1.0, 4.5], [x, 1.0, 4.5]]
                .map(|p| Marked::clear(Op::Intersection, false, at_frame(&g, p))),
        );
    }
    let exact = Exact {
        intersection_volume: Some(volume),
        intersection_area: kept.then_some(area),
        betti_intersection: kept.then_some([1, 0, 0]),
        small_intersection: kept_across(s),
        marked,
        variant: Some("booleans/tolerance/key-in-its-own-pocket"),
        ..Default::default()
    };
    (
        Shape::bool(Op::Difference, block, pocket),
        key.into(),
        exact,
    )
}

/// The hole's tilt off the plate's normal, toward the cut, rad.
const TILT: f64 = 5.7e-10;

/// A plate 10 × 10 × 4 with a hole of radius 1.6 through (5, 5, 2), tilted 5.7·10⁻¹⁰ rad toward
/// +y, cut by y ≤ 5.5, half a unit from the hole's axis: the plane meets the hole's side in an
/// ellipse billions of millimetres long, of which two lines lie in the plate. Each level z of the
/// plate keeps the hole's section on the near side of the line 0.5 − (z − 2)·tan θ from its centre,
/// a disc of radius r less the segment beyond it, stretched by 1/cos θ: `r²acos(d/r) − d√(r² − d²)`
/// for the segment, integrated over the plate's thickness by the suite's quadrature.
pub(super) fn plane_along_tilted_hole(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let rad = 1.6;
    let (st, ct) = TILT.psin_cos();
    let axis = [0, 1, 2].map(|k| st * f.y[k] + ct * f.z[k]);
    let centre = at_frame(&f, [5.0, 5.0, 2.0]);
    let rod = Primitive::Cylinder {
        frame: Frame {
            origin: [0, 1, 2].map(|k| centre[k] - 10.0 * axis[k]),
            x: f.x,
            y: [0, 1, 2].map(|k| ct * f.y[k] - st * f.z[k]),
            z: axis,
        },
        radius: rad,
        height: 20.0,
    };
    let plate = Shape::bool(
        Op::Difference,
        frame_box(&f, [0.0; 3], [10.0, 10.0, 4.0]),
        rod,
    );
    let below = beyond(at_frame(&f, [5.0, 5.5, 2.0]), f.y.map(|x| -x), 0.0, 100.0);
    let tan = st / ct;
    let kept = |z: f64| {
        let d: f64 = (0.5 - (z - 2.0) * tan) * ct;
        let segment = rad * rad * (d / rad).acos() - d * (rad * rad - d * d).sqrt();
        (PI * rad * rad - segment) / ct
    };
    let hole = crate::swept::integrate(kept, 0.0, 4.0);
    let exact = Exact {
        intersection_volume: Some(10.0 * 5.5 * 4.0 - hole),
        variant: Some("booleans/tolerance/plane-along-a-nearly-parallel-hole"),
        ..Default::default()
    };
    (plate, below.into(), exact)
}

/// The sides of the 48-gon the splines are drawn on.
const SIDES: usize = 48;

/// A periodic spline of `degree` on uniform knots, or on knots alternately 1 and 2 apart, through
/// the regular 48-gon of circumradius `rad`.
fn polygon_spline(degree: usize, rad: f64, uneven: bool) -> Spline {
    let mut ctrl: Vec<[f64; 2]> = (0..SIDES)
        .map(|i| {
            let (s, c) = (TAU * i as f64 / SIDES as f64).psin_cos();
            [rad * c, rad * s]
        })
        .collect();
    ctrl.extend_from_within(..degree);
    let n = ctrl.len() + degree + 1;
    let knots = if uneven {
        (0..n)
            .scan(0.0, |k, i| {
                let at = *k;
                *k += if i % 2 == 0 { 1.0 } else { 2.0 };
                Some(at)
            })
            .collect()
    } else {
        (0..n).map(|k| k as f64).collect()
    };
    Spline::new(degree, knots, ctrl)
}

/// A prism 5 high on a periodic spline through the regular 48-gon of circumradius 3, inside a box
/// that holds it whole. Of degree 1, on even or uneven knots, the spline is the polygon: area
/// `24R²·sin θ`, θ = 2π/48, outline `96R·sin(θ/2)`. Of degree 2 on even knots, each span is the
/// parabola from one side's midpoint to the next's, over the corner between: the polygon of
/// midpoints, circumradius `R cos(θ/2)`, and two thirds of each corner's triangle
/// `R² cos(θ/2) sin³(θ/2)`; its outline by the suite's quadrature. The three kinds are taken in
/// turn.
pub(super) fn spline_prisms(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let (rad, h, n) = (3.0, 5.0, SIDES as f64);
    let th = TAU / n;
    let (degree, uneven) = [(1, false), (1, true), (2, false)][r.turn(3)];
    let (area, outline) = if degree == 1 {
        (
            0.5 * n * rad * rad * th.sin(),
            2.0 * n * rad * (th / 2.0).sin(),
        )
    } else {
        let (s, c) = ((th / 2.0).sin(), (th / 2.0).cos());
        let mid = rad * c;
        let corner = rad * rad * c * s * s * s;
        // A span from m₀ through the corner P to m₁: B′(t) = 2((1 − t)(P − m₀) + t(m₁ − P)).
        let p = [rad, 0.0];
        let m0 = [mid * c, -mid * s];
        let m1 = [mid * c, mid * s];
        let span = crate::swept::integrate(
            |t| {
                let d = [0, 1].map(|k| 2.0 * ((1.0 - t) * (p[k] - m0[k]) + t * (m1[k] - p[k])));
                d[0].hypot(d[1])
            },
            0.0,
            1.0,
        );
        (
            n * (0.5 * mid * mid * th.sin() + 2.0 / 3.0 * corner),
            n * span,
        )
    };
    let prism = Primitive::Extrude {
        frame: f,
        profile: Profile {
            loops: vec![vec![Seg::Spline(polygon_spline(degree, rad, uneven))]],
        },
        height: h,
    };
    let exact = Exact {
        intersection_volume: Some(area * h),
        intersection_area: Some(2.0 * area + outline * h),
        variant: Some("constructions/spline-prism-of-degree-one-and-two"),
        ..Default::default()
    };
    let around = frame_box(&f, [-4.0, -4.0, -1.0], [4.0, 4.0, h + 1.0]);
    (prism.into(), around.into(), exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spline_prism_meets_the_protocols_own_measures() {
        for seed in 0..12 {
            let mut r = Rng::new(seed);
            r.at_case(seed as usize);
            let (a, _, e) = spline_prisms(&mut r);
            let Shape::Prim(p) = a else { unreachable!() };
            let (v, s) = (e.intersection_volume.unwrap(), e.intersection_area.unwrap());
            assert!((v - p.volume()).abs() < 1e-9 * v, "{v} {}", p.volume());
            assert!((s - p.area()).abs() < 1e-9 * s, "{s} {}", p.area());
        }
    }

    #[test]
    fn a_hole_tilted_by_nothing_leaves_the_upright_holes_closed_form() {
        let (_, _, e) = plane_along_tilted_hole(&mut Rng::new(3));
        let (rad, d): (f64, f64) = (1.6, 0.5);
        let segment = rad * rad * (d / rad).acos() - d * (rad * rad - d * d).sqrt();
        let upright = 220.0 - 4.0 * (PI * rad * rad - segment);
        let v = e.intersection_volume.unwrap();
        // The tilt moves the volume by about its tangent times the chord's moment: 10⁻⁸.
        assert!((v - upright).abs() < 1e-7, "{v} {upright}");
    }
}
