//! Rolling-ball blends between curved faces, and on a spline face that is exactly a plane: a
//! round or chamfer whose result is still a boolean of primitives, worked in closed form.

use super::plane;
use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use std::f64::consts::SQRT_2;

fn sub3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul3(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot3(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit3(a: Vec3) -> Vec3 {
    mul3(a, 1.0 / dot3(a, a).sqrt())
}

fn revolved(lp: Vec<Seg>) -> Primitive {
    Primitive::Revolve {
        frame: Frame::at([0.0; 3]),
        profile: Profile { loops: vec![lp] },
        angle: TAU,
    }
}

/// The meridian of two balls of radius `big` with centres `2h` apart on the axis, counter-clockwise
/// from the axis: their union, or their intersection (a lens). The two meet in the circle of radius
/// `√(big² − h²)` at height 0, the meridian's one corner off the axis.
pub(super) fn two_balls(big: f64, h: f64, lens: bool) -> (Vec<Seg>, [f64; 2]) {
    let rho = (big * big - h * h).sqrt();
    let a = h.patan2(rho);
    let lp = if lens {
        vec![
            Seg::Arc {
                center: [0.0, h],
                radius: big,
                start: -FRAC_PI_2,
                sweep: FRAC_PI_2 - a,
            },
            Seg::Arc {
                center: [0.0, -h],
                radius: big,
                start: a,
                sweep: FRAC_PI_2 - a,
            },
            Seg::Line {
                a: [0.0, big - h],
                b: [0.0, h - big],
            },
        ]
    } else {
        vec![
            Seg::Arc {
                center: [0.0, -h],
                radius: big,
                start: -FRAC_PI_2,
                sweep: FRAC_PI_2 + a,
            },
            Seg::Arc {
                center: [0.0, h],
                radius: big,
                start: -a,
                sweep: FRAC_PI_2 + a,
            },
            Seg::Line {
                a: [0.0, big + h],
                b: [0.0, -big - h],
            },
        ]
    };
    (lp, [rho, 0.0])
}

/// Two balls with centres on one line, united or intersected, the circle where they meet rounded
/// or chamfered. The solid stays turned, so the result is its meridian with the corner rounded by
/// circle tangency, or cut by the chord between the two points `d` straight from the corner: for
/// equal balls a band of a cylinder. Half the cases are the draft's worked pair, balls of radius 5
/// six apart, at 1.
pub(super) fn analytic_pairs_sphere_sphere(r: &mut Rng) -> FeatureDraw {
    loop {
        let worked = r.next_u64().is_multiple_of(2);
        let (big, h, size) = if worked {
            (5.0, 3.0, 1.0)
        } else {
            let big = r.range(4.0, 7.0);
            (big, big * r.range(0.4, 0.75), big * r.range(0.1, 0.25))
        };
        let lens = r.next_u64().is_multiple_of(2);
        let (lp, corner) = two_balls(big, h, lens);
        let at = plane::ending_at(&lp, corner);
        let fillet = r.next_u64().is_multiple_of(2);
        let done = if fillet {
            plane::round(&lp, at, size)
        } else {
            plane::chamfer(&lp, at, size, size)
        };
        let Some(done) = done else {
            continue;
        };
        let phi = r.range(0.0, TAU);
        let edge = [corner[0] * phi.pcos(), corner[0] * phi.psin(), 0.0];
        let act = if fillet { Act::Fillet } else { Act::Chamfer };
        let exact = Exact {
            variant: Some("fillets/analytic-pairs-off-axis"),
            ..Default::default()
        };
        return (
            revolved(lp),
            blend(act, vec![edge], size, vec![]),
            revolved(done).into(),
            exact,
        );
    }
}

/// The slab on 20 × 20 whose bicubic top is exactly the plane `z = 5 + x/10 + y/20`: one span each
/// way, heights `5 + (2i + j)/3`, since a Bernstein basis reproduces a linear function from its
/// values at the control abscissae.
pub(super) fn plane_slab() -> Primitive {
    Primitive::Slab {
        frame: Frame::at([0.0; 3]),
        size: [20.0, 20.0],
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        heights: (0..4)
            .map(|i| (0..4).map(|j| 5.0 + (2 * i + j) as f64 / 3.0).collect())
            .collect(),
    }
}

/// The plane slab's top at `(x, y)`.
pub(super) fn slab_top(x: f64, y: f64) -> f64 {
    5.0 + x / 10.0 + y / 20.0
}

/// The plane slab's top's upward unit normal.
fn slab_normal() -> Vec3 {
    unit3([-0.1, -0.05, 1.0])
}

/// The plane slab's area: the bottom, the tilted top, and four sides under the top's edges.
pub(super) fn slab_area() -> f64 {
    400.0 + 400.0 * 1.0125f64.sqrt() + 120.0 + 140.0 + 110.0 + 150.0
}

/// One top edge of the plane slab blended at `size`: what the blend takes off per unit length
/// square to the edge, with `phi` the turn between the side's and the top's normals; the edge's
/// length; the area it takes off the two faces and the end faces and the area of its own face.
/// `(volume, area)` after the blend.
pub(super) fn slab_edge_blended(side: usize, fillet: bool, size: f64) -> (f64, f64) {
    let (n1, end_cos, len) = slab_side(side);
    let k = dot3(n1, slab_normal());
    let phi = k.pacos();
    let (section, strip, face) = if fillet {
        let t = (phi / 2.0).ptan();
        (size * size * (t - phi / 2.0), size * t, size * phi)
    } else {
        (
            0.5 * size * size * phi.psin(),
            size,
            2.0 * size * (phi / 2.0).pcos(),
        )
    };
    let volume = 2600.0 - section * len;
    let area = slab_area() - 2.0 * strip * len + face * len - 2.0 * section / end_cos;
    (volume, area)
}

/// The plane slab's side `side` (front y = 0, right x = 20, back y = 20, left x = 0): its outward
/// normal, the cosine between its top edge and the end faces' normal, and the edge's length.
fn slab_side(side: usize) -> (Vec3, f64, f64) {
    let (n, slope): (Vec3, f64) = match side {
        0 => ([0.0, -1.0, 0.0], 0.1),
        1 => ([1.0, 0.0, 0.0], 0.05),
        2 => ([0.0, 1.0, 0.0], 0.1),
        _ => ([-1.0, 0.0, 0.0], 0.05),
    };
    let c = 1.0 / (1.0 + slope * slope).sqrt();
    (n, c, 20.0 / c)
}

/// A point on the plane slab's top edge over side `side`, at `s` of the way along it.
fn slab_edge_point(side: usize, s: f64) -> Vec3 {
    let (x, y) = match side {
        0 => (20.0 * s, 0.0),
        1 => (20.0, 20.0 * s),
        2 => (20.0 * s, 20.0),
        _ => (0.0, 20.0 * s),
    };
    [x, y, slab_top(x, y)]
}

/// A top edge of a slab whose spline top is exactly a plane, rounded or chamfered. The edge leans,
/// so near its ends the ball rolls on the top's continuation past the slab and the round is cut by
/// the end faces. The round is the wedge from its centre line between the two contacts, less the
/// cylinder about that line; the chamfer the half-space past the plane through its two contacts,
/// each `d` straight from the edge. By Cavalieri the volume is the section square to the edge
/// times the edge's length.
pub(super) fn edge_of_a_slab_top(r: &mut Rng) -> FeatureDraw {
    let worked = r.next_u64().is_multiple_of(2);
    let side = if worked {
        0
    } else {
        (r.next_u64() % 4) as usize
    };
    let size = if worked { 1.0 } else { r.range(0.5, 2.0) };
    let fillet = r.next_u64().is_multiple_of(2);
    let base = plane_slab();
    let (n1, _, _) = slab_side(side);
    let n2 = slab_normal();
    let e = unit3(cross3(n1, n2));
    let at = slab_edge_point(side, r.range(0.2, 0.8));
    // The material's side of each face, square to the edge within it.
    let into1 = unit3(cross3(e, n1));
    let into1 = if dot3(into1, n2) > 0.0 {
        mul3(into1, -1.0)
    } else {
        into1
    };
    let into2 = unit3(cross3(e, n2));
    let into2 = if dot3(into2, n1) > 0.0 {
        mul3(into2, -1.0)
    } else {
        into2
    };
    let taken = if fillet {
        let k = dot3(n1, n2);
        let c = sub3(at, mul3(add3(n1, n2), size / (1.0 + k)));
        // The wedge between the directions to the contacts, `n1` and `n2` from `c`: on the `n2`
        // side of the plane through `c` holding `n1` and `e`, and on the `n1` side of the other.
        let side_of = |a: Vec3, b: Vec3| {
            let m = unit3(cross3(e, a));
            if dot3(m, b) > 0.0 { m } else { mul3(m, -1.0) }
        };
        let (m1, m2) = (side_of(n1, n2), side_of(n2, n1));
        let wedge = Shape::bool(Op::Intersection, halfspace(c, m1, e), halfspace(c, m2, e));
        Shape::bool(
            Op::Difference,
            wedge,
            rod(sub3(c, mul3(e, 60.0)), add3(c, mul3(e, 60.0)), size),
        )
    } else {
        let (p1, p2) = (add3(at, mul3(into1, size)), add3(at, mul3(into2, size)));
        let m = unit3(cross3(sub3(p2, p1), e));
        let m = if dot3(m, add3(n1, n2)) > 0.0 {
            m
        } else {
            mul3(m, -1.0)
        };
        halfspace(p1, m, e).into()
    };
    let (volume, area) = slab_edge_blended(side, fillet, size);
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some("fillets/edge-of-a-slab-top"),
        ..Default::default()
    };
    let want = Shape::bool(Op::Difference, base.clone(), taken);
    (base, blend(act, vec![at], size, vec![]), want, exact)
}

/// What a blend of size `s` at an upright corner of a rectangle takes or fills, in plan: its area,
/// its centroid, the width of the strip it takes off each wall, and its own face's length along
/// the plan at unit height. `out` points from the corner out of the region the corner bounds.
fn corner_blend(fillet: bool, s: f64) -> (f64, f64, f64) {
    if fillet {
        let (a, inset) = (
            s * s * (1.0 - FRAC_PI_4),
            s * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI),
        );
        (a, inset, s * FRAC_PI_2)
    } else {
        (s * s / 2.0, s / 3.0, s * SQRT_2)
    }
}

/// The post, pit or flush post of `ends-on-a-spline-face` on the plane slab, its upright edge at
/// `corner` blended at `s`, `out` the signs from the corner out of the post's or the pit's plan.
/// `(base volume, base area, volume, area)`.
pub(super) fn spline_face_end(
    kind: usize,
    corner: [f64; 2],
    out: [f64; 2],
    fillet: bool,
    s: f64,
) -> (f64, f64, f64, f64) {
    let (top, floor) = (15.0, 2.0);
    let tilt = 1.0125f64.sqrt();
    let (lo, hi) = post_plan(kind);
    let z = |x: f64, y: f64| slab_top(x, y);
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let (w, d) = (hi[0] - lo[0], hi[1] - lo[1]);
    // Each wall's area between the top (or the floor) and the slab's top, by its mean height.
    let walls = |h: &dyn Fn(f64, f64) -> f64| {
        w * (h(mid[0], lo[1]) + h(mid[0], hi[1])) + d * (h(lo[0], mid[1]) + h(hi[0], mid[1]))
    };
    let (a, inset, face) = corner_blend(fillet, s);
    let cen = [corner[0] - out[0] * inset, corner[1] - out[1] * inset];
    // Each wall's strip runs `s` back from the corner; its mean height is at its middle.
    let strips = |h: &dyn Fn(f64, f64) -> f64| {
        s * (h(corner[0] - out[0] * s / 2.0, corner[1])
            + h(corner[0], corner[1] - out[1] * s / 2.0))
    };
    // The blend's own face: a quarter cylinder about the ball's axis, or the chamfer's strip.
    let own = |h: &dyn Fn(f64, f64) -> f64, sign: f64| {
        if fillet {
            let c = [corner[0] - out[0] * s, corner[1] - out[1] * s];
            // ∫ h over the quarter arc, h linear: its value at the axis plus its slope along the
            // arc's mean direction (out, from the axis) times s.
            s * (FRAC_PI_2 * h(c[0], c[1]) + sign * s * (0.1 * out[0] + 0.05 * out[1]))
        } else {
            let m = [corner[0] - out[0] * s / 2.0, corner[1] - out[1] * s / 2.0];
            face * h(m[0], m[1])
        }
    };
    if kind == 1 {
        let depth = |x: f64, y: f64| z(x, y) - floor;
        let v0 = 2600.0 - w * d * depth(mid[0], mid[1]);
        let a0 = slab_area() - w * d * tilt + w * d + walls(&depth);
        let v = v0 + a * depth(cen[0], cen[1]);
        let ar = a0 - a + a * tilt - strips(&depth) + own(&depth, 1.0);
        (v0, a0, v, ar)
    } else {
        let height = |x: f64, y: f64| top - z(x, y);
        // A flush post's front wall stands on the slab's front face, over the slab's top.
        let v0 = 2600.0 + w * d * height(mid[0], mid[1]);
        let a0 = slab_area() - w * d * tilt + w * d + walls(&height);
        let v = v0 - a * height(cen[0], cen[1]);
        let ar = a0 - a + a * tilt - strips(&height) + own(&height, -1.0);
        (v0, a0, v, ar)
    }
}

/// The plan of the post (0), the pit (1) or the post flush with the slab's front face (2).
fn post_plan(kind: usize) -> ([f64; 2], [f64; 2]) {
    match kind {
        2 => ([8.0, 0.0], [12.0, 4.0]),
        _ => ([8.0, 8.0], [12.0, 12.0]),
    }
}

/// A round or chamfer whose upright edge ends on a spline face: a post standing on the plane
/// slab, a pit sunk into it, or a post flush with its front face, so the edge ends where the
/// spline top and the front face meet. The blend runs on to the top and is cut by it: the
/// section in plan times the height over the top at its centroid, the top being a plane.
pub(super) fn ends_on_a_spline_face(r: &mut Rng) -> Drawn {
    let kind = (r.next_u64() % 3) as usize;
    let (lo, hi) = post_plan(kind);
    let worked = r.next_u64().is_multiple_of(2);
    let (corner, out) = if worked {
        match kind {
            2 => ([12.0, 0.0], [1.0, -1.0]),
            _ => ([12.0, 12.0], [1.0, 1.0]),
        }
    } else {
        let i = (r.next_u64() % 4) as usize;
        let x = if i.is_multiple_of(2) { lo[0] } else { hi[0] };
        let y = if i / 2 == 0 { lo[1] } else { hi[1] };
        (
            [x, y],
            [
                if i.is_multiple_of(2) { -1.0 } else { 1.0 },
                if i / 2 == 0 { -1.0 } else { 1.0 },
            ],
        )
    };
    let fillet = r.next_u64().is_multiple_of(2);
    let s = if worked { 1.0 } else { r.range(0.5, 1.8) };
    let slab = plane_slab();
    let (base, holder) = if kind == 1 {
        let pit = axis_box([lo[0], lo[1], 2.0], [hi[0], hi[1], 20.0]);
        (Shape::bool(Op::Difference, slab.clone(), pit.clone()), pit)
    } else {
        let post = axis_box([lo[0], lo[1], 1.0], [hi[0], hi[1], 15.0]);
        (Shape::bool(Op::Union, slab.clone(), post.clone()), post)
    };
    // The region the blend takes or fills, in plan, made upright through everything.
    let c = [corner[0] - out[0] * s, corner[1] - out[1] * s];
    let quad = axis_box(
        [c[0].min(corner[0]), c[1].min(corner[1]), -1.0],
        [c[0].max(corner[0]), c[1].max(corner[1]), 30.0],
    );
    let region: Shape = if fillet {
        Shape::bool(
            Op::Difference,
            quad,
            rod([c[0], c[1], -2.0], [c[0], c[1], 31.0], s),
        )
    } else {
        let mid = [
            corner[0] - out[0] * s / 2.0,
            corner[1] - out[1] * s / 2.0,
            0.0,
        ];
        let n = unit3([out[0], out[1], 0.0]);
        Shape::bool(Op::Intersection, quad, halfspace(mid, n, [0.0, 0.0, 1.0]))
    };
    let want = if kind == 1 {
        // The pit less what the round fills: the slab less the pit, with the fill joined but kept
        // under the slab's top and above the floor.
        let fill = Shape::bool(
            Op::Intersection,
            region,
            Shape::bool(Op::Intersection, slab.clone(), holder),
        );
        Shape::bool(Op::Union, base.clone(), fill)
    } else {
        // The post less what the blend takes, the slab under it kept.
        let post = Shape::bool(Op::Difference, holder, region);
        Shape::bool(Op::Union, slab.clone(), post)
    };
    let (_, _, volume, area) = spline_face_end(kind, corner, out, fillet, s);
    let z = if kind == 1 {
        r.range(2.5, 4.5)
    } else {
        r.range(10.0, 14.0)
    };
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            act,
            vec![[corner[0], corner[1], z]],
            s,
            vec![],
        ))]),
        variant: Some("fillets/ends-on-a-spline-face"),
        ..Default::default()
    };
    (base, want, exact)
}

/// The fill a round of radius `r` makes where a key's side `y = sign·a` meets a bore of radius
/// `bore` about the z axis, in plan: the loop through the contact on the key, the edge, the arc of
/// the bore to its contact and the ball's centre, counter-clockwise; and the ball's centre.
fn key_fill(bore: f64, a: f64, r: f64, sign: f64) -> (Vec<Seg>, [f64; 2]) {
    let c = [((bore - r) * (bore - r) - (a + r) * (a + r)).sqrt(), a + r];
    let k = [c[0], a];
    let e = [(bore * bore - a * a).sqrt(), a];
    let q = [c[0] * bore / (bore - r), c[1] * bore / (bore - r)];
    let (t0, t1) = (e[1].patan2(e[0]), q[1].patan2(q[0]));
    let m = |p: [f64; 2]| [p[0], sign * p[1]];
    if sign > 0.0 {
        let lp = vec![
            Seg::Line { a: k, b: e },
            Seg::Arc {
                center: [0.0, 0.0],
                radius: bore,
                start: t0,
                sweep: t1 - t0,
            },
            Seg::Line { a: q, b: c },
            Seg::Line { a: c, b: k },
        ];
        (lp, c)
    } else {
        let lp = vec![
            Seg::Line { a: m(k), b: m(c) },
            Seg::Line { a: m(c), b: m(q) },
            Seg::Arc {
                center: [0.0, 0.0],
                radius: bore,
                start: -t1,
                sweep: t1 - t0,
            },
            Seg::Line { a: m(e), b: m(k) },
        ];
        (lp, m(c))
    }
}

/// The section a round of radius `r` fills between a key's side `a` off the axis and a bore of
/// radius `bore`: the loop's area less the ball's sector between its contacts.
pub(super) fn key_spandrel(bore: f64, a: f64, r: f64) -> f64 {
    let (lp, _) = key_fill(bore, a, r, 1.0);
    let whole = Profile { loops: vec![lp] }.area();
    let beta = (-(a + r) / (bore - r)).pacos();
    whole - beta / 2.0 * r * r
}

/// A plate 60 × 60 × 10 with a bore of radius 20, and a key `2a` wide standing in the bore, its far
/// end in the bore's wall. The key's sides meet the wall in two straight upright concave edges,
/// rounded `r` in one call. The ball's centre is `r` from the side and `bore − r` from the axis;
/// the fill is the loop of contact, edge, arc and centre less the ball, times the plate's height.
pub(super) fn straight_edge_plane_and_bore(r: &mut Rng) -> Drawn {
    let worked = r.next_u64().is_multiple_of(2);
    let (x0, a, rad) = if worked {
        (18.0, 3.0, 1.0)
    } else {
        (r.range(17.6, 19.0), r.range(2.0, 4.0), r.range(0.5, 1.5))
    };
    let (bore, h) = (20.0, 10.0);
    let plate = axis_box([-30.0, -30.0, 0.0], [30.0, 30.0, h]);
    let hole = rod([0.0, 0.0, -1.0], [0.0, 0.0, h + 1.0], bore);
    let key = axis_box([x0 - 3.0, -a, 0.0], [x0 + 3.0, a, h]);
    let base = Shape::bool(Op::Union, Shape::bool(Op::Difference, plate, hole), key);
    let mut want = base.clone();
    let mut points = Vec::new();
    for sign in [1.0, -1.0] {
        let (lp, c) = key_fill(bore, a, rad, sign);
        let fill = Shape::bool(
            Op::Difference,
            Primitive::Extrude {
                frame: Frame::at([0.0; 3]),
                profile: Profile { loops: vec![lp] },
                height: h,
            },
            rod([c[0], c[1], -1.0], [c[0], c[1], h + 1.0], rad),
        );
        want = Shape::bool(Op::Union, want, fill);
        points.push([
            (bore * bore - a * a).sqrt(),
            sign * a,
            h * r.range(0.3, 0.7),
        ]);
    }
    let inside =
        |y: f64| (y * (bore * bore - y * y).sqrt() + bore * bore * (y / bore).pasin()) / 2.0;
    let key_in_bore = inside(a) - inside(-a) - 2.0 * a * (x0 - 3.0);
    let volume = h * (3600.0 - PI * bore * bore + key_in_bore + 2.0 * key_spandrel(bore, a, rad));
    let exact = Exact {
        result_volume: Some(volume),
        chain: Some(vec![Step::Act(blend(Act::Fillet, points, rad, vec![]))]),
        variant: Some("fillets/straight-edge-between-a-plane-and-a-bore"),
        ..Default::default()
    };
    (base, want, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned_volume(lp: Vec<Seg>) -> f64 {
        revolved(lp).volume()
    }

    /// The draft's worked pair: balls of radius 5 six apart, rounded and chamfered 1.
    #[test]
    fn two_balls_keep_the_worked_volumes() {
        for (lens, whole, rounded, chamfered) in [
            (false, 938.289006, 940.043906, 949.473221),
            (true, 108.908545, 104.156958, 97.028142),
        ] {
            let (lp, corner) = two_balls(5.0, 3.0, lens);
            let at = plane::ending_at(&lp, corner);
            let v = turned_volume(lp.clone());
            assert!((v - whole).abs() < 1e-6, "{v}");
            let round = plane::round(&lp, at, 1.0).unwrap();
            let c = plane::tests::centre(&round, 1.0);
            let want = if lens { 7f64.sqrt() } else { 27f64.sqrt() };
            assert!((c[0] - want).abs() < 1e-12 && c[1].abs() < 1e-12, "{c:?}");
            let v = turned_volume(round);
            assert!((v - rounded).abs() < 1e-6, "{v}");
            let v = turned_volume(plane::chamfer(&lp, at, 1.0, 1.0).unwrap());
            assert!((v - chamfered).abs() < 1e-6, "{v}");
        }
    }

    #[test]
    fn the_plane_slab_is_its_plane() {
        let s = plane_slab();
        let f = s.height_field().unwrap();
        for (u, v) in [(0.5, 0.25), (0.1, 0.9), (0.73, 0.4)] {
            let z = f.eval(u, v).0;
            assert!((z - slab_top(20.0 * u, 20.0 * v)).abs() < 1e-12, "{z}");
        }
        assert!((s.volume() - 2600.0).abs() < 1e-9);
        assert!((s.area() - slab_area()).abs() < 1e-9, "{}", s.area());
    }

    /// The draft's figures for the slab's front top edge at 1: φ = acos(0.05/√1.0125).
    #[test]
    fn a_slab_tops_edge_keeps_the_worked_volumes() {
        let phi = (0.05 / 1.0125f64.sqrt()).acos();
        let (v, _) = slab_edge_blended(0, true, 1.0);
        let want = 2600.0 - ((phi / 2.0).tan() - phi / 2.0) * 20.0 * 1.01f64.sqrt();
        assert!((v - want).abs() < 1e-9, "{v} {want}");
        let (v, _) = slab_edge_blended(0, false, 1.0);
        assert!((v - 2589.962539).abs() < 1e-6, "{v}");
    }

    #[test]
    fn spline_face_ends_keep_the_worked_volumes() {
        for (kind, corner, out, fillet, want) in [
            (0, [12.0, 12.0], [1.0, 1.0], true, 2734.233075),
            (0, [12.0, 12.0], [1.0, 1.0], false, 2731.875),
            (1, [12.0, 12.0], [1.0, 1.0], true, 2529.022899),
            (1, [12.0, 12.0], [1.0, 1.0], false, 2530.375),
            (2, [12.0, 0.0], [1.0, -1.0], true, 2740.509107),
            (2, [12.0, 0.0], [1.0, -1.0], false, 2737.991667),
        ] {
            let (v0, _, v, _) = spline_face_end(kind, corner, out, fillet, 1.0);
            let base = [2736.0, 2528.0, 2742.4][kind];
            assert!((v0 - base).abs() < 1e-9, "{kind} {v0}");
            assert!((v - want).abs() < 1e-6, "{kind} {fillet} {v} {want}");
        }
    }

    /// The areas by direct quadrature over each face the blend changes, against the closed forms.
    #[test]
    fn spline_face_end_areas_add_up_face_by_face() {
        use crate::swept::integrate;
        let tilt = 1.0125f64.sqrt();
        let a = 1.0 - FRAC_PI_4;
        for (kind, corner, out) in [
            (0, [12.0, 12.0], [1.0, 1.0]),
            (1, [8.0, 12.0], [-1.0, 1.0]),
            (2, [12.0, 0.0], [1.0, -1.0]),
        ] {
            let h = |x: f64, y: f64| {
                if kind == 1 {
                    slab_top(x, y) - 2.0
                } else {
                    15.0 - slab_top(x, y)
                }
            };
            let (_, a0, _, got) = spline_face_end(kind, corner, out, true, 1.0);
            let c = [corner[0] - out[0], corner[1] - out[1]];
            let wall_x = integrate(|t| h(corner[0], corner[1] - out[1] * t), 0.0, 1.0);
            let wall_y = integrate(|t| h(corner[0] - out[0] * t, corner[1]), 0.0, 1.0);
            let patch = integrate(
                |t| h(c[0] + out[0] * t.pcos(), c[1] + out[1] * t.psin()),
                0.0,
                FRAC_PI_2,
            );
            let want = a0 - a + a * tilt - wall_x - wall_y + patch;
            assert!((got - want).abs() < 1e-9, "{kind} {got} {want}");
        }
    }

    /// The draft's worked key: the round's centre at (√345, 4).
    #[test]
    fn a_keys_round_in_a_bore_has_its_worked_centre() {
        let (_, c) = key_fill(20.0, 3.0, 1.0, 1.0);
        assert!((c[0] - 345f64.sqrt()).abs() < 1e-12 && c[1] == 4.0, "{c:?}");
        let (_, m) = key_fill(20.0, 3.0, 1.0, -1.0);
        assert_eq!(m, [c[0], -4.0]);
        let s = key_spandrel(20.0, 3.0, 1.0);
        // The bore's wall meets the key's side at less than a right angle, so the fill is more than
        // a square corner's.
        assert!(s > 1.0 - FRAC_PI_4 && s < 1.0, "{s}");
    }
}
