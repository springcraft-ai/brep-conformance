//! Rolling-ball blends between curved faces, and on a spline face that is exactly a plane: a
//! round or chamfer whose result is still a boolean of primitives, worked in closed form.

use super::plane;
use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use crate::profile::rounded;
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
/// six apart, at 1; the worked pair and the drawn one, and the union and the intersection, are
/// taken in turn.
pub(super) fn analytic_pairs_sphere_sphere(r: &mut Rng, fillet: bool) -> FeatureDraw {
    let [pair, op] = r.turns([2, 2]);
    loop {
        let worked = pair == 0;
        let (big, h, size) = if worked {
            (5.0, 3.0, 1.0)
        } else {
            let big = r.range(4.0, 7.0);
            (big, big * r.range(0.4, 0.75), big * r.range(0.1, 0.25))
        };
        let lens = op == 1;
        let (lp, corner) = two_balls(big, h, lens);
        let at = plane::ending_at(&lp, corner);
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
            variant: Some(if fillet {
                "fillets/analytic-pairs-off-axis"
            } else {
                "chamfers/analytic-pairs-off-axis"
            }),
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
/// times the edge's length. The worked edge and a drawn one are taken in turn.
pub(super) fn edge_of_a_slab_top(r: &mut Rng, fillet: bool) -> FeatureDraw {
    let worked = r.turn(2) == 0;
    let side = if worked {
        0
    } else {
        (r.next_u64() % 4) as usize
    };
    let size = if worked { 1.0 } else { r.range(0.5, 2.0) };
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
        variant: Some(if fillet {
            "fillets/edge-of-a-slab-top"
        } else {
            "chamfers/edge-of-a-slab-top"
        }),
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
/// section in plan times the height over the top at its centroid, the top being a plane. The
/// post, the pit and the flush post are taken in turn.
pub(super) fn ends_on_a_spline_face(r: &mut Rng, fillet: bool) -> Drawn {
    let kind = r.turn(3);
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
        variant: Some(if fillet {
            "fillets/ends-on-a-spline-face"
        } else {
            "chamfers/ends-on-a-spline-face"
        }),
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

/// The area of [`straight_edge_plane_and_bore`]'s result, its key from `x0 − 3` and `2a` wide,
/// rounded `r`. The plate: its faces less the bore's discs, its four sides and the bore's wall. The
/// key adds its plan in the bore top and bottom, its inner end and its sides out to the bore, and
/// covers the bore's wall between them. Each round adds its fill's plan top and bottom and its
/// face, the ball's arc between its contacts `β = acos(−(a + r)/(bore − r))` along the plate's
/// height, and takes the key's side from its contact to the edge and the bore's wall from the
/// edge to its contact.
pub(super) fn key_in_bore_area(x0: f64, a: f64, r: f64) -> f64 {
    let (bore, h) = (20.0f64, 10.0);
    let inside =
        |y: f64| (y * (bore * bore - y * y).sqrt() + bore * bore * (y / bore).pasin()) / 2.0;
    let key_in_bore = inside(a) - inside(-a) - 2.0 * a * (x0 - 3.0);
    let e = (bore * bore - a * a).sqrt();
    let plate = 2.0 * (3600.0 - PI * bore * bore) + 4.0 * 60.0 * h + TAU * bore * h;
    let key = 2.0 * key_in_bore + h * (2.0 * a + 2.0 * (e - (x0 - 3.0)))
        - h * bore * 2.0 * (a / bore).pasin();
    let (_, c) = key_fill(bore, a, r, 1.0);
    let beta = (-(a + r) / (bore - r)).pacos();
    let (t0, t1) = (a.patan2(e), c[1].patan2(c[0]));
    let round = 2.0 * key_spandrel(bore, a, r) + h * (r * beta - (e - c[0]) - bore * (t1 - t0));
    plate + key + 2.0 * round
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
        result_area: Some(key_in_bore_area(x0, a, rad)),
        chain: Some(vec![Step::Act(blend(Act::Fillet, points, rad, vec![]))]),
        variant: Some("fillets/straight-edge-between-a-plane-and-a-bore"),
        ..Default::default()
    };
    (base, want, exact)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The round's face over the rim's span, as [`HoleRim::round_area`] gives it, against the
    /// area of the face itself, `∫∫ |X_y × X_α| dα dy` with `X = c + r(d₁ cos α + e sin α)` over
    /// the arc between the contacts, its y derivative by central differences.
    #[test]
    fn the_rim_s_ride_meets_its_face_s_area() {
        let rim = HoleRim {
            wall: 12.0,
            r: 1.5,
            hole: 2.5,
            tall: 2.5,
            mid: 6.0,
            high: 3.25,
        };
        let at = |y: f64, a: f64| {
            let (c, _, _, [da, db]) = rim.spine(y);
            let k = dot3(da, db);
            let e2 = unit3(sub3(db, mul3(da, k)));
            let theta = k.pacos();
            let (s, co) = (a * theta).psin_cos();
            (add3(c, mul3(add3(mul3(da, co), mul3(e2, s)), rim.r)), theta)
        };
        let g = |y: f64| {
            let eps = 1e-5;
            crate::swept::gauss(
                &|a: f64| {
                    let dy = mul3(sub3(at(y + eps, a).0, at(y - eps, a).0), 0.5 / eps);
                    let da = mul3(sub3(at(y, a + eps).0, at(y, a - eps).0), 0.5 / eps);
                    dot3(cross3(dy, da), cross3(dy, da)).sqrt()
                },
                0.0,
                1.0,
                8,
            )
        };
        let h = rim.half_span();
        let direct = 2.0 * crate::swept::gauss(&g, rim.mid, rim.mid + h, 16);
        let gray = rim.round_area(12.0) - rim.r * FRAC_PI_2 * (12.0 - 2.0 * h);
        assert!((gray - direct).abs() < 1e-7 * direct, "{gray} {direct}");
    }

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

    /// The stepped boss's area face by face, each face built from the solid's own geometry and
    /// checked against `want` (see `Plane` and `surface_area`): in each plane of the block and the
    /// boss, the rectangles of its faces the rounds' strips leave, and each round's section where
    /// it ends on solid (a convex round's cut) or on nothing (a concave round's fill); and each
    /// round by a mesh of its quarter turn about its ball's centre line, `r` from both faces. To
    /// 10⁻¹⁰ of the whole, convex and concave, at r = 1 and between.
    #[test]
    fn an_edge_turning_convex_to_concave_meets_its_area() {
        use super::super::tests::{Plane, rect, spandrel, surface_area};
        let mut rng = Rng::new(5);
        // The draws still wanted: concave and convex, at r = 1 and drawn.
        let mut wanted = [[1u32, 2], [1, 2]];
        let mut case = 0;
        while wanted != [[0; 2]; 2] {
            rng.at_case(case);
            case += 1;
            let (_, want, exact) = edge_turning_convex_to_concave(&mut rng);
            let Some(Step::Act(f)) = exact.chain.as_ref().map(|c| c[0].clone()) else {
                unreachable!()
            };
            // Four named edges where the convex ones are rounded, three for the concave.
            let convex = f.points.len() == 4;
            let r = f.size;
            let slot = &mut wanted[usize::from(convex)][usize::from(r != 1.0)];
            if *slot == 0 {
                continue;
            }
            *slot -= 1;

            let (ex, ey, ez) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
            let plane = |axis: usize, at: f64, faces: Vec<(f64, Profile)>| {
                // The other two axes in order, and the solid's box about them, grown by 1.
                let (lo, hi) = ([-11.0, -11.0, -1.0], [16.0, 11.0, 16.0]);
                let (i, j) = match axis {
                    0 => (1, 2),
                    1 => (0, 2),
                    _ => (0, 1),
                };
                let mut o = [0.0; 3];
                o[axis] = at;
                Plane {
                    o,
                    u: [ex, ey, ez][i],
                    v: [ex, ey, ez][j],
                    lo: [lo[i], lo[j]],
                    hi: [hi[i], hi[j]],
                    faces,
                }
            };
            let s = |p: [f64; 2], q: [f64; 2]| (1.0, spandrel(p, q, r));
            let cut = |p: [f64; 2], q: [f64; 2]| (-1.0, spandrel(p, q, r));
            let b = |a0: f64, b0: f64, a1: f64, b1: f64| (1.0, rect(a0, b0, a1, b1));
            // Each round: its edge from `e0` to `e1` and the directions `d1`, `d2` the two faces
            // run from it; the ball's centre is `r` along both.
            type Round = (Vec3, Vec3, Vec3, Vec3);
            let (planes, rounds): (Vec<Plane>, Vec<Round>) = if convex {
                (
                    vec![
                        plane(2, 0.0, vec![b(-10.0, -10.0, 10.0, 10.0)]),
                        plane(2, 15.0, vec![b(5.0, -5.0, 15.0, 5.0)]),
                        plane(0, -10.0, vec![b(-10.0, 0.0, 10.0, 10.0)]),
                        plane(0, 5.0, vec![b(-5.0, 10.0, 5.0, 15.0)]),
                        // The boss's far end less each round's section.
                        plane(
                            0,
                            15.0,
                            vec![
                                b(-5.0, 10.0, 5.0, 15.0),
                                cut([5.0, 10.0], [-1.0, 1.0]),
                                cut([-5.0, 10.0], [1.0, 1.0]),
                            ],
                        ),
                        // The block's sides beyond the boss less the section of the round
                        // along x = 10.
                        plane(
                            1,
                            10.0,
                            vec![b(-10.0, 0.0, 10.0, 10.0), cut([10.0, 10.0], [-1.0, -1.0])],
                        ),
                        plane(
                            1,
                            -10.0,
                            vec![b(-10.0, 0.0, 10.0, 10.0), cut([10.0, 10.0], [-1.0, -1.0])],
                        ),
                        // The boss's sides above the strip the round over the overhang takes,
                        // and the section the round along x = 10 leaves on the block below.
                        plane(
                            1,
                            5.0,
                            vec![
                                b(5.0, 10.0, 10.0, 15.0),
                                b(10.0, 10.0 + r, 15.0, 15.0),
                                s([10.0, 10.0], [-1.0, -1.0]),
                            ],
                        ),
                        plane(
                            1,
                            -5.0,
                            vec![
                                b(5.0, 10.0, 10.0, 15.0),
                                b(10.0, 10.0 + r, 15.0, 15.0),
                                s([10.0, 10.0], [-1.0, -1.0]),
                            ],
                        ),
                        // The block's side less the strips beyond the boss, and the sections
                        // the rounds over the overhang leave on the boss.
                        plane(
                            0,
                            10.0,
                            vec![
                                b(-10.0, 0.0, 10.0, 10.0 - r),
                                b(-5.0, 10.0 - r, 5.0, 10.0),
                                s([5.0, 10.0], [-1.0, 1.0]),
                                s([-5.0, 10.0], [1.0, 1.0]),
                            ],
                        ),
                        // The block's top outside the boss's foot and the strips, and the
                        // overhang's underside between its strips.
                        plane(
                            2,
                            10.0,
                            vec![
                                b(-10.0, -10.0, 5.0, 10.0),
                                b(5.0, 5.0, 10.0 - r, 10.0),
                                b(5.0, -10.0, 10.0 - r, -5.0),
                                b(10.0, -5.0 + r, 15.0, 5.0 - r),
                            ],
                        ),
                    ],
                    vec![
                        ([10.0, 5.0, 10.0], [15.0, 5.0, 10.0], ez, [0.0, -1.0, 0.0]),
                        ([10.0, -5.0, 10.0], [15.0, -5.0, 10.0], ez, ey),
                        (
                            [10.0, 5.0, 10.0],
                            [10.0, 10.0, 10.0],
                            [-1.0, 0.0, 0.0],
                            [0.0, 0.0, -1.0],
                        ),
                        (
                            [10.0, -10.0, 10.0],
                            [10.0, -5.0, 10.0],
                            [-1.0, 0.0, 0.0],
                            [0.0, 0.0, -1.0],
                        ),
                    ],
                )
            } else {
                (
                    vec![
                        plane(2, 0.0, vec![b(-10.0, -10.0, 10.0, 10.0)]),
                        plane(2, 15.0, vec![b(5.0, -5.0, 15.0, 5.0)]),
                        plane(0, -10.0, vec![b(-10.0, 0.0, 10.0, 10.0)]),
                        plane(0, 15.0, vec![b(-5.0, 10.0, 5.0, 15.0)]),
                        plane(1, 10.0, vec![b(-10.0, 0.0, 10.0, 10.0)]),
                        plane(1, -10.0, vec![b(-10.0, 0.0, 10.0, 10.0)]),
                        // The boss's near end and the fills' sections that end there.
                        plane(
                            0,
                            5.0,
                            vec![
                                b(-5.0, 10.0, 5.0, 15.0),
                                s([5.0, 10.0], [1.0, 1.0]),
                                s([-5.0, 10.0], [-1.0, 1.0]),
                            ],
                        ),
                        // The boss's sides above the fill's strip, and the section of the fill
                        // under the overhang, which ends there.
                        plane(
                            1,
                            5.0,
                            vec![
                                b(5.0, 10.0 + r, 10.0, 15.0),
                                b(10.0, 10.0, 15.0, 15.0),
                                s([10.0, 10.0], [1.0, -1.0]),
                            ],
                        ),
                        plane(
                            1,
                            -5.0,
                            vec![
                                b(5.0, 10.0 + r, 10.0, 15.0),
                                b(10.0, 10.0, 15.0, 15.0),
                                s([10.0, 10.0], [1.0, -1.0]),
                            ],
                        ),
                        // The block's side less the strip under the overhang, and the sections of
                        // the fills along the boss's sides, which end there.
                        plane(
                            0,
                            10.0,
                            vec![
                                b(-10.0, 0.0, 10.0, 10.0 - r),
                                b(5.0, 10.0 - r, 10.0, 10.0),
                                b(-10.0, 10.0 - r, -5.0, 10.0),
                                s([5.0, 10.0], [1.0, 1.0]),
                                s([-5.0, 10.0], [-1.0, 1.0]),
                            ],
                        ),
                        // The block's top outside the boss's foot and the fills' strips, and the
                        // overhang's underside beyond the fill's strip.
                        plane(
                            2,
                            10.0,
                            vec![
                                b(-10.0, -10.0, 5.0, 10.0),
                                b(5.0, 5.0 + r, 10.0, 10.0),
                                b(5.0, -10.0, 10.0, -5.0 - r),
                                b(10.0 + r, -5.0, 15.0, 5.0),
                            ],
                        ),
                    ],
                    vec![
                        ([5.0, 5.0, 10.0], [10.0, 5.0, 10.0], ez, ey),
                        ([5.0, -5.0, 10.0], [10.0, -5.0, 10.0], ez, [0.0, -1.0, 0.0]),
                        ([10.0, -5.0, 10.0], [10.0, 5.0, 10.0], [0.0, 0.0, -1.0], ex),
                    ],
                )
            };
            let flat: f64 = planes.iter().map(|p| p.area(&want)).sum();
            let curved: f64 = rounds
                .iter()
                .map(|&(e0, e1, d1, d2)| {
                    surface_area(&want, |s, u| {
                        let (sn, cs) = (u * FRAC_PI_2).sin_cos();
                        [0, 1, 2].map(|k| {
                            e0[k] + s * (e1[k] - e0[k]) + r * (d1[k] + d2[k])
                                - r * (cs * d2[k] + sn * d1[k])
                        })
                    })
                })
                .sum();
            let got = flat + curved;
            let a = exact.result_area.unwrap();
            assert!(
                (got - a).abs() < 1e-10 * a,
                "{convex} {r} {got} {a} {:e}",
                (got - a) / a
            );
        }
    }

    /// The key in the bore's area against the prism it is: its plan twice and its perimeter along
    /// the plate's height. The plan is the square less a hole whose loop runs round the bore's
    /// arc, the lower round's arc, the key's end and the upper round's arc; its area along the
    /// height meets the volume.
    #[test]
    fn a_key_in_a_bore_is_a_prism_of_its_plan() {
        let mut rng = Rng::new(6);
        for _ in 0..6 {
            let (base, _, exact) = straight_edge_plane_and_bore(&mut rng);
            let Some(Step::Act(f)) = exact.chain.as_ref().map(|c| c[0].clone()) else {
                unreachable!()
            };
            let Shape::Bool(_, _, key) = &base else {
                unreachable!()
            };
            let Shape::Prim(Primitive::Box { frame, size }) = &**key else {
                unreachable!()
            };
            let (end, a, r) = (frame.origin[0], size[1] / 2.0, f.size);
            let (bore, h) = (20.0f64, 10.0);
            // The upper ball's centre, and the angle of its contact with the bore, which lies on
            // the ray from the axis through the centre.
            let c = [((bore - r).powi(2) - (a + r).powi(2)).sqrt(), a + r];
            let t = c[1].patan2(c[0]);
            let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
            let hole = Profile {
                loops: vec![vec![
                    Seg::Arc {
                        center: [0.0, 0.0],
                        radius: bore,
                        start: t,
                        sweep: TAU - 2.0 * t,
                    },
                    Seg::Arc {
                        center: [c[0], -c[1]],
                        radius: r,
                        start: -t,
                        sweep: FRAC_PI_2 + t,
                    },
                    line([c[0], -a], [end, -a]),
                    line([end, -a], [end, a]),
                    line([end, a], [c[0], a]),
                    Seg::Arc {
                        center: c,
                        radius: r,
                        start: -FRAC_PI_2,
                        sweep: FRAC_PI_2 + t,
                    },
                ]],
            };
            let plan = 3600.0 - hole.area();
            let v = exact.result_volume.unwrap();
            assert!((h * plan - v).abs() < 1e-12 * v, "{} {v}", h * plan);
            let want = 2.0 * plan + h * (240.0 + hole.perimeter());
            let got = exact.result_area.unwrap();
            assert!((got - want).abs() < 1e-12 * want, "{got} {want}");
        }
    }

    /// The tee's section and volume converge, the edge splitting each section, and the ball's
    /// centre is its radius from both faces.
    #[test]
    fn the_pipe_tees_round_is_its_tube() {
        for (rho, union) in [
            (1.8, true),
            (3.0, true),
            (4.8, true),
            (1.8, false),
            (3.0, false),
        ] {
            let tee = Tee {
                big: 6.0,
                rho,
                r: 1.0,
                union,
            };
            for phi in [0.0, 0.4, 1.2, FRAC_PI_2] {
                let (c, d1, _) = tee.spine(phi);
                let stem = c[0].hypot(c[1]) - rho;
                let bar = c[1].hypot(c[2]) - 6.0;
                let want_bar = if union { 1.0 } else { -1.0 };
                assert!((stem - 1.0).abs() < 1e-12 && (bar - want_bar).abs() < 1e-12);
                let [a, b] = tee.sides(c);
                assert!(dot3(a, d1).abs() < 1e-12 && dot3(b, d1).abs() < 1e-12);
                let (area, _, far) = tee.section_and_reach(phi);
                assert!(area > 0.0 && area < 2.0, "{area}");
                // The truth's sections reach 3r, past the edge.
                assert!(far > 1.0 && far < 2.9, "{far}");
            }
            let v = tee.swept_volume();
            assert!(v > 0.0 && v < 2.0 * PI * (rho + 1.0) * 1.0, "{rho} {v}");
        }
        // Against a bar so big its top is nearly a plane, the round is a cylinder's foot round, by
        // Pappus 2π(ρ + inset)·r²(1 − π/4), less a correction of order (ρ + r)/R: the bar's top
        // tilts by up to that across the stem, opening the faces' angle.
        let flat = Tee {
            big: 1e4,
            rho: 3.0,
            r: 1.0,
            union: true,
        };
        let pappus = TAU * (3.0 + (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI)) * (1.0 - FRAC_PI_4);
        let v = flat.swept_volume();
        assert!((v / pappus - 1.0).abs() < 1e-3, "{v} {pappus}");
        // The shared volume of a stem of radius 6 in a bar of radius 6, the Steinmetz solid's half.
        let half = Tee {
            big: 6.0,
            rho: 6.0,
            r: 1.0,
            union: true,
        }
        .shared_half();
        assert!((half - 8.0 * 216.0 / 3.0).abs() < 1e-9, "{half}");
    }

    /// The area of a mesh of a ball's arcs between its contacts at `n + 1` places over [a, b],
    /// 32 pieces to each arc.
    pub(in crate::generate) fn arc_mesh(
        r: f64,
        spine: impl Fn(f64) -> (Vec3, Vec3, Vec3, [Vec3; 2]),
        a: f64,
        b: f64,
        n: usize,
    ) -> f64 {
        let m = 32;
        let grid: Vec<Vec<Vec3>> = (0..=n)
            .map(|i| {
                let (c, _, _, [d1, d2]) = spine(a + (b - a) * i as f64 / n as f64);
                let k = dot3(d1, d2);
                let off = sub3(d2, mul3(d1, k));
                let e2 = if dot3(off, off) > 0.0 {
                    unit3(off)
                } else {
                    off
                };
                let theta = k.min(1.0).pacos();
                (0..=m)
                    .map(|j| {
                        let (s, co) = (theta * j as f64 / m as f64).psin_cos();
                        add3(c, mul3(add3(mul3(d1, co), mul3(e2, s)), r))
                    })
                    .collect()
            })
            .collect();
        let tri = |p: Vec3, q: Vec3, w: Vec3| {
            let (u, v) = (sub3(q, p), sub3(w, p));
            let x = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            dot3(x, x).sqrt() / 2.0
        };
        let mut sum = 0.0;
        for i in 0..n {
            for j in 0..m {
                let (p, q) = (&grid[i], &grid[i + 1]);
                sum += tri(p[j], q[j], q[j + 1]) + tri(p[j], q[j + 1], p[j + 1]);
            }
        }
        sum
    }

    /// The draft's worked hole rim: the round adds 5.385299 to 1476 − 18.75π, and the floor
    /// contact under the hole's lowest point is √1.6875 in from the wall.
    #[test]
    fn a_hole_rims_round_keeps_the_worked_volume() {
        let rim = HoleRim {
            wall: 12.0,
            r: 1.5,
            hole: 2.5,
            tall: 2.5,
            mid: 6.0,
            high: 3.25,
        };
        let (x, x1, _) = rim.centre_x(6.0);
        assert!(
            (x - (12.0 - 1.6875f64.sqrt())).abs() < 1e-12 && x1.abs() < 1e-12,
            "{x}"
        );
        // The centre's derivatives against differences.
        let h = 1e-5;
        let (a, a1, a2) = rim.centre_x(6.7);
        let (b, b1, _) = rim.centre_x(6.7 + h);
        let (c, c1, _) = rim.centre_x(6.7 - h);
        assert!(
            ((b - c) / (2.0 * h) - a1).abs() < 1e-8 && ((b1 - c1) / (2.0 * h) - a2).abs() < 1e-6
        );
        let _ = a;
        // The contact on the rim is square to the spine.
        for y in [5.0, 6.3, 7.5] {
            let (c, d1, _, [_, to_rim]) = rim.spine(y);
            assert!(dot3(to_rim, d1).abs() < 1e-12, "{y}");
            assert!(
                (dot3(sub3(rim.rim_point(y), c), sub3(rim.rim_point(y), c)) - 2.25).abs() < 1e-12
            );
        }
        let v = rim.swept_volume(12.0);
        assert!((v - 5.385299).abs() < 1e-6, "{v}");
        // The round's area against a mesh of the ball's arcs at 4800 places along the wall, and
        // the rim's lowest at the span's end level with the wall's plain contact.
        let mesh = arc_mesh(1.5, |y| rim.spine(y), 0.0, 12.0, 4800);
        let area = rim.round_area(12.0);
        assert!((mesh - area).abs() < 1e-4 * area, "{mesh} {area}");
        let h = rim.half_span();
        assert!((3.25 - 2.5 * (1.0 - (h / 2.5).powi(2)).sqrt() - 1.5).abs() < 1e-12);
        assert!((1476.0 - 18.75 * PI + v - 1422.480436).abs() < 1e-6);
        assert!((1296.0 + 31.25 * PI - v - 1388.789472).abs() < 1e-6);
    }

    /// Round the saddle (10, 5, 10), what the drawn shapes take or fill, by a jittered sample of
    /// the oracle: two of each round's section and none shared.
    #[test]
    fn a_stepped_boss_rounds_end_apart_at_its_saddles() {
        let a = 1.0 - FRAC_PI_4;
        let mut rng = Rng::new(7);
        let mut jitter = Rng::new(11);
        let mut seen = [false; 2];
        let mut case = 0;
        while seen != [true; 2] {
            rng.at_case(case);
            case += 1;
            let (base, want, exact) = edge_turning_convex_to_concave(&mut rng);
            let v = exact.result_volume.unwrap();
            let convex = v < 4500.0;
            if seen[convex as usize] || v != turning_edge_volume(1.0, convex) {
                continue;
            }
            seen[convex as usize] = true;
            let (lo, h, n) = ([8.0, 3.0, 8.0], 0.05, 80);
            let mut changed = 0usize;
            for i in 0..n {
                for j in 0..n {
                    for k in 0..n {
                        let p = [0, 1, 2]
                            .map(|m| lo[m] + h * ([i, j, k][m] as f64 + jitter.range(0.0, 1.0)));
                        let (b, w) = (
                            crate::oracle::contains(&base, p),
                            crate::oracle::contains(&want, p),
                        );
                        changed += (b != w) as usize;
                    }
                }
            }
            let got = changed as f64 * h * h * h;
            assert!((got - 4.0 * a).abs() < 0.02, "{convex} {got}");
        }
    }

    /// The 0° edge's closed forms: against a groove of radius R a ball of r has its centre at
    /// (r, H − 2√(Rr)) and takes the trapezoid less two sectors, (R + r)√(Rr) − ½R²α − ½r²(π − α)
    /// with α = acos((R − r)/(R + r)); between planes at θ it takes r²(cot(θ/2) − (π − θ)/2).
    #[test]
    fn knife_edges_round_as_their_closed_forms() {
        let area = |lp: &[Seg]| {
            Profile {
                loops: vec![lp.to_vec()],
            }
            .area()
        };
        let (big, h, r) = (10.0, 14.0, 1.0);
        let lp = grooved_block(big, h);
        let done = plane::round(&lp, plane::ending_at(&lp, [0.0, h]), r).unwrap();
        let c = plane::tests::centre(&done, r);
        assert!((c[0] - r).abs() < 1e-12 && (c[1] - (h - 2.0 * (big * r).sqrt())).abs() < 1e-12);
        let alpha = ((big - r) / (big + r)).acos();
        let want =
            (big + r) * (big * r).sqrt() - 0.5 * big * big * alpha - 0.5 * r * r * (PI - alpha);
        let got = area(&lp) - area(&done);
        assert!((got - want).abs() < 1e-11, "{got} {want}");
        for deg in [0.1f64, 0.5, 1.0] {
            let theta = deg.to_radians();
            let lp = thin_wedge(theta, 60.0);
            let r = 0.02;
            let done = plane::round(&lp, plane::ending_at(&lp, [0.0, 0.0]), r).unwrap();
            let want = r * r * (1.0 / (theta / 2.0).tan() - (PI - theta) / 2.0);
            let got = area(&lp) - area(&done);
            assert!((got / want - 1.0).abs() < 1e-8, "{deg} {got} {want}");
        }
    }

    /// The draft's bounds at r = 1.5, 3808.622870 and 3817.856728 (each ball adding 4.616929);
    /// and the pivoting shape against its stated volume and its part outside the balls, by its own
    /// jittered sample over the top layer, where it differs from the plain prism.
    #[test]
    fn a_tight_loops_bounds_hold_the_pivoting_ball() {
        let tl = TightLoop { r: 1.5 };
        assert!((tl.least() - 3808.622870).abs() < 1e-6, "{}", tl.least());
        assert!((tl.most() - 3817.856728).abs() < 1e-6, "{}", tl.most());
        let pivot = tl.pivot();
        let turns = tl.turns();
        let mut jitter = Rng::new(5);
        let (h, n, z0) = (0.1, 200, 8.0);
        let (mut all, mut out) = (0usize, 0usize);
        for i in 0..n {
            for j in 0..n {
                for k in 0..20 {
                    let p = [
                        h * (i as f64 + jitter.range(0.0, 1.0)),
                        h * (j as f64 + jitter.range(0.0, 1.0)),
                        z0 + h * (k as f64 + jitter.range(0.0, 1.0)),
                    ];
                    if crate::oracle::contains(&pivot, p) {
                        all += 1;
                        let far = |c: Vec3| sub3(p, c).iter().map(|x| x * x).sum::<f64>().sqrt();
                        out += turns.iter().all(|&c| far(c) > tl.reach()) as usize;
                    }
                }
            }
        }
        let below = 8.0 * (400.0 - (72.0 + 0.5) * (1.0 - FRAC_PI_4));
        // The balls reach below z = 8 by the pieces of them the prism holds there: each ball's
        // cap below the plane 0.5 under its centre, cut square by the two walls at 1.5 and round the upright round.
        let below_balls: f64 = {
            let cut = super::tight::SquareTurn { r: 1.5, rho: 0.5 };
            let (big, m) = (cut.reach(), 400);
            let d = 2.0 * big / m as f64;
            let mut sum = 0.0;
            for a in 0..m {
                for b in 0..m {
                    let (u, v) = (-big + d * (a as f64 + 0.5), -big + d * (b as f64 + 0.5));
                    let rounded =
                        u > 1.0 && v > 1.0 && (u - 1.0).powi(2) + (v - 1.0).powi(2) > 0.25;
                    if u > 1.5 || v > 1.5 || rounded {
                        continue;
                    }
                    let q = big * big - u * u - v * v;
                    if q > 0.25 {
                        sum += (q.sqrt() - 0.5) * d * d;
                    }
                }
            }
            2.0 * sum
        };
        let cell = h * h * h;
        let (v, vo) = (
            below + all as f64 * cell,
            below - below_balls + out as f64 * cell,
        );
        assert!((v - tl.least()).abs() < 0.3, "{v} {}", tl.least());
        assert!((vo - tl.outside()).abs() < 0.5, "{vo} {}", tl.outside());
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

/// The pipe tee: a bar of radius `big` along x and a stem of radius `rho` up z, their saddle
/// rounded `r`, as a union (concave: the ball outside both) or as a bore of the stem's radius
/// through the bar (convex: the ball in the bar, outside the bore).
#[derive(Clone, Copy, Debug)]
pub(super) struct Tee {
    pub big: f64,
    pub rho: f64,
    pub r: f64,
    pub union: bool,
}

impl Tee {
    /// The ball's centre's distances from the stem's axis and the bar's.
    fn offsets(&self) -> (f64, f64) {
        let bar = if self.union {
            self.big + self.r
        } else {
            self.big - self.r
        };
        (self.rho + self.r, bar)
    }

    /// The ball's centre at `phi` round the stem, and its first and second derivatives: on the
    /// meeting of the two cylinders offset by `r`, `a` about z and `b` about x.
    pub(super) fn spine(&self, phi: f64) -> (Vec3, Vec3, Vec3) {
        let (a, b) = self.offsets();
        let (s, co) = phi.psin_cos();
        let z = (b * b - a * a * s * s).sqrt();
        let z1 = -a * a * s * co / z;
        let z2 = -a * a * (co * co - s * s) / z - a.powi(4) * s * s * co * co / (z * z * z);
        (
            [a * co, a * s, z],
            [-a * s, a * co, z1],
            [-a * co, -a * s, z2],
        )
    }

    /// The unit directions from the ball's centre to its contacts with the stem (or bore) and with
    /// the bar.
    fn sides(&self, c: Vec3) -> [Vec3; 2] {
        let (a, b) = self.offsets();
        let to_stem = [-c[0] / a, -c[1] / a, 0.0];
        let s = if self.union { -1.0 } else { 1.0 };
        [to_stem, [0.0, s * c[1] / b, s * c[2] / b]]
    }

    /// How far a ray from the ball's centre `c` along unit `u` runs before it meets the base:
    /// enters the stem or the bar for a union, leaves the bar or enters the bore for a bore.
    fn hits(&self, c: Vec3, u: Vec3) -> (f64, f64) {
        // |(p_i, p_j)|² = R² along the ray, for the cylinder about the remaining axis.
        let roots = |i: usize, j: usize, rad: f64| {
            let qa = u[i] * u[i] + u[j] * u[j];
            let qb = 2.0 * (c[i] * u[i] + c[j] * u[j]);
            let qc = c[i] * c[i] + c[j] * c[j] - rad * rad;
            let disc = qb * qb - 4.0 * qa * qc;
            if qa == 0.0 || disc < 0.0 {
                (f64::INFINITY, f64::INFINITY)
            } else {
                let d = disc.sqrt();
                ((-qb - d) / (2.0 * qa), (-qb + d) / (2.0 * qa))
            }
        };
        // A face met only behind the centre is not met.
        let ahead = |t: f64| if t > 0.0 { t } else { f64::INFINITY };
        let (s0, _) = roots(0, 1, self.rho);
        let (b0, b1) = roots(1, 2, self.big);
        let (s0, b0) = (ahead(s0), ahead(b0));
        if self.union { (s0, b0) } else { (s0, b1) }
    }

    /// The section's area and first moment about the centre at `phi`, in polar coordinates about
    /// the ball's centre: the ray runs from the ball to the stem side of the edge, then to the bar
    /// side, split where the edge is so each piece is smooth.
    pub(super) fn section(&self, phi: f64) -> (f64, Vec3) {
        let (area, moment, _) = self.section_and_reach(phi);
        (area, moment)
    }

    /// As [`Tee::section`], with the distance from the centre to the edge, the section's farthest
    /// point.
    pub(super) fn section_and_reach(&self, phi: f64) -> (f64, Vec3, f64) {
        let (c, _, _) = self.spine(phi);
        let [d1, d2] = self.sides(c);
        let k = dot3(d1, d2);
        let e2 = unit3(sub3(d2, mul3(d1, k)));
        let theta = k.pacos();
        let dir = |t: f64| {
            let (s, co) = t.psin_cos();
            add3(mul3(d1, co), mul3(e2, s))
        };
        let reach = |t: f64| {
            let (a, b) = self.hits(c, dir(t));
            (a, b)
        };
        // Where the ray passes through the edge, the two faces are met at once. Near each contact
        // the ray grazes that face, so the search keeps a thousandth of the turn clear of both.
        let edge = crate::swept::brent(
            |t| {
                let (a, b) = reach(t);
                a - b
            },
            1e-3 * theta,
            theta * (1.0 - 1e-3),
            1e-15,
        )
        .expect("the ray passes the edge between the contacts");
        let r = self.r;
        let mut area = 0.0;
        let mut moment = [0.0; 3];
        for (lo, hi, which) in [(0.0, edge, 0), (edge, theta, 1)] {
            let len = |t: f64| {
                let (a, b) = reach(t);
                if which == 0 { a } else { b }
            };
            area += crate::swept::integrate(|t| (len(t).powi(2) - r * r) / 2.0, lo, hi);
            for (m, slot) in moment.iter_mut().enumerate() {
                *slot += crate::swept::integrate(
                    |t| (len(t).powi(3) - r * r * r) / 3.0 * dir(t)[m],
                    lo,
                    hi,
                );
            }
        }
        (area, moment, reach(edge).0)
    }

    /// The volume the round fills or takes off, by the tube formula along the spine: a quarter of
    /// the way round, four times, the tee being symmetric in x and in y.
    pub(super) fn swept_volume(&self) -> f64 {
        4.0 * crate::swept::tube_volume(
            |phi| {
                let (_, d1, d2) = self.spine(phi);
                let (a, m) = self.section(phi);
                (d1, d2, a, m)
            },
            0.0,
            FRAC_PI_2,
        )
    }

    /// The bar ∩ stem (or bore) volume: over the stem's disc, the bar's height above its axis,
    /// `∫ 2√(ρ² − y²)·√(R² − y²) dy`, on one side of the bar's axis.
    pub(super) fn shared_half(&self) -> f64 {
        let (rho, big) = (self.rho, self.big);
        // y = ρ sin t takes the square roots' end off.
        crate::swept::integrate(
            |t| {
                let (s, co) = t.psin_cos();
                let y = rho * s;
                2.0 * rho * co * (big * big - y * y).sqrt() * rho * co
            },
            -FRAC_PI_2,
            FRAC_PI_2,
        )
    }

    /// The truth: the base with the round's region filled in or taken off.
    fn truth(&self, base: Shape) -> crate::swept::Truth {
        let spine = crate::swept::Spine::sample(
            |phi| {
                let (c, d1, _) = self.spine(phi);
                (c, d1, self.sides(c))
            },
            0.0,
            TAU,
            512,
            true,
        );
        // The section reaches no farther than the edge, which lies within the ball's radius over
        // the sine of half the faces' least angle; 3r is past that for every tee drawn.
        crate::swept::Truth {
            base,
            sweeps: vec![crate::swept::Sweep {
                spine,
                section: crate::swept::Section::Round {
                    radius: self.r,
                    reach: 3.0 * self.r,
                },
                fill: self.union,
            }],
            cut: vec![],
            join: vec![],
        }
    }
}

/// A cylinder of `radius` along unit `axis` from `from`, `len` long, its frame turned `turn` about
/// the axis, so its seam lies where the drawing puts it.
fn seamed_cylinder(from: Vec3, axis: Vec3, radius: f64, len: f64, turn: f64) -> Primitive {
    let f = Frame::along(from, axis);
    let (s, c) = turn.psin_cos();
    let x = add3(mul3(f.x, c), mul3(f.y, s));
    let y = cross3(axis, x);
    Primitive::Cylinder {
        frame: Frame {
            origin: from,
            x,
            y,
            z: axis,
        },
        radius,
        height: len,
    }
}

/// The pipe tee: a bar of radius 6 along x and a stem up z united, or bored through by the stem's
/// radius, the saddle where they meet rounded 1, with the stem at 0.3, 0.5 or 0.8 of the bar's
/// radius (a bore of 0.8 leaves the ball no room in the bar, so bores take the first two). The
/// bar's seam is drawn on the junction, opposite it or anywhere. The ball's centre runs on the
/// meeting of two cylinders offset by 1, a closed form; the round's volume is the tube formula
/// over its section, found in polar coordinates about the centre. Each seam, united and bored, is
/// taken in turn.
pub(super) fn pipe_tee_junction(r: &mut Rng) -> Drawn {
    let [at, joined] = r.turns([3, 2]);
    let union = joined == 0;
    let ratios: &[f64] = if union { &[0.3, 0.5, 0.8] } else { &[0.3, 0.5] };
    let ratio = ratios[(r.next_u64() % ratios.len() as u64) as usize];
    let tee = Tee {
        big: 6.0,
        rho: 6.0 * ratio,
        r: 1.0,
        union,
    };
    let seam = match at {
        0 => FRAC_PI_2,
        1 => -FRAC_PI_2,
        _ => r.range(0.0, TAU),
    };
    let (len, top) = (30.0, 14.0);
    let bar = seamed_cylinder([-len / 2.0, 0.0, 0.0], [1.0, 0.0, 0.0], tee.big, len, seam);
    let stem_turn = r.range(0.0, TAU);
    let shared = tee.shared_half();
    let tool;
    let bar_volume = PI * tee.big * tee.big * len;
    let (base, base_volume) = if union {
        let stem = seamed_cylinder([0.0; 3], [0.0, 0.0, 1.0], tee.rho, top, stem_turn);
        let v = bar_volume + PI * tee.rho * tee.rho * top - shared;
        tool = stem.clone();
        (Shape::bool(Op::Union, bar.clone(), stem), v)
    } else {
        let bore = seamed_cylinder(
            [0.0, 0.0, -top],
            [0.0, 0.0, 1.0],
            tee.rho,
            2.0 * top,
            stem_turn,
        );
        tool = bore.clone();
        (
            Shape::bool(Op::Difference, bar.clone(), bore),
            bar_volume - 2.0 * shared,
        )
    };
    let swept = tee.swept_volume();
    let volume = if union {
        base_volume + swept
    } else {
        base_volume - swept
    };
    // A point on the saddle edge, on the stem.
    let phi = r.range(0.0, TAU);
    let (s, co) = phi.psin_cos();
    let y = tee.rho * s;
    let edge = [tee.rho * co, y, (tee.big * tee.big - y * y).sqrt()];
    let truth = tee.truth(base.clone());
    let exact = Exact {
        result_volume: Some(volume),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![edge],
            tee.r,
            vec![],
        ))]),
        truth: Some(truth),
        result_area: Some(tee_area(&tee, bar, tool, super::pairs::Blend::Round(tee.r))),
        variant: Some("fillets/pipe-tee-junction"),
        ..Default::default()
    };
    // The drawn result is the base: the truth judges the sample points.
    (base.clone(), base, exact)
}

/// [`pipe_tee_junction`] chamfered: the saddle edge where the stem meets the bar, or the bore's
/// upper rim, chamfered 1, or 1 along the bar and 0.5 along the stem, by the general pair solver.
/// Judged by the truth; the volume by the tube formula over the chamfer's ruled section. Each seam
/// with each chamfer is taken in turn.
pub(super) fn pipe_tee_chamfers(r: &mut Rng) -> Drawn {
    use super::pairs::{Blend, Join, Pair, Surf, case};
    let [at, uneven] = r.turns([3, 2]);
    let union = r.next_u64().is_multiple_of(2);
    let ratios: &[f64] = if union { &[0.3, 0.5, 0.8] } else { &[0.3, 0.5] };
    let ratio = ratios[(r.next_u64() % ratios.len() as u64) as usize];
    let tee = Tee {
        big: 6.0,
        rho: 6.0 * ratio,
        r: 1.0,
        union,
    };
    let blend = if uneven == 0 {
        Blend::Chamfer(1.0, 1.0)
    } else {
        Blend::Chamfer(1.0, 0.5)
    };
    let seam = match at {
        0 => FRAC_PI_2,
        1 => -FRAC_PI_2,
        _ => r.range(0.0, TAU),
    };
    let (len, top) = (30.0, 14.0);
    let bar = seamed_cylinder([-len / 2.0, 0.0, 0.0], [1.0, 0.0, 0.0], tee.big, len, seam);
    let stem_turn = r.range(0.0, TAU);
    let shared = tee.shared_half();
    let tool;
    let bar_volume = PI * tee.big * tee.big * len;
    let (base, base_volume) = if union {
        let stem = seamed_cylinder([0.0; 3], [0.0, 0.0, 1.0], tee.rho, top, stem_turn);
        let v = bar_volume + PI * tee.rho * tee.rho * top - shared;
        tool = stem.clone();
        (Shape::bool(Op::Union, bar.clone(), stem), v)
    } else {
        let bore = seamed_cylinder(
            [0.0, 0.0, -top],
            [0.0, 0.0, 1.0],
            tee.rho,
            2.0 * top,
            stem_turn,
        );
        tool = bore.clone();
        (
            Shape::bool(Op::Difference, bar.clone(), bore),
            bar_volume - 2.0 * shared,
        )
    };
    let pair = Pair {
        a: Surf::Cylinder {
            o: [0.0; 3],
            a: [1.0, 0.0, 0.0],
            radius: tee.big,
        },
        b: Surf::Cylinder {
            o: [0.0; 3],
            a: [0.0, 0.0, 1.0],
            radius: tee.rho,
        },
        join: if union { Join::Union } else { Join::Difference },
        o: [0.0; 3],
        e1: [1.0, 0.0, 0.0],
        e2: [0.0, 1.0, 0.0],
        e3: [0.0, 0.0, 1.0],
        start: [tee.rho, tee.big],
        mirror: true,
    };
    let t = r.range(0.0, TAU);
    let mut drawn = case(
        &pair,
        base,
        base_volume,
        blend,
        t,
        [10.0, 0.0, tee.big],
        "chamfers/pipe-tee-junction",
    );
    drawn.2.result_area = Some(tee_area(&tee, bar, tool, blend));
    drawn
}

/// A pipe tee's result area by [`super::matrix::result_area`]: the stem a tool from the bar's
/// axis up, its foot hidden in the bar; or the bore through both walls, the lower rim sharp, so
/// the faces inside it are those inside the upper rim's edge, by the mirror across z = 0.
fn tee_area(tee: &Tee, bar: Primitive, tool: Primitive, blend: super::pairs::Blend) -> f64 {
    use super::matrix::{Placed, Reach, faces, result_area};
    use super::pairs::{Blend, Join, Pair, Surf};
    let pair = Pair {
        a: Surf::Cylinder {
            o: [0.0; 3],
            a: [1.0, 0.0, 0.0],
            radius: tee.big,
        },
        b: Surf::Cylinder {
            o: [0.0; 3],
            a: [0.0, 0.0, 1.0],
            radius: tee.rho,
        },
        join: if tee.union {
            Join::Union
        } else {
            Join::Difference
        },
        o: [0.0; 3],
        e1: [1.0, 0.0, 0.0],
        e2: [0.0, 1.0, 0.0],
        e3: [0.0, 0.0, 1.0],
        start: [tee.rho, tee.big],
        mirror: true,
    };
    let placed = Placed {
        pair,
        body: bar,
        tool,
        reach: Reach::Rod {
            radius: tee.rho,
            from: 0.0,
            to: 14.0,
        },
        face: [10.0, 0.0, tee.big],
        least: 0.0,
        kinds: ("cylinder", "cylinder"),
    };
    if tee.union {
        result_area(&placed, blend)
    } else {
        placed.body.area()
            + faces(&placed, blend)
            + faces(&placed, Blend::Round(0.0))
            + placed.pair.blend_area(blend)
    }
}

/// A floor round of radius `r` along the foot of a wall `x = wall` that a round hole of radius
/// `hole` pierces about the line `y = mid`, `z = high` along x, its lowest point under the ball's
/// centre height. Away from the hole the ball's centre runs at `(wall − r, y, r)`; where the wall's
/// contact would fall in the hole the ball rides the hole's rim, its centre `r` from the floor and
/// `r` from the rim's nearest point. A hole that leans through the wall in the xz plane meets it in
/// an ellipse, `hole` across in y and `tall` in z; a square hole has `tall = hole`.
#[derive(Clone, Copy, Debug)]
pub(super) struct HoleRim {
    pub wall: f64,
    pub r: f64,
    pub hole: f64,
    pub tall: f64,
    pub mid: f64,
    pub high: f64,
}

impl HoleRim {
    /// Half the span of y over which the ball rides the rim: where the wall's contact `(wall, y, r)`
    /// lies in the hole.
    pub(super) fn half_span(&self) -> f64 {
        let dz = self.high - self.r;
        if self.tall != self.hole {
            return self.hole * (1.0 - (dz / self.tall).powi(2)).sqrt();
        }
        (self.hole * self.hole - dz * dz).sqrt()
    }

    /// For an elliptic rim, the parameter `t` of its point `(mid + hole·cos t, high + tall·sin t)`
    /// nearest `(y, r)` in the wall's plane, by Newton's method on `(P − Q)·Q′ = 0` from the
    /// point's own angle; that point; and `t′(y)` by implicit differentiation.
    fn ellipse_foot(&self, y: f64) -> (f64, [f64; 2], f64) {
        let (a, b) = (self.hole, self.tall);
        let p = [y - self.mid, self.r - self.high];
        let f = |t: f64| {
            let (s, c) = t.psin_cos();
            let (q, d, dd) = ([a * c, b * s], [-a * s, b * c], [-a * c, -b * s]);
            let e = [p[0] - q[0], p[1] - q[1]];
            let g = e[0] * d[0] + e[1] * d[1];
            let dg = -(d[0] * d[0] + d[1] * d[1]) + e[0] * dd[0] + e[1] * dd[1];
            (g, dg, q, d)
        };
        let mut t = (p[1] / b).patan2(p[0] / a);
        for _ in 0..60 {
            let (g, dg, ..) = f(t);
            let step = g / dg;
            t -= step;
            if step.abs() < 1e-15 {
                break;
            }
        }
        let (_, dg, q, d) = f(t);
        // ∂/∂y of (P − Q)·Q′ is Q′'s y part.
        (t, [self.mid + q[0], self.high + q[1]], -d[0] / dg)
    }

    /// The ball's centre's x at `y` within the rim's span, and its first and second derivatives:
    /// `wall − √(r² − g²)`, `g = hole − √((y − mid)² + (high − r)²)` the rim's distance from the
    /// wall's contact point.
    /// For an elliptic rim `g` is the distance to its nearest point Q: `g′ = (y − Q_y)/g` and
    /// `g″ = (1 − Q_y′)/g − (y − Q_y)·g′/g²`, with `Q_y′ = −hole·sin t · t′`.
    pub(super) fn centre_x(&self, y: f64) -> (f64, f64, f64) {
        let (g, g1, g2) = if self.tall != self.hole {
            let (t, q, t1) = self.ellipse_foot(y);
            let e = [y - q[0], self.r - q[1]];
            let g = e[0].hypot(e[1]);
            let g1 = e[0] / g;
            let qy1 = -self.hole * t.psin() * t1;
            (g, g1, (1.0 - qy1) / g - e[0] * g1 / (g * g))
        } else {
            let (dy, dz) = (y - self.mid, self.high - self.r);
            let p = dy.hypot(dz);
            let (p1, p2) = (dy / p, dz * dz / (p * p * p));
            (self.hole - p, -p1, -p2)
        };
        let w = (self.r * self.r - g * g).sqrt();
        let w1 = -g * g1 / w;
        let w2 = -(g1 * g1 + g * g2) / w - (g * g1).powi(2) / (w * w * w);
        (self.wall - w, -w1, -w2)
    }

    /// The point of the rim nearest the ball's centre at `y`.
    pub(super) fn rim_point(&self, y: f64) -> Vec3 {
        if self.tall != self.hole {
            let (_, q, _) = self.ellipse_foot(y);
            return [self.wall, q[0], q[1]];
        }
        let (dy, dz) = (y - self.mid, self.r - self.high);
        let p = dy.hypot(dz);
        [
            self.wall,
            self.mid + self.hole * dy / p,
            self.high + self.hole * dz / p,
        ]
    }

    /// The ball's centre and its derivatives in y, and the unit directions to its two contacts.
    pub(super) fn spine(&self, y: f64) -> (Vec3, Vec3, Vec3, [Vec3; 2]) {
        let down = [0.0, 0.0, -1.0];
        if (y - self.mid).abs() >= self.half_span() {
            let c = [self.wall - self.r, y, self.r];
            return (c, [0.0, 1.0, 0.0], [0.0; 3], [down, [1.0, 0.0, 0.0]]);
        }
        let (x, x1, x2) = self.centre_x(y);
        let c = [x, y, self.r];
        let q = self.rim_point(y);
        (
            c,
            [x1, 1.0, 0.0],
            [x2, 0.0, 0.0],
            [down, mul3(sub3(q, c), 1.0 / self.r)],
        )
    }

    /// The section the round fills (or, mirrored, takes) at `y` within the rim's span, and its
    /// first moment about the centre, in polar coordinates about the centre: each ray from the ball
    /// runs to the floor or to the wall below the rim, split at the direction of the foot.
    pub(super) fn section(&self, y: f64) -> (f64, Vec3) {
        let (c, d, _, [d1, d2]) = self.spine(y);
        let k = dot3(d1, d2);
        let e2 = unit3(sub3(d2, mul3(d1, k)));
        let theta = k.pacos();
        let dir = |t: f64| {
            let (s, co) = t.psin_cos();
            add3(mul3(d1, co), mul3(e2, s))
        };
        // The foot, where the floor meets the wall, in the plane square to the spine.
        let foot = [self.wall, y - (self.wall - c[0]) * d[0], 0.0];
        let u = unit3(sub3(foot, c));
        let edge = dot3(u, e2).patan2(dot3(u, d1));
        let r = self.r;
        let mut area = 0.0;
        let mut moment = [0.0; 3];
        for (lo, hi, floor) in [(0.0, edge, true), (edge, theta, false)] {
            let len = |t: f64| {
                let u = dir(t);
                if floor {
                    -c[2] / u[2]
                } else {
                    (self.wall - c[0]) / u[0]
                }
            };
            area += crate::swept::integrate(|t| (len(t).powi(2) - r * r) / 2.0, lo, hi);
            for (m, slot) in moment.iter_mut().enumerate() {
                *slot += crate::swept::integrate(
                    |t| (len(t).powi(3) - r * r * r) / 3.0 * dir(t)[m],
                    lo,
                    hi,
                );
            }
        }
        (area, moment)
    }

    /// What the round fills along `len` of wall: the square section along all of it, and over the
    /// rim's span the tube formula instead, by symmetry twice its half.
    pub(super) fn swept_volume(&self, len: f64) -> f64 {
        let h = self.half_span();
        let plain = self.r * self.r * (1.0 - FRAC_PI_4) * (len - 2.0 * h);
        let ride = crate::swept::tube_volume(
            |y| {
                let (_, d1, d2, _) = self.spine(y);
                let (a, m) = self.section(y);
                (d1, d2, a, m)
            },
            self.mid,
            self.mid + h,
        );
        plain + 2.0 * ride
    }

    /// The round's area along `len` of wall: a quarter turn of the ball, `πr/2` a unit length,
    /// along all of it, and over the rim's span the ball's arc from the floor to the rim swept
    /// instead, by symmetry twice its half.
    pub(super) fn round_area(&self, len: f64) -> f64 {
        let h = self.half_span();
        let ride = crate::swept::round_area(
            self.r,
            |y| {
                let (_, d1, d2, [a, b]) = self.spine(y);
                (d1, d2, a, b)
            },
            self.mid,
            self.mid + h,
        );
        self.r * FRAC_PI_2 * (len - 2.0 * h) + 2.0 * ride
    }

    /// What the round takes from the floor and the wall along `len`: a strip `r` wide on each,
    /// but over the rim's span the floor's strip runs to the floor contact under the centre,
    /// `wall − x` wide, and the wall's to the rim, which the ball rides, its lowest
    /// `high − tall·√(1 − ((y − mid)/hole)²)` above the floor.
    pub(super) fn faces_taken(&self, len: f64) -> f64 {
        let h = self.half_span();
        let ride = crate::swept::integrate(
            |y| {
                let e = (y - self.mid) / self.hole;
                let under = self.high - self.tall * (1.0 - e * e).sqrt();
                self.wall - self.centre_x(y).0 + under
            },
            self.mid,
            self.mid + h,
        );
        2.0 * self.r * (len - 2.0 * h) + 2.0 * ride
    }

    pub(super) fn truth(&self, base: Shape, len: f64, fill: bool) -> crate::swept::Truth {
        let spine = crate::swept::Spine::sample(
            |y| {
                let (c, d1, _, s) = self.spine(y);
                (c, d1, s)
            },
            0.0,
            len,
            768,
            false,
        );
        crate::swept::Truth {
            base,
            sweeps: vec![crate::swept::Sweep {
                spine,
                section: crate::swept::Section::Round {
                    radius: self.r,
                    // The farthest point of a section is the foot, at most r√2 away.
                    reach: self.r * SQRT_2 * 1.01,
                },
                fill,
            }],
            cut: vec![],
            join: vec![],
        }
    }
}

/// The plane-wall setup of `fillets/rides-a-hole-rim`: a plate (0, 0, −4) to (24, 12, 0) and a wall
/// (12, 0, 0) to (15, 12, 9), one solid, a hole of radius 2.5 through the wall along x about
/// (y, z) = (6, 3.25), its lowest point 0.75 above the floor, and the wall's foot rounded 1.5. Its
/// mirror, `fillets/rides-a-rod-root` where `mirror`, is a block (0, 0, 0) to (12, 12, 9) with a
/// solid rod of the hole's size from x = 9 to 17, the block's bottom edge at x = 12 rounded alike,
/// riding over the rod's root: the same section taken instead of filled, so its figures check the
/// hole's. The round's volume is the square section where the ball touches the wall, and the tube
/// formula where it rides the rim.
pub(super) fn rides_a_hole_rim(r: &mut Rng, mirror: bool) -> Drawn {
    let rim = HoleRim {
        wall: 12.0,
        r: 1.5,
        hole: 2.5,
        tall: 2.5,
        mid: 6.0,
        high: 3.25,
    };
    let len = 12.0;
    let swept = rim.swept_volume(len);
    let hole = rod([9.0, 6.0, 3.25], [17.0, 6.0, 3.25], 2.5);
    // The faces: the block's 720 with the rod's side past the face and its end, or the plate and
    // wall's 1134 less the hole's mouths and with its side; less the strips the round takes from
    // the floor and the wall and the section it takes (fills) at each end, with its own area.
    let ends = 2.0 * rim.r * rim.r * (1.0 - FRAC_PI_4);
    let round = rim.round_area(len) - rim.faces_taken(len);
    let (base, volume, area) = if mirror {
        let block = axis_box([0.0; 3], [12.0, 12.0, 9.0]);
        let v = 1296.0 + 31.25 * PI - swept;
        let a = 720.0 + 25.0 * PI + round - ends;
        (Shape::bool(Op::Union, block, hole), v, a)
    } else {
        let plate = axis_box([0.0, 0.0, -4.0], [24.0, 12.0, 0.0]);
        let wall = axis_box([12.0, 0.0, 0.0], [15.0, 12.0, 9.0]);
        let v = 1476.0 - 18.75 * PI + swept;
        let a = 1134.0 - 12.5 * PI + 15.0 * PI + round + ends;
        (
            Shape::bool(Op::Difference, Shape::bool(Op::Union, plate, wall), hole),
            v,
            a,
        )
    };
    let truth = rim.truth(base.clone(), len, !mirror);
    // A point of the foot edge clear of the hole.
    let y = if r.next_u64().is_multiple_of(2) {
        r.range(0.5, 3.5)
    } else {
        r.range(8.5, 11.5)
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[12.0, y, 0.0]],
            rim.r,
            vec![],
        ))]),
        truth: Some(truth),
        variant: Some(if mirror {
            "fillets/rides-a-rod-root"
        } else {
            "fillets/rides-a-hole-rim"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The volume after a round of radius `r` along the stepped boss's convex or concave edges:
/// `4500 ∓ 20·r²(1 − π/4)`, each round taking or filling its square section along its whole edge.
pub(super) fn turning_edge_volume(r: f64, convex: bool) -> f64 {
    let a = r * r * (1.0 - FRAC_PI_4);
    if convex {
        4500.0 - 20.0 * a
    } else {
        4500.0 + 20.0 * a
    }
}

/// The area after the same rounds: the block and boss's 1900, and along the 20 of edge the
/// round's quarter turn `πr/2` for the two strips `r` wide it takes. Each round ends in planes
/// square to its edge. A convex round takes its spandrel `r²(1 − π/4)` from the face at its far
/// end and, cut at the saddle by the plane of the face there, leaves the same spandrel as a new
/// face, the solid beyond it: the ends cancel. A concave round's fill ends on nothing at all six
/// of its ends, each a new face.
pub(super) fn turning_edge_area(r: f64, convex: bool) -> f64 {
    let ends = if convex {
        0.0
    } else {
        6.0 * r * r * (1.0 - FRAC_PI_4)
    };
    1900.0 + 20.0 * r * (FRAC_PI_2 - 2.0) + ends
}

/// A block [−10, 10]² × [0, 10] with a boss [5, 15] × [−5, 5] × [10, 15] on top overhanging its +x
/// side, so the lines y = ±5, z = 10 and x = 10, z = 10 each turn from concave to convex at the
/// saddles (10, ±5, 10). The convex edges (y = ±5 over the overhang, x = 10 beyond the boss; four of
/// 5) or the concave ones (y = ±5 over the block and x = 10 under the overhang; 20 in all) are
/// rounded `r` in one call. Where an edge line's convexity flips the tangent chain stops, so each
/// round ends there as at a vertex with one named edge: it runs on and is cut by the plane of the
/// face at its end. The two rounds that end at a saddle lie on opposite sides of z = 10 and do not
/// meet, so each takes or fills its square section along its whole edge. The convex and the concave
/// are taken in turn.
pub(super) fn edge_turning_convex_to_concave(r: &mut Rng) -> Drawn {
    let worked = r.next_u64().is_multiple_of(2);
    let rad = if worked { 1.0 } else { r.range(0.5, 2.0) };
    let convex = r.turn(2) == 0;
    let block = axis_box([-10.0, -10.0, 0.0], [10.0, 10.0, 10.0]);
    let boss = axis_box([5.0, -5.0, 10.0], [15.0, 5.0, 15.0]);
    let base = Shape::bool(Op::Union, block, boss);
    let mut along = |lo: f64, hi: f64| r.range(lo + 0.2 * (hi - lo), hi - 0.2 * (hi - lo));
    // The region between a round's ball and its edge: the square of side `rad` at the edge less
    // the ball's cylinder, `lo`..`hi` along the edge's axis `k`.
    let piece = |k: usize, lo: f64, hi: f64, corner: [f64; 2], out: [f64; 2]| -> Shape {
        let (i, j) = if k == 0 { (1, 2) } else { (0, 2) };
        let c = [corner[0] - out[0] * rad, corner[1] - out[1] * rad];
        let (mut a, mut b, mut p, mut q) = ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]);
        a[k] = lo;
        b[k] = hi;
        p[k] = lo - 1.0;
        q[k] = hi + 1.0;
        a[i] = c[0].min(corner[0]);
        b[i] = c[0].max(corner[0]);
        a[j] = c[1].min(corner[1]);
        b[j] = c[1].max(corner[1]);
        p[i] = c[0];
        q[i] = c[0];
        p[j] = c[1];
        q[j] = c[1];
        Shape::bool(Op::Difference, axis_box(a, b), rod(p, q, rad))
    };
    let (mut points, mut want) = (Vec::new(), base.clone());
    for s in [1.0f64, -1.0] {
        let y = 5.0 * s;
        let (along_x, along_y) = if convex {
            // The boss's side and underside over the overhang; the block's top and side beyond
            // the boss.
            (
                piece(0, 10.0, 15.0, [y, 10.0], [s, -1.0]),
                piece(
                    1,
                    y.min(10.0 * s),
                    y.max(10.0 * s),
                    [10.0, 10.0],
                    [1.0, 1.0],
                ),
            )
        } else {
            // The boss's side over the block, filled out to y = ±(5 + r); under the overhang, the
            // block's side, one edge for both signs.
            (
                piece(0, 5.0, 10.0, [y, 10.0], [-s, -1.0]),
                piece(1, -5.0, 5.0, [10.0, 10.0], [-1.0, 1.0]),
            )
        };
        let op = if convex { Op::Difference } else { Op::Union };
        want = Shape::bool(op, want, along_x);
        if convex || s > 0.0 {
            want = Shape::bool(op, want, along_y);
        }
        if convex {
            points.push([along(10.0, 15.0), y, 10.0]);
            points.push([10.0, s * along(5.0, 10.0), 10.0]);
        } else {
            points.push([along(5.0, 10.0), y, 10.0]);
        }
    }
    if !convex {
        points.push([10.0, along(-5.0, 5.0), 10.0]);
    }
    let exact = Exact {
        result_volume: Some(turning_edge_volume(rad, convex)),
        result_area: Some(turning_edge_area(rad, convex)),
        chain: Some(vec![Step::Act(blend(Act::Fillet, points, rad, vec![]))]),
        variant: Some("fillets/edge-turning-convex-to-concave-on-one-line"),
        ..Default::default()
    };
    (base, want, exact)
}

/// A block `2R` wide and `h` tall grooved along its top by a cylinder of radius `R` about the top's
/// centre line, in profile: each side wall meets the groove tangentially at its top, an edge at
/// 0°. Counter-clockwise; the left wall's top is the corner after segment 2.
pub(super) fn grooved_block(big: f64, h: f64) -> Vec<Seg> {
    vec![
        Seg::Line {
            a: [0.0, 0.0],
            b: [2.0 * big, 0.0],
        },
        Seg::Line {
            a: [2.0 * big, 0.0],
            b: [2.0 * big, h],
        },
        Seg::Arc {
            center: [big, h],
            radius: big,
            start: 0.0,
            sweep: -PI,
        },
        Seg::Line {
            a: [0.0, h],
            b: [0.0, 0.0],
        },
    ]
}

/// A wedge `len` long whose two faces meet at `angle` at the origin, in profile; the apex is the
/// corner after segment 2.
pub(super) fn thin_wedge(angle: f64, len: f64) -> Vec<Seg> {
    let w = len * (angle / 2.0).ptan();
    plane::sharp(&[[0.0, 0.0], [len, -w], [len, w]])
}

/// An edge whose faces meet at 0°: a side wall tangent to a groove along its top, and the planar
/// limit, two planes at 0.1° to 1°. Rounded or chamfered; the ball still fits by the contract's
/// definition, touching the wall far down it and the groove. The result is the prism on the
/// profile the round or chord leaves. The groove and the planes are taken in turn.
pub(super) fn knife_edge_at_zero_degrees(r: &mut Rng, fillet: bool) -> FeatureDraw {
    let grooved = r.turn(2) == 0;
    loop {
        let (lp, corner, size) = if grooved {
            let big = r.range(6.0, 12.0);
            let h = big + r.range(3.0, 6.0);
            let size = big * r.range(0.03, 0.15);
            (grooved_block(big, h), [0.0, h], size)
        } else {
            let angle = r.range(0.1, 1.0).to_radians();
            let len = r.range(40.0, 80.0);
            let size = 0.6 * len * (angle / 2.0).ptan() * r.range(0.3, 1.0);
            (thin_wedge(angle, len), [0.0, 0.0], size)
        };
        let at = plane::ending_at(&lp, corner);
        let done = if fillet {
            plane::round(&lp, at, size)
        } else {
            plane::chamfer(&lp, at, size, size)
        };
        let Some(done) = done else {
            continue;
        };
        let depth = r.range(5.0, 15.0);
        let prism = |lp: Vec<Seg>| Primitive::Extrude {
            frame: Frame::at([0.0; 3]),
            profile: Profile { loops: vec![lp] },
            height: depth,
        };
        let act = if fillet { Act::Fillet } else { Act::Chamfer };
        let edge = [corner[0], corner[1], depth * r.range(0.2, 0.8)];
        let exact = Exact {
            variant: Some(if fillet {
                "fillets/knife-edge-at-zero-degrees"
            } else {
                "chamfers/knife-edge-at-zero-degrees"
            }),
            ..Default::default()
        };
        return (
            prism(lp),
            blend(act, vec![edge], size, vec![]),
            prism(done).into(),
            exact,
        );
    }
}

/// The top loop of a prism 20 × 20 × 10 whose corners at x = 0 are rounded 6 and at x = 20 only
/// 0.5, rounded `r` in one call (`r` between 1 and 2, so the 0.5 corners are tighter than the ball).
/// By the contract the ball's centre path, the outline inset by `r` at height `10 − r`, has its
/// self-crossing trimmed at each tight corner and turns there sharply; within a ball of radius
/// `r(1 + 1/sin(α/2))` about each turn (α = 90°) the result is open between the solid and what the
/// pivoting ball leaves, and is that elsewhere.
pub(super) struct TightLoop {
    pub r: f64,
}

impl TightLoop {
    const WIDE: f64 = 6.0;
    pub(super) const TIGHT: f64 = 0.5;

    pub(super) fn outline(&self) -> Vec<Seg> {
        rounded(
            &[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
            &[Self::WIDE, Self::TIGHT, Self::TIGHT, Self::WIDE],
        )
    }

    /// Each tight corner in its own frame: its upright round and the loop's ball.
    fn turn(&self) -> super::tight::SquareTurn {
        super::tight::SquareTurn {
            r: self.r,
            rho: Self::TIGHT,
        }
    }

    /// The radius of each ball about a turn within which the result is open.
    pub(super) fn reach(&self) -> f64 {
        self.turn().reach()
    }

    /// The centres of the balls about the two turns, where the open zone is.
    pub(super) fn turns(&self) -> [Vec3; 2] {
        let r = self.r;
        [[20.0 - r, r, 10.0 - r], [20.0 - r, 20.0 - r, 10.0 - r]]
    }

    /// The volume of what the pivoting ball leaves: the prism to `10 − r`, and above it the core
    /// region Q (the outline inset by r, its tight corners sharp) swelled by r and halved, by
    /// Steiner's formula `r·A_Q + (π r²/4)·L_Q + 2π r³/3` (Rossignac and Requicha, 1986, offsetting
    /// operations in solid modelling).
    pub(super) fn least(&self) -> f64 {
        let r = self.r;
        let k = 1.0 - FRAC_PI_4;
        let w = Self::WIDE - r;
        let side = 20.0 - 2.0 * r;
        let outline = 400.0 - (2.0 * Self::WIDE * Self::WIDE + 2.0 * Self::TIGHT * Self::TIGHT) * k;
        let aq = side * side - 2.0 * w * w * k;
        let lq = 4.0 * side - 2.0 * w * (2.0 - FRAC_PI_2);
        (10.0 - r) * outline + r * aq + FRAC_PI_4 * r * r * lq + 2.0 * PI * r.powi(3) / 3.0
    }

    /// The most any acceptable result holds: the pivoting result, with the solid in its place
    /// inside each ball about a turn, which adds what the solid holds there and the pivoting result
    /// does not.
    pub(super) fn most(&self) -> f64 {
        self.least() + 2.0 * self.turn().taken()
    }

    /// The pivoting result outside the two balls, where it is the answer: the most, less the
    /// solid's share of each ball.
    pub(super) fn outside(&self) -> f64 {
        self.most() - 2.0 * self.turn().held()
    }

    /// The pivoting result as a boolean of primitives: the prism to `10 − r`, Q's prism above it to
    /// 10, a rod along each of Q's straight sides, a ring round each of its wide corners and a ball
    /// at each tight one.
    pub(super) fn pivot(&self) -> Shape {
        let r = self.r;
        let z = 10.0 - r;
        let (lo, hi) = (r, 20.0 - r);
        let w = Self::WIDE - r;
        let mut s: Shape = Primitive::Extrude {
            frame: Frame::at([0.0; 3]),
            profile: Profile {
                loops: vec![self.outline()],
            },
            height: z,
        }
        .into();
        let q = rounded(&[[lo, lo], [hi, lo], [hi, hi], [lo, hi]], &[w, 0.0, 0.0, w]);
        let mut add = |p: Shape| s = Shape::bool(Op::Union, s.clone(), p);
        add(Primitive::Extrude {
            frame: Frame::at([0.0, 0.0, z]),
            profile: Profile { loops: vec![q] },
            height: r,
        }
        .into());
        let wide = Self::WIDE;
        for (a, b) in [
            ([wide, lo], [hi, lo]),
            ([hi, lo], [hi, hi]),
            ([hi, hi], [wide, hi]),
            ([lo, 20.0 - wide], [lo, wide]),
        ] {
            add(rod([a[0], a[1], z], [b[0], b[1], z], r).into());
        }
        for y in [lo, hi] {
            add(Primitive::Sphere {
                frame: Frame::at([hi, y, z]),
                radius: r,
            }
            .into());
        }
        for y in [wide, 20.0 - wide] {
            add(Primitive::Torus {
                frame: Frame::at([wide, y, z]),
                major: w,
                minor: r,
            }
            .into());
        }
        s
    }
}

/// `fillets/pocket-floor-loop`'s convex twin: a prism's top loop with corners both wider and
/// tighter than the ball, rounded in one call. The runs and the wide corners' rings are exact; each
/// tight corner is open within a ball about the path's turn, between the solid and what the
/// pivoting ball leaves (sound). The open zone is those two balls.
pub(super) fn top_loop_with_tight_corners(r: &mut Rng) -> FeatureDraw {
    let rad = if r.next_u64().is_multiple_of(2) {
        1.5
    } else {
        r.range(1.0, 2.0)
    };
    let tl = TightLoop { r: rad };
    let base = Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![tl.outline()],
        },
        height: 10.0,
    };
    let pivot = tl.pivot();
    let z = 10.0 - rad;
    let [p, q] = tl.turns();
    let balls = Shape::bool(Op::Union, sphere(p, tl.reach()), sphere(q, tl.reach()));
    let outer = Shape::bool(
        Op::Union,
        pivot.clone(),
        Shape::bool(Op::Intersection, base.clone(), balls.clone()),
    );
    let x = r.range(7.0, 12.0);
    // Where the round meets the top and the front wall, square to the run.
    let contacts = vec![
        ([x, rad, 10.0], [0.0, 0.0, 1.0]),
        ([x, 0.0, z], [0.0, -1.0, 0.0]),
    ];
    let away = vec![[x, 0.05 * rad, 10.0 - 0.05 * rad]];
    // Down the diagonal of the tight corner at (20, 0, 10): every acceptable result joins what it
    // meets there with no crease.
    let (s3, s2, s6) = (3f64.sqrt(), 2f64.sqrt(), 6f64.sqrt());
    let scan = Scan {
        from: [21.0, -1.0, 11.0],
        along: [-1.0 / s3, 1.0 / s3, -1.0 / s3],
        across: [[1.0 / s2, 1.0 / s2, 0.0], [1.0 / s6, -1.0 / s6, -2.0 / s6]],
        half: rad,
        size: TightLoop::TIGHT,
        curvature: false,
        same: Vec::new(),
    };
    let exact = Exact {
        variant: Some("fillets/pocket-floor-loop"),
        sound: Some(Sound {
            zone: Some(balls),
            outside: tl.outside(),
            least: tl.least(),
            most: tl.most(),
            betti: [1, 0, 0],
            contacts,
            away,
            limits: Some(Limits::Between {
                inner: Box::new(pivot),
                outer: Box::new(outer),
            }),
            scans: vec![scan],
            ..Default::default()
        }),
        ..Default::default()
    };
    (
        base.clone(),
        blend(Act::Fillet, vec![[x, 0.0, 10.0]], rad, vec![]),
        base.into(),
        exact,
    )
}
