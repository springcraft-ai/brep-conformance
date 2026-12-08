//! Rounds and chamfers of solids with curved faces whose result is still a boolean of primitives:
//! every edge of a convex prism on a curved outline, whose result is the union of the balls inside
//! it, measured by Steiner's formula; chamfers measured by straight distance on curved faces; and
//! the round at a turned groove's mouth; and a wall's foot through a valley round.

use super::rolling::blend;
use super::*;
use crate::portable::Portable;

fn prism(lp: Vec<Seg>, z0: f64, h: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, z0]),
        profile: Profile { loops: vec![lp] },
        height: h,
    }
}

/// The ends of a segment of a counter-clockwise loop, and its outward normals there.
fn ends(s: &Seg) -> ([[f64; 2]; 2], [[f64; 2]; 2]) {
    match *s {
        Seg::Line { a, b } => {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy);
            let n = [dy / l, -dx / l];
            ([a, b], [n, n])
        }
        Seg::Arc {
            center,
            radius,
            start,
            sweep,
        } => {
            let at = |t: f64| {
                let (s, c) = t.psin_cos();
                ([center[0] + radius * c, center[1] + radius * s], [c, s])
            };
            let (p, n) = at(start);
            let (q, m) = at(start + sweep);
            ([p, q], [n, m])
        }
        _ => unreachable!("the loops here are lines and counter-clockwise arcs"),
    }
}

/// A convex counter-clockwise loop of lines and counter-clockwise arcs grown by `r`: each line
/// moved out by `r`, each arc's radius grown by `r`, and an arc of radius `r` about each corner
/// from one piece's normal to the next's.
fn grown(lp: &[Seg], r: f64) -> Vec<Seg> {
    let mut out = Vec::new();
    for (i, s) in lp.iter().enumerate() {
        let ([a, b], [na, nb]) = ends(s);
        out.push(match *s {
            Seg::Line { .. } => Seg::Line {
                a: [a[0] + r * na[0], a[1] + r * na[1]],
                b: [b[0] + r * nb[0], b[1] + r * nb[1]],
            },
            Seg::Arc {
                center,
                radius,
                start,
                sweep,
            } => Seg::Arc {
                center,
                radius: radius + r,
                start,
                sweep,
            },
            _ => unreachable!(),
        });
        let (_, [n_next, _]) = ends(&lp[(i + 1) % lp.len()]);
        let from = nb[1].patan2(nb[0]);
        let mut turn = n_next[1].patan2(n_next[0]) - from;
        while turn < 0.0 {
            turn += TAU;
        }
        if turn > 1e-12 {
            out.push(Seg::Arc {
                center: b,
                radius: r,
                start: from,
                sweep: turn,
            });
        }
    }
    out
}

/// The union of the balls of radius `r` inside the prism on `outer` from z = 0 to `len`, given
/// `inner`, the outline shrunk by `r`: the inner prism `[r, len − r]` grown by `r`. As a union of
/// primitives: the grown outline's prism over `[r, len − r]`, the inner outline's over the whole
/// length, and at each end a cylinder along each straight edge of the inner outline, a ring's
/// sector along each arc and a ball at each corner.
fn balls_inside(inner: &[Seg], r: f64, len: f64) -> Shape {
    let mut parts: Vec<Shape> = vec![
        prism(grown(inner, r), r, len - 2.0 * r).into(),
        prism(inner.to_vec(), 0.0, len).into(),
    ];
    for z in [r, len - r] {
        for s in inner {
            let ([a, b], _) = ends(s);
            parts.push(sphere([a[0], a[1], z], r).into());
            match *s {
                Seg::Line { .. } => parts.push(rod([a[0], a[1], z], [b[0], b[1], z], r).into()),
                Seg::Arc {
                    center,
                    radius,
                    start,
                    sweep,
                } => {
                    let (sn, cs) = start.psin_cos();
                    parts.push(
                        Primitive::Revolve {
                            frame: Frame {
                                origin: [center[0], center[1], z],
                                x: [cs, sn, 0.0],
                                y: [-sn, cs, 0.0],
                                z: [0.0, 0.0, 1.0],
                            },
                            profile: Profile {
                                loops: vec![vec![Seg::Arc {
                                    center: [radius, 0.0],
                                    radius: r,
                                    start: 0.0,
                                    sweep: TAU,
                                }]],
                            },
                            angle: sweep,
                        }
                        .into(),
                    );
                }
                _ => unreachable!(),
            }
        }
    }
    let mut it = parts.into_iter();
    let first = it.next().unwrap();
    it.fold(first, |a, b| Shape::bool(Op::Union, a, b))
}

/// Steiner's formula for the inner prism, of area `a` and perimeter `p` over `len − 2r`, grown by
/// `r` (L. A. Santaló, *Integral Geometry and Geometric Probability*, 1976, ch. 13): the volume
/// `aL + (2a + pL)r + (πL + πp/2)r² + 4πr³/3`, where the mean-curvature term is the outline's whole
/// turn 2π along the length and a right angle round each end; and the area, its derivative in `r`
/// with the inner prism held.
fn steiner(a: f64, p: f64, r: f64, len: f64) -> (f64, f64) {
    let l = len - 2.0 * r;
    let s = 2.0 * a + p * l;
    let m = PI * l + PI * p / 2.0;
    (
        a * l + s * r + m * r * r + 4.0 * PI * r.ppowi(3) / 3.0,
        s + 2.0 * m * r + 4.0 * PI * r * r,
    )
}

/// A half disc of radius `big` on y ≥ 0, shrunk by `r` (none for the half disc itself): the
/// chord at y = r and the arc of radius `big − r` from it.
fn half_disc(big: f64, r: f64) -> Vec<Seg> {
    let rho = big - r;
    let u = (rho * rho - r * r).sqrt();
    let a0 = r.patan2(u);
    vec![
        Seg::Line {
            a: [-u, r],
            b: [u, r],
        },
        Seg::Arc {
            center: [0.0, 0.0],
            radius: rho,
            start: a0,
            sweep: PI - 2.0 * a0,
        },
    ]
}

/// The lens where discs of radius `big − r` about (±d, 0) overlap: the arc about (−d, 0) on the
/// right and the one about (d, 0) on the left.
fn lens(big: f64, d: f64, r: f64) -> Vec<Seg> {
    let rho = big - r;
    let beta = (d / rho).pacos();
    vec![
        Seg::Arc {
            center: [-d, 0.0],
            radius: rho,
            start: -beta,
            sweep: 2.0 * beta,
        },
        Seg::Arc {
            center: [d, 0.0],
            radius: rho,
            start: PI - beta,
            sweep: 2.0 * beta,
        },
    ]
}

/// A half cylinder of radius `big` or a lens prism (discs of radius `big` about (±d, 0)), `len`
/// long up z, and a point on each of its edges.
fn curved_prism(r: &mut Rng) -> (f64, f64, f64, Vec<[f64; 3]>, bool) {
    let big = r.range(4.0, 10.0);
    let len = big * r.range(2.0, 3.0);
    let half = r.next_u64().is_multiple_of(2);
    let d = if half { 0.0 } else { big * r.range(0.2, 0.6) };
    let m = len / 2.0;
    let points = if half {
        vec![
            [big, 0.0, m],
            [-big, 0.0, m],
            [0.0, big, 0.0],
            [0.0, big, len],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, len],
        ]
    } else {
        let tip = (big * big - d * d).sqrt();
        vec![
            [0.0, tip, m],
            [0.0, -tip, m],
            [big - d, 0.0, 0.0],
            [d - big, 0.0, 0.0],
            [big - d, 0.0, len],
            [d - big, 0.0, len],
        ]
    };
    (big, len, d, points, half)
}

/// The largest round that fits: half the radius in a half cylinder, `big − d` in a lens.
fn widest(big: f64, d: f64, half: bool) -> f64 {
    if half { big / 2.0 } else { big - d }
}

/// Every edge of a half cylinder or a lens prism rounded in one call. The solid is convex, so the
/// result is the union of the balls inside it: the prism on the outline shrunk by r, from r to
/// `len − r`, grown by r, whose volume and area are Steiner's formula over the shrunk outline's
/// area and perimeter. Rounds from a tenth to 0.45 of the largest that fits.
pub(super) fn every_edge_of_a_curved_solid(r: &mut Rng) -> FeatureDraw {
    let (big, len, d, points, half) = curved_prism(r);
    let rad = widest(big, d, half) * r.range(0.1, 0.9);
    let outline = |s: f64| {
        if half {
            half_disc(big, s)
        } else {
            lens(big, d, s)
        }
    };
    let base = prism(outline(0.0), 0.0, len);
    let inner = Profile {
        loops: vec![outline(rad)],
    };
    let (volume, area) = steiner(inner.area(), inner.perimeter(), rad, len);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some("fillets/every-edge-of-a-curved-solid"),
        ..Default::default()
    };
    (
        base,
        blend(Act::Fillet, points, rad, vec![]),
        balls_inside(&outline(rad), rad, len),
        exact,
    )
}

/// The same solids with every edge rounded past the largest ball that fits, by 2·10⁻⁵ or more: no
/// ball fits, so the call must be refused.
pub(super) fn every_edge_past_the_widest(r: &mut Rng) -> FeatureDraw {
    let (big, len, d, points, half) = curved_prism(r);
    let rad = widest(big, d, half) + [2e-5, 1e-3, 0.1][(r.next_u64() % 3) as usize];
    let outline = if half {
        half_disc(big, 0.0)
    } else {
        lens(big, d, 0.0)
    };
    let base = prism(outline, 0.0, len);
    let exact = Exact {
        variant: Some("fillets/every-edge-of-a-curved-solid"),
        ..Default::default()
    };
    (
        base.clone(),
        blend(Act::Fillet, points, rad, vec![]),
        base.into(),
        exact,
    )
}

/// What a cut through the contacts `flat` back along the flat and `curve` straight from the edge
/// along the arc takes from a half disc of radius `big` at its corner (big, 0): the contact on the
/// arc, at `x = big − curve²/2big`; the triangle on the edge and the two contacts and the circle's
/// segment beyond the chord from the edge to the arc's contact, `½·big²(φ − sin φ)` with
/// `φ = 2·asin(curve/2big)`; and the cut's width, the chord between the contacts.
fn corner_cut(big: f64, flat: f64, curve: f64) -> ([f64; 2], f64, f64) {
    let x = big - curve * curve / (2.0 * big);
    let y = curve * (1.0 - (curve / (2.0 * big)).powi(2)).sqrt();
    let phi = 2.0 * (curve / (2.0 * big)).pasin();
    let section = flat * y / 2.0 + big * big * (phi - phi.psin()) / 2.0;
    let width = (x - (big - flat)).hypot(y);
    ([x, y], section, width)
}

/// A half cylinder of radius `big`, `len` long up z on y ≥ 0, one or both of its long edges
/// (90° between the flat and the curve) chamfered: `d` along each face, or `chamfer_two` with `d1`
/// along the flat and `d2` along the curve. Each distance is straight from the edge, so the
/// contact on the curve is `d` from it in a straight line, at `x = big − d²/2big`; the cut is the
/// plane through the two contacts, and the solid loses the section along its length. The draft's
/// case, R 10, 20 long, d 3, is one draw in four.
pub(super) fn half_cylinder_chamfers(r: &mut Rng) -> FeatureDraw {
    let worked = r.next_u64().is_multiple_of(4);
    let big = if worked { 10.0 } else { r.range(5.0, 12.0) };
    let len = if worked {
        20.0
    } else {
        big * r.range(1.5, 3.0)
    };
    let (act, d1, d2, both) = match r.next_u64() % 3 {
        0 if !worked => {
            let d1 = big * r.range(0.1, 0.5);
            (Act::ChamferTwo, d1, big * r.range(0.1, 0.5), false)
        }
        k => {
            let d = if worked { 3.0 } else { big * r.range(0.1, 0.6) };
            (Act::Chamfer, d, d, k == 2)
        }
    };
    let base = prism(half_disc(big, 0.0), 0.0, len);
    let ([bx, by], section, width) = corner_cut(big, d1, d2);
    let sides: &[f64] = if both { &[1.0, -1.0] } else { &[1.0] };
    let mut want: Shape = base.clone().into();
    for &s in sides {
        // The half-space past the plane through the contacts, on the edge's side.
        let a = [s * (big - d1), 0.0];
        let t = [s * bx - a[0], by - a[1]];
        let l = t[0].hypot(t[1]);
        let t = [t[0] / l, t[1] / l];
        let n = [s * t[1], -s * t[0]];
        let cut = Primitive::Box {
            frame: Frame {
                origin: [a[0] - 2.0 * big * t[0], a[1] - 2.0 * big * t[1], -1.0],
                x: [t[0], t[1], 0.0],
                y: [n[0], n[1], 0.0],
                z: [0.0, 0.0, 1.0],
            },
            size: [4.0 * big, 2.0 * big, len + 2.0],
        };
        want = Shape::bool(Op::Difference, want, cut);
    }
    let k = sides.len() as f64;
    let volume = PI * big * big * len / 2.0 - k * section * len;
    let phi = 2.0 * (d2 / (2.0 * big)).pasin();
    let area = PI * big * big + PI * big * len + 2.0 * big * len
        - k * (len * (d1 + big * phi - width) + 2.0 * section);
    let (points, radii) = match act {
        Act::ChamferTwo => (vec![[big, 0.0, len / 2.0], [0.0, 0.0, len / 2.0]], vec![d2]),
        _ if both => (vec![[big, 0.0, len / 2.0], [-big, 0.0, len / 2.0]], vec![]),
        _ => (vec![[big, 0.0, len / 2.0]], vec![]),
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some("chamfers/distances-on-curved-faces"),
        ..Default::default()
    };
    (base, blend(act, points, d1, radii), want, exact)
}

/// A ball of radius 5 bored through along z by radius 2, as one turned solid, its upper rim
/// chamfered by `chamfer_two` 2 down the bore and 1 along the ball (or the other way round), its
/// lower rim, between the same two faces, left sharp. About a turned circle the cut is the cone
/// through the two contact circles, each contact straight from the rim: down the bore at
/// `z = √21 − d`, and on the ball where the circle of 5 meets the circle of `d` about the rim,
/// `2·asin(d/10)` round from it. The result is the meridian with that corner cut by the chord.
pub(super) fn bored_ball_chamfer(r: &mut Rng) -> FeatureDraw {
    let (big, bore) = (5.0f64, 2.0f64);
    let top = (big * big - bore * bore).sqrt();
    let swap = r.next_u64().is_multiple_of(2);
    let (on_bore, on_ball) = if swap { (1.0, 2.0) } else { (2.0, 1.0) };
    let rim = top.patan2(bore);
    let b = rim - 2.0 * (on_ball / (2.0 * big)).pasin();
    let (bs, bc) = b.psin_cos();
    let low = -rim;
    let meridian = |cut: bool| -> Vec<Seg> {
        let end = if cut { b } else { rim };
        let mut lp = vec![Seg::Arc {
            center: [0.0, 0.0],
            radius: big,
            start: low,
            sweep: end - low,
        }];
        if cut {
            lp.push(Seg::Line {
                a: [big * bc, big * bs],
                b: [bore, top - on_bore],
            });
            lp.push(Seg::Line {
                a: [bore, top - on_bore],
                b: [bore, -top],
            });
        } else {
            lp.push(Seg::Line {
                a: [bore, top],
                b: [bore, -top],
            });
        }
        lp
    };
    let turned = |lp: Vec<Seg>| Primitive::Revolve {
        frame: Frame::at([0.0; 3]),
        profile: Profile { loops: vec![lp] },
        angle: TAU,
    };
    let base = turned(meridian(false));
    let want = turned(meridian(true));
    let phi = r.range(0.0, TAU);
    let (s, c) = phi.psin_cos();
    let exact = Exact {
        result_volume: Some(want.volume()),
        result_area: Some(want.area()),
        variant: Some("chamfers/distances-on-curved-faces"),
        ..Default::default()
    };
    // The rim at `phi`, and a point on the bore halfway down.
    let f = blend(
        Act::ChamferTwo,
        vec![[bore * c, bore * s, top], [-bore * c, -bore * s, 0.0]],
        on_bore,
        vec![on_ball],
    );
    (base, f, want.into(), exact)
}

/// The groove of `groove-mouth` in the meridian: a cylinder of radius 6, 12 tall, less the half
/// ellipse about (6, 6) 3 deep and 1.5 high, `(6 + 3cos t, 6 + 1.5 sin t)` for t in [π/2, 3π/2].
const GROOVE: [f64; 4] = [6.0, 6.0, 3.0, 1.5];

fn groove_point(t: f64) -> ([f64; 2], [f64; 2]) {
    let [cx, cz, a, b] = GROOVE;
    let (s, c) = t.psin_cos();
    ([cx + a * c, cz + b * s], [-a * s, b * c])
}

/// The ellipse's arc from `t0` to `t1` as one conic segment: the rational quadratic through its
/// ends with its apex where their tangents cross and weight `cos((t1 − t0)/2)`, exact for an
/// ellipse since it is an affine image of a circle (L. Piegl and W. Tiller, *The NURBS Book*,
/// 2nd ed., 1997, §7.5).
fn groove_arc(t0: f64, t1: f64) -> Seg {
    let ([a0, a1], _) = groove_point(t0);
    let ([b0, b1], _) = groove_point(t1);
    let h = (t1 - t0) / 2.0;
    let (m, _) = groove_point(t0 + h);
    let [cx, cz, ..] = GROOVE;
    // The apex lies on the ray from the centre through the middle point, 1/cos h out.
    let k = 1.0 / h.pcos();
    Seg::Conic {
        a: [a0, a1],
        apex: [cx + k * (m[0] - cx), cz + k * (m[1] - cz)],
        b: [b0, b1],
        w: h.pcos(),
    }
}

/// The lower mouth of the groove rounded `r`: the ball, in the material, `r` in from the wall and
/// `r` out from the ellipse, so its centre is `p(t) + r·ν(t)` with `6 + 3cos t + r·ν_x(t) = 6 − r`,
/// ν the ellipse's outward unit normal; found by Brent's method. The parameter of the contact on
/// the ellipse, and the centre.
fn groove_mouth_ball(r: f64) -> (f64, [f64; 2]) {
    let normal = |t: f64| {
        let (_, d) = groove_point(t);
        let l = d[0].hypot(d[1]);
        [d[1] / l, -d[0] / l]
    };
    let f = |t: f64| groove_point(t).0[0] + r * normal(t)[0] - (GROOVE[0] - r);
    let t = crate::swept::brent(f, PI, 1.5 * PI, 1e-15).expect("the mouth's ball has a contact");
    let (p, _) = groove_point(t);
    let n = normal(t);
    (t, [p[0] + r * n[0], p[1] + r * n[1]])
}

/// The groove's meridian, its lower mouth rounded `r` or left sharp, counter-clockwise.
fn groove_meridian(r: Option<f64>) -> Vec<Seg> {
    let [cx, ..] = GROOVE;
    let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
    let mut lp = vec![line([0.0, 0.0], [cx, 0.0])];
    let t_low = match r {
        Some(r) => {
            let (t, c) = groove_mouth_ball(r);
            let (p, _) = groove_point(t);
            lp.push(line([cx, 0.0], [cx, c[1]]));
            lp.push(Seg::Arc {
                center: c,
                radius: r,
                start: 0.0,
                sweep: (p[1] - c[1]).patan2(p[0] - c[0]),
            });
            t
        }
        None => {
            lp.push(line([cx, 0.0], [cx, 4.5]));
            1.5 * PI
        }
    };
    // The ellipse runs clockwise round its centre, from the lower mouth to the upper.
    lp.push(groove_arc(t_low, PI));
    lp.push(groove_arc(PI, 0.5 * PI));
    lp.extend([
        line([cx, 7.5], [cx, 12.0]),
        line([cx, 12.0], [0.0, 12.0]),
        line([0.0, 12.0], [0.0, 0.0]),
    ]);
    lp
}

/// The volume and area of the groove turned with its lower mouth rounded `r`, by the suite's own
/// integrals round the meridian: `π∮x² dz` (Green's theorem with Pappus) and `2π∫x ds`, the
/// ellipse in its own parameter and the arc in its angle.
fn groove_measures(r: f64) -> (f64, f64) {
    let [cx, cz, a, b] = GROOVE;
    let (t, c) = groove_mouth_ball(r);
    let (p, _) = groove_point(t);
    let theta = (p[1] - c[1]).patan2(p[0] - c[0]);
    use crate::swept::integrate;
    // Lines: the wall x = 6 from 0 to the round and from 7.5 to 12, the top; the axis gives none.
    let mut volume = PI * cx * cx * (c[1] + 4.5);
    let mut area = TAU * cx * (c[1] + 4.5) + PI * cx * cx * 2.0;
    // The round, counter-clockwise from 0 to θ.
    volume += PI
        * integrate(
            |s: f64| (c[0] + r * s.pcos()).powi(2) * r * s.pcos(),
            0.0,
            theta,
        );
    area += TAU * integrate(|s: f64| (c[0] + r * s.pcos()) * r, 0.0, theta);
    // The ellipse, from t down to π/2.
    let x = |s: f64| cx + a * s.pcos();
    volume -= PI * integrate(|s: f64| x(s).powi(2) * b * s.pcos(), 0.5 * PI, t);
    area += TAU
        * integrate(
            |s| {
                let (sn, cs) = s.psin_cos();
                x(s) * (a * sn).hypot(b * cs)
            },
            0.5 * PI,
            t,
        );
    let _ = cz;
    (volume, area)
}

/// A cylinder of radius 6, 12 tall, turned with a half-elliptic groove 3 deep and 3 high about
/// z = 6, its lower mouth, a circle where the groove meets the wall at 90°, rounded `r`. The solid
/// stays turned, so the round is a ring's sector: the meridian rounded by the circle `r` from the
/// wall and from the ellipse, the volume and area by the meridian's own integrals. The draft's
/// round is 0.5.
pub(super) fn groove_mouth(r: &mut Rng) -> FeatureDraw {
    let rad = if r.next_u64().is_multiple_of(3) {
        0.5
    } else {
        r.range(0.2, 1.2)
    };
    let turned = |lp: Vec<Seg>| Primitive::Revolve {
        frame: Frame::at([0.0; 3]),
        profile: Profile { loops: vec![lp] },
        angle: TAU,
    };
    let base = turned(groove_meridian(None));
    let want = turned(groove_meridian(Some(rad)));
    let (volume, area) = groove_measures(rad);
    let phi = r.range(0.0, TAU);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some("fillets/groove-mouth"),
        ..Default::default()
    };
    let edge = [GROOVE[0] * phi.pcos(), GROOVE[0] * phi.psin(), 4.5];
    (
        base,
        blend(Act::Fillet, vec![edge], rad, vec![]),
        want.into(),
        exact,
    )
}

/// The foot of `foot-through-a-valley-round`: a floor whose section in xz is flat to x = 0, then a
/// valley round of radius `rho` (or, for the ridge, a convex round) turning 30°, then a ramp 8
/// long ending square to itself, with an upright wall along y ≤ 0. Each is drawn as a profile in
/// xz extruded along y. The floor's top's points: the round's end `p1` and the ramp's end `p2`,
/// the ramp's direction `t` and the floor's upward normal along it `n`.
struct Valley {
    rho: f64,
    ridge: bool,
}

const RAMP: f64 = 8.0;

impl Valley {
    fn sign(&self) -> f64 {
        if self.ridge { -1.0 } else { 1.0 }
    }

    /// The ramp's start, its direction and its upward normal, in xz.
    fn ramp(&self) -> ([f64; 2], [f64; 2], [f64; 2]) {
        let k = self.sign();
        let (s, c) = (0.5, 0.75f64.sqrt());
        (
            [self.rho * s, k * self.rho * (1.0 - c)],
            [c, k * s],
            [-k * s, c],
        )
    }

    /// The profile in xz up to `top` (the floor's own top where `top` is `None`), from z = −10.
    fn profile(&self, top: Option<f64>) -> Vec<Seg> {
        let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
        let (p1, t, n) = self.ramp();
        let p2 = [p1[0] + RAMP * t[0], p1[1] + RAMP * t[1]];
        let low = -10.0;
        // The square end through p2, down to the bottom and up to `top`.
        let at = |z: f64| [p2[0] + (z - p2[1]) / n[1] * n[0], z];
        let mut lp = vec![line([-10.0, low], at(low))];
        match top {
            Some(h) => lp.extend([line(at(low), at(h)), line(at(h), [-10.0, h])]),
            None => {
                let k = self.sign();
                lp.extend([
                    line(at(low), p2),
                    line(p2, p1),
                    Seg::Arc {
                        center: [0.0, k * self.rho],
                        radius: self.rho,
                        start: -k * FRAC_PI_2 + k * PI / 6.0,
                        sweep: -k * PI / 6.0,
                    },
                    line([0.0, 0.0], [-10.0, 0.0]),
                ]);
            }
        }
        let first = match lp.last().unwrap() {
            Seg::Line { b, .. } => *b,
            _ => unreachable!(),
        };
        lp.push(line(first, [-10.0, low]));
        lp
    }
}

/// A floor in xz extruded along y from `y0` by `w` (toward −y where `w` is negative).
fn along_y(lp: Vec<Seg>, y0: f64, w: f64) -> Primitive {
    let (y0, w, z) = if w > 0.0 {
        (y0 + w, w, [0.0, -1.0, 0.0])
    } else {
        (y0, -w, [0.0, -1.0, 0.0])
    };
    Primitive::Extrude {
        frame: Frame {
            origin: [0.0, y0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 0.0, 1.0],
            z,
        },
        profile: Profile { loops: vec![lp] },
        height: w,
    }
}

/// The square spandrel of a round of radius `r` between the wall y = 0 and a floor through `from`
/// along unit `t` in xz, `len` long, its upward normal `n`: the box on the corner less the
/// cylinder about the ball's centre line.
fn spandrel(from: [f64; 2], t: [f64; 2], n: [f64; 2], len: f64, r: f64) -> Shape {
    let o = [from[0], 0.0, from[1]];
    let tt = [t[0], 0.0, t[1]];
    let nn = [n[0], 0.0, n[1]];
    let corner = Primitive::Box {
        frame: Frame {
            origin: o,
            x: tt,
            y: [0.0, 1.0, 0.0],
            z: nn,
        },
        size: [len, r, r],
    };
    let c = [o[0] + r * nn[0], r, o[2] + r * nn[2]];
    let ball = rod(
        [c[0] - tt[0], c[1], c[2] - tt[2]],
        [c[0] + (len + 1.0) * tt[0], c[1], c[2] + (len + 1.0) * tt[2]],
        r,
    );
    Shape::bool(Op::Difference, corner, ball)
}

/// The area after the valley's foot is rounded `r`: the floor's prism, 6 deep, and the wall's,
/// 5 deep, less the floor's profile twice where they meet at y = 0; then, along the flat and the
/// ramp, 18 long, the round's quarter turn `πr/2` for the two strips `r` wide it takes; through the
/// 30° turn about the round's axis, by Pappus, the round's quarter circle, its centre `ρ ∓ r` from
/// the axis, `(π/6)·r((ρ ∓ r)π/2 ± r)`, for the floor's strip `(π/6)ρr` and the wall's annular
/// sector `(π/12)(2ρr ∓ r²)`; and the spandrel `r²(1 − π/4)` added to each end face.
fn valley_area(floor: &Primitive, wall: &Primitive, rho: f64, r: f64, ridge: bool) -> f64 {
    let k = Valley { rho, ridge }.sign();
    let shared = floor.volume() / 6.0;
    let base = floor.area() + wall.area() - 2.0 * shared;
    let turn = PI / 6.0;
    let straight = (10.0 + RAMP) * r * (FRAC_PI_2 - 2.0);
    let round = turn * r * ((rho - k * r) * FRAC_PI_2 + k * r);
    let taken = turn * rho * r + turn / 2.0 * (2.0 * rho * r - k * r * r);
    let ends = 2.0 * r * r * (1.0 - FRAC_PI_4);
    base + straight + round - taken + ends
}

/// The foot of a wall on a floor that runs flat, through a valley round of radius `rho` (or a
/// ridge) turning 30°, and up (or down) a ramp, rounded `r`: one tangent chain. The wall is square
/// to the floor everywhere and the ends are square to the foot, so the fill is the square
/// spandrel `A = r²(1 − π/4)` along the flat and the ramp and turned about the round's axis
/// through 30°, where Pappus gives `(π/6)(ρA ∓ M)`, `M = r³(5/6 − π/4)` its moment from the floor:
/// added `A·L ∓ (π/6)·M`, L the foot's length. The ball fits the valley up to `r = ρ`, where its
/// centre's path closes to a point; drawn at 0.5ρ, ρ(1 − 10⁻⁵) and ρ, and between. The draw at ρ
/// is at the limit, judged by the closed form if it builds; the one at ρ(1 − 10⁻⁵) lies 10⁻⁵
/// from it, ten times the `10·ε` band, and must build.
pub(super) fn foot_through_a_valley_round(r: &mut Rng) -> Drawn {
    let ridge = r.next_u64().is_multiple_of(3);
    let rho = 1.0;
    let rad = match r.next_u64() % 4 {
        0 => 0.5 * rho,
        1 if !ridge => rho * (1.0 - 1e-5),
        2 if !ridge => rho,
        _ => rho * r.range(0.2, if ridge { 2.0 } else { 0.95 }),
    };
    let v = Valley { rho, ridge };
    let floor = along_y(v.profile(None), 0.0, 6.0);
    let wall = along_y(v.profile(Some(12.0)), 0.0, -5.0);
    let base = Shape::bool(Op::Union, floor.clone(), wall.clone());
    let a = rad * rad * (1.0 - FRAC_PI_4);
    let m = rad.ppowi(3) * (5.0 / 6.0 - FRAC_PI_4);
    let k = v.sign();
    let len = 10.0 + rho * PI / 6.0 + RAMP;
    let fill = a * len - k * PI / 6.0 * m;
    // The floor's and the wall's own volumes: the floor's profile over 6, and the wall's over 5.
    let volume = floor.volume() + wall.volume() + fill;
    let (p1, t, n) = v.ramp();
    // The turned piece, about the round's axis along y, from the floor point at x = 0 to p1.
    let (x_axis, z_axis, section) = if ridge {
        (
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            vec![
                Seg::Line {
                    a: [rho, 0.0],
                    b: [rho + rad, 0.0],
                },
                Seg::Arc {
                    center: [rho + rad, rad],
                    radius: rad,
                    start: -FRAC_PI_2,
                    sweep: -FRAC_PI_2,
                },
                Seg::Line {
                    a: [rho, rad],
                    b: [rho, 0.0],
                },
            ],
        )
    } else {
        (
            [0.0, 0.0, -1.0],
            [0.0, -1.0, 0.0],
            vec![
                Seg::Line {
                    a: [rho, 0.0],
                    b: [rho - rad, 0.0],
                },
                Seg::Arc {
                    center: [rho - rad, -rad],
                    radius: rad,
                    start: FRAC_PI_2,
                    sweep: -FRAC_PI_2,
                },
                Seg::Line {
                    a: [rho, -rad],
                    b: [rho, 0.0],
                },
            ],
        )
    };
    let cross = |a: Vec3, b: Vec3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let turned = Primitive::Revolve {
        frame: Frame {
            origin: [0.0, 0.0, k * rho],
            x: x_axis,
            y: cross(z_axis, x_axis),
            z: z_axis,
        },
        profile: Profile {
            loops: vec![section],
        },
        angle: PI / 6.0,
    };
    let pieces = [
        spandrel([-10.0, 0.0], [1.0, 0.0], [0.0, 1.0], 10.0, rad),
        turned.into(),
        spandrel(p1, t, n, RAMP, rad),
    ];
    let want = pieces
        .into_iter()
        .fold(base.clone(), |s, p| Shape::bool(Op::Union, s, p));
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(valley_area(&floor, &wall, rho, rad, ridge)),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[r.range(-9.0, -1.0), 0.0, 0.0]],
            rad,
            vec![],
        ))]),
        variant: Some("fillets/foot-through-a-valley-round"),
        at_limit: (!ridge && rad == rho).then_some(AtLimit::Formed),
        ..Default::default()
    };
    (base, want, exact)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `s` as it is within the box `bx`: the primitives that miss it dropped, `None` where nothing
    /// of it is left there.
    fn pruned(s: &Shape, bx: crate::oracle::Bounds) -> Option<Shape> {
        match s {
            Shape::Prim(_) => {
                crate::oracle::overlap(crate::oracle::bounds(s)?, bx).map(|_| s.clone())
            }
            Shape::Bool(op, a, b) => match (op, pruned(a, bx), pruned(b, bx)) {
                (Op::Union, Some(a), Some(b)) => Some(Shape::bool(Op::Union, a, b)),
                (Op::Union, a, b) => a.or(b),
                (Op::Difference, Some(a), Some(b)) => Some(Shape::bool(Op::Difference, a, b)),
                (Op::Difference, a, None) => a,
                (Op::Difference, None, _) => None,
                (Op::Intersection, Some(a), Some(b)) => Some(Shape::bool(Op::Intersection, a, b)),
                (Op::Intersection, ..) => None,
            },
        }
    }

    /// How much more boundary `want` has than `base`, where `want` is `base` with pieces joined to
    /// it or cut from it one after another, by the Cauchy–Crofton formula (L. A. Santaló,
    /// *Integral Geometry and Geometric Probability*, 1976, ch. 14): over all lines, `∫ n dℓ` is
    /// `2π` times the area of a surface that `n` of them cross, counting directions over the
    /// whole sphere. Each piece changes the boundary only inside its own box, grown by `margin`:
    /// a box's frame and size where the piece is a box less something, else its world box. The
    /// change is the difference in the crossings of lines through that box, each solid's found as
    /// its membership changes along the line in steps of `step`. The box is cut into cells near
    /// cubes, each counting only the crossings within it, so that few of the lines miss it; each
    /// cell takes `n` lines by a shifted Halton sequence (J. H. Halton, *Numerische Mathematik*
    /// 2, 1960), a direction and a point of the square across it that covers the cell's ball.
    pub(crate) fn crofton_change(
        base: &Shape,
        want: &Shape,
        n: u64,
        step: f64,
        margin: f64,
    ) -> f64 {
        let mut layers = Vec::new();
        let mut s = want;
        while s != base {
            let Shape::Bool(_, prev, piece) = s else {
                panic!("not the base with pieces joined or cut")
            };
            layers.push((&**prev, s, &**piece));
            s = prev;
        }
        const SHIFT: [f64; 4] = [
            0.414_213_562_373_095,
            0.732_050_807_568_877,
            0.236_067_977_499_79,
            0.645_751_311_064_59,
        ];
        let h = |i: u64, k: usize| {
            (crate::oracle::radical_inverse(i, [2, 3, 5, 7][k]) + SHIFT[k]).fract()
        };
        let cross = |a: Vec3, b: Vec3| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let dot = |a: Vec3, b: Vec3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let contains = crate::oracle::contains;
        let mut change = 0.0;
        let mut first = 0;
        for (prev, next, piece) in layers {
            let (frame, lo, size) = match piece {
                Shape::Bool(Op::Difference, a, _)
                    if matches!(&**a, Shape::Prim(Primitive::Box { .. })) =>
                {
                    let Shape::Prim(Primitive::Box { frame, size }) = &**a else {
                        unreachable!()
                    };
                    (*frame, [0.0; 3], *size)
                }
                _ => {
                    let (lo, hi) = crate::oracle::bounds(piece).unwrap();
                    (Frame::at([0.0; 3]), lo, [0, 1, 2].map(|k| hi[k] - lo[k]))
                }
            };
            let axes = [frame.x, frame.y, frame.z];
            let size = size.map(|x| x + 2.0 * margin);
            let lo = lo.map(|x| x - margin);
            let side = size.iter().copied().fold(f64::INFINITY, f64::min);
            let cuts = size.map(|x| (x / side).round().max(1.0) as usize);
            let cell = [0, 1, 2].map(|k| size[k] / cuts[k] as f64);
            let ball = cell.iter().map(|x| x * x).sum::<f64>().sqrt() / 2.0;
            for ci in 0..cuts[0] * cuts[1] * cuts[2] {
                let at = [
                    ci % cuts[0],
                    ci / cuts[0] % cuts[1],
                    ci / (cuts[0] * cuts[1]),
                ];
                // The cell's centre in the box's frame, and lines through it in the same frame.
                let mid = [0, 1, 2].map(|k| lo[k] + (at[k] as f64 + 0.5) * cell[k]);
                let to_world = |l: Vec3| {
                    [0, 1, 2]
                        .map(|k| frame.origin[k] + (0..3).map(|a| l[a] * axes[a][k]).sum::<f64>())
                };
                // Only the primitives that reach the cell's world box decide membership in it.
                let corners = (0..8).map(|c| {
                    to_world([0, 1, 2].map(|k| mid[k] + (f64::from(c >> k & 1) - 0.5) * cell[k]))
                });
                let (mut wlo, mut whi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
                for q in corners {
                    for k in 0..3 {
                        wlo[k] = wlo[k].min(q[k] - 1e-6);
                        whi[k] = whi[k].max(q[k] + 1e-6);
                    }
                }
                let empty = Shape::from(Primitive::Box {
                    frame: Frame::at([1e9; 3]),
                    size: [1.0; 3],
                });
                let (prev, next) = (
                    pruned(prev, (wlo, whi)).unwrap_or_else(|| empty.clone()),
                    pruned(next, (wlo, whi)).unwrap_or(empty),
                );
                let (prev, next) = (&prev, &next);
                let mut sum = 0i64;
                for i in 1..=n {
                    // Each cell its own run of the sequence, so their errors do not add up.
                    let i = i + (ci as u64 + first) * n;
                    let z = 2.0 * h(i, 0) - 1.0;
                    let (sn, cs) = (TAU * h(i, 1)).sin_cos();
                    let w = (1.0 - z * z).sqrt();
                    let u = [w * cs, w * sn, z];
                    let other = if u[0].abs() < 0.9 {
                        [1.0, 0.0, 0.0]
                    } else {
                        [0.0, 1.0, 0.0]
                    };
                    let e1 = cross(u, other);
                    let e1 = e1.map(|x| x / dot(e1, e1).sqrt());
                    let e2 = cross(u, e1);
                    let (a, b) = ((2.0 * h(i, 2) - 1.0) * ball, (2.0 * h(i, 3) - 1.0) * ball);
                    let p = [0, 1, 2].map(|k| mid[k] + a * e1[k] + b * e2[k]);
                    // The line's run through the cell.
                    let (mut t0, mut t1) = (-2.0 * ball, 2.0 * ball);
                    for k in 0..3 {
                        let (c0, c1) = (mid[k] - cell[k] / 2.0, mid[k] + cell[k] / 2.0);
                        if u[k] == 0.0 {
                            if p[k] < c0 || p[k] > c1 {
                                t1 = t0;
                            }
                            continue;
                        }
                        let (ta, tb) = ((c0 - p[k]) / u[k], (c1 - p[k]) / u[k]);
                        t0 = t0.max(ta.min(tb));
                        t1 = t1.min(ta.max(tb));
                    }
                    if t1 <= t0 {
                        continue;
                    }
                    let o = to_world([0, 1, 2].map(|k| p[k] + t0 * u[k]));
                    let d = to_world(u);
                    let d = [0, 1, 2].map(|k| d[k] - frame.origin[k]);
                    // Only the number of crossings counts, so each is found to a step: a pair
                    // closer than that, as where the line clips an edge, is missed. That loss
                    // falls with the step, so the count in half steps, twice over, less that in
                    // whole ones (Richardson) takes it out.
                    let steps = 2 * ((t1 - t0) / step).ceil().max(1.0) as usize;
                    let at = |j: usize| {
                        let t = (t1 - t0) * j as f64 / steps as f64;
                        let q = [0, 1, 2].map(|k| o[k] + t * d[k]);
                        (contains(next, q), contains(prev, q))
                    };
                    let (mut half, mut whole) = (at(0), at(0));
                    for j in 1..=steps {
                        let is = at(j);
                        sum += 2 * (i64::from(is.0 != half.0) - i64::from(is.1 != half.1));
                        half = is;
                        if j % 2 == 0 {
                            sum -= i64::from(is.0 != whole.0) - i64::from(is.1 != whole.1);
                            whole = is;
                        }
                    }
                }
                // Directions over the sphere, 4π, times the square, (2·ball)², over 2π.
                change += 8.0 * ball * ball * sum as f64 / n as f64;
            }
            first += (cuts[0] * cuts[1] * cuts[2]) as u64;
        }
        change
    }

    /// Steiner's formula against the union of balls it describes, by a jittered sample, and the
    /// half disc and lens outlines against their closed-form areas.
    #[test]
    fn curved_prisms_rounded_hold_steiners_volume() {
        // A half disc of 6 shrunk by 1: the chord at 1, the arc of 5.
        let hd = Profile {
            loops: vec![half_disc(6.0, 1.0)],
        };
        let a0 = (1.0f64 / 5.0).pasin();
        let seg = 25.0 * (PI - 2.0 * a0) / 2.0 - 24f64.sqrt();
        assert!((hd.area() - seg).abs() < 1e-12, "{} {seg}", hd.area());
        let lz = Profile {
            loops: vec![lens(6.0, 2.0, 1.0)],
        };
        let b = (2.0f64 / 5.0).pacos();
        let want = 2.0 * (25.0 * b - 2.0 * 21f64.sqrt());
        assert!((lz.area() - want).abs() < 1e-12);
        assert!((lz.perimeter() - 20.0 * b).abs() < 1e-12);
        let mut jitter = Rng::new(3);
        for (inner, len, rad) in [
            (half_disc(6.0, 1.5), 14.0, 1.5),
            (lens(6.0, 2.0, 1.0), 12.0, 1.0),
        ] {
            let p = Profile {
                loops: vec![inner.clone()],
            };
            let (v, _) = steiner(p.area(), p.perimeter(), rad, len);
            let s = balls_inside(&inner, rad, len);
            let (lo, hi) = crate::oracle::bounds(&s).unwrap();
            let n = 64;
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n as f64).product();
            let mut got = 0.0;
            for i in 0..n {
                for j in 0..n {
                    for k in 0..n {
                        let q = [i, j, k].map(|x| x as f64 + jitter.range(0.0, 1.0));
                        let q = [0, 1, 2].map(|a| lo[a] + q[a] * (hi[a] - lo[a]) / n as f64);
                        if crate::oracle::contains(&s, q) {
                            got += cell;
                        }
                    }
                }
            }
            assert!((got - v).abs() < 0.01 * v, "{got} {v}");
        }
    }

    /// The groove's own integrals: with no round to speak of they give the cylinder less the
    /// groove by Pappus, `432π − (27π² − 18π)`; rounded, they meet the turned primitive's measures.
    #[test]
    fn a_groove_mouths_round_meets_its_closed_forms() {
        let bare = 432.0 * PI - (27.0 * PI * PI - 18.0 * PI);
        let (v, _) = groove_measures(1e-9);
        assert!((v - bare).abs() < 1e-6, "{v} {bare}");
        let (t, c) = groove_mouth_ball(0.5);
        assert!((c[0] - 5.5).abs() < 1e-12);
        let (p, _) = groove_point(t);
        assert!(((p[0] - c[0]).hypot(p[1] - c[1]) - 0.5).abs() < 1e-12);
        let (v, a) = groove_measures(0.5);
        let want = Primitive::Revolve {
            frame: Frame::at([0.0; 3]),
            profile: Profile {
                loops: vec![groove_meridian(Some(0.5))],
            },
            angle: TAU,
        };
        assert!(
            (v - want.volume()).abs() < 1e-6 * v,
            "{v} {}",
            want.volume()
        );
        assert!((a - want.area()).abs() < 1e-6 * a, "{a} {}", want.area());
        // Less than a square corner's spandrel round the wall's circle takes, since the ellipse
        // turns away from the ball.
        let square = TAU * 6.0 * 0.25 * (1.0 - FRAC_PI_4);
        assert!(v > bare - square && v < bare - 0.5 * square, "{v} {bare}");
    }

    /// The draft's half cylinder, R 10 and d 3: the contact on the curve at x = 10 − 0.45, and
    /// the section `½d²√(1 − d²/4R²) + ½R²(φ − sin φ)`, against the cut by a jittered sample.
    #[test]
    fn a_half_cylinders_chamfer_keeps_the_straight_distance() {
        let ([x, y], section, _) = corner_cut(10.0, 3.0, 3.0);
        assert!((x - 9.55).abs() < 1e-12 && ((10.0 - x).hypot(y) - 3.0).abs() < 1e-12);
        let phi = 2.0 * 0.15f64.pasin();
        let want = 4.5 * (1.0 - 0.0225f64).sqrt() + 50.0 * (phi - phi.psin());
        assert!((section - want).abs() < 1e-12);
        let mut rng = Rng::new(1);
        let mut jitter = Rng::new(2);
        for _ in 0..6 {
            let (base, _, want, exact) = half_cylinder_chamfers(&mut rng);
            let v = exact.result_volume.unwrap();
            let (lo, hi) = crate::oracle::bounds(&want).unwrap();
            let n = 48;
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n as f64).product();
            let mut got = 0.0;
            for i in 0..n {
                for j in 0..n {
                    for k in 0..n {
                        let q = [i, j, k].map(|x| x as f64 + jitter.range(0.0, 1.0));
                        let q = [0, 1, 2].map(|a| lo[a] + q[a] * (hi[a] - lo[a]) / n as f64);
                        if crate::oracle::contains(&want, q) {
                            got += cell;
                        }
                    }
                }
            }
            assert!((got - v).abs() < 0.01 * v, "{got} {v}");
            assert!(v < base.volume());
        }
    }

    /// The half cylinder's area against the prism it is: its profile, the half disc with each
    /// chamfered corner cut by the chord between the contacts, twice, and the profile's perimeter
    /// along the length; its volume, the profile's area along the length, as drawn.
    #[test]
    fn a_half_cylinders_chamfer_meets_its_prisms_area() {
        let mut rng = Rng::new(1);
        for _ in 0..12 {
            let (base, f, _, exact) = half_cylinder_chamfers(&mut rng);
            let Primitive::Extrude {
                profile, height, ..
            } = &base
            else {
                unreachable!()
            };
            let Seg::Arc { radius: big, .. } = profile.loops[0][1] else {
                unreachable!()
            };
            let (d1, d2) = (f.size, f.radii.first().copied().unwrap_or(f.size));
            let both = f.act == Act::Chamfer && f.points.len() == 2;
            let ([bx, by], ..) = corner_cut(big, d1, d2);
            let tb = by.patan2(bx);
            let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
            let left = if both { -(big - d1) } else { -big };
            let mut lp = vec![
                line([left, 0.0], [big - d1, 0.0]),
                line([big - d1, 0.0], [bx, by]),
            ];
            if both {
                lp.push(Seg::Arc {
                    center: [0.0, 0.0],
                    radius: big,
                    start: tb,
                    sweep: PI - 2.0 * tb,
                });
                lp.push(line([-bx, by], [left, 0.0]));
            } else {
                lp.push(Seg::Arc {
                    center: [0.0, 0.0],
                    radius: big,
                    start: tb,
                    sweep: PI - tb,
                });
            }
            let cut = prism(lp, 0.0, *height);
            let (v, a) = (exact.result_volume.unwrap(), exact.result_area.unwrap());
            assert!((cut.volume() - v).abs() < 1e-12 * v, "{} {v}", cut.volume());
            assert!((cut.area() - a).abs() < 1e-12 * a, "{} {a}", cut.area());
        }
    }

    /// The bored ball's area against its faces' closed forms: the ball's zone `2πRΔz` from the
    /// lower rim to the chamfer's contact, the bore `2π·2` along its height to the chamfer, and the
    /// chamfer's frustum `π(r₁ + r₂)` along its slant.
    #[test]
    fn a_bored_balls_chamfer_meets_its_faces_areas() {
        let mut rng = Rng::new(4);
        for _ in 0..6 {
            let (_, f, want, exact) = bored_ball_chamfer(&mut rng);
            let (on_bore, on_ball) = (f.size, f.radii[0]);
            let (big, bore) = (5.0f64, 2.0f64);
            let top = 21f64.sqrt();
            // The contact on the ball: `on_ball` straight from the rim (2, √21), on the circle.
            let Shape::Prim(Primitive::Revolve { profile, .. }) = want else {
                unreachable!()
            };
            let Seg::Line { a: p, .. } = profile.loops[0][1] else {
                unreachable!()
            };
            assert!(((p[0] - bore).hypot(p[1] - top) - on_ball).abs() < 1e-12);
            let zone = TAU * big * (p[1] + top);
            let side = TAU * bore * (2.0 * top - on_bore);
            let cone = PI * (p[0] + bore) * (p[0] - bore).hypot(p[1] - (top - on_bore));
            let got = exact.result_area.unwrap();
            let want = zone + side + cone;
            assert!((got - want).abs() < 1e-12 * want, "{got} {want}");
        }
    }

    /// The bored ball's contact on the ball is 1 (or 2) straight from the rim.
    #[test]
    fn a_bored_balls_chamfer_cuts_one_rim() {
        let mut rng = Rng::new(4);
        for _ in 0..4 {
            let (base, f, want, exact) = bored_ball_chamfer(&mut rng);
            let v = exact.result_volume.unwrap();
            let taken = base.volume() - v;
            // The cone's cut lies within the corner's triangle and its circle's segment.
            assert!(taken > 0.0 && taken < 2.0 * PI * 5.0 * 2.0, "{taken}");
            let Shape::Prim(Primitive::Revolve { profile, .. }) = want else {
                unreachable!()
            };
            let Seg::Line { a, .. } = profile.loops[0][1] else {
                unreachable!()
            };
            let rim = [2.0, 21f64.sqrt()];
            let on_ball = f.radii[0];
            assert!(((a[0] - rim[0]).hypot(a[1] - rim[1]) - on_ball).abs() < 1e-12);
            assert!((a[0].hypot(a[1]) - 5.0).abs() < 1e-12);
        }
    }

    /// The valley's fill against a jittered sample of the shape it names, near the round.
    #[test]
    fn a_valleys_foot_fills_its_closed_form() {
        let mut rng = Rng::new(8);
        let mut jitter = Rng::new(9);
        for _ in 0..4 {
            let (base, want, exact) = foot_through_a_valley_round(&mut rng);
            let Some(Step::Act(f)) = exact.chain.as_ref().map(|c| c[0].clone()) else {
                unreachable!()
            };
            let r = f.size;
            let base_v = match &base {
                Shape::Bool(_, a, b) => match (&**a, &**b) {
                    (Shape::Prim(a), Shape::Prim(b)) => a.volume() + b.volume(),
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            };
            let fill = exact.result_volume.unwrap() - base_v;
            // Sample the box by the foot: x in [−10, 10], y in [0, r], z in [−6, 6].
            let (lo, hi) = ([-10.0, 0.0, -6.0], [10.0, r, 6.0]);
            let n = [160, 16, 96];
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
            let mut got = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for k in 0..n[2] {
                        let q = [i, j, k].map(|x| x as f64 + jitter.range(0.0, 1.0));
                        let q = [0, 1, 2].map(|a| lo[a] + q[a] * (hi[a] - lo[a]) / n[a] as f64);
                        if crate::oracle::contains(&want, q) && !crate::oracle::contains(&base, q) {
                            got += cell;
                        }
                    }
                }
            }
            assert!(
                (got - fill).abs() < 0.03 * fill + 2.0 * cell,
                "{got} {fill} {r}"
            );
        }
    }

    /// The valley's area against its pieces' own: the base by its prisms' profiles, the wall's
    /// `2W + 5P_w` and the floor's side `6P_f` (its face at y = 0 meeting the wall's), and the
    /// round's change by the Cauchy–Crofton formula over lines through each piece, to within its
    /// sampling, about a percent. A valley and a ridge.
    #[test]
    fn a_valleys_foot_meets_its_area() {
        let mut rng = Rng::new(8);
        let mut seen = [false; 2];
        while seen != [true; 2] {
            let (base, want, exact) = foot_through_a_valley_round(&mut rng);
            let Shape::Bool(_, floor, wall) = &base else {
                unreachable!()
            };
            let profile = |s: &Shape| match s {
                Shape::Prim(Primitive::Extrude { profile, .. }) => profile.clone(),
                _ => unreachable!(),
            };
            let (f, w) = (profile(floor), profile(wall));
            let ridge = f.loops[0]
                .iter()
                .any(|s| matches!(s, Seg::Arc { center, .. } if center[1] < 0.0));
            if std::mem::replace(&mut seen[usize::from(ridge)], true) {
                continue;
            }
            let base_a = 2.0 * w.area() + 5.0 * w.perimeter() + 6.0 * f.perimeter();
            let change = exact.result_area.unwrap() - base_a;
            let got = crofton_change(&base, &want, 12_000, 0.02, 0.05);
            assert!(
                (got - change).abs() < 0.03 * change.abs(),
                "{ridge} {got} {change}"
            );
        }
    }

    /// The near draw lies clear of the band about the limit r = ρ, and only the draw on it is
    /// marked at the limit.
    #[test]
    fn a_valleys_near_draw_lies_clear_of_the_band() {
        let mut rng = Rng::new(11);
        let mut near = 0;
        for _ in 0..64 {
            let (_, _, exact) = foot_through_a_valley_round(&mut rng);
            let Some(Step::Act(f)) = exact.chain.as_ref().map(|c| c[0].clone()) else {
                unreachable!()
            };
            let off = 1.0 - f.size;
            assert!(!inside_the_band(off), "{off}");
            assert_eq!(exact.at_limit.is_some(), off == 0.0, "{off}");
            near += usize::from(off > 0.0 && off < 1e-4);
        }
        assert!(near > 0);
    }
}
