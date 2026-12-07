//! Rolling-ball blends past a box's edges: rounds that land on earlier rounds, rounds of turned
//! parts' rims where a plane meets a sphere or a torus, and others whose result is a profile or a
//! meridian worked exactly in its plane.

use super::plane;
use super::*;
use crate::portable::Portable;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

/// The point of a turned part's meridian at `p`, turned to `phi` about the z axis.
fn turned(p: [f64; 2], phi: f64) -> Vec3 {
    [p[0] * phi.pcos(), p[0] * phi.psin(), p[1]]
}

fn one_loop(lp: Vec<Seg>) -> Profile {
    Profile { loops: vec![lp] }
}

fn revolved(lp: Vec<Seg>) -> Primitive {
    Primitive::Revolve {
        frame: Frame::at([0.0; 3]),
        profile: one_loop(lp),
        angle: TAU,
    }
}

fn extruded(lp: Vec<Seg>, h: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: one_loop(lp),
        height: h,
    }
}

pub(super) fn blend(act: Act, points: Vec<Vec3>, size: f64, radii: Vec<f64>) -> Feature {
    Feature {
        act,
        points,
        size,
        pull: None,
        radii,
        matrix: None,
    }
}

/// Two corners of a profile next to each other, rounded one call after the other: `first` at `r0`
/// and then `second` at `r1`, each corner named by where it stands. The loop the two rounds leave,
/// or `None` where the second ball does not fit.
fn two_rounds(
    pts: &[[f64; 2]],
    first: [f64; 2],
    r0: f64,
    second: [f64; 2],
    r1: f64,
) -> Option<Vec<Seg>> {
    let lp = plane::sharp(pts);
    let a = plane::round(&lp, plane::ending_at(&lp, first), r0)?;
    plane::round(&a, plane::ending_at(&a, second), r1)
}

/// An L prism's concave inner corner and the convex corner at the far end of the short step
/// beside it, rounded one call after the other, in either order. The step is shorter than the two
/// rounds' reach along it in a third of the cases, so the second round lands on the first and the
/// two make an S-curve; in a third the rounds exactly meet; in the rest they stay clear. Two convex
/// corners cannot do this: a first round that fits leaves room before it for any second one
/// small enough to land on it. The result is the prism on the loop the rounds leave, worked in the
/// profile: circle tangency, times the height.
pub(super) fn onto_an_earlier_round_prism(r: &mut Rng) -> Drawn {
    loop {
        let (t, s, arm) = (r.range(4.0, 7.0), r.range(2.0, 3.5), r.range(5.0, 9.0));
        let (w, h) = (s + arm, r.range(3.0, 8.0));
        let pts = [
            [0.0, 0.0],
            [w, 0.0],
            [w, t],
            [arm, t],
            [arm, t + arm],
            [0.0, t + arm],
        ];
        let (inner, outer) = ([arm, t], [w, t]);
        // The convex round fits the arm t thick; the concave one is drawn against the step.
        let ro = t * r.range(0.15, 0.45);
        let ri = match r.next_u64() % 3 {
            0 => (s - ro) * r.range(0.3, 0.95),
            1 => s - ro,
            _ => (s - ro) + r.range(0.3, 1.5),
        };
        if ri <= 0.05 {
            continue;
        }
        let concave_first = r.next_u64().is_multiple_of(2);
        let z = h * r.range(0.2, 0.8);
        let at = |p: [f64; 2]| vec![[p[0], p[1], z]];
        let (a, b, ra, rb) = if concave_first {
            (inner, outer, ri, ro)
        } else {
            (outer, inner, ro, ri)
        };
        let Some(done) = two_rounds(&pts, a, ra, b, rb) else {
            continue;
        };
        let profile = one_loop(done.clone());
        let (area, len) = (profile.area(), profile.perimeter());
        let steps = vec![
            Step::Act(blend(Act::Fillet, at(a), ra, vec![])),
            Step::Act(blend(Act::Fillet, at(b), rb, vec![])),
        ];
        let exact = Exact {
            result_volume: Some(area * h),
            result_area: Some(2.0 * area + len * h),
            chain: Some(steps),
            variant: Some("fillets/onto-an-earlier-round/prism"),
            ..Default::default()
        };
        return (
            extruded(plane::sharp(&pts), h).into(),
            extruded(done, h).into(),
            exact,
        );
    }
}

/// Two corners of a loop next to each other, each named by where it stands.
type Pair = ([f64; 2], [f64; 2]);

/// A turned part's meridian, counter-clockwise from the axis, and the corners off the axis two
/// rounds may take, each with the next corner along: a shoulder between two cylinders, a cone
/// running into a cylinder, a ball's cap on a cylinder, and a blind bore's mouth and floor.
fn meridian(r: &mut Rng) -> (Vec<Seg>, Vec<Pair>) {
    match r.next_u64() % 4 {
        0 => {
            let (big, small) = (r.range(6.0, 10.0), r.range(2.5, 4.5));
            let (h1, h2) = (r.range(3.0, 6.0), r.range(9.0, 13.0));
            let pts = [
                [0.0, 0.0],
                [big, 0.0],
                [big, h1],
                [small, h1],
                [small, h2],
                [0.0, h2],
            ];
            (
                plane::sharp(&pts),
                vec![([big, h1], [small, h1]), ([small, h1], [big, h1])],
            )
        }
        1 => {
            let (big, small) = (r.range(6.0, 10.0), r.range(2.5, 4.5));
            let (h1, rise, h2) = (r.range(3.0, 6.0), r.range(1.5, 4.0), r.range(13.0, 16.0));
            let pts = [
                [0.0, 0.0],
                [big, 0.0],
                [big, h1],
                [small, h1 + rise],
                [small, h2],
                [0.0, h2],
            ];
            (
                plane::sharp(&pts),
                vec![
                    ([big, h1], [small, h1 + rise]),
                    ([small, h1 + rise], [big, h1]),
                ],
            )
        }
        2 => {
            // A cylinder of radius `rad` capped by a ball of radius `cap` > `rad` about the axis.
            let (rad, h) = (r.range(4.0, 7.0), r.range(4.0, 8.0));
            let cap = rad * r.range(1.3, 2.0);
            let zc = h - (cap * cap - rad * rad).sqrt();
            let start = (h - zc).patan2(rad);
            let lp = vec![
                Seg::Line {
                    a: [0.0, 0.0],
                    b: [rad, 0.0],
                },
                Seg::Line {
                    a: [rad, 0.0],
                    b: [rad, h],
                },
                Seg::Arc {
                    center: [0.0, zc],
                    radius: cap,
                    start,
                    sweep: FRAC_PI_2 - start,
                },
                Seg::Line {
                    a: [0.0, zc + cap],
                    b: [0.0, 0.0],
                },
            ];
            (lp, vec![([rad, 0.0], [rad, h]), ([rad, h], [rad, 0.0])])
        }
        _ => {
            let (rad, bore) = (r.range(7.0, 10.0), r.range(2.5, 4.5));
            let (h, floor) = (r.range(8.0, 12.0), r.range(3.0, 5.0));
            let pts = [
                [0.0, 0.0],
                [rad, 0.0],
                [rad, h],
                [bore, h],
                [bore, floor],
                [0.0, floor],
            ];
            (
                plane::sharp(&pts),
                vec![([rad, h], [bore, h]), ([bore, h], [rad, h])],
            )
        }
    }
}

/// [`onto_an_earlier_round_prism`] in a turned part's meridian: two corners next to each other
/// rounded one call after the other, the second landing on the first or staying clear of it, worked
/// in the meridian and turned, so the volume is Pappus's.
pub(super) fn onto_an_earlier_round_turned(r: &mut Rng) -> Drawn {
    loop {
        let (lp, pairs) = meridian(r);
        let (a, b) = pairs[(r.next_u64() % pairs.len() as u64) as usize];
        // The side between them, and the rounds drawn to reach past it about half the time.
        let side = ((b[0] - a[0]).phypot(b[1] - a[1])).min(6.0);
        let ra = side * r.range(0.2, 0.7);
        let rb = side * r.range(0.2, 0.9);
        let Some(first) = plane::round(&lp, plane::ending_at(&lp, a), ra) else {
            continue;
        };
        let Some(second) = plane::round(&first, plane::ending_at(&first, b), rb) else {
            continue;
        };
        let phi = r.range(0.0, TAU);
        let steps = vec![
            Step::Act(blend(Act::Fillet, vec![turned(a, phi)], ra, vec![])),
            Step::Act(blend(Act::Fillet, vec![turned(b, phi + 1.0)], rb, vec![])),
        ];
        let want = revolved(second);
        let exact = Exact {
            result_volume: Some(want.volume()),
            result_area: Some(want.area()),
            chain: Some(steps),
            variant: Some("fillets/onto-an-earlier-round/turned"),
            ..Default::default()
        };
        return (revolved(lp).into(), want.into(), exact);
    }
}

/// A plane meeting a sphere or a torus round a circle, that rim rounded, chamfered or cut by two
/// distances: a hemisphere's equator, whose round's centre lies inside the ball `r` above the flat
/// and `R − r` from the ball's centre; and a ring whose section is a quarter of a torus's tube,
/// its outer rim rounded about a circle `√((ρ − r)² − r²)` out from the tube's centre. The
/// result is the meridian with that corner rounded or cut, turned; a chamfer's cut is the cone
/// through its two contact circles, each the straight distance from the edge.
pub(super) fn turned_rim(r: &mut Rng) -> FeatureDraw {
    loop {
        let (lp, corner, rho) = if r.next_u64().is_multiple_of(2) {
            let big = r.range(6.0, 12.0);
            let lp = vec![
                Seg::Line {
                    a: [0.0, 0.0],
                    b: [big, 0.0],
                },
                Seg::Arc {
                    center: [0.0, 0.0],
                    radius: big,
                    start: 0.0,
                    sweep: FRAC_PI_2,
                },
                Seg::Line {
                    a: [0.0, big],
                    b: [0.0, 0.0],
                },
            ];
            (lp, [big, 0.0], big)
        } else {
            let (major, tube) = (r.range(15.0, 25.0), r.range(3.0, 6.0));
            let lp = vec![
                Seg::Line {
                    a: [major, 0.0],
                    b: [major + tube, 0.0],
                },
                Seg::Arc {
                    center: [major, 0.0],
                    radius: tube,
                    start: 0.0,
                    sweep: FRAC_PI_2,
                },
                Seg::Line {
                    a: [major, tube],
                    b: [major, 0.0],
                },
            ];
            (lp, [major + tube, 0.0], tube)
        };
        let at = plane::ending_at(&lp, corner);
        let size = rho * r.range(0.08, 0.3);
        let phi = r.range(0.0, TAU);
        let edge = turned(corner, phi);
        let (act, done, radii, points) = match r.next_u64() % 3 {
            0 => (Act::Fillet, plane::round(&lp, at, size), vec![], vec![edge]),
            1 => (
                Act::Chamfer,
                plane::chamfer(&lp, at, size, size),
                vec![],
                vec![edge],
            ),
            _ => {
                // The first distance along the flat, which the face point names.
                let d2 = size * r.range(0.4, 0.9);
                let face = turned([corner[0] - size * 1.5, 0.0], phi);
                (
                    Act::ChamferTwo,
                    plane::chamfer(&lp, at, size, d2),
                    vec![d2],
                    vec![edge, face],
                )
            }
        };
        let Some(done) = done else {
            continue;
        };
        let exact = Exact {
            variant: Some("fillets/turned-rim-on-a-sphere-spheroid-or-torus"),
            ..Default::default()
        };
        let feature = blend(act, points, size, radii);
        return (revolved(lp), feature, revolved(done).into(), exact);
    }
}

/// The section a convex round of radius `r` takes off a square edge, `r²(1 − π/4)`, and its
/// centroid's distance in from each face, `r(10 − 3π)/(12 − 3π)`.
fn spandrel(r: f64) -> (f64, f64) {
    (
        r * r * (1.0 - FRAC_PI_4),
        r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI),
    )
}

/// A box with one corner at the origin.
fn block(hi: Vec3) -> Primitive {
    axis_box([0.0; 3], hi)
}

/// The cylinder of `radius` along x from `x0` to `x1` about the line `(y, z)`.
fn rod_x(y: f64, z: f64, x0: f64, x1: f64, radius: f64) -> Primitive {
    rod([x0, y, z], [x1, y, z], radius)
}

/// A cube of side `a` less a cube of side `b` at its far corner, the notch's three concave edges
/// rounded by `r` in one call: every edge named, all concave, so the result is what the balls
/// outside the solid leave. That is the cube less the notch opened by `r`: the notch shrunk by `r`
/// from its three inner faces and swelled by `r` again, so its inner corner is an eighth of a
/// ball and its edges quarter cylinders. `V = a³ − b³ + (1 − π/4)r²·3(b − r) + (1 − π/6)r³`.
pub(super) fn inside_corner_of_a_notch(r: &mut Rng) -> Drawn {
    let a = r.range(16.0, 24.0);
    let b = a * r.range(0.4, 0.6);
    let rad = b * r.range(0.1, 0.35);
    let (c, far) = (a - b, a + 1.0);
    let k = c + rad;
    let mut notch: Shape = axis_box([c, k, k], [far; 3]).into();
    notch = Shape::bool(Op::Union, notch, axis_box([k, c, k], [far; 3]));
    notch = Shape::bool(Op::Union, notch, axis_box([k, k, c], [far; 3]));
    for axis in 0..3 {
        let from = [k; 3];
        let mut to = [k; 3];
        to[axis] = far;
        notch = Shape::bool(Op::Union, notch, rod(from, to, rad));
    }
    notch = Shape::bool(Op::Union, notch, sphere([k; 3], rad));
    let cube = block([a; 3]);
    let base = Shape::bool(Op::Difference, cube.clone(), axis_box([c; 3], [far; 3]));
    let points = (0..3)
        .map(|axis| {
            let mut p = [c; 3];
            p[axis] = a - b * r.range(0.2, 0.8);
            p
        })
        .collect();
    let (q, rest) = (1.0 - FRAC_PI_4, b - rad);
    let volume =
        a.ppowi(3) - b.ppowi(3) + 3.0 * q * rad * rad * rest + (1.0 - PI / 6.0) * rad.ppowi(3);
    let inner = 3.0 * rest * rest + 3.0 * FRAC_PI_2 * rad * rest + FRAC_PI_2 * rad * rad;
    // Each outer face the notch opens loses its square less the rounded corner.
    let area = 6.0 * a * a - 3.0 * (b * b - q * rad * rad) + inner;
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(Act::Fillet, points, rad, vec![]))]),
        variant: Some("fillets/inside-corner-of-a-notch"),
        ..Default::default()
    };
    (base, Shape::bool(Op::Difference, cube, notch), exact)
}

/// A 40 × 30 × 20 box's top edge along x at y = 0, filleted by `r` or chamfered by `d`: the box
/// less the quarter-square-less-quarter-disc, or the triangle, along the edge, with the volume
/// and area that leaves.
fn top_edge_taken(act: Act, size: f64) -> (Shape, f64, f64) {
    let (l, w, h) = (40.0, 30.0, 20.0);
    let full = 2.0 * (l * w + l * h + w * h);
    if act == Act::Chamfer {
        let cut = halfspace(
            [0.0, 0.0, h - size],
            [0.0, -FRAC_1_SQRT_2, FRAC_1_SQRT_2],
            [1.0, 0.0, 0.0],
        );
        let shape = Shape::bool(Op::Difference, block([l, w, h]), cut);
        let area = full - 2.0 * size * l + SQRT_2 * size * l - size * size;
        (shape, l * w * h - l * size * size / 2.0, area)
    } else {
        let (q, _) = spandrel(size);
        let mut shape: Shape = axis_box([0.0, size, 0.0], [l, w, h]).into();
        shape = Shape::bool(Op::Union, shape, axis_box([0.0; 3], [l, w, h - size]));
        shape = Shape::bool(Op::Union, shape, rod_x(size, h - size, 0.0, l, size));
        let area = full - 2.0 * size * l + FRAC_PI_2 * size * l - 2.0 * q;
        (shape, l * w * h - l * q, area)
    }
}

/// A box with a hole of ⌀1.6 along x, or a cube void of 1, wholly in what a chamfer of 4 or a
/// fillet of 8 on its top edge at y = 0 takes away: the hole or void goes with the wedge, and the
/// result is the box blended as if it had none.
pub(super) fn removes_a_hole_in_its_wedge(r: &mut Rng) -> Drawn {
    let (act, size) = if r.next_u64().is_multiple_of(2) {
        (Act::Chamfer, 4.0)
    } else {
        (Act::Fillet, 8.0)
    };
    let (shift, y) = (r.range(-0.1, 0.1), r.range(-0.1, 0.1));
    let gone: Primitive = if r.next_u64().is_multiple_of(2) {
        rod_x(1.2 + y, 18.8 + y, -1.0, 41.0, 0.8)
    } else {
        let lo = [20.0 + 10.0 * shift, 0.7 + y, 18.3 + y];
        axis_box(lo, [lo[0] + 1.0, lo[1] + 1.0, lo[2] + 1.0])
    };
    let base = Shape::bool(Op::Difference, block([40.0, 30.0, 20.0]), gone);
    let (want, volume, area) = top_edge_taken(act, size);
    let point = [r.range(5.0, 35.0), 0.0, 20.0];
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(act, vec![point], size, vec![]))]),
        variant: Some("fillets/removes-a-hole-in-its-wedge"),
        ..Default::default()
    };
    (base, want, exact)
}

/// One edge of a 40 × 30 × 20 box named by two points in one fillet call: it is blended once.
pub(super) fn edge_named_twice(r: &mut Rng) -> FeatureDraw {
    let rad = r.range(2.0, 8.0);
    let points = vec![
        [r.range(2.0, 18.0), 0.0, 20.0],
        [r.range(22.0, 38.0), 0.0, 20.0],
    ];
    let (want, volume, area) = top_edge_taken(Act::Fillet, rad);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some("fillets/edge-named-twice"),
        ..Default::default()
    };
    (
        block([40.0, 30.0, 20.0]),
        blend(Act::Fillet, points, rad, vec![]),
        want,
        exact,
    )
}

/// A cylinder's top rim blended at or a hair under its radius, past what the rim families draw.
/// Chamfered at the radius it leaves a cone on the cylinder; filleted at the radius, a hemisphere.
/// Filleted a part in 10⁴ or 10⁷ under it, the ball's centre runs round a circle `ε = R − r` about
/// the axis, and the top is the cylinder to `H − r` and the balls about the disc of radius `ε`:
/// turned, the meridian's rectangle `ε` wide and the half disc beside it, a spindle torus's outer
/// part. `V = πR²H − 2π(R − x̄)·r²(1 − π/4)`, `x̄` the section's centroid in from the wall.
pub(super) fn rim_takes_the_whole_end(r: &mut Rng) -> FeatureDraw {
    let big = r.range(4.0, 12.0);
    let h = big * r.range(2.0, 2.5);
    let phi = r.range(0.0, TAU);
    let edge = [big * phi.pcos(), big * phi.psin(), h];
    let base = Primitive::Cylinder {
        frame: Frame::at([0.0; 3]),
        radius: big,
        height: h,
    };
    let stem = |top: f64| Primitive::Cylinder {
        frame: Frame::at([0.0; 3]),
        radius: big,
        height: top,
    };
    let disc = PI * big * big;
    let (act, size, want, volume, area) = match r.next_u64() % 4 {
        0 => {
            let tip = cone(Frame::at([0.0, 0.0, h - big]), big, 0.0, big);
            let v = disc * (h - big) + disc * big / 3.0;
            let a = disc + TAU * big * (h - big) + PI * big * big * SQRT_2;
            (
                Act::Chamfer,
                big,
                Shape::bool(Op::Union, stem(h - big), tip),
                v,
                a,
            )
        }
        1 => {
            let dome = sphere([0.0, 0.0, h - big], big);
            let v = disc * (h - big) + TAU / 3.0 * big.ppowi(3);
            let a = disc + TAU * big * (h - big) + TAU * big * big;
            (
                Act::Fillet,
                big,
                Shape::bool(Op::Union, stem(h - big), dome),
                v,
                a,
            )
        }
        k => {
            let rad = big * (1.0 - if k == 2 { 1e-4 } else { 1e-7 });
            let eps = big - rad;
            let zc = h - rad;
            let top = revolved(vec![
                Seg::Line {
                    a: [0.0, zc - rad],
                    b: [eps, zc - rad],
                },
                Seg::Arc {
                    center: [eps, zc],
                    radius: rad,
                    start: -FRAC_PI_2,
                    sweep: PI,
                },
                Seg::Line {
                    a: [eps, h],
                    b: [0.0, h],
                },
                Seg::Line {
                    a: [0.0, h],
                    b: [0.0, zc - rad],
                },
            ]);
            let (q, bar) = spandrel(rad);
            let v = disc * h - TAU * (big - bar) * q;
            let a = disc
                + TAU * big * (h - rad)
                + PI * eps * eps
                + PI * PI * rad * eps
                + TAU * rad * rad;
            (
                Act::Fillet,
                rad,
                Shape::bool(Op::Union, stem(zc), top),
                v,
                a,
            )
        }
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some("fillets/rim-blend-takes-the-whole-end"),
        ..Default::default()
    };
    (base, blend(act, vec![edge], size, vec![]), want, exact)
}

/// A cylinder's top rim filleted a part in a million past its radius: no ball fits.
pub(super) fn rim_past_the_radius(r: &mut Rng) -> FeatureDraw {
    let big = r.range(4.0, 12.0);
    let h = big * r.range(2.0, 2.5);
    let phi = r.range(0.0, TAU);
    let base = Primitive::Cylinder {
        frame: Frame::at([0.0; 3]),
        radius: big,
        height: h,
    };
    let f = blend(
        Act::Fillet,
        vec![[big * phi.pcos(), big * phi.psin(), h]],
        big * (1.0 + 1e-6),
        vec![],
    );
    let exact = Exact {
        variant: Some("fillets/rim-blend-takes-the-whole-end"),
        ..Default::default()
    };
    (base.clone(), f, base.into(), exact)
}

/// An L prism, legs 40 × 10 and 10 × 30, 20 high, the top edge of its inner face y = 10 chamfered
/// or filleted. That edge ends on the other inner face, x = 10, which grows by the blend's end
/// section: `V = 12000 − 30·S`, the section `S` along the 30 of the edge.
pub(super) fn edge_ending_at_an_inner_corner(r: &mut Rng) -> FeatureDraw {
    let pts = [
        [0.0, 0.0],
        [40.0, 0.0],
        [40.0, 10.0],
        [10.0, 10.0],
        [10.0, 30.0],
        [0.0, 30.0],
    ];
    let base = extruded(plane::sharp(&pts), 20.0);
    let size = r.range(0.5, 4.0);
    let chamfer = r.next_u64().is_multiple_of(2);
    let along_x = Frame {
        origin: [10.0, 0.0, 0.0],
        x: [0.0, 1.0, 0.0],
        y: [0.0, 0.0, 1.0],
        z: [1.0, 0.0, 0.0],
    };
    let (act, taken, section, face) = if chamfer {
        let tri = Primitive::Extrude {
            frame: along_x,
            profile: polygon(&[[10.0 - size, 20.0], [10.0, 20.0 - size], [10.0, 20.0]]),
            height: 30.0,
        };
        (
            Act::Chamfer,
            Shape::from(tri),
            size * size / 2.0,
            SQRT_2 * size,
        )
    } else {
        let corner = axis_box([10.0, 10.0 - size, 20.0 - size], [40.0, 10.0, 20.0]);
        let round = rod_x(10.0 - size, 20.0 - size, 10.0, 40.0, size);
        let (q, _) = spandrel(size);
        (
            Act::Fillet,
            Shape::bool(Op::Difference, corner, round),
            q,
            FRAC_PI_2 * size,
        )
    };
    let exact = Exact {
        result_volume: Some(12000.0 - 30.0 * section),
        result_area: Some(4000.0 - 60.0 * size + 30.0 * face),
        variant: Some("chamfers/edge-ending-at-an-inner-corner"),
        ..Default::default()
    };
    let point = [r.range(15.0, 35.0), 10.0, 20.0];
    (
        base.clone(),
        blend(act, vec![point], size, vec![]),
        Shape::bool(Op::Difference, base, taken),
        exact,
    )
}

/// The section a concave round of radius `r` fills at the foot of a wall whose floor runs only
/// `g` out before it ends at a convex rim: with `g < r` the ball, outside the solid, rides the rim,
/// its centre `r` from the wall and `r` from the rim, `h = √(r² − (r − g)²)` up. The section is
/// the rectangle `g × h` less the disc's part in it: `g·h − (πr²/4 − ½((r − g)h + r²·asin((r −
/// g)/r)))`; with `g ≥ r` it is the plain round's. Also the reach `g` and height `h` it fills.
fn ridden(r: f64, g: f64) -> (f64, f64, f64) {
    let g = g.min(r);
    let h = (r * r - (r - g) * (r - g)).sqrt();
    let disc = PI * r * r / 4.0 - 0.5 * ((r - g) * h + r * r * ((r - g) / r).pasin());
    (g * h - disc, g, h)
}

/// A wall standing `g` back from a low ledge's front edge, its foot in front rounded by `r`: with
/// `g` under `r` the ball rides the ledge's front rim all along, a hair under `r`, at `r` or past
/// it. On a ledge 10 × 4 × 30 with a wall 4 × 6 × 20, `V = 1680 + 20·S` with the section `S` of
/// [`ridden`]; on a disc with a boss standing on it, turned, by Pappus.
pub(super) fn rides_a_rim_along_its_edge(r: &mut Rng) -> Drawn {
    let rad = r.range(1.5, 3.0);
    let g = rad
        * match r.next_u64() % 4 {
            0 => r.range(0.3, 0.7),
            1 => 1.0 - 1e-6,
            2 => 1.0,
            _ => r.range(1.1, 1.5),
        };
    let (section, reach, h) = ridden(rad, g);
    let ledge = block([10.0, 30.0, 4.0]);
    let wall = axis_box([g, 5.0, 4.0], [g + 4.0, 25.0, 10.0]);
    let base = Shape::bool(Op::Union, ledge, wall);
    let (x0, centre) = (g - reach, [g - rad, 4.0 + h]);
    let fill = Shape::bool(
        Op::Difference,
        axis_box([x0, 5.0, 4.0], [g, 25.0, 4.0 + h]),
        rod(
            [centre[0], 4.0, centre[1]],
            [centre[0], 26.0, centre[1]],
            rad,
        ),
    );
    let turn = ((rad - reach) / rad).pacos();
    let area = 1208.0 - 20.0 * reach - 20.0 * h + 20.0 * rad * turn + 2.0 * section;
    let point = [g, r.range(8.0, 22.0), 4.0];
    let exact = Exact {
        result_volume: Some(1680.0 + 20.0 * section),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![point],
            rad,
            vec![],
        ))]),
        variant: Some("fillets/rides-a-rim-along-its-edge"),
        ..Default::default()
    };
    (base.clone(), Shape::bool(Op::Union, base, fill), exact)
}

/// The meridian of a disc of radius `disc`, 4 thick, with a boss `g` inside its rim standing 6
/// higher, the boss's foot rounded by `rad`.
fn ridden_meridian(disc: f64, g: f64, rad: f64) -> Vec<Seg> {
    let boss = disc - g;
    let (_, reach, h) = ridden(rad, g);
    let centre = [boss + rad, 4.0 + h];
    let foot = [boss + reach, 4.0];
    let start = (foot[1] - centre[1]).patan2(foot[0] - centre[0]);
    let mut lp = vec![
        Seg::Line {
            a: [0.0, 0.0],
            b: [disc, 0.0],
        },
        Seg::Line {
            a: [disc, 0.0],
            b: [disc, 4.0],
        },
    ];
    if foot[0] < disc {
        lp.push(Seg::Line {
            a: [disc, 4.0],
            b: foot,
        });
    }
    lp.extend([
        Seg::Arc {
            center: centre,
            radius: rad,
            start,
            sweep: -(start + PI),
        },
        Seg::Line {
            a: [boss, 4.0 + h],
            b: [boss, 10.0],
        },
        Seg::Line {
            a: [boss, 10.0],
            b: [0.0, 10.0],
        },
        Seg::Line {
            a: [0.0, 10.0],
            b: [0.0, 0.0],
        },
    ]);
    lp
}

/// [`rides_a_rim_along_its_edge`] turned: a disc of radius `R` 4 thick with a boss `g` inside its
/// rim, 6 higher, the boss's foot rounded by `r`.
pub(super) fn rides_a_rim_turned(r: &mut Rng) -> FeatureDraw {
    let rad = r.range(1.5, 3.0);
    let g = rad
        * match r.next_u64() % 4 {
            0 => r.range(0.3, 0.7),
            1 => 1.0 - 1e-6,
            2 => 1.0,
            _ => r.range(1.1, 1.5),
        };
    let disc = r.range(9.0, 12.0);
    let boss = disc - g;
    let lp = ridden_meridian(disc, g, rad);
    let pts = [
        [0.0, 0.0],
        [disc, 0.0],
        [disc, 4.0],
        [boss, 4.0],
        [boss, 10.0],
        [0.0, 10.0],
    ];
    let phi = r.range(0.0, TAU);
    let exact = Exact {
        variant: Some("fillets/rides-a-rim-along-its-edge"),
        ..Default::default()
    };
    (
        revolved(plane::sharp(&pts)),
        blend(Act::Fillet, vec![turned([boss, 4.0], phi)], rad, vec![]),
        revolved(lp).into(),
        exact,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The issue's worked figures: a hemisphere R 10 rounded 2 has its round's centre at (√60, 2);
    /// a quarter tube R 20, r 5 rounded 1 at (20 + √15, 1).
    #[test]
    fn turned_rims_round_about_their_closed_form_centres() {
        let hemi = vec![
            Seg::Line {
                a: [0.0, 0.0],
                b: [10.0, 0.0],
            },
            Seg::Arc {
                center: [0.0, 0.0],
                radius: 10.0,
                start: 0.0,
                sweep: FRAC_PI_2,
            },
            Seg::Line {
                a: [0.0, 10.0],
                b: [0.0, 0.0],
            },
        ];
        let c = plane::tests::centre(&plane::round(&hemi, 0, 2.0).unwrap(), 2.0);
        assert!((c[0] - 60f64.sqrt()).abs() < 1e-12 && (c[1] - 2.0).abs() < 1e-12);
        let tube = vec![
            Seg::Line {
                a: [20.0, 0.0],
                b: [25.0, 0.0],
            },
            Seg::Arc {
                center: [20.0, 0.0],
                radius: 5.0,
                start: 0.0,
                sweep: FRAC_PI_2,
            },
            Seg::Line {
                a: [20.0, 5.0],
                b: [20.0, 0.0],
            },
        ];
        let c = plane::tests::centre(&plane::round(&tube, 0, 1.0).unwrap(), 1.0);
        assert!((c[0] - 20.0 - 15f64.sqrt()).abs() < 1e-12);
        assert!((c[1] - 1.0).abs() < 1e-12);
    }

    /// The prism family draws each outcome: the second round landing on the first (an arc cut
    /// short of its quarter turn), the two meeting end to end, and the two apart.
    #[test]
    fn the_prism_family_lands_meets_and_stays_clear() {
        let mut rng = Rng::new(7);
        let (mut lands, mut meets, mut clear) = (0, 0, 0);
        for _ in 0..60 {
            let (_, want, _) = onto_an_earlier_round_prism(&mut rng);
            let Shape::Prim(Primitive::Extrude { profile, .. }) = want else {
                unreachable!()
            };
            let lp = &profile.loops[0];
            let arcs: Vec<usize> = (0..lp.len())
                .filter(|&i| matches!(lp[i], Seg::Arc { .. }))
                .collect();
            let short = arcs.iter().any(|&i| match lp[i] {
                Seg::Arc { sweep, .. } => (sweep.abs() - FRAC_PI_2).abs() > 1e-9,
                _ => false,
            });
            let touching = arcs.windows(2).any(|w| w[1] == w[0] + 1);
            match (short, touching) {
                (true, _) => lands += 1,
                (false, true) => meets += 1,
                _ => clear += 1,
            }
        }
        assert!(
            lands > 5 && meets > 5 && clear > 5,
            "{lands} {meets} {clear}"
        );
    }

    /// The issue's worked figures for a ball riding a rim, r = 3 and g = 2: the section kept,
    /// the ledge and the turned disc.
    #[test]
    fn a_ball_riding_a_rim_keeps_the_worked_section() {
        let (kept, _, h) = ridden(3.0, 2.0);
        assert!((h - 8f64.sqrt()).abs() < 1e-15);
        let closed = 5.0 * SQRT_2 + 4.5 * (1.0f64 / 3.0).pasin() - 9.0 * PI / 4.0;
        assert!((kept - closed).abs() < 1e-13, "{kept} {closed}");
        assert!((1680.0 + 20.0 * kept - 1710.6350).abs() < 1e-4);
        let disc = revolved(ridden_meridian(10.0, 2.0, 3.0));
        assert!(
            (disc.volume() - 2545.1803).abs() < 1e-4,
            "{}",
            disc.volume()
        );
        // m = ∫₀² x·w(x) dx with w(x) = √8 − √(9 − (x − 3)²), x out from the wall; with
        // x = 3 − 3cos θ the root is 3 sin θ, smooth to the rim.
        let m = crate::swept::integrate(
            |t| {
                let (s, c) = t.psin_cos();
                let x = 3.0 - 3.0 * c;
                (8.0 + x) * (8f64.sqrt() - 3.0 * s) * 3.0 * s
            },
            0.0,
            (1.0f64 / 3.0).pacos(),
        );
        let pappus = 784.0 * PI + TAU * m;
        assert!(
            (disc.volume() - pappus).abs() < 1e-9,
            "{} {pappus}",
            disc.volume()
        );
    }
}
