//! Edits whose faces close, open or merge: a convex prism grown by Steiner's formula, a box shelled
//! open at two faces and a plate round a bore, bores and walls sharing an edge thickened, faces
//! deleted so that the surfaces round them close over a whole turn, faces moved in until one
//! closes, and faces moved until two holes merge or a round is carried up.

use super::cuts::frame_box;
use super::*;

fn pick(r: &mut Rng, n: usize) -> usize {
    (r.next_u64() % n as u64) as usize
}

fn any_origin(r: &mut Rng) -> Vec3 {
    [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)]
}

/// The point at `l` in the frame's coordinates.
fn at(f: &Frame, l: Vec3) -> Vec3 {
    at_frame(f, l)
}

/// The frame `l`, given in `f`'s coordinates, in the world.
fn within(f: &Frame, l: Frame) -> Frame {
    Frame {
        origin: at(f, l.origin),
        x: framed(f, l.x).1,
        y: framed(f, l.y).1,
        z: framed(f, l.z).1,
    }
}

fn shifted(f: &Frame, l: Vec3) -> Frame {
    Frame {
        origin: at(f, l),
        ..*f
    }
}

fn act(act: Act, points: Vec<Vec3>, size: f64) -> Feature {
    Feature {
        act,
        points,
        size,
        pull: None,
        radii: Vec::new(),
        matrix: None,
    }
}

fn line(a: [f64; 2], b: [f64; 2]) -> Seg {
    Seg::Line { a, b }
}

fn prism(frame: Frame, lp: Vec<Seg>, height: f64) -> Primitive {
    Primitive::Extrude {
        frame,
        profile: Profile { loops: vec![lp] },
        height,
    }
}

/// The arc of the ellipse `(a cos t, b sin t)` from `t0` to `t1`, less than a half turn apart: the
/// affine image of a circular arc, a rational quadratic whose middle control point is where the
/// end tangents meet and whose weight is the cosine of half the turn (L. Piegl and W. Tiller,
/// *The NURBS Book*, 2nd ed., 1997, §7.3).
pub(super) fn ellipse_arc(a: f64, b: f64, t0: f64, t1: f64) -> Seg {
    let (m, h) = (0.5 * (t0 + t1), 0.5 * (t1 - t0));
    let (sm, cm) = m.psin_cos();
    let ch = h.pcos();
    let p = |t: f64| {
        let (s, c) = t.psin_cos();
        [a * c, b * s]
    };
    Seg::Conic {
        a: p(t0),
        apex: [a * cm / ch, b * sm / ch],
        b: p(t1),
        w: ch,
    }
}

/// A convex prism grown by d: the prism on (0, 0), (5, 0), (1, 3), 2.5 tall, by 0.1, 1 and 4.
/// Steiner's formula gives the volume `V + S·d + M·d² + 4πd³/3` and the area `S + 2M·d + 4πd²`,
/// with `M = ½ΣLθ` over the edges, θ the turn of the normal across each: `πh + πP/2` for a prism
/// of perimeter P. The grown solid is the prism grown sideways, the prism grown up and down,
/// rods along its top and bottom edges and balls at its corners. The three distances are taken in
/// turn.
pub(super) fn offset_polyhedron(r: &mut Rng) -> FeatureDraw {
    let pts = [[0.0, 0.0], [5.0, 0.0], [1.0, 3.0]];
    let h = 2.5;
    let d = [0.1, 1.0, 4.0][r.turn(3)];
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let n = pts.len();
    let lp: Vec<Seg> = (0..n).map(|i| line(pts[i], pts[(i + 1) % n])).collect();
    let base = prism(f, lp, h);
    // The sides moved out by d, and the corners rounded by d about the prism's own corners.
    let normal = |i: usize| {
        let (p, q) = (pts[i], pts[(i + 1) % n]);
        let l = (q[0] - p[0]).phypot(q[1] - p[1]);
        [(q[1] - p[1]) / l, -(q[0] - p[0]) / l]
    };
    let angle = |m: [f64; 2]| m[1].patan2(m[0]);
    let mut grown = Vec::new();
    for i in 0..n {
        let (m0, m1) = (normal((i + n - 1) % n), normal(i));
        let (p, q) = (pts[i], pts[(i + 1) % n]);
        grown.push(Seg::Arc {
            center: p,
            radius: d,
            start: angle(m0),
            sweep: (angle(m1) - angle(m0)).rem_euclid(TAU),
        });
        grown.push(line(
            [p[0] + d * m1[0], p[1] + d * m1[1]],
            [q[0] + d * m1[0], q[1] + d * m1[1]],
        ));
    }
    let mut want: Shape = prism(f, grown, h).into();
    let lp: Vec<Seg> = (0..n).map(|i| line(pts[i], pts[(i + 1) % n])).collect();
    want = Shape::bool(
        Op::Union,
        want,
        prism(shifted(&f, [0.0, 0.0, -d]), lp, h + 2.0 * d),
    );
    for z in [0.0, h] {
        for i in 0..n {
            let (p, q) = (pts[i], pts[(i + 1) % n]);
            want = Shape::bool(
                Op::Union,
                want,
                rod(at(&f, [p[0], p[1], z]), at(&f, [q[0], q[1], z]), d),
            );
            want = Shape::bool(Op::Union, want, sphere(at(&f, [p[0], p[1], z]), d));
        }
    }
    let area: f64 = 7.5;
    let perimeter: f64 = (0..n)
        .map(|i| {
            let (p, q) = (pts[i], pts[(i + 1) % n]);
            (q[0] - p[0]).phypot(q[1] - p[1])
        })
        .sum();
    let (v, s) = (area * h, 2.0 * area + perimeter * h);
    let m = PI * h + PI * perimeter / 2.0;
    let exact = Exact {
        result_volume: Some(v + s * d + m * d * d + 4.0 * PI * d.ppowi(3) / 3.0),
        result_area: Some(s + 2.0 * m * d + 4.0 * PI * d * d),
        variant: Some("modify/offset-convex-polyhedron"),
        ..Default::default()
    };
    (base, act(Act::Offset, vec![], d), want, exact)
}

/// Shells open at two faces: a box 10 × 8 × 6 shelled 1 open at its top and bottom, a tube
/// `480 − 8·6·6`; the same open at its top and one side, which share an edge, `480 − 9·6·5`; and a
/// plate 10 × 4 × 2 with a bore of radius 1 through it, shelled 0.4 open at its top, whose cavity
/// keeps a wall 0.4 thick round the bore: `80 − 2π − (9.2·3.2·1.6 − π·1.4²·1.6)`. The three are
/// taken in turn.
pub(super) fn shell_two_faces(r: &mut Rng) -> FeatureDraw {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let variant = Some("modify/shell-open-at-two-faces");
    match r.turn(3) {
        k @ (0 | 1) => {
            let (a, b, c, t) = (10.0, 8.0, 6.0, 1.0);
            let base = frame_box(&f, [0.0; 3], [a, b, c]);
            let top = at(&f, [3.0, 4.0, c]);
            let (points, inner, volume, area) = if k == 0 {
                let inner = frame_box(&f, [t, t, -1.0], [a - t, b - t, c + 1.0]);
                let (ia, ib) = (a - 2.0 * t, b - 2.0 * t);
                // The four outer sides, the four inner ones, and the two rims.
                let area = 2.0 * (a + b) * c + 2.0 * (ia + ib) * c + 2.0 * (a * b - ia * ib);
                (
                    vec![top, at(&f, [3.0, 4.0, 0.0])],
                    inner,
                    a * b * c - ia * ib * c,
                    area,
                )
            } else {
                let inner = frame_box(&f, [t, t, t], [a + 1.0, b - t, c + 1.0]);
                let (ia, ib, ic) = (a - t, b - 2.0 * t, c - t);
                // The outer faces less the two open ones, their rims, and the cavity's floor,
                // its two long walls and its end wall.
                let outer = 2.0 * (a * b + b * c + c * a) - a * b - b * c;
                let rims = (a * b - ia * ib) + (b * c - ib * ic);
                let area = outer + rims + ia * ib + 2.0 * ia * ic + ib * ic;
                (
                    vec![top, at(&f, [a, 4.0, 3.0])],
                    inner,
                    a * b * c - ia * ib * ic,
                    area,
                )
            };
            let want = Shape::bool(Op::Difference, base.clone(), inner);
            let exact = Exact {
                result_volume: Some(volume),
                result_area: Some(area),
                variant,
                ..Default::default()
            };
            (base, act(Act::Shell, points, t), want, exact)
        }
        _ => {
            let (a, b, c, t, rb) = (10.0, 4.0, 2.0, 0.4, 1.0);
            let centre = [a / 2.0, b / 2.0];
            let mut lp = vec![
                line([0.0, 0.0], [a, 0.0]),
                line([a, 0.0], [a, b]),
                line([a, b], [0.0, b]),
                line([0.0, b], [0.0, 0.0]),
            ];
            let profile = Profile {
                loops: vec![std::mem::take(&mut lp), circle(centre, rb, false)],
            };
            let base = Primitive::Extrude {
                frame: f,
                profile,
                height: c,
            };
            let cavity = Shape::bool(
                Op::Difference,
                frame_box(&f, [t, t, t], [a - t, b - t, c + 1.0]),
                Primitive::Cylinder {
                    frame: shifted(&f, [centre[0], centre[1], -1.0]),
                    radius: rb + t,
                    height: c + 2.0,
                },
            );
            let want = Shape::bool(Op::Difference, base.clone(), cavity);
            let (ia, ib, ic, rw) = (a - 2.0 * t, b - 2.0 * t, c - t, rb + t);
            let floor = ia * ib - PI * rw * rw;
            let face = a * b - PI * rb * rb;
            // The plate's bottom and sides and its bore; the top's rim, the cavity's floor, its
            // walls, and the wall round the bore.
            let area = face
                + 2.0 * (a + b) * c
                + TAU * rb * c
                + (face - floor)
                + floor
                + 2.0 * (ia + ib) * ic
                + TAU * rw * ic;
            let exact = Exact {
                result_volume: Some(a * b * c - PI * rb * rb * c - floor * ic),
                result_area: Some(area),
                variant,
                ..Default::default()
            };
            let points = vec![at(&f, [1.0, 1.0, c])];
            (base, act(Act::Shell, points, t), want, exact)
        }
    }
}

/// `thicken` gives the slab its faces sweep, and only that: the bore of radius 3 through a block
/// 20 × 20 × 10 thickened by +1 (toward its axis) and −1, tubes of radii 2–3 and 3–4; a 10 × 4 × 2
/// plate's bore of radius 1 by +0.4 and −0.5, and its top, which the bore pierces, by +1; and the
/// two walls of an L prism that meet at its concave edge thickened together by ±1, whose slabs
/// join with no notch and no overlap: 50 outward, 60 inward. The four are taken in turn, each both
/// ways where it has two.
pub(super) fn thicken_bores(r: &mut Rng) -> FeatureDraw {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let variant = Some("modify/thicken-bores-and-faces-sharing-an-edge");
    let holed = |a: f64, b: f64, c: f64, rb: f64| Primitive::Extrude {
        frame: f,
        profile: Profile {
            loops: vec![
                vec![
                    line([0.0, 0.0], [a, 0.0]),
                    line([a, 0.0], [a, b]),
                    line([a, b], [0.0, b]),
                    line([0.0, b], [0.0, 0.0]),
                ],
                circle([a / 2.0, b / 2.0], rb, false),
            ],
        },
        height: c,
    };
    let tube = |cx: f64, cy: f64, r0: f64, r1: f64, h: f64| {
        let want = Shape::bool(
            Op::Difference,
            Primitive::Cylinder {
                frame: shifted(&f, [cx, cy, 0.0]),
                radius: r1,
                height: h,
            },
            Primitive::Cylinder {
                frame: shifted(&f, [cx, cy, -1.0]),
                radius: r0,
                height: h + 2.0,
            },
        );
        let exact = Exact {
            result_volume: Some(PI * (r1 * r1 - r0 * r0) * h),
            result_area: Some(TAU * (r0 + r1) * h + 2.0 * PI * (r1 * r1 - r0 * r0)),
            variant,
            ..Default::default()
        };
        (want, exact)
    };
    let [kind, way] = r.turns([4, 2]);
    match kind {
        0 => {
            let t = [1.0, -1.0][way];
            let base = holed(20.0, 20.0, 10.0, 3.0);
            let (r0, r1) = if t > 0.0 { (2.0, 3.0) } else { (3.0, 4.0) };
            let (want, exact) = tube(10.0, 10.0, r0, r1, 10.0);
            let p = at(&f, [13.0, 10.0, 5.0]);
            (base, act(Act::Thicken, vec![p], t), want, exact)
        }
        1 => {
            let t = [0.4, -0.5][way];
            let base = holed(10.0, 4.0, 2.0, 1.0);
            let (r0, r1) = if t > 0.0 { (0.6, 1.0) } else { (1.0, 1.5) };
            let (want, exact) = tube(5.0, 2.0, r0, r1, 2.0);
            let p = at(&f, [6.0, 2.0, 1.0]);
            (base, act(Act::Thicken, vec![p], t), want, exact)
        }
        2 => {
            let base = holed(10.0, 4.0, 2.0, 1.0);
            let slab = Shape::bool(
                Op::Difference,
                frame_box(&f, [0.0, 0.0, 2.0], [10.0, 4.0, 3.0]),
                Primitive::Cylinder {
                    frame: shifted(&f, [5.0, 2.0, 1.0]),
                    radius: 1.0,
                    height: 3.0,
                },
            );
            let face = 40.0 - PI;
            let exact = Exact {
                result_volume: Some(face),
                result_area: Some(2.0 * face + 28.0 + TAU),
                variant,
                ..Default::default()
            };
            let p = at(&f, [1.0, 1.0, 2.0]);
            (base, act(Act::Thicken, vec![p], 1.0), slab, exact)
        }
        _ => {
            let t = [1.0, -1.0][way];
            let pts = [
                [0.0, 0.0],
                [9.0, 0.0],
                [9.0, 3.0],
                [3.0, 3.0],
                [3.0, 8.0],
                [0.0, 8.0],
            ];
            let n = pts.len();
            let base = prism(
                f,
                (0..n).map(|i| line(pts[i], pts[(i + 1) % n])).collect(),
                5.0,
            );
            let joined: Vec<[f64; 2]> = if t > 0.0 {
                vec![
                    [3.0, 3.0],
                    [9.0, 3.0],
                    [9.0, 4.0],
                    [4.0, 4.0],
                    [4.0, 8.0],
                    [3.0, 8.0],
                ]
            } else {
                vec![
                    [2.0, 2.0],
                    [9.0, 2.0],
                    [9.0, 3.0],
                    [3.0, 3.0],
                    [3.0, 8.0],
                    [2.0, 8.0],
                ]
            };
            let m = joined.len();
            let want = prism(
                f,
                (0..m)
                    .map(|i| line(joined[i], joined[(i + 1) % m]))
                    .collect(),
                5.0,
            );
            // Outward the L of 6 + 4 by 1 runs 6, 1, 5, 4, 1, 5 round; inward the L of 7 + 5,
            // 7, 1, 6, 5, 1, 6.
            let (area, perimeter) = if t > 0.0 { (10.0, 22.0) } else { (12.0, 26.0) };
            let exact = Exact {
                result_volume: Some(area * 5.0),
                result_area: Some(2.0 * area + perimeter * 5.0),
                variant,
                ..Default::default()
            };
            let points = vec![at(&f, [6.0, 3.0, 2.5]), at(&f, [3.0, 5.5, 2.5])];
            (base, act(Act::Thicken, points, t), want.into(), exact)
        }
    }
}

/// Faces deleted so that the surfaces round them run on over a whole turn or past the deleted
/// face's edges, each giving back the primitive they were cut from: a ball of radius 5 cut flat at
/// z = 3, a spheroid (oblate, prolate or round) halved at its equator, a shaft of radius 5 with
/// flats at |x| = 4, an elliptic cylinder 5 × 3 cut flat at x = 4, a 4 × 3 × 2 block with a
/// nick 1 wide and 1 deep across one side, and a box 8 × 6 under the sloping top z = 1.8 − 0.2x
/// with its high top edge chamfered 0.5, restored to `6·∫₀⁸(1.8 − 0.2x) dx = 48` whatever the
/// chamfer. The six are taken in turn.
pub(super) fn delete_closing(r: &mut Rng) -> FeatureDraw {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let phi = r.range(0.0, TAU);
    let (sp, cp) = phi.psin_cos();
    let around = |rho: f64, z: f64| at(&f, [rho * cp, rho * sp, z]);
    let revolve = |lp: Vec<Seg>| Primitive::Revolve {
        frame: f,
        profile: Profile { loops: vec![lp] },
        angle: TAU,
    };
    let (base, points, want) = match r.turn(6) {
        0 => {
            let rho = (25.0f64 - 9.0).sqrt();
            let start = -FRAC_PI_2;
            let end = 3.0f64.patan2(rho);
            let base = revolve(vec![
                Seg::Arc {
                    center: [0.0, 0.0],
                    radius: 5.0,
                    start,
                    sweep: end - start,
                },
                line([rho, 3.0], [0.0, 3.0]),
                line([0.0, 3.0], [0.0, -5.0]),
            ]);
            let want = Primitive::Sphere {
                frame: f,
                radius: 5.0,
            };
            (base, vec![around(1.5, 3.0)], want)
        }
        1 => {
            let (a, c) = [(6.0, 3.0), (3.0, 6.0), (4.0, 4.0)][pick(r, 3)];
            let base = revolve(vec![
                Seg::Conic {
                    a: [0.0, -c],
                    apex: [a, -c],
                    b: [a, 0.0],
                    w: std::f64::consts::FRAC_1_SQRT_2,
                },
                line([a, 0.0], [0.0, 0.0]),
                line([0.0, 0.0], [0.0, -c]),
            ]);
            let want = super::conics::spheroid(f, a, c);
            (base, vec![around(a / 2.0, 0.0)], want)
        }
        2 => {
            let t0 = 3.0f64.patan2(4.0);
            let lp = vec![
                line([4.0, -3.0], [4.0, 3.0]),
                Seg::Arc {
                    center: [0.0, 0.0],
                    radius: 5.0,
                    start: t0,
                    sweep: PI - 2.0 * t0,
                },
                line([-4.0, 3.0], [-4.0, -3.0]),
                Seg::Arc {
                    center: [0.0, 0.0],
                    radius: 5.0,
                    start: PI + t0,
                    sweep: PI - 2.0 * t0,
                },
            ];
            let base = prism(f, lp, 20.0);
            let want = Primitive::Cylinder {
                frame: f,
                radius: 5.0,
                height: 20.0,
            };
            let points = vec![at(&f, [4.0, 1.0, 10.0]), at(&f, [-4.0, -1.0, 10.0])];
            (base, points, want)
        }
        3 => {
            let (a, b) = (5.0, 3.0);
            let t0 = 0.8f64.pacos();
            let y0 = b * t0.psin();
            let lp = vec![
                line([4.0, -y0], [4.0, y0]),
                ellipse_arc(a, b, t0, PI),
                ellipse_arc(a, b, PI, TAU - t0),
            ];
            let base = prism(f, lp, 6.0);
            let whole = (0..4)
                .map(|k| {
                    let t = FRAC_PI_2 * k as f64;
                    ellipse_arc(a, b, t, t + FRAC_PI_2)
                })
                .collect();
            let want = prism(f, whole, 6.0);
            (base, vec![at(&f, [4.0, 0.5, 3.0])], want)
        }
        4 => {
            let pts = [
                [0.0, 0.0],
                [4.0, 0.0],
                [4.0, 3.0],
                [2.5, 3.0],
                [2.5, 2.0],
                [1.5, 2.0],
                [1.5, 3.0],
                [0.0, 3.0],
            ];
            let n = pts.len();
            let base = prism(
                f,
                (0..n).map(|i| line(pts[i], pts[(i + 1) % n])).collect(),
                2.0,
            );
            let points = vec![
                at(&f, [2.5, 2.5, 1.0]),
                at(&f, [2.0, 2.0, 1.0]),
                at(&f, [1.5, 2.5, 1.0]),
            ];
            (base, points, frame_box(&f, [0.0; 3], [4.0, 3.0, 2.0]))
        }
        _ => {
            // The section across y, in x and up, extruded 6 along −y from y = 6.
            let across = within(
                &f,
                Frame {
                    origin: [0.0, 6.0, 0.0],
                    x: [1.0, 0.0, 0.0],
                    y: [0.0, 0.0, 1.0],
                    z: [0.0, -1.0, 0.0],
                },
            );
            let leg = 0.5;
            let run = leg / 1.04f64.sqrt();
            let pts = [
                [0.0, 0.0],
                [8.0, 0.0],
                [8.0, 0.2],
                [run, 1.8 - 0.2 * run],
                [0.0, 1.8 - leg],
            ];
            let n = pts.len();
            let base = prism(
                across,
                (0..n).map(|i| line(pts[i], pts[(i + 1) % n])).collect(),
                6.0,
            );
            let sharp = [[0.0, 0.0], [8.0, 0.0], [8.0, 0.2], [0.0, 1.8]];
            let want = prism(
                across,
                (0..4).map(|i| line(sharp[i], sharp[(i + 1) % 4])).collect(),
                6.0,
            );
            let mid = [0.5 * run, 0.5 * (1.8 - 0.2 * run + 1.8 - leg)];
            (base, vec![at(&f, [mid[0], 3.0, mid[1]])], want)
        }
    };
    let exact = Exact {
        variant: Some("modify/delete-faces-closing-past-their-edges"),
        ..Default::default()
    };
    (base, act(Act::DeleteFaces, points, 0.0), want.into(), exact)
}

/// A 4 × 3 × 2.5 box with one upright edge chamfered 0.6, every face moved in by t = 0.3, 0.9 and
/// 1.1, taken in turn. The chamfer's legs shrink by `(2 − √2)·t`, so its face closes at t ≈ 1.024
/// and the box is sharp again: `((a − 2t)(b − 2t) − ℓ²/2)(h − 2t)` with `ℓ = max(0.6 − (2 − √2)t,
/// 0)`.
pub(super) fn shrink_chamfered_box(r: &mut Rng) -> FeatureDraw {
    let (a, b, h, c) = (4.0, 3.0, 2.5, 0.6);
    let t = [0.3, 0.9, 1.1][r.turn(3)];
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let outline = |lo: f64, hi: [f64; 2], leg: f64| {
        let mut pts = vec![[lo, lo], [hi[0], lo]];
        if leg > 0.0 {
            pts.extend([[hi[0], hi[1] - leg], [hi[0] - leg, hi[1]]]);
        } else {
            pts.push(hi);
        }
        pts.push([lo, hi[1]]);
        let n = pts.len();
        (0..n)
            .map(|i| line(pts[i], pts[(i + 1) % n]))
            .collect::<Vec<Seg>>()
    };
    let base = prism(f, outline(0.0, [a, b], c), h);
    let leg = (c - (2.0 - 2f64.sqrt()) * t).max(0.0);
    let want = prism(
        shifted(&f, [0.0, 0.0, t]),
        outline(t, [a - t, b - t], leg),
        h - 2.0 * t,
    );
    let (ia, ib, ih) = (a - 2.0 * t, b - 2.0 * t, h - 2.0 * t);
    let section = ia * ib - leg * leg / 2.0;
    let perimeter = 2.0 * (ia + ib) - 2.0 * leg + 2f64.sqrt() * leg;
    let points = vec![
        at(&f, [a / 2.0, 0.0, h / 2.0]),
        at(&f, [a, b / 3.0, h / 2.0]),
        at(&f, [a / 3.0, b, h / 2.0]),
        at(&f, [0.0, b / 2.0, h / 2.0]),
        at(&f, [a - c / 2.0, b - c / 2.0, h / 2.0]),
        at(&f, [a / 2.0, b / 2.0, 0.0]),
        at(&f, [a / 2.0, b / 2.0, h]),
    ];
    let exact = Exact {
        result_volume: Some(section * ih),
        result_area: Some(2.0 * section + perimeter * ih),
        variant: Some("modify/shrink-convex-polyhedron-face-closes"),
        ..Default::default()
    };
    (base, act(Act::OffsetFaces, points, -t), want.into(), exact)
}

/// Faces moved until a face or a gap closes: two holes of radius 3 10 apart in a 40 × 30 × 8 plate
/// widened to radius 6, so they merge, `8·(1200 − 72(π − α) − 10√11)` with `α = acos(5/6)`; a ball
/// of radius 5 cut flat at z = 4.5 whose spherical face alone moves in by 1, so it no longer
/// reaches the flat, which goes, and a ball of radius 4 is left; a 40 × 30 × 10 block's top and
/// the round of radius 3 on one of its top edges moved 6 up, `40·30·16 − (1 − π/4)·9·40`; and
/// every face of a turned or extruded part moved, closing a round or a face, in
/// [`every_face_moved`]. The ten are taken in turn.
pub(super) fn faces_past_closing(r: &mut Rng) -> FeatureDraw {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let variant = Some("modify/offset-faces-past-a-closing");
    let k = r.turn(10);
    if k >= 3 {
        return every_face_moved(f, k - 3);
    }
    match k {
        0 => {
            let (w, d, h) = (40.0, 30.0, 8.0);
            let rect = vec![
                line([0.0, 0.0], [w, 0.0]),
                line([w, 0.0], [w, d]),
                line([w, d], [0.0, d]),
                line([0.0, d], [0.0, 0.0]),
            ];
            let base = Primitive::Extrude {
                frame: f,
                profile: Profile {
                    loops: vec![
                        rect,
                        circle([15.0, 15.0], 3.0, false),
                        circle([25.0, 15.0], 3.0, false),
                    ],
                },
                height: h,
            };
            let hole = |x: f64| Primitive::Cylinder {
                frame: shifted(&f, [x, 15.0, -1.0]),
                radius: 6.0,
                height: h + 2.0,
            };
            let want = Shape::bool(
                Op::Difference,
                Shape::bool(
                    Op::Difference,
                    frame_box(&f, [0.0; 3], [w, d, h]),
                    hole(15.0),
                ),
                hole(25.0),
            );
            let alpha = (5.0f64 / 6.0).pacos();
            let gone = 72.0 * (PI - alpha) + 10.0 * 11f64.sqrt();
            let exact = Exact {
                result_volume: Some(h * (w * d - gone)),
                result_area: Some(
                    2.0 * (w * d - gone) + 2.0 * (w + d) * h + h * 24.0 * (PI - alpha),
                ),
                variant,
                ..Default::default()
            };
            let points = vec![at(&f, [12.0, 15.0, 4.0]), at(&f, [28.0, 15.0, 4.0])];
            (base, act(Act::OffsetFaces, points, -3.0), want, exact)
        }
        1 => {
            let rho = (25.0f64 - 4.5 * 4.5).sqrt();
            let start = -FRAC_PI_2;
            let end = 4.5f64.patan2(rho);
            let base = Primitive::Revolve {
                frame: f,
                profile: Profile {
                    loops: vec![vec![
                        Seg::Arc {
                            center: [0.0, 0.0],
                            radius: 5.0,
                            start,
                            sweep: end - start,
                        },
                        line([rho, 4.5], [0.0, 4.5]),
                        line([0.0, 4.5], [0.0, -5.0]),
                    ]],
                },
                angle: TAU,
            };
            let want = Primitive::Sphere {
                frame: f,
                radius: 4.0,
            };
            let points = vec![at(&f, [5.0, 0.0, 0.0])];
            let exact = Exact {
                variant,
                ..Default::default()
            };
            (
                base,
                act(Act::OffsetFaces, points, -1.0),
                want.into(),
                exact,
            )
        }
        _ => {
            // The profile across the block, its y up the block's height, extruded along its length.
            let (len, width, h, rad) = (40.0, 30.0, 10.0, 3.0);
            let across = within(
                &f,
                Frame {
                    origin: [0.0; 3],
                    x: [0.0, 1.0, 0.0],
                    y: [0.0, 0.0, 1.0],
                    z: [1.0, 0.0, 0.0],
                },
            );
            let outline = |top: f64| Profile {
                loops: vec![rounded(
                    &[[0.0, 0.0], [width, 0.0], [width, top], [0.0, top]],
                    &[0.0, 0.0, rad, 0.0],
                )],
            };
            let base = Primitive::Extrude {
                frame: across,
                profile: outline(h),
                height: len,
            };
            let want = Primitive::Extrude {
                frame: across,
                profile: outline(h + 6.0),
                height: len,
            };
            let up = f.z;
            let mut feature = act(
                Act::MoveFaces,
                vec![
                    at(&f, [20.0, 10.0, h]),
                    at(
                        &f,
                        [
                            20.0,
                            width - rad + rad * FRAC_PI_4.pcos(),
                            h - rad + rad * FRAC_PI_4.psin(),
                        ],
                    ),
                ],
                0.0,
            );
            feature.matrix = Some([
                [1.0, 0.0, 0.0, 6.0 * up[0]],
                [0.0, 1.0, 0.0, 6.0 * up[1]],
                [0.0, 0.0, 1.0, 6.0 * up[2]],
            ]);
            let exact = Exact {
                variant,
                ..Default::default()
            };
            (base, feature, want.into(), exact)
        }
    }
}

/// Every face of a part moved by d, until a round or a face closes:
///
/// 0. A plate of radius 8, 4 thick, under a coaxial post of radius 3 standing 8 above it, a round
///    of radius 2 at the post's foot; +3: the concave round drops out, `π(11²·10 + 6²·8)`.
/// 1. and 2. A puck of radius 6, 10 thick, both rims rounded 2; −2 and −3: the rounds close and the
///    puck is sharp, `π·4²·6` and `π·3²·4`.
/// 3. A cylinder of radius 3 from z = 1 under a dome on the sphere of radius 4 about (0, 0, 9); +1:
///    the side, now of radius 4, runs on to meet the sphere of radius 5 at z = 12, a cylinder
///    under a cap 2 high, `16π·12 + π·2²·13/3 = 192π + 52π/3`.
/// 4. The ring turned from (1, 0), (6, 0), (2.25, 5), (1, 5); −1: its top, moved down to z = 4,
///    lies above where the bore and the cone now meet, at (2, 11/3), so it goes and the triangle
///    (2, 1), (4, 1), (2, 11/3) is left, `2π·(8/3)·(8/3) = 2π·64/9` by Pappus.
/// 5. A plate 9 × 7, 5 thick, its upright corners rounded 1; −1: the rounds close, `7·5·3 = 105`.
/// 6. A ball of radius 5 cut flat at z = 4.5; −1: the ball of radius 4 still reaches the flat, now
///    at z = 3.5 and of radius √3.75, `256π/3 − 23π/24`.
///
/// The draft gives the figures, not the parts; the parts here are readings that give them.
fn every_face_moved(f: Frame, k: usize) -> FeatureDraw {
    let variant = Some("modify/offset-faces-past-a-closing");
    let revolve = |lp: Vec<Seg>| Primitive::Revolve {
        frame: f,
        profile: Profile { loops: vec![lp] },
        angle: TAU,
    };
    let polyline = |pts: &[[f64; 2]]| -> Vec<Seg> {
        let n = pts.len();
        (0..n).map(|i| line(pts[i], pts[(i + 1) % n])).collect()
    };
    let on = |rho: f64, z: f64| at(&f, [rho, 0.0, z]);
    let s2 = std::f64::consts::FRAC_1_SQRT_2;
    let (base, points, d, want): (Primitive, Vec<Vec3>, f64, Primitive) = match k {
        0 => {
            let base = revolve(vec![
                line([0.0, 0.0], [8.0, 0.0]),
                line([8.0, 0.0], [8.0, 4.0]),
                line([8.0, 4.0], [5.0, 4.0]),
                Seg::Arc {
                    center: [5.0, 6.0],
                    radius: 2.0,
                    start: -FRAC_PI_2,
                    sweep: -FRAC_PI_2,
                },
                line([3.0, 6.0], [3.0, 12.0]),
                line([3.0, 12.0], [0.0, 12.0]),
                line([0.0, 12.0], [0.0, 0.0]),
            ]);
            let points = vec![
                on(4.0, 0.0),
                on(8.0, 2.0),
                on(6.5, 4.0),
                on(5.0 - 2.0 * s2, 6.0 - 2.0 * s2),
                on(3.0, 9.0),
                on(1.5, 12.0),
            ];
            let want = revolve(polyline(&[
                [0.0, -3.0],
                [11.0, -3.0],
                [11.0, 7.0],
                [6.0, 7.0],
                [6.0, 15.0],
                [0.0, 15.0],
            ]));
            (base, points, 3.0, want)
        }
        1 | 2 => {
            let d = if k == 1 { 2.0 } else { 3.0 };
            let base = revolve(vec![
                line([0.0, 0.0], [4.0, 0.0]),
                Seg::Arc {
                    center: [4.0, 2.0],
                    radius: 2.0,
                    start: -FRAC_PI_2,
                    sweep: FRAC_PI_2,
                },
                line([6.0, 2.0], [6.0, 8.0]),
                Seg::Arc {
                    center: [4.0, 8.0],
                    radius: 2.0,
                    start: 0.0,
                    sweep: FRAC_PI_2,
                },
                line([4.0, 10.0], [0.0, 10.0]),
                line([0.0, 10.0], [0.0, 0.0]),
            ]);
            let points = vec![
                on(2.0, 0.0),
                on(4.0 + 2.0 * s2, 2.0 - 2.0 * s2),
                on(6.0, 5.0),
                on(4.0 + 2.0 * s2, 8.0 + 2.0 * s2),
                on(2.0, 10.0),
            ];
            let want = Primitive::Cylinder {
                frame: shifted(&f, [0.0, 0.0, d]),
                radius: 6.0 - d,
                height: 10.0 - 2.0 * d,
            };
            (base, points, -d, want)
        }
        3 => {
            let meet = 9.0 + 7f64.sqrt();
            let from = 7f64.sqrt().patan2(3.0);
            let base = revolve(vec![
                line([0.0, 1.0], [3.0, 1.0]),
                line([3.0, 1.0], [3.0, meet]),
                Seg::Arc {
                    center: [0.0, 9.0],
                    radius: 4.0,
                    start: from,
                    sweep: FRAC_PI_2 - from,
                },
                line([0.0, 13.0], [0.0, 1.0]),
            ]);
            let mid = 0.5 * (from + FRAC_PI_2);
            let (sm, cm) = mid.psin_cos();
            let points = vec![on(1.5, 1.0), on(3.0, 5.0), on(4.0 * cm, 9.0 + 4.0 * sm)];
            let to = 3f64.patan2(4.0);
            let want = revolve(vec![
                line([0.0, 0.0], [4.0, 0.0]),
                line([4.0, 0.0], [4.0, 12.0]),
                Seg::Arc {
                    center: [0.0, 9.0],
                    radius: 5.0,
                    start: to,
                    sweep: FRAC_PI_2 - to,
                },
                line([0.0, 14.0], [0.0, 0.0]),
            ]);
            (base, points, 1.0, want)
        }
        4 => {
            let base = revolve(polyline(&[[1.0, 0.0], [6.0, 0.0], [2.25, 5.0], [1.0, 5.0]]));
            let points = vec![on(3.0, 0.0), on(4.125, 2.5), on(1.6, 5.0), on(1.0, 2.5)];
            let want = revolve(polyline(&[[2.0, 1.0], [4.0, 1.0], [2.0, 11.0 / 3.0]]));
            (base, points, -1.0, want)
        }
        6 => {
            let cut = |radius: f64, z: f64| {
                let rho = (radius * radius - z * z).sqrt();
                let start = -FRAC_PI_2;
                revolve(vec![
                    Seg::Arc {
                        center: [0.0, 0.0],
                        radius,
                        start,
                        sweep: z.patan2(rho) - start,
                    },
                    line([rho, z], [0.0, z]),
                    line([0.0, z], [0.0, -radius]),
                ])
            };
            let points = vec![on(5.0, 0.0), on(1.0, 4.5)];
            (cut(5.0, 4.5), points, -1.0, cut(4.0, 3.5))
        }
        _ => {
            let c = [[0.0, 0.0], [9.0, 0.0], [9.0, 7.0], [0.0, 7.0]];
            let base = prism(f, rounded(&c, &[1.0; 4]), 5.0);
            let q = 1.0 - s2;
            let points = vec![
                at(&f, [4.5, 3.5, 0.0]),
                at(&f, [4.5, 3.5, 5.0]),
                at(&f, [4.5, 0.0, 2.5]),
                at(&f, [9.0, 3.5, 2.5]),
                at(&f, [4.5, 7.0, 2.5]),
                at(&f, [0.0, 3.5, 2.5]),
                at(&f, [q, q, 2.5]),
                at(&f, [9.0 - q, q, 2.5]),
                at(&f, [9.0 - q, 7.0 - q, 2.5]),
                at(&f, [q, 7.0 - q, 2.5]),
            ];
            (base, points, -1.0, frame_box(&f, [1.0; 3], [8.0, 6.0, 4.0]))
        }
    };
    let exact = Exact {
        variant,
        ..Default::default()
    };
    (base, act(Act::OffsetFaces, points, d), want.into(), exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each drawn thickening states the volume and area of the solid it must give, as that
    /// solid's own measure finds them from its outline: the L's slabs outward have perimeter 22,
    /// inward 26.
    #[test]
    fn thicken_states_the_figures_of_the_solid_it_must_give() {
        let mut r = Rng::new(3);
        let mut seen = 0;
        for i in 0..64 {
            r.at_case(i);
            let (_, _, want, exact) = thicken_bores(&mut r);
            let Shape::Prim(p) = want else { continue };
            let (v, a) = (exact.result_volume.unwrap(), exact.result_area.unwrap());
            assert!((p.volume() - v).abs() < 1e-9 * v, "{} {v}", p.volume());
            assert!((p.area() - a).abs() < 1e-9 * a, "{} {a}", p.area());
            seen += 1;
        }
        assert!(seen > 8, "{seen}");
    }

    #[test]
    fn every_face_moved_gives_the_drafts_figures() {
        let f = Frame::at([0.0; 3]);
        let want = [
            PI * (121.0 * 10.0 + 36.0 * 8.0),
            PI * 16.0 * 6.0,
            PI * 9.0 * 4.0,
            192.0 * PI + 52.0 * PI / 3.0,
            TAU * 64.0 / 9.0,
            105.0,
            256.0 * PI / 3.0 - 23.0 * PI / 24.0,
        ];
        for (k, w) in want.iter().enumerate() {
            let (base, feature, b, _) = every_face_moved(f, k);
            let Shape::Prim(p) = b else { unreachable!() };
            assert!((p.volume() - w).abs() < 1e-9 * w, "{k}: {} {w}", p.volume());
            // Each point is on the base's boundary: points a hair from it on each axis fall
            // both in and out.
            let base: Shape = base.into();
            for q in &feature.points {
                let near: Vec<bool> = (0..6)
                    .map(|j| {
                        let mut p = *q;
                        p[j / 2] += if j % 2 == 0 { 1e-6 } else { -1e-6 };
                        crate::oracle::contains(&base, p)
                    })
                    .collect();
                assert!(near.contains(&true) && near.contains(&false), "{k}: {q:?}");
            }
        }
    }

    #[test]
    fn an_elliptic_arc_passes_through_the_ellipse() {
        let s = ellipse_arc(5.0, 3.0, 0.3, 2.5);
        for k in 0..=10 {
            let (p, _) = s.eval(k as f64 / 10.0);
            let e = (p[0] / 5.0).powi(2) + (p[1] / 3.0).powi(2);
            assert!((e - 1.0).abs() < 1e-14, "{e}");
        }
    }

    #[test]
    fn the_steiner_prism_has_the_area_and_perimeter_of_its_triangle() {
        let p = Profile {
            loops: vec![vec![
                line([0.0, 0.0], [5.0, 0.0]),
                line([5.0, 0.0], [1.0, 3.0]),
                line([1.0, 3.0], [0.0, 0.0]),
            ]],
        };
        assert!((p.area() - 7.5).abs() < 1e-14);
    }
}
