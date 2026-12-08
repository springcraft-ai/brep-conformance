//! Rounds and chamfers of an elliptic prism's rim, a boss's elliptic foot and an elliptic hole's
//! rim: the blend's section swept along a closed outline whose offset is regular, measured by the
//! tube formula, where the outline's whole turn is 2π (Hopf's Umlaufsatz).

use super::rolling::blend;
use super::*;
use crate::portable::Portable;
use std::f64::consts::SQRT_2;

/// The ellipse `(a cos t, b sin t)` about the origin.
#[derive(Clone, Copy, Debug)]
struct Ellipse {
    a: f64,
    b: f64,
}

impl Ellipse {
    /// The point at `t`, the derivative there, and the outward unit normal and its derivative.
    fn at(&self, t: f64) -> ([f64; 2], [f64; 2], [f64; 2], [f64; 2]) {
        let (s, c) = t.psin_cos();
        let (a, b) = (self.a, self.b);
        let n = [b * c, a * s];
        let n1 = [-b * s, a * c];
        let q = n[0].hypot(n[1]);
        let k = (n[0] * n1[0] + n[1] * n1[1]) / (q * q * q);
        (
            [a * c, b * s],
            [-a * s, b * c],
            [n[0] / q, n[1] / q],
            [n1[0] / q - n[0] * k, n1[1] / q - n[1] * k],
        )
    }

    /// The perimeter, by the suite's own quadrature.
    fn length(&self) -> f64 {
        crate::swept::integrate(
            |t| {
                let (s, c) = t.psin_cos();
                (self.a * s).hypot(self.b * c)
            },
            0.0,
            TAU,
        )
    }

    /// The ellipse as four quarter conics, counter-clockwise from (a, 0): each quarter is the
    /// rational quadratic with its apex at the corner of the bounding box and weight `1/√2`.
    fn outline(&self) -> Vec<Seg> {
        let (a, b) = (self.a, self.b);
        let w = 0.5f64.sqrt();
        let pts = [[a, 0.0], [0.0, b], [-a, 0.0], [0.0, -b]];
        let apex = [[a, b], [-a, b], [-a, -b], [a, -b]];
        (0..4)
            .map(|i| Seg::Conic {
                a: pts[i],
                apex: apex[i],
                b: pts[(i + 1) % 4],
                w,
            })
            .collect()
    }

    /// The least radius of curvature, at the ends of the major axis: `b²/a`.
    fn tightest(&self) -> f64 {
        self.b * self.b / self.a
    }
}

/// The bean: the periodic uniform cubic B-spline on the ten control points
/// `(14 cos tₖ, 8 sin tₖ + 5 cos 2tₖ)`, `tₖ = 2πk/10`, over the parameters 3 to 13. It turns
/// counter-clockwise, dented on top; its tightest convex bend has a radius of about 1.19.
fn bean() -> Spline {
    let mut ctrl: Vec<[f64; 2]> = (0..10)
        .map(|k| {
            let t = TAU * k as f64 / 10.0;
            [14.0 * t.pcos(), 8.0 * t.psin() + 5.0 * (2.0 * t).pcos()]
        })
        .collect();
    ctrl.extend_from_within(..3);
    Spline::new(3, (0..17).map(|k| k as f64).collect(), ctrl)
}

/// A closed outline that turns once counter-clockwise: an ellipse, or a periodic uniform cubic
/// B-spline such as [`bean`].
#[derive(Clone, Debug)]
enum Outline {
    Ellipse(Ellipse),
    Spline(Spline),
}

impl Outline {
    /// The parameters the outline runs over once.
    fn range(&self) -> (f64, f64) {
        match self {
            Outline::Ellipse(_) => (0.0, TAU),
            Outline::Spline(sp) => (sp.knots[3], sp.knots[sp.ctrl.len()]),
        }
    }

    /// The point at `t`, the derivative there, and the outward unit normal and its derivative.
    fn at(&self, t: f64) -> ([f64; 2], [f64; 2], [f64; 2], [f64; 2]) {
        match self {
            Outline::Ellipse(e) => e.at(t),
            Outline::Spline(sp) => {
                let (p, d, dd) = uniform_cubic(sp, t);
                // n = J·d/|d| with J(x, y) = (y, −x), so n′ = J·(d″/|d| − d·(d·d″)/|d|³).
                let q = d[0].hypot(d[1]);
                let k = (d[0] * dd[0] + d[1] * dd[1]) / (q * q * q);
                let u = [dd[0] / q - d[0] * k, dd[1] / q - d[1] * k];
                (p, d, [d[1] / q, -d[0] / q], [u[1], -u[0]])
            }
        }
    }

    /// The length, by the suite's own quadrature: on each knot span of a spline, where the
    /// integrand is smooth.
    fn length(&self) -> f64 {
        match self {
            Outline::Ellipse(e) => e.length(),
            Outline::Spline(_) => {
                let (t0, t1) = self.range();
                let n = (t1 - t0).round() as usize;
                (0..n)
                    .map(|i| {
                        let a = t0 + i as f64;
                        crate::swept::integrate(
                            |t| {
                                let (_, d, ..) = self.at(t);
                                d[0].hypot(d[1])
                            },
                            a,
                            a + 1.0,
                        )
                    })
                    .sum()
            }
        }
    }

    /// The area inside, by the protocol's own measure of the profile.
    fn area(&self) -> f64 {
        Profile {
            loops: vec![self.outline()],
        }
        .area()
    }

    /// The outline as a profile's loop.
    fn outline(&self) -> Vec<Seg> {
        match self {
            Outline::Ellipse(e) => e.outline(),
            Outline::Spline(sp) => vec![Seg::Spline(sp.clone())],
        }
    }
}

/// The point, first and second derivative at `t` of a uniform cubic B-spline with unit knot
/// spacing, from the four control points of `t`'s span and the uniform cubic basis (C. de Boor,
/// *A Practical Guide to Splines*, Springer, 1978, ch. IX).
fn uniform_cubic(sp: &Spline, t: f64) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let span = (t.floor() as usize).clamp(3, sp.ctrl.len() - 1);
    let s = t - span as f64;
    let u = 1.0 - s;
    let b = [
        u * u * u / 6.0,
        (3.0 * s * s * s - 6.0 * s * s + 4.0) / 6.0,
        (-3.0 * s * s * s + 3.0 * s * s + 3.0 * s + 1.0) / 6.0,
        s * s * s / 6.0,
    ];
    let d = [
        -u * u / 2.0,
        (3.0 * s * s - 4.0 * s) / 2.0,
        (-3.0 * s * s + 2.0 * s + 1.0) / 2.0,
        s * s / 2.0,
    ];
    let dd = [u, 3.0 * s - 2.0, 1.0 - 3.0 * s, s];
    let sum = |w: [f64; 4]| -> [f64; 2] {
        std::array::from_fn(|k| (0..4).map(|i| w[i] * sp.ctrl[span - 3 + i][k]).sum())
    };
    (sum(b), sum(d), sum(dd))
}

/// What a blend of `size` along a closed outline of length `len` takes (or fills), by the tube
/// formula `∫ (A − κ·M) ds` along the edge: the section `A` with its first moment `M` from the
/// edge toward the outline's inside, and `∫κ ds = 2π` (Hopf's Umlaufsatz: H. Hopf, "Über die
/// Drehung der Tangenten und Sehnen ebener Kurven", Compositio Mathematica 2, 1935, pp. 50–62).
/// Seen from the material, `inward` is +1 where the material lies inside the outline (a prism's
/// rim) and −1 where it lies outside (a hole's rim, a boss's foot). A round's section is the
/// square spandrel, `A = r²(1 − π/4)` and `M = r³(5/6 − π/4)`; a chamfer's the triangle on its
/// legs, `size` across the face square to the wall and `side` along the wall, `A = size·side/2`
/// and `M = A·size/3`.
fn swept(fillet: bool, size: f64, side: f64, len: f64, inward: f64) -> f64 {
    let (a, m) = if fillet {
        (
            size * size * (1.0 - FRAC_PI_4),
            size.ppowi(3) * (5.0 / 6.0 - FRAC_PI_4),
        )
    } else {
        let a = size * side / 2.0;
        (a, a * size / 3.0)
    };
    a * len - inward * TAU * m
}

/// The blend along the outline at height `z` as a truth on `base`: for a round, the ball's centre
/// `size` from the wall and from the floor or top, its contacts straight up or down and out to
/// the wall; for a chamfer, the edge and its two contacts, `size` across the floor or top and
/// `side` along the wall. `up` is +1 where the other face is the top above the material (a rim)
/// and −1 where it is a floor below (a foot); `inward` as in [`swept`].
#[allow(clippy::too_many_arguments)]
fn truth(
    o: &Outline,
    z: f64,
    fillet: bool,
    size: f64,
    side: f64,
    up: f64,
    inward: f64,
    base: Shape,
) -> crate::swept::Truth {
    let (t0, t1) = o.range();
    let spine = crate::swept::Spine::sample(
        |t| {
            let (p, d, n, n1) = o.at(t);
            // Toward the material across the wall, and the wall's side of it.
            let (m, m1) = (
                [-inward * n[0], -inward * n[1]],
                [-inward * n1[0], -inward * n1[1]],
            );
            if fillet {
                let c = [p[0] + size * m[0], p[1] + size * m[1], z - up * size];
                let dc = [d[0] + size * m1[0], d[1] + size * m1[1], 0.0];
                (c, dc, [[0.0, 0.0, up], [-m[0], -m[1], 0.0]])
            } else {
                let sides = [[size * m[0], size * m[1], 0.0], [0.0, 0.0, -up * side]];
                ([p[0], p[1], z], [d[0], d[1], 0.0], sides)
            }
        },
        t0,
        t1,
        1024,
        true,
    );
    crate::swept::Truth {
        base,
        sweeps: vec![crate::swept::Sweep {
            spine,
            section: if fillet {
                crate::swept::Section::Round {
                    radius: size,
                    reach: size * SQRT_2 * 1.01,
                }
            } else {
                crate::swept::Section::Ruled
            },
            fill: up < 0.0,
        }],
        cut: vec![],
        join: vec![],
    }
}

fn elliptic_prism(e: Ellipse, z0: f64, h: f64) -> Primitive {
    prism(&Outline::Ellipse(e), z0, h)
}

/// The prism on the outline from `z0`, `h` high.
fn prism(o: &Outline, z0: f64, h: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, z0]),
        profile: Profile {
            loops: vec![o.outline()],
        },
        height: h,
    }
}

/// An ellipse with `a` in [6, 12] and `b` from 0.4 to 0.8 of it.
fn draw_ellipse(r: &mut Rng) -> Ellipse {
    let a = r.range(6.0, 12.0);
    Ellipse {
        a,
        b: a * r.range(0.4, 0.8),
    }
}

/// An elliptic prism's top rim rounded or chamfered. The blend's section sweeps the ellipse, and
/// while the size stays within the least radius of curvature `b²/a` its inner offset is regular,
/// so the prism loses `A·L − 2π·M` and its area changes by `L·r(π/2 − 2) − π·r²(π − 3)` for a round
/// and `L·d(√2 − 2) + π·d²(1 − √2)` for a chamfer, L by quadrature. A chamfer is drawn at `b²/a` itself,
/// where the cut's lines meet in the centre of curvature at the ends of the major axis, and a hair
/// under it; the draw at `b²/a` is at the limit, judged by these closed forms if it builds.
pub(super) fn elliptic_prism_rim(r: &mut Rng) -> FeatureDraw {
    let e = draw_ellipse(r);
    let h = r.range(4.0, 8.0);
    let fillet = r.next_u64().is_multiple_of(2);
    let most = e.tightest().min(0.45 * h);
    let kind = r.next_u64() % 4;
    let at = kind == 0 && !fillet && e.tightest() < 0.45 * h;
    let size = match kind {
        0 if at => e.tightest(),
        1 if !fillet && e.tightest() < 0.45 * h => e.tightest() * (1.0 - 1e-6),
        _ => most * r.range(0.15, 0.9),
    };
    let len = e.length();
    let base = elliptic_prism(e, 0.0, h);
    let area0 = 2.0 * PI * e.a * e.b + len * h;
    let volume = PI * e.a * e.b * h - swept(fillet, size, size, len, 1.0);
    let area = area0
        + if fillet {
            len * size * (FRAC_PI_2 - 2.0) - PI * size * size * (PI - 3.0)
        } else {
            len * size * (SQRT_2 - 2.0) + PI * size * size * (1.0 - SQRT_2)
        };
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let truth = truth(
        &Outline::Ellipse(e),
        h,
        fillet,
        size,
        size,
        1.0,
        1.0,
        base.clone().into(),
    );
    let t = r.range(0.0, TAU);
    let (p, ..) = e.at(t);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        truth: Some(truth),
        variant: Some("fillets/elliptic-and-spline-rims"),
        at_limit: at.then_some(AtLimit::Formed),
        ..Default::default()
    };
    (
        base.clone(),
        blend(act, vec![[p[0], p[1], h]], size, vec![]),
        base.into(),
        exact,
    )
}

/// How much a prism's area changes when its top rim along an outline of length `len` is
/// chamfered `top` across the top and `side` down the wall: the top loses the strip inside the
/// outline, `top·L − π·top²` (Steiner, with the outline's whole turn 2π), the wall loses
/// `side·L`, and the ruled cut adds its slant `√(top² + side²)` times the length of its middle
/// line, `L − π·top` (Pappus).
fn rim_chamfer_area(len: f64, top: f64, side: f64) -> f64 {
    -(top * len - PI * top * top) - side * len + top.phypot(side) * (len - PI * top)
}

/// The prism on the bean, 6 high, its top rim rounded 1, chamfered 1, or chamfered 1 across the
/// top and √3 down the wall by `chamfer_two`, the face named either way. The bean's tightest
/// convex bend has a radius of about 1.19, so the offsets inward by 1 are regular and the tube
/// formula with Hopf's whole turn gives the volume from the length alone; the area as for the
/// ellipse.
pub(super) fn spline_prism_rim(r: &mut Rng) -> FeatureDraw {
    let o = Outline::Spline(bean());
    let h = 6.0;
    let (len, area) = (o.length(), o.area());
    let (t0, t1) = o.range();
    let t = r.range(t0, t1);
    let (p, ..) = o.at(t);
    let edge = [p[0], p[1], h];
    let (q, ..) = o.at(t0 + (t - t0 + 2.5) % (t1 - t0));
    let wall = [q[0], q[1], h / 2.0];
    let top_point = [0.0, -4.0, h];
    let s3 = 3f64.sqrt();
    let (fillet, top, side, feature) = match r.next_u64() % 4 {
        0 => (true, 1.0, 1.0, blend(Act::Fillet, vec![edge], 1.0, vec![])),
        1 => (
            false,
            1.0,
            1.0,
            blend(Act::Chamfer, vec![edge], 1.0, vec![]),
        ),
        2 => (
            false,
            1.0,
            s3,
            blend(Act::ChamferTwo, vec![edge, top_point], 1.0, vec![s3]),
        ),
        _ => (
            false,
            1.0,
            s3,
            blend(Act::ChamferTwo, vec![edge, wall], s3, vec![1.0]),
        ),
    };
    let base = prism(&o, 0.0, h);
    let volume = area * h - swept(fillet, top, side, len, 1.0);
    let change = if fillet {
        len * (FRAC_PI_2 - 2.0) - PI * (PI - 3.0)
    } else {
        rim_chamfer_area(len, top, side)
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(2.0 * area + len * h + change),
        truth: Some(truth(
            &o,
            h,
            fillet,
            top,
            side,
            1.0,
            1.0,
            base.clone().into(),
        )),
        variant: Some("fillets/elliptic-and-spline-rims"),
        ..Default::default()
    };
    (base.clone(), feature, base.into(), exact)
}

/// An elliptic drum a 10, b 6, h 8, its top rim cut by `chamfer_two` at (2, 1) and (1, 2), the
/// face named the top or the wall, and at (√3, 1) and (1, √3): the forms a distance and an angle
/// from the named face give, `d2 = d1·tan(angle)`, at atan(1/2), atan 2, 30° and 60°. With `t`
/// across the top and `w` down the wall, both inside the least radius of curvature `b²/a = 3.6`,
/// Pappus with Hopf gives `V = πabh − ½·t·w·(L − 2π·t/3)` and the area
/// `2πab + L·h − (t·L − π·t²) − w·L + √(t² + w²)·(L − π·t)`, L by quadrature.
pub(super) fn elliptic_drum_chamfer_two(r: &mut Rng) -> FeatureDraw {
    let e = Ellipse { a: 10.0, b: 6.0 };
    let o = Outline::Ellipse(e);
    let h = 8.0;
    let len = e.length();
    let t = r.range(0.0, TAU);
    let (p, ..) = e.at(t);
    let edge = [p[0], p[1], h];
    let (q, ..) = e.at(t + 2.0);
    let wall = [q[0], q[1], h / 2.0];
    let top_point = [0.0, 0.0, h];
    let s3 = 3f64.sqrt();
    // (d1, d2, the named face is the top).
    let (d1, d2, on_top) = match r.next_u64() % 6 {
        0 => (2.0, 1.0, true),
        1 => (1.0, 2.0, true),
        2 => (2.0, 1.0, false),
        3 => (1.0, 2.0, false),
        4 => (s3, 1.0, r.next_u64().is_multiple_of(2)),
        _ => (1.0, s3, r.next_u64().is_multiple_of(2)),
    };
    let (top, side, named) = if on_top {
        (d1, d2, top_point)
    } else {
        (d2, d1, wall)
    };
    let base = prism(&o, 0.0, h);
    let area0 = 2.0 * PI * e.a * e.b + len * h;
    let exact = Exact {
        result_volume: Some(PI * e.a * e.b * h - swept(false, top, side, len, 1.0)),
        result_area: Some(area0 + rim_chamfer_area(len, top, side)),
        truth: Some(truth(
            &o,
            h,
            false,
            top,
            side,
            1.0,
            1.0,
            base.clone().into(),
        )),
        variant: Some("chamfers/distances-on-curved-faces"),
        ..Default::default()
    };
    (
        base.clone(),
        blend(Act::ChamferTwo, vec![edge, named], d1, vec![d2]),
        base.into(),
        exact,
    )
}

/// An elliptic prism's rim chamfered past `b²/a` by 2·10⁻⁵ or more: the cut's lines would cross
/// past the centre of curvature at the ends of the major axis and fold, so the call must be
/// refused.
pub(super) fn elliptic_chamfer_past_the_curvature(r: &mut Rng) -> FeatureDraw {
    let a = r.range(8.0, 12.0);
    let e = Ellipse {
        a,
        b: a * r.range(0.4, 0.6),
    };
    let h = 3.0 * e.tightest();
    let size = e.tightest() + [2e-5, 1e-3, 0.05][(r.next_u64() % 3) as usize];
    let base = elliptic_prism(e, 0.0, h);
    let t = r.range(0.0, TAU);
    let (p, ..) = e.at(t);
    let exact = Exact {
        variant: Some("fillets/elliptic-and-spline-rims"),
        ..Default::default()
    };
    (
        base.clone(),
        blend(Act::Chamfer, vec![[p[0], p[1], h]], size, vec![]),
        base.into(),
        exact,
    )
}

/// How a plate's area changes when the edge where it meets a wall on a closed outline of length
/// `len` is blended by `size`, the material outside the outline (a hole's rim, a boss's foot):
/// the plate's face loses the strip outside the outline, `s·L + π·s²` (Steiner), and the wall
/// `s·L`; a round adds its quarter arc `πs/2` times the length of the curve its centroid runs
/// on, `s(1 − 2/π)` outside the outline, and a chamfer its slant `√2·s` times its middle line's,
/// `s/2` outside (Pappus, with the whole turn 2π).
fn outside_change(fillet: bool, size: f64, len: f64) -> f64 {
    let strip = -(size * len + PI * size * size) - size * len;
    if fillet {
        strip + FRAC_PI_2 * size * (len + TAU * size * (1.0 - 2.0 / PI))
    } else {
        strip + SQRT_2 * size * (len + PI * size)
    }
}

/// The concave and the hole versions: an elliptic boss on a plate, its foot rounded or chamfered
/// (the blend fills, `A·L + 2π·M`), and an elliptic hole through a plate, its top rim rounded or
/// chamfered, a countersink (the blend takes `A·L + 2π·M`). Seen from the material the outline
/// turns the other way, so its offset is regular at any size.
pub(super) fn elliptic_foot_and_hole(r: &mut Rng) -> Drawn {
    let e = draw_ellipse(r);
    let fillet = r.next_u64().is_multiple_of(2);
    let hole = r.next_u64().is_multiple_of(2);
    let size = r.range(0.3, 2.0);
    let len = e.length();
    let (span, low) = (2.0 * e.a + 10.0, -4.0);
    let plate = axis_box([-span, -span, low], [span, span, 0.0]);
    let plate_v = 4.0 * span * span * -low;
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let t = r.range(0.0, TAU);
    let (p, ..) = e.at(t);
    let change = outside_change(fillet, size, len);
    // Top and bottom (2·span)² each, and four sides 2·span by −low.
    let plate_a = 8.0 * span * span + 8.0 * span * -low;
    let (base, volume, truth, at) = if hole {
        let well = elliptic_prism(e, low - 1.0, 1.0 - low + 1.0);
        let base = Shape::bool(Op::Difference, plate, well);
        let v = plate_v - PI * e.a * e.b * -low - swept(fillet, size, size, len, -1.0);
        let truth = truth(
            &Outline::Ellipse(e),
            0.0,
            fillet,
            size,
            size,
            1.0,
            -1.0,
            base.clone(),
        );
        let area = plate_a - TAU * e.a * e.b + len * -low + change;
        (base, (v, area), truth, [p[0], p[1], 0.0])
    } else {
        let h = 6.0;
        let boss = elliptic_prism(e, 0.0, h);
        let base = Shape::bool(Op::Union, plate, boss);
        let v = plate_v + PI * e.a * e.b * h + swept(fillet, size, size, len, -1.0);
        let truth = truth(
            &Outline::Ellipse(e),
            0.0,
            fillet,
            size,
            size,
            -1.0,
            -1.0,
            base.clone(),
        );
        let area = plate_a + len * h + change;
        (base, (v, area), truth, [p[0], p[1], 0.0])
    };
    let exact = Exact {
        result_volume: Some(volume.0),
        result_area: Some(volume.1),
        chain: Some(vec![Step::Act(blend(act, vec![at], size, vec![]))]),
        truth: Some(truth),
        variant: Some("fillets/elliptic-and-spline-rims"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// A piece of a plane outline: its point, derivative, outward unit normal and the normal's
/// derivative at a parameter, over a range, closed where it runs round the whole outline.
type Piece = (Box<dyn Fn(f64) -> Outlined>, f64, f64, bool);
type Outlined = ([f64; 2], [f64; 2], [f64; 2], [f64; 2]);

/// The stadium `2·half` between its arcs' centres on the x axis, of radius `rad`: its four
/// smooth pieces counter-clockwise from the bottom line's left end, each by arc length, and its
/// loop.
fn stadium(half: f64, rad: f64) -> (Vec<Piece>, Vec<Seg>) {
    let line = |y: f64, dir: f64| -> Box<dyn Fn(f64) -> Outlined> {
        Box::new(move |s: f64| {
            (
                [dir * (s - half), y],
                [dir, 0.0],
                [0.0, y.signum()],
                [0.0, 0.0],
            )
        })
    };
    let arc = |cx: f64, start: f64| -> Box<dyn Fn(f64) -> Outlined> {
        Box::new(move |s: f64| {
            let (sn, co) = (start + s / rad).psin_cos();
            (
                [cx + rad * co, rad * sn],
                [-sn, co],
                [co, sn],
                [-sn / rad, co / rad],
            )
        })
    };
    let (l, a) = (2.0 * half, PI * rad);
    let pieces: Vec<Piece> = vec![
        (line(-rad, 1.0), 0.0, l, false),
        (arc(half, -FRAC_PI_2), 0.0, a, false),
        (line(rad, -1.0), 0.0, l, false),
        (arc(-half, FRAC_PI_2), 0.0, a, false),
    ];
    let lp = vec![
        Seg::Line {
            a: [-half, -rad],
            b: [half, -rad],
        },
        Seg::Arc {
            center: [half, 0.0],
            radius: rad,
            start: -FRAC_PI_2,
            sweep: PI,
        },
        Seg::Line {
            a: [half, rad],
            b: [-half, rad],
        },
        Seg::Arc {
            center: [-half, 0.0],
            radius: rad,
            start: FRAC_PI_2,
            sweep: PI,
        },
    ];
    (pieces, lp)
}

/// The slope the sloped rims stand in: `z = 7.5 − x/4`.
fn slope(x: f64) -> f64 {
    7.5 - x / 4.0
}

/// How far a ball's centre stands above (or below) the slope, measured upright, to lie `r` from
/// it: `r·√(1 + 1/16)`.
fn lift(r: f64) -> f64 {
    r * (1.0f64 + 1.0 / 16.0).sqrt()
}

/// A round of radius `r` where an upright wall on an outline meets the slope, as a truth on
/// `base`: the ball's centre is the outline offset outward by `r`, `lift(r)` above the slope for
/// a boss's foot (the ball in the air, the round filling) and below it for a hole's rim (the ball
/// in the material, the round taking). Its contacts lie straight across to the wall and along the
/// slope's normal.
fn sloped_truth(pieces: &[Piece], r: f64, boss: bool, base: Shape) -> crate::swept::Truth {
    let up = if boss { 1.0 } else { -1.0 };
    let q = (1.0f64 + 1.0 / 16.0).sqrt();
    let nu = [0.25 / q, 0.0, 1.0 / q];
    // The wall and the slope meet at no less than 90° − atan(1/4) inside the material or the
    // air, so the centre is no farther than r/sin(38°) from the edge.
    let reach = r / (0.5 * (FRAC_PI_2 - 0.25f64.patan())).psin() * 1.01;
    let sweeps = pieces
        .iter()
        .map(|(at, t0, t1, closed)| {
            let n = if *closed { 1024 } else { 256 };
            let spine = crate::swept::Spine::sample(
                |t| {
                    let (p, d, m, m1) = at(t);
                    let c = [p[0] + r * m[0], p[1] + r * m[1]];
                    let dc = [d[0] + r * m1[0], d[1] + r * m1[1]];
                    (
                        [c[0], c[1], slope(c[0]) + up * lift(r)],
                        [dc[0], dc[1], -dc[0] / 4.0],
                        [[-m[0], -m[1], 0.0], [-up * nu[0], 0.0, -up * nu[2]]],
                    )
                },
                *t0,
                *t1,
                n,
                *closed,
            );
            crate::swept::Sweep {
                spine,
                section: crate::swept::Section::Round { radius: r, reach },
                fill: boss,
            }
        })
        .collect();
    crate::swept::Truth {
        base,
        sweeps,
        cut: vec![],
        join: vec![],
    }
}

/// `fillets/sloped-rims`: a block whose top is the slope `z = 7.5 − x/4`, with a boss standing
/// through the slope or a hole through it, on the bean, a circle ⌀6 or a 14 × 6 slot, the edge
/// where the upright wall meets the slope rounded 1. The ball's centre curve is the outline
/// offset by `r`, lifted `r·√(1 + 1/16)` off the slope, so every blend point is known (the
/// truth, Q10), though the volume has no closed form; the case is sound. Outside a box about the
/// rim the solid is unchanged (Q4, by the outline's area and first moment); the round meets the
/// wall and the slope tangentially just past its contacts (Q6); the hole's sharp rim is taken
/// and the boss's balls' centres stay empty (Q9).
pub(super) fn sloped_rim(rng: &mut Rng) -> Drawn {
    let r = 1.0;
    let boss = rng.next_u64().is_multiple_of(2);
    let (pieces, lp): (Vec<Piece>, Vec<Seg>) = match rng.next_u64() % 3 {
        0 => {
            let o = Outline::Spline(bean());
            let (t0, t1) = o.range();
            let lp = o.outline();
            (vec![(Box::new(move |t| o.at(t)), t0, t1, true)], lp)
        }
        1 => {
            let o = Outline::Ellipse(Ellipse { a: 3.0, b: 3.0 });
            let lp = o.outline();
            (vec![(Box::new(move |t| o.at(t)), 0.0, TAU, true)], lp)
        }
        _ => stadium(4.0, 3.0),
    };
    let profile = Profile {
        loops: vec![lp.clone()],
    };
    let (area, mx) = (profile.area(), profile.area_moment(1, 0));
    let (lo, hi) = profile.bounds();
    let (big_x, big_y) = (lo[0].abs().max(hi[0]) + 6.0, lo[1].abs().max(hi[1]) + 6.0);
    // The block, as the trapezoid in the xz plane carried from y = big_y to −big_y.
    let block = Primitive::Extrude {
        frame: Frame {
            origin: [0.0, big_y, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 0.0, 1.0],
            z: [0.0, -1.0, 0.0],
        },
        profile: Profile {
            loops: vec![plane::sharp(&[
                [-big_x, 0.0],
                [big_x, 0.0],
                [big_x, slope(big_x)],
                [-big_x, slope(-big_x)],
            ])],
        },
        height: 2.0 * big_y,
    };
    let tall = 16.0;
    let wall = |z0: f64, h: f64| Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, z0]),
        profile: profile.clone(),
        height: h,
    };
    let block_v = 2.0 * big_y * 2.0 * big_x * 7.5;
    // ∫∫ slope dA over the outline, by its area and first moment.
    let under = 7.5 * area - mx / 4.0;
    let (base, whole) = if boss {
        (
            Shape::bool(Op::Union, block, wall(0.0, tall)),
            block_v + tall * area - under,
        )
    } else {
        (
            Shape::bool(Op::Difference, block, wall(-1.0, 20.0)),
            block_v - under,
        )
    };
    // The zone: the outline's box grown by 2, between 2 under and 2 over the slope there.
    let (x0, x1, y0, y1) = (lo[0] - 2.0, hi[0] + 2.0, lo[1] - 2.0, hi[1] + 2.0);
    let (zl, zh) = (slope(x1) - 2.0, slope(x0) + 2.0);
    let zone = axis_box([x0, y0, zl], [x1, y1, zh]);
    let in_block = (y1 - y0) * ((7.5 - zl) * (x1 - x0) - (x1 * x1 - x0 * x0) / 8.0);
    let in_zone = if boss {
        in_block + (zh - 7.5) * area + mx / 4.0
    } else {
        in_block - ((7.5 - zl) * area - mx / 4.0)
    };
    // The round's section is largest where wall and slope meet at their tightest, 90° − atan ¼:
    // r²(cot(α/2) − (π − α)/2) < 0.38 r²; the edge is no longer than the outline times
    // √(1 + 1/16), and the round's middle no farther out than r; a fifth more for the section's
    // slant to the edge: a bound on what it takes or fills.
    let len = profile.perimeter();
    let bound = 1.2 * 0.38 * r * r * lift(1.0) * (len + TAU * r);
    let (least, most) = if boss {
        (whole, whole + bound)
    } else {
        (whole - bound, whole)
    };
    let truth = sloped_truth(&pieces, r, boss, base.clone());
    let q = lift(1.0);
    let nu = [0.25 / q, 0.0, 1.0 / q];
    let up = if boss { 1.0 } else { -1.0 };
    let mut contacts = Vec::new();
    let mut away = Vec::new();
    let mut scans = Vec::new();
    for (k, (at, t0, t1, _)) in pieces.iter().enumerate() {
        for f in [0.3, 0.7] {
            let t = t0 + f * (t1 - t0);
            let (p, _, m, _) = at(t);
            let c = [p[0] + r * m[0], p[1] + r * m[1]];
            let zc = slope(c[0]) + up * lift(r);
            // Up the boss's wall past its contact, or down the hole's.
            let side = if boss { m } else { [-m[0], -m[1]] };
            contacts.push(([p[0], p[1], zc + up * 0.5 * r], [side[0], side[1], 0.0]));
            // Along the slope past its contact, away from the wall.
            let foot = [c[0] - up * r * nu[0], c[1], zc - up * r * nu[2]];
            let past = [
                foot[0] + 0.5 * r * m[0],
                foot[1] + 0.5 * r * m[1],
                foot[2] - 0.5 * r * m[0] / 4.0,
            ];
            contacts.push((past, nu));
            let e = [p[0], p[1], slope(p[0])];
            if boss {
                away.push([c[0], c[1], zc]);
            } else {
                // A tenth of r into the material from the sharp rim, on the bisector; the round
                // lies near r(√2 − 1) in from it.
                let b = [m[0] - nu[0], m[1], -nu[2]];
                let bl = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
                away.push([0, 1, 2].map(|i| e[i] + 0.1 * r * b[i] / bl));
            }
            if k == 0 && f == 0.3 {
                // Rays from the air onto the rim or the foot, along the bisector.
                let b = if boss {
                    [m[0] + nu[0], m[1], nu[2]]
                } else {
                    [-m[0] + nu[0], -m[1], nu[2]]
                };
                let bl = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
                let out = b.map(|v| v / bl);
                let along = out.map(|v| -v);
                let t_dir = [-m[1], m[0], 0.0];
                let cross = [
                    along[1] * t_dir[2] - along[2] * t_dir[1],
                    along[2] * t_dir[0] - along[0] * t_dir[2],
                    along[0] * t_dir[1] - along[1] * t_dir[0],
                ];
                let cl = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
                // The rim's tangent has a slope; across the rays take its part square to them.
                let dot = t_dir[0] * along[0] + t_dir[1] * along[1];
                let tt = [
                    t_dir[0] - dot * along[0],
                    t_dir[1] - dot * along[1],
                    -dot * along[2],
                ];
                let tl = (tt[0] * tt[0] + tt[1] * tt[1] + tt[2] * tt[2]).sqrt();
                scans.push(Scan {
                    from: [0, 1, 2].map(|i| e[i] + 2.0 * r * out[i]),
                    along,
                    across: [tt.map(|v| v / tl), cross.map(|v| v / cl)],
                    half: 0.8 * r,
                    size: r,
                    curvature: false,
                    same: Vec::new(),
                });
            }
        }
    }
    let (at, t0, t1, _) = &pieces[0];
    let (p, ..) = at(t0 + rng.range(0.1, 0.9) * (t1 - t0));
    let exact = Exact {
        variant: Some("fillets/sloped-rims"),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[p[0], p[1], slope(p[0])]],
            r,
            vec![],
        ))]),
        sound: Some(Sound {
            zone: Some(zone.into()),
            outside: whole - in_zone,
            least,
            most,
            betti: if boss { [1, 0, 0] } else { [1, 1, 0] },
            contacts,
            away,
            limits: Some(Limits::Swept {
                inner: Box::new(truth.clone()),
                outer: Box::new(truth),
            }),
            scans,
            ..Default::default()
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tube formula against a jittered sample of each truth, about the edge, and the perimeter
    /// of a circle.
    #[test]
    fn elliptic_blends_take_and_fill_their_closed_forms() {
        let circle = Ellipse { a: 5.0, b: 5.0 };
        assert!((circle.length() - TAU * 5.0).abs() < 1e-12);
        let e = Ellipse { a: 8.0, b: 5.0 };
        let len = e.length();
        let mut jitter = Rng::new(12);
        // (fillet, size, up, inward): a rim round, a rim chamfer at b²/a, a foot round, a
        // countersink.
        for (fillet, size, up, inward) in [
            (true, 1.5, 1.0, 1.0),
            (false, e.tightest(), 1.0, 1.0),
            (true, 1.5, -1.0, -1.0),
            (false, 1.5, 1.0, -1.0),
        ] {
            // The material: inside the ellipse below z = 0 for a rim; outside it, below z = 0
            // for a hole, or above z = 0 for a boss over a floor below (flipped so the floor is z = 0).
            let base: Shape = match (up > 0.0, inward > 0.0) {
                (true, true) => elliptic_prism(e, -6.0, 6.0).into(),
                (true, false) => Shape::bool(
                    Op::Difference,
                    axis_box([-20.0, -20.0, -6.0], [20.0, 20.0, 0.0]),
                    elliptic_prism(e, -7.0, 8.0),
                ),
                _ => Shape::bool(
                    Op::Union,
                    axis_box([-20.0, -20.0, -6.0], [20.0, 20.0, 0.0]),
                    elliptic_prism(e, 0.0, 6.0),
                ),
            };
            let truth = truth(
                &Outline::Ellipse(e),
                0.0,
                fillet,
                size,
                size,
                up,
                inward,
                base.clone(),
            );
            // Sample a band about the ellipse in elliptic coordinates: (λ e(t), z), λ near 1.
            let (n0, n1, n2) = (12, 256, 12);
            let (l0, l1) = (1.0 - 1.2 * size / e.b, 1.0 + 1.2 * size / e.b);
            let (z0, z1) = (-1.2 * size, 1.2 * size);
            let mut got = 0.0;
            for i in 0..n0 {
                for j in 0..n1 {
                    for k in 0..n2 {
                        let l = l0 + (i as f64 + jitter.range(0.0, 1.0)) * (l1 - l0) / n0 as f64;
                        let t = (j as f64 + jitter.range(0.0, 1.0)) * TAU / n1 as f64;
                        let z = z0 + (k as f64 + jitter.range(0.0, 1.0)) * (z1 - z0) / n2 as f64;
                        let (p, ..) = e.at(t);
                        let q = [l * p[0], l * p[1], z];
                        if truth.contains(q) != crate::oracle::contains(&base, q) {
                            // The map's Jacobian is λ·a·b.
                            got += l * e.a * e.b;
                        }
                    }
                }
            }
            got *= (l1 - l0) * TAU * (z1 - z0) / (n0 * n1 * n2) as f64;
            let want = swept(fillet, size, size, len, inward);
            assert!(
                (got - want).abs() < 0.04 * want,
                "{fillet} {up} {inward}: {got} {want}"
            );
        }
    }

    /// The bean's own evaluation against the protocol's spline, its tightest convex bend, its
    /// whole turn, and its length against an independent figure (71.972166731, a python sum on
    /// 20000 points); and the tube formula with uneven chamfer legs against a jittered sample of
    /// the truth, on the bean and the drum.
    #[test]
    fn the_bean_and_uneven_chamfers_meet_their_closed_forms() {
        let sp = bean();
        let o = Outline::Spline(sp.clone());
        let (mut least, mut turn) = (f64::INFINITY, 0.0);
        let n = 4000;
        for i in 0..n {
            let t = 3.0 + 10.0 * (i as f64 + 0.5) / n as f64;
            let (p, d, dd) = uniform_cubic(&sp, t);
            let (q, e) = sp.eval(t);
            assert!((0..2).all(|k| (p[k] - q[k]).abs() < 1e-12 && (d[k] - e[k]).abs() < 1e-12));
            let speed = d[0].hypot(d[1]);
            let k = (d[0] * dd[1] - d[1] * dd[0]) / speed.ppowi(3);
            if k > 0.0 {
                least = least.min(1.0 / k);
            }
            turn += k * speed * 10.0 / n as f64;
            // The normal's derivative against a central difference.
            let (.., n0, n1) = o.at(t);
            let (.., na, _) = o.at(t - 1e-6);
            let (.., nb, _) = o.at(t + 1e-6);
            assert!((0..2).all(|k| ((nb[k] - na[k]) / 2e-6 - n1[k]).abs() < 1e-5));
            assert!((n0[0] * d[0] + n0[1] * d[1]).abs() < 1e-12);
        }
        assert!(least > 1.18 && least < 1.2, "{least}");
        assert!((turn - TAU).abs() < 1e-5, "{turn}");
        assert!((o.length() - 71.972_166_731).abs() < 1e-6, "{}", o.length());
        let mut jitter = Rng::new(5);
        let drum = Outline::Ellipse(Ellipse { a: 10.0, b: 6.0 });
        for (o, top, side) in [(&o, 1.0, 3f64.sqrt()), (&drum, 2.0, 1.0), (&drum, 1.0, 2.0)] {
            let base: Shape = prism(o, -6.0, 6.0).into();
            let truth = truth(o, 0.0, false, top, side, 1.0, 1.0, base.clone());
            // A band about the outline along its normal, (p + λ·n, z), Jacobian |(d + λ·n′) × n|.
            let (t0, t1) = o.range();
            let (n0, n1, n2) = (8, 240, 8);
            let (l0, l1, z0) = (-1.2 * top, 0.2, -1.2 * side);
            let mut got = 0.0;
            for i in 0..n0 {
                for j in 0..n1 {
                    for k in 0..n2 {
                        let l = l0 + (i as f64 + jitter.range(0.0, 1.0)) * (l1 - l0) / n0 as f64;
                        let t = t0 + (j as f64 + jitter.range(0.0, 1.0)) * (t1 - t0) / n1 as f64;
                        let z = z0 + (k as f64 + jitter.range(0.0, 1.0)) * -z0 / n2 as f64;
                        let (p, d, nn, n1) = o.at(t);
                        let q = [p[0] + l * nn[0], p[1] + l * nn[1], z];
                        if truth.contains(q) != crate::oracle::contains(&base, q) {
                            let dq = [d[0] + l * n1[0], d[1] + l * n1[1]];
                            got += (dq[0] * nn[1] - dq[1] * nn[0]).abs();
                        }
                    }
                }
            }
            got *= (l1 - l0) * (t1 - t0) * -z0 / (n0 * n1 * n2) as f64;
            let want = swept(false, top, side, o.length(), 1.0);
            assert!(
                (got - want).abs() < 0.03 * want,
                "{top} {side}: {got} {want}"
            );
        }
    }

    /// Each sloped rim's zone holds what the case says of the base, by a sample; the points the
    /// result must leave are left by the truth; each contact lies on the base's boundary with
    /// its outward normal; the volume the truth changes is within the case's bounds.
    #[test]
    fn sloped_rims_hold_their_closed_forms() {
        let mut rng = Rng::new(21);
        let mut seen = std::collections::BTreeSet::new();
        let mut jitter = Rng::new(2);
        while seen.len() < 6 {
            let (base, _, exact) = sloped_rim(&mut rng);
            let sound = exact.sound.unwrap();
            let Some(Limits::Swept { inner: truth, .. }) = sound.limits else {
                panic!("a swept truth");
            };
            let boss = sound.betti == [1, 0, 0];
            let key = format!("{boss} {:.3}", crate::oracle::bounds(&base).unwrap().1[0]);
            if !seen.insert(key) {
                continue;
            }
            for p in &sound.away {
                assert!(!truth.contains(*p), "{p:?}");
            }
            for (p, n) in &sound.contacts {
                let at = |d: f64| [0, 1, 2].map(|i| p[i] + d * n[i]);
                assert!(
                    truth.contains(at(-1e-6)) && !truth.contains(at(1e-6)),
                    "{p:?}"
                );
            }
            let zone: Shape = sound.zone.unwrap();
            let (lo, hi) = crate::oracle::bounds(&zone).unwrap();
            let n = [40, 40, 16];
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
            let (mut held, mut changed) = (0.0, 0.0);
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for k in 0..n[2] {
                        let q = [i, j, k].map(|x| x as f64 + jitter.range(0.0, 1.0));
                        let q = [0, 1, 2].map(|a| lo[a] + q[a] * (hi[a] - lo[a]) / n[a] as f64);
                        let inside = crate::oracle::contains(&base, q);
                        if inside {
                            held += cell;
                        }
                        if inside != truth.contains(q) {
                            changed += cell;
                        }
                    }
                }
            }
            let whole = if boss { sound.least } else { sound.most };
            let in_zone = whole - sound.outside;
            assert!((held - in_zone).abs() < 0.01 * in_zone, "{held} {in_zone}");
            let bound = sound.most - sound.least;
            assert!(
                changed > 0.05 * bound && changed < bound,
                "{changed} {bound}"
            );
        }
    }

    /// The elliptic foot and hole's stated area, less the blend's change, is the base's: the
    /// protocol's own areas of the plate box and of the elliptic prism (its perimeter from the
    /// conic segments, not the suite's quadrature), with the faces the two share taken off.
    #[test]
    fn the_elliptic_foot_and_hole_start_from_the_bases_area() {
        let mut rng = Rng::new(3);
        let mut seen = [false; 2];
        for _ in 0..16 {
            let (base, _, exact) = elliptic_foot_and_hole(&mut rng);
            let Shape::Bool(op, plate, other) = &base else {
                panic!("a boolean base")
            };
            let (Shape::Prim(plate), Shape::Prim(prism)) = (&**plate, &**other) else {
                panic!("two primitives")
            };
            let Primitive::Extrude { profile, .. } = prism else {
                panic!("an elliptic prism")
            };
            let Step::Act(f) = &exact.chain.as_ref().unwrap()[0] else {
                panic!("one act")
            };
            let Seg::Conic { a, apex, .. } = profile.loops[0][0] else {
                panic!("a quarter conic")
            };
            let e = Ellipse {
                a: a[0],
                b: apex[1],
            };
            let ab = PI * e.a * e.b;
            let (fillet, hole) = (f.act == Act::Fillet, *op == Op::Difference);
            seen[hole as usize] = true;
            // The plate is 4 deep; the well runs 1 past it each way, the boss stands 6 on it.
            let wall = |h: f64| elliptic_prism(e, 0.0, h).area() - 2.0 * ab;
            let want = if hole {
                plate.area() - 2.0 * ab + wall(4.0)
            } else {
                plate.area() + wall(6.0)
            };
            let got = exact.result_area.unwrap() - outside_change(fillet, f.size, e.length());
            assert!((got - want).abs() < 1e-9 * want, "{hole} {got} {want}");
        }
        assert_eq!(seen, [true, true]);
    }

    /// A round hole's rim rounded: the annulus and the wall lost, the quarter torus
    /// `2πs((R + s)π/2 − s)` gained; chamfered, the cone's band `π(2R + s)·√2·s` gained.
    #[test]
    fn a_round_holes_rim_changes_its_area_as_the_torus_and_cone_do() {
        let (rad, s) = (5.0, 1.2);
        let lost = PI * ((rad + s).ppowi(2) - rad * rad) + TAU * rad * s;
        let torus = TAU * s * ((rad + s) * FRAC_PI_2 - s);
        let got = outside_change(true, s, TAU * rad);
        assert!((got - (torus - lost)).abs() < 1e-12, "{got}");
        // The cone from radius R at depth s to R + s on the face: π(r₁ + r₂)·slant.
        let cone = PI * (2.0 * rad + s) * SQRT_2 * s;
        let got = outside_change(false, s, TAU * rad);
        assert!((got - (cone - lost)).abs() < 1e-12, "{got}");
    }
}
