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
/// under it; the draw at `b²/a` is at the limit, judged by these closed forms if it builds. A
/// chamfer's sizes at `b²/a`, a hair under and two at random are taken in turn.
pub(super) fn elliptic_prism_rim(r: &mut Rng, fillet: bool) -> FeatureDraw {
    let e = draw_ellipse(r);
    let h = r.range(4.0, 8.0);
    let most = e.tightest().min(0.45 * h);
    let kind = r.turn(4);
    let near = !fillet && e.tightest() < 0.45 * h;
    let size = match kind {
        0 if near => e.tightest(),
        1 if near => e.tightest() * (1.0 - 1e-6),
        _ => most * r.range(0.15, 0.9),
    };
    // The hair under is at the limit too where it lies within `10·ε` of it.
    let at = near && (kind == 0 || (kind == 1 && super::inside_the_band(e.tightest() - size)));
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
        variant: Some(if fillet {
            "fillets/elliptic-and-spline-rims"
        } else {
            "chamfers/elliptic-and-spline-rims"
        }),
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
/// ellipse. The three chamfers are taken in turn.
pub(super) fn spline_prism_rim(r: &mut Rng, fillet: bool) -> FeatureDraw {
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
    let kind = if fillet { 0 } else { 1 + r.turn(3) };
    let (fillet, top, side, feature) = match kind {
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
        variant: Some(if fillet {
            "fillets/elliptic-and-spline-rims"
        } else {
            "chamfers/elliptic-and-spline-rims"
        }),
        ..Default::default()
    };
    (base.clone(), feature, base.into(), exact)
}

/// An elliptic drum a 10, b 6, h 8, its top rim cut by `chamfer_two` at (2, 1) and (1, 2), the
/// face named the top or the wall, and at (√3, 1) and (1, √3): the forms a distance and an angle
/// from the named face give, `d2 = d1·tan(angle)`, at atan(1/2), atan 2, 30° and 60°. With `t`
/// across the top and `w` down the wall, both inside the least radius of curvature `b²/a = 3.6`,
/// Pappus with Hopf gives `V = πabh − ½·t·w·(L − 2π·t/3)` and the area
/// `2πab + L·h − (t·L − π·t²) − w·L + √(t² + w²)·(L − π·t)`, L by quadrature. The six are taken in
/// turn.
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
    let (d1, d2, on_top) = match r.turn(6) {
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
/// refused. The three are taken in turn.
pub(super) fn elliptic_chamfer_past_the_curvature(r: &mut Rng) -> FeatureDraw {
    let a = r.range(8.0, 12.0);
    let e = Ellipse {
        a,
        b: a * r.range(0.4, 0.6),
    };
    let h = 3.0 * e.tightest();
    let size = e.tightest() + [2e-5, 1e-3, 0.05][r.turn(3)];
    let base = elliptic_prism(e, 0.0, h);
    let t = r.range(0.0, TAU);
    let (p, ..) = e.at(t);
    let exact = Exact {
        variant: Some("chamfers/elliptic-and-spline-rims"),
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
/// turns the other way, so its offset is regular at any size. The boss and the hole are taken in
/// turn.
pub(super) fn elliptic_foot_and_hole(r: &mut Rng, fillet: bool) -> Drawn {
    let e = draw_ellipse(r);
    let hole = r.turn(2) == 1;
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
        variant: Some(if fillet {
            "fillets/elliptic-and-spline-rims"
        } else {
            "chamfers/elliptic-and-spline-rims"
        }),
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

/// The second derivatives at a parameter of an outline piece: the point's and the outward unit
/// normal's.
type Bends = Box<dyn Fn(f64) -> ([f64; 2], [f64; 2])>;

/// The second derivative of the outward unit normal `n = J·d/|d|`, `J(x, y) = (y, −x)`, from the
/// curve's first three derivatives: with `u = d/q`, `q = |d|` and `k = d·d″/q²`,
/// `u′ = (d″ − k d)/q` and `u″ = (d‴ − k′d − 2k d″ + k²d)/q`, `k′ = (|d″|² + d·d‴)/q² − 2k²`.
fn normal_bend(d: [f64; 2], dd: [f64; 2], ddd: [f64; 2]) -> [f64; 2] {
    let q2 = d[0] * d[0] + d[1] * d[1];
    let q = q2.sqrt();
    let k = (d[0] * dd[0] + d[1] * dd[1]) / q2;
    let k1 = (dd[0] * dd[0] + dd[1] * dd[1] + d[0] * ddd[0] + d[1] * ddd[1]) / q2 - 2.0 * k * k;
    let u2 = [0, 1].map(|i| (ddd[i] - k1 * d[i] - 2.0 * k * dd[i] + k * k * d[i]) / q);
    [u2[1], -u2[0]]
}

/// The third derivative of a uniform cubic B-spline with unit knot spacing at `t`: constant on
/// each span, the basis's `(−1, 3, −3, 1)` on its four control points.
fn uniform_cubic_third(sp: &Spline, t: f64) -> [f64; 2] {
    let span = (t.floor() as usize).clamp(3, sp.ctrl.len() - 1);
    let w = [-1.0, 3.0, -3.0, 1.0];
    std::array::from_fn(|k| (0..4).map(|i| w[i] * sp.ctrl[span - 3 + i][k]).sum())
}

/// What a sloped rim's round of radius `r` makes: the volume of the region `F` it fills (a boss's
/// foot) or takes (a hole's rim), the plan area of the slope it covers, the wall it covers, and
/// its own area. Over each span `[a, b]` of each piece the centre is `S = (c, slope(c_x) ± lift)`,
/// `c = p + r n` the outline offset by `r`, with `S′` and `S″` from the outline's own
/// derivatives. `F` lies between the round, the upright wall and the slope; by the divergence
/// theorem with the field `(0, 0, z)` its volume is the round's flux ([`round_flux_z`], taken
/// with `F`'s outward normal, toward the centre) and the slope's, `∓∫∫ slope dA` over the plan
/// between the edge and the slope's contact (down out of `F` above a foot, up out of it below a
/// rim); the wall adds nothing.
///
/// [`round_flux_z`]: crate::swept::round_flux_z
fn sloped_measures(
    pieces: &[Piece],
    bends: &[Bends],
    spans: &[Vec<f64>],
    r: f64,
    boss: bool,
) -> (f64, f64, f64, f64) {
    let up = if boss { 1.0 } else { -1.0 };
    let q = lift(1.0);
    let nu = [0.25 / q, 0.0, 1.0 / q];
    let (mut fill, mut plan, mut strip, mut round) = (0.0, 0.0, 0.0, 0.0);
    for ((at, _, _, _), (bend, cuts)) in pieces.iter().zip(bends.iter().zip(spans)) {
        let path = |t: f64| {
            let (p, d, n, n1) = at(t);
            let (dd, n2) = bend(t);
            let c = [p[0] + r * n[0], p[1] + r * n[1]];
            let c1 = [d[0] + r * n1[0], d[1] + r * n1[1]];
            let c2 = [dd[0] + r * n2[0], dd[1] + r * n2[1]];
            (
                [c[0], c[1], slope(c[0]) + up * lift(r)],
                [c1[0], c1[1], -c1[0] / 4.0],
                [c2[0], c2[1], -c2[0] / 4.0],
                [-n[0], -n[1], 0.0],
                [-up * nu[0], 0.0, -up * nu[2]],
                (p, d),
            )
        };
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let flux = crate::swept::integrate(
                |t| {
                    let (s, s1, s2, d1, d2, _) = path(t);
                    crate::swept::round_flux_z(r, s, s1, s2, d1, d2)
                },
                a,
                b,
            );
            // From the edge to the slope's contact, the centre's plan moved along `d2`'s.
            let band = |g: &dyn Fn(f64, f64) -> f64| {
                crate::swept::integrate(
                    |t| {
                        let (s, s1, _, _, d2, (p, d)) = path(t);
                        let o = [s[0] + r * d2[0], s[1]];
                        let across = [o[0] - p[0], o[1] - p[1]];
                        crate::swept::integrate(
                            |l| {
                                let along = [d[0] + l * (s1[0] - d[0]), d[1] + l * (s1[1] - d[1])];
                                let x = p[0] + l * across[0];
                                let y = p[1] + l * across[1];
                                g(x, y) * (along[0] * across[1] - along[1] * across[0]).abs()
                            },
                            0.0,
                            1.0,
                        )
                    },
                    a,
                    b,
                )
            };
            fill += -flux - up * band(&|x, _| slope(x));
            plan += band(&|_, _| 1.0);
            strip += crate::swept::integrate(
                |t| {
                    let (s, .., (p, d)) = path(t);
                    (s[2] - slope(p[0])).abs() * d[0].hypot(d[1])
                },
                a,
                b,
            );
            round += crate::swept::round_area(
                r,
                |t| {
                    let (_, s1, s2, d1, d2, _) = path(t);
                    (s1, s2, d1, d2)
                },
                a,
                b,
            );
        }
    }
    (fill, plan, strip, round)
}

/// `∫ x ds` along an outline's pieces, span by span.
fn outline_x_ds(pieces: &[Piece], spans: &[Vec<f64>]) -> f64 {
    pieces
        .iter()
        .zip(spans)
        .flat_map(|((at, ..), cuts)| {
            cuts.windows(2).map(move |w| {
                crate::swept::integrate(
                    |t| {
                        let (p, d, ..) = at(t);
                        p[0] * d[0].hypot(d[1])
                    },
                    w[0],
                    w[1],
                )
            })
        })
        .sum()
}

/// A sloped rim's outline of `kind`: 0 the bean, 1 the circle ⌀6, 2 the 14 × 6 slot. Each piece,
/// its loop, its second derivatives and the spans it is smooth on.
type SlopedOutline = (Vec<Piece>, Vec<Seg>, Vec<Bends>, Vec<Vec<f64>>);

fn sloped_outline(kind: u64) -> SlopedOutline {
    match kind {
        0 => {
            let sp = bean();
            let o = Outline::Spline(sp.clone());
            let (t0, t1) = o.range();
            let lp = o.outline();
            let bend: Bends = Box::new(move |t| {
                let (_, d, dd) = uniform_cubic(&sp, t);
                (dd, normal_bend(d, dd, uniform_cubic_third(&sp, t)))
            });
            let knots = (t0 as usize..=t1 as usize).map(|k| k as f64).collect();
            (
                vec![(Box::new(move |t| o.at(t)), t0, t1, true)],
                lp,
                vec![bend],
                vec![knots],
            )
        }
        1 => {
            let o = Outline::Ellipse(Ellipse { a: 3.0, b: 3.0 });
            let lp = o.outline();
            let bend: Bends = Box::new(|t: f64| {
                let (sn, co) = t.psin_cos();
                ([-3.0 * co, -3.0 * sn], [-co, -sn])
            });
            (
                vec![(Box::new(move |t| o.at(t)), 0.0, TAU, true)],
                lp,
                vec![bend],
                vec![vec![0.0, TAU]],
            )
        }
        _ => {
            let (pieces, lp) = stadium(4.0, 3.0);
            // By arc length: on a half circle of curvature κ, p″ = −κn and n″ = −κ²n.
            let bends = (0..4)
                .map(|k| -> Bends {
                    let kappa = if k % 2 == 1 { 1.0 / 3.0 } else { 0.0 };
                    let at = stadium(4.0, 3.0).0.swap_remove(k).0;
                    Box::new(move |t| {
                        let (_, _, n, _) = at(t);
                        (
                            [-kappa * n[0], -kappa * n[1]],
                            [-kappa * kappa * n[0], -kappa * kappa * n[1]],
                        )
                    })
                })
                .collect();
            let spans = pieces.iter().map(|p| vec![p.1, p.2]).collect();
            (pieces, lp, bends, spans)
        }
    }
}

/// `fillets/sloped-rims`: a block whose top is the slope `z = 7.5 − x/4`, with a boss standing
/// through the slope or a hole through it, on the bean, a circle ⌀6 or a 14 × 6 slot, the edge
/// where the upright wall meets the slope rounded 1. The ball's centre curve is the outline
/// offset by `r`, lifted `r·√(1 + 1/16)` off the slope, so every blend point is known (the
/// truth), and the volume and area are the suite's quadrature along it ([`sloped_measures`]):
/// the base's by the outline's area and first moment, the round's by the divergence theorem. Each
/// outline, with a boss and with a hole, is taken in turn.
pub(super) fn sloped_rim(rng: &mut Rng) -> Drawn {
    let r = 1.0;
    let [outline, through] = rng.turns([3, 2]);
    let boss = through == 0;
    let (pieces, lp, bends, spans) = sloped_outline(outline as u64);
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
    let block_a = block.area();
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
    let truth = sloped_truth(&pieces, r, boss, base.clone());
    let q = lift(1.0);
    // The base's area: the block's bottom, its two trapezoid sides, its ends and its slope, less
    // the slope over the outline; a boss adds its wall above the slope and its top, a hole its
    // wall below the slope and takes its floor. Along the outline, `∫ slope ds = 7.5 L − ∫x ds/4`.
    let len = profile.perimeter();
    let x_ds = outline_x_ds(&pieces, &spans);
    let along = 7.5 * len - x_ds / 4.0;
    let base_a = if boss {
        block_a - area * q + tall * len - along + area
    } else {
        block_a - area * q - area + along
    };
    let (fill, plan, strip, round) = sloped_measures(&pieces, &bends, &spans, r, boss);
    let volume = if boss { whole + fill } else { whole - fill };
    let result_area = base_a - q * plan - strip + round;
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
        result_volume: Some(volume),
        result_area: Some(result_area),
        truth: Some(truth),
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

    /// Each sloped rim's round against the tube formula (Pappus–Guldin with the curvature's
    /// correction: Gray, *Tubes*, ch. 1), `∫ (A|S′| − M·S″/|S′|) dt`, its section in the plane
    /// square to the centre's path by rays from the centre past the ball to the wall (by Newton's
    /// method on the outline) or to the slope, split at the edge: a method apart from the
    /// divergence theorem [`sloped_measures`] uses. Its areas against meshes: the ball's arc,
    /// the slope's band by the shoelace sum of the contact curve less the outline's area, the
    /// wall's strip by its polyline. The case's measures are the base's and these.
    #[test]
    fn sloped_rims_meet_the_tube_formula_and_their_meshes() {
        let r = 1.0;
        let q = lift(1.0);
        let nu = [0.25 / q, 0.0, 1.0 / q];
        for kind in 0..3 {
            for boss in [true, false] {
                let (pieces, lp, bends, spans) = sloped_outline(kind);
                let up = if boss { 1.0 } else { -1.0 };
                let (fill, plan, strip, round) = sloped_measures(&pieces, &bends, &spans, r, boss);
                let mut tube = 0.0;
                let (mut arcs, mut shoelace, mut poly, mut x_poly) = (0.0, 0.0, 0.0, 0.0);
                for ((at, t0, t1, closed), (bend, cuts)) in
                    pieces.iter().zip(bends.iter().zip(&spans))
                {
                    // A closed outline runs on round its start, where a foot may lie.
                    let at = |t: f64| {
                        if *closed {
                            at(t0 + (t - t0).rem_euclid(t1 - t0))
                        } else {
                            at(t)
                        }
                    };
                    let path = |t: f64| {
                        let (p, d, n, n1) = at(t);
                        let (dd, n2) = bend(t);
                        let c = [p[0] + r * n[0], p[1] + r * n[1]];
                        let c1 = [d[0] + r * n1[0], d[1] + r * n1[1]];
                        let c2 = [dd[0] + r * n2[0], dd[1] + r * n2[1]];
                        (
                            [c[0], c[1], slope(c[0]) + up * lift(r)],
                            [c1[0], c1[1], -c1[0] / 4.0],
                            [c2[0], c2[1], -c2[0] / 4.0],
                            [-n[0], -n[1], 0.0],
                            [-up * nu[0], 0.0, -up * nu[2]],
                        )
                    };
                    let section = |t: f64| {
                        let (c, c1, c2, d1, d2) = path(t);
                        let l = c1.iter().map(|v| v * v).sum::<f64>().sqrt();
                        let k = d1.iter().zip(&d2).map(|(a, b)| a * b).sum::<f64>();
                        let e2 = [0, 1, 2].map(|i| d2[i] - k * d1[i]);
                        let el = e2.iter().map(|v| v * v).sum::<f64>().sqrt();
                        let e2 = e2.map(|v| v / el);
                        let theta = k.pacos();
                        let dir = |a: f64| {
                            let (sn, co) = a.psin_cos();
                            [0, 1, 2].map(|i| co * d1[i] + sn * e2[i])
                        };
                        // The edge's point in the section, and its angle from d1.
                        let edge = |tau: f64| {
                            let (p, ..) = at(tau);
                            [p[0], p[1], slope(p[0])]
                        };
                        let g = |tau: f64| (0..3).map(|i| (edge(tau)[i] - c[i]) * c1[i]).sum();
                        let tau = crate::swept::brent(g, t - 0.5, t + 0.5, 1e-15).expect("a foot");
                        let foot = [0, 1, 2].map(|i| edge(tau)[i] - c[i]);
                        let fe = foot.iter().zip(&e2).map(|(a, b)| a * b).sum::<f64>();
                        let fd = foot.iter().zip(&d1).map(|(a, b)| a * b).sum::<f64>();
                        let split = fe.patan2(fd);
                        let to_slope = |a: f64| {
                            let u = dir(a);
                            (7.5 - c[0] / 4.0 - c[2]) / (u[2] + u[0] / 4.0)
                        };
                        let to_wall = |a: f64| {
                            let u = dir(a);
                            let x = crate::swept::newton(
                                |[tau, s]: [f64; 2]| {
                                    let (p, ..) = at(tau);
                                    [c[0] + s * u[0] - p[0], c[1] + s * u[1] - p[1]]
                                },
                                [t, r],
                                1e-13,
                            )
                            .expect("a ray to the wall");
                            x[1]
                        };
                        let mut area = 0.0;
                        let mut moment = [0.0; 3];
                        for (lo, hi, len) in [
                            (0.0, split, &to_wall as &dyn Fn(f64) -> f64),
                            (split, theta, &to_slope),
                        ] {
                            area +=
                                crate::swept::gauss(&|a| (len(a).powi(2) - r * r) / 2.0, lo, hi, 4);
                            for (m, slot) in moment.iter_mut().enumerate() {
                                *slot += crate::swept::gauss(
                                    &|a| (len(a).powi(3) - r * r * r) / 3.0 * dir(a)[m],
                                    lo,
                                    hi,
                                    4,
                                );
                            }
                        }
                        area * l - (0..3).map(|i| moment[i] * c2[i]).sum::<f64>() / l
                    };
                    for w in cuts.windows(2) {
                        let panels = ((w[1] - w[0]) * 8.0).ceil() as usize;
                        tube += crate::swept::gauss(&section, w[0], w[1], panels);
                        let ball = |t: f64, l: f64| {
                            let (c, _, _, d1, d2) = path(t);
                            let k = d1.iter().zip(&d2).map(|(a, b)| a * b).sum::<f64>();
                            let e2 = [0, 1, 2].map(|i| d2[i] - k * d1[i]);
                            let el = e2.iter().map(|v| v * v).sum::<f64>().sqrt();
                            let (sn, co) = (l * k.pacos()).psin_cos();
                            [0, 1, 2].map(|i| c[i] + r * (co * d1[i] + sn * e2[i] / el))
                        };
                        let n = ((w[1] - w[0]) * 64.0).ceil() as usize;
                        arcs += crate::swept::mesh_area(&ball, w[0], w[1], n, 64);
                        // The contact curve's shoelace sum and the wall strip's trapezoids
                        // along polylines of 2048 and 4096 steps, extrapolated (Richardson).
                        let contact = |t: f64| {
                            let (c, ..) = path(t);
                            [c[0] - up * r * nu[0], c[1]]
                        };
                        let wall = |t: f64| {
                            let (c, ..) = path(t);
                            let (p, ..) = at(t);
                            ([p[0], p[1]], (c[2] - slope(p[0])).abs())
                        };
                        let sums = |n: usize| {
                            let (mut lace, mut strip) = (0.0, 0.0);
                            for i in 0..n {
                                let ta = w[0] + (w[1] - w[0]) * i as f64 / n as f64;
                                let tb = w[0] + (w[1] - w[0]) * (i + 1) as f64 / n as f64;
                                let (a, b) = (contact(ta), contact(tb));
                                lace += (a[0] * b[1] - b[0] * a[1]) / 2.0;
                                let ((pa, ha), (pb, hb)) = (wall(ta), wall(tb));
                                strip += (pa[0] - pb[0]).hypot(pa[1] - pb[1]) * (ha + hb) / 2.0;
                            }
                            (lace, strip)
                        };
                        let ((l1, s1), (l2, s2)) = (sums(2048), sums(4096));
                        shoelace += (4.0 * l2 - l1) / 3.0;
                        poly += (4.0 * s2 - s1) / 3.0;
                        // `∫ x ds` along the outline, for the base's walls.
                        let xs = |n: usize| {
                            (0..n)
                                .map(|i| {
                                    let (pa, ..) = at(w[0] + (w[1] - w[0]) * i as f64 / n as f64);
                                    let (pb, ..) =
                                        at(w[0] + (w[1] - w[0]) * (i + 1) as f64 / n as f64);
                                    (pa[0] + pb[0]) / 2.0 * (pa[0] - pb[0]).hypot(pa[1] - pb[1])
                                })
                                .sum::<f64>()
                        };
                        x_poly += (4.0 * xs(4096) - xs(2048)) / 3.0;
                    }
                }
                let rel = |a: f64, b: f64| (a - b).abs() / b.abs();
                let key = format!("{kind} {boss}");
                assert!(rel(tube, fill) < 1e-9, "{key}: {tube} {fill}");
                assert!(rel(arcs, round) < 1e-9, "{key}: {arcs} {round}");
                let inside = Profile { loops: vec![lp] }.area();
                assert!(
                    rel(shoelace - inside, plan) < 1e-9,
                    "{key}: {shoelace} {plan}"
                );
                assert!(rel(poly, strip) < 1e-9, "{key}: {poly} {strip}");
                let x_ds = outline_x_ds(&pieces, &spans);
                assert!((x_poly - x_ds).abs() < 1e-9, "{key}: {x_poly} {x_ds}");
            }
        }
    }

    /// The elliptic foot and hole's stated area, less the blend's change, is the base's: the
    /// protocol's own areas of the plate box and of the elliptic prism (its perimeter from the
    /// conic segments, not the suite's quadrature), with the faces the two share taken off.
    #[test]
    fn the_elliptic_foot_and_hole_start_from_the_bases_area() {
        let mut rng = Rng::new(3);
        let mut seen = [false; 2];
        for i in 0..16 {
            rng.at_case(i / 2);
            let (base, _, exact) = elliptic_foot_and_hole(&mut rng, i % 2 == 0);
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

    /// An elliptic prism `h` high, its top rim rounded `top` or chamfered `top` across the top and
    /// `side` down the wall, as flat faces on `n` points round the ellipse and `n/16` across the
    /// blend: the bottom and the top's inner offset by the shoelace sum, the wall's strip below
    /// the blend by the polygon's perimeter, and the blend as triangles between its sections.
    fn meshed_rim_area(e: Ellipse, h: f64, fillet: bool, top: f64, side: f64, n: usize) -> f64 {
        let m = n / 16;
        let polygon = |pts: &[[f64; 2]]| -> (f64, f64) {
            (0..pts.len()).fold((0.0, 0.0), |(a, l), i| {
                let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
                (
                    a + 0.5 * (p[0] * q[1] - q[0] * p[1]),
                    l + (q[0] - p[0]).hypot(q[1] - p[1]),
                )
            })
        };
        let at = |i: usize| e.at(TAU * i as f64 / n as f64);
        let outline: Vec<[f64; 2]> = (0..n).map(|i| at(i).0).collect();
        let inner: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let (p, _, nn, _) = at(i);
                [p[0] - top * nn[0], p[1] - top * nn[1]]
            })
            .collect();
        let (bottom, perimeter) = polygon(&outline);
        let mut area = bottom + polygon(&inner).0 + perimeter * (h - side);
        // The blend's point at (i, j): across the round from the wall up to the top, or along
        // the chamfer's line from the wall to the top.
        let point = |i: usize, j: usize| -> [f64; 3] {
            let (p, _, nn, _) = at(i % n);
            let u = j as f64 / m as f64;
            if fillet {
                let (sn, cs) = (FRAC_PI_2 * u).psin_cos();
                let k = top * (cs - 1.0);
                [p[0] + k * nn[0], p[1] + k * nn[1], h - top + top * sn]
            } else {
                let k = -top * u;
                [p[0] + k * nn[0], p[1] + k * nn[1], h - side + side * u]
            }
        };
        let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let w = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            0.5 * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt()
        };
        for i in 0..n {
            for j in 0..m {
                let (p, q) = (point(i, j), point(i + 1, j + 1));
                area += tri(p, point(i + 1, j), q) + tri(p, q, point(i, j + 1));
            }
        }
        area
    }

    /// The elliptic prism's rim and the elliptic drum's chamfers by two distances: each draw's
    /// stated area against [`meshed_rim_area`] at two sizes, the error's leading h² term taken
    /// out (Richardson), to a part in 10⁹.
    #[test]
    fn elliptic_rims_areas_meet_their_meshes() {
        let mut rng = Rng::new(7);
        let mut seen = [0; 3];
        for k in 0..36 {
            rng.at_case(k / 4);
            let (base, f, _, exact) = if k % 2 == 0 {
                elliptic_prism_rim(&mut rng, k % 4 == 0)
            } else {
                elliptic_drum_chamfer_two(&mut rng)
            };
            let Primitive::Extrude {
                profile, height, ..
            } = &base
            else {
                panic!("an elliptic prism")
            };
            let Seg::Conic { a, apex, .. } = profile.loops[0][0] else {
                panic!("a quarter conic")
            };
            let e = Ellipse {
                a: a[0],
                b: apex[1],
            };
            let h = *height;
            let (top, side) = match f.act {
                Act::ChamferTwo if f.points[1] == [0.0, 0.0, h] => (f.size, f.radii[0]),
                Act::ChamferTwo => (f.radii[0], f.size),
                _ => (f.size, f.size),
            };
            let fillet = f.act == Act::Fillet;
            seen[if fillet {
                0
            } else if f.act == Act::Chamfer {
                1
            } else {
                2
            }] += 1;
            let coarse = meshed_rim_area(e, h, fillet, top, side, 1024);
            let fine = meshed_rim_area(e, h, fillet, top, side, 2048);
            let mesh = (4.0 * fine - coarse) / 3.0;
            let area = exact.result_area.unwrap();
            assert!(
                (area - mesh).abs() < 1e-9 * area,
                "{k} {:?} {top} {side}: {area} against {mesh}",
                f.act
            );
        }
        assert!(seen.iter().all(|&c| c > 0), "{seen:?}");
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

    /// Each sloped rim's base, face by face and apart from the profile's own measures: the
    /// block's bottom, sides, ends and slope in closed form; the outline as a polygon of 4096 and
    /// 8192 steps, extrapolated (Richardson), for the slope it pierces (`√(17/16)` times the
    /// shoelace area), the boss's top or the hole's floor, the wall's trapezoids up to 16 or down
    /// to the floor, and the base's volume by the polygon's area and first moment (`∫∫ x dA`
    /// by `∮ x² dy / 2`). The case's volume and area, less the round's measures, are these.
    #[test]
    fn sloped_rims_bases_meet_their_faces() {
        let r = 1.0;
        let q = lift(1.0);
        for i in 0..6 {
            let (kind, boss) = ((i % 3) as u64, i / 3 == 0);
            let mut rng = Rng::new(i as u64);
            rng.at_case(i);
            let (_, _, exact) = sloped_rim(&mut rng);
            let (pieces, lp, bends, spans) = sloped_outline(kind);
            let (lo, hi) = Profile { loops: vec![lp] }.bounds();
            let (bx, by) = (lo[0].abs().max(hi[0]) + 6.0, lo[1].abs().max(hi[1]) + 6.0);
            // The polygon's area, its `∫∫ x dA` and its walls' areas, at n steps a piece.
            let poly = |n: usize| {
                let (mut a, mut mx, mut up, mut down) = (0.0, 0.0, 0.0, 0.0);
                for (at, t0, t1, _) in &pieces {
                    for i in 0..n {
                        let (p, ..) = at(t0 + (t1 - t0) * i as f64 / n as f64);
                        let (w, ..) = at(t0 + (t1 - t0) * (i + 1) as f64 / n as f64);
                        a += (p[0] * w[1] - w[0] * p[1]) / 2.0;
                        // ∮ x² dy / 2 along the chord, exact for a straight piece.
                        mx += (p[0] * p[0] + p[0] * w[0] + w[0] * w[0]) / 6.0 * (w[1] - p[1]);
                        let ds = (w[0] - p[0]).hypot(w[1] - p[1]);
                        let h = (slope(p[0]) + slope(w[0])) / 2.0;
                        up += (16.0 - h) * ds;
                        down += h * ds;
                    }
                }
                [a, mx, up, down]
            };
            let (p1, p2) = (poly(4096), poly(8192));
            let [a, mx, up, down] = [0, 1, 2, 3].map(|k| (4.0 * p2[k] - p1[k]) / 3.0);
            let block = 4.0 * bx * by + 2.0 * 15.0 * bx + 2.0 * by * 15.0 + q * 4.0 * bx * by;
            let block_v = 4.0 * bx * by * 7.5;
            let under = 7.5 * a - mx / 4.0;
            let (base_a, base_v) = if boss {
                (block - q * a + up + a, block_v + 16.0 * a - under)
            } else {
                (block - q * a + down - a, block_v - under)
            };
            let (fill, plan, strip, round) = sloped_measures(&pieces, &bends, &spans, r, boss);
            let area = exact.result_area.unwrap() + q * plan + strip - round;
            let volume = exact.result_volume.unwrap() - if boss { fill } else { -fill };
            let key = format!("{kind} {boss}");
            assert!(
                (area - base_a).abs() < 1e-12 * base_a,
                "{key}: {area} {base_a}"
            );
            assert!(
                (volume - base_v).abs() < 1e-12 * base_v,
                "{key}: {volume} {base_v}"
            );
        }
    }
}
