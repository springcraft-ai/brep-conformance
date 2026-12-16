//! Blends on spline faces (§1i): rounds and chamfers where a face is the side of an extruded or
//! revolved periodic spline loop. The suite evaluates each spline exactly, from its own uniform
//! cubic B-spline basis; finds the ball's centre by root-finding on the two faces offset by the
//! radius (Brent's method, or Newton's for two unknowns); and finds the volume a blend takes or
//! fills from its section, by Green's theorem round the section's boundary and, for a turned
//! section, Pappus's theorem. Each quadrature runs over the spline's knot spans, where it is a
//! polynomial, so it is exact to rounding.
//!
//! Every loop here is the bean: the periodic cubic on ten control points of (14 cos t, 8 sin t +
//! 5 cos 2t), a closed outline whose top is dented, so it turns both ways.

use super::rolling::blend;
use super::*;
use crate::swept::{self, Section, Spine, Sweep, Truth, brent, integrate, integrate2, newton};
use std::f64::consts::SQRT_2;

type P2 = [f64; 2];

fn sub2(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot2(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross2(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn len2(a: P2) -> f64 {
    dot2(a, a).sqrt()
}

/// A closed periodic cubic B-spline on uniform knots: its parameter `t` runs over [0, n) for `n`
/// control points, and the span ⌊t⌋ = i is weighted on control points i to i + 3, counted round.
/// This is the protocol's spline of degree 3 on knots 0, 1, …, n + 6 with the first three control
/// points repeated at the end, at `t + 3`.
#[derive(Clone, Debug)]
pub(super) struct Loop {
    ctrl: Vec<P2>,
}

impl Loop {
    /// The bean: control points `(14 cos tₖ, 8 sin tₖ + 5 cos 2tₖ)`, `tₖ = 2πk/10`.
    pub(super) fn bean() -> Loop {
        let ctrl = (0..10)
            .map(|k| {
                let t = TAU * k as f64 / 10.0;
                [14.0 * t.pcos(), 8.0 * t.psin() + 5.0 * (2.0 * t).pcos()]
            })
            .collect();
        Loop { ctrl }
    }

    /// The loop with each control point mapped by `f`, which must be affine, so that the curve is
    /// mapped alike.
    fn mapped(&self, f: impl Fn(P2) -> P2) -> Loop {
        Loop {
            ctrl: self.ctrl.iter().map(|&p| f(p)).collect(),
        }
    }

    fn n(&self) -> f64 {
        self.ctrl.len() as f64
    }

    /// The point, first and second derivative at `t`, from the uniform cubic B-spline basis on
    /// its span (C. de Boor, *A Practical Guide to Splines*, 1978, ch. IX).
    fn at(&self, t: f64) -> [P2; 3] {
        let n = self.ctrl.len();
        let t = t.rem_euclid(self.n());
        let i = (t.floor() as usize).min(n - 1);
        let u = t - i as f64;
        let (u2, u3, v) = (u * u, u * u * u, 1.0 - u);
        let b = [
            v * v * v / 6.0,
            (3.0 * u3 - 6.0 * u2 + 4.0) / 6.0,
            (-3.0 * u3 + 3.0 * u2 + 3.0 * u + 1.0) / 6.0,
            u3 / 6.0,
        ];
        let d = [
            -0.5 * v * v,
            0.5 * (3.0 * u2 - 4.0 * u),
            0.5 * (-3.0 * u2 + 2.0 * u + 1.0),
            0.5 * u2,
        ];
        let dd = [v, 3.0 * u - 2.0, 1.0 - 3.0 * u, u];
        let mut out = [[0.0; 2]; 3];
        for k in 0..4 {
            let p = self.ctrl[(i + k) % n];
            for (o, w) in out.iter_mut().zip([b[k], d[k], dd[k]]) {
                o[0] += w * p[0];
                o[1] += w * p[1];
            }
        }
        out
    }

    fn point(&self, t: f64) -> P2 {
        self.at(t)[0]
    }

    /// The third derivative at `t`, constant on each knot span.
    fn third(&self, t: f64) -> P2 {
        let n = self.ctrl.len();
        let t = t.rem_euclid(self.n());
        let i = (t.floor() as usize).min(n - 1);
        let w = [-1.0, 3.0, -3.0, 1.0];
        let mut out = [0.0; 2];
        for (k, wk) in w.iter().enumerate() {
            let p = self.ctrl[(i + k) % n];
            out[0] += wk * p[0];
            out[1] += wk * p[1];
        }
        out
    }

    /// The unit normal to the left of the direction of travel, into a counter-clockwise loop.
    fn inward(&self, t: f64) -> P2 {
        let d = self.at(t)[1];
        let l = len2(d);
        [-d[1] / l, d[0] / l]
    }

    /// The signed curvature: positive where the loop turns left.
    fn curvature(&self, t: f64) -> f64 {
        let [_, d, dd] = self.at(t);
        cross2(d, dd) / len2(d).powi(3)
    }

    /// The protocol's form of the loop.
    pub(super) fn spline(&self) -> Spline {
        let n = self.ctrl.len();
        let mut ctrl = self.ctrl.clone();
        ctrl.extend_from_within(..3);
        Spline::new(3, (0..n + 7).map(|k| k as f64).collect(), ctrl)
    }

    /// The loop as a profile.
    pub(super) fn profile(&self) -> Profile {
        Profile {
            loops: vec![vec![Seg::Spline(self.spline())]],
        }
    }

    /// ∫ g(t) dt from `a` to `b` (either way round, and past the ends of [0, n), which the loop
    /// runs on through), each knot span by itself, where `g` is smooth.
    fn along(&self, g: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
        if b < a {
            return -self.along(g, b, a);
        }
        let mut sum = 0.0;
        let mut lo = a;
        while lo < b {
            let hi = (lo.floor() + 1.0).min(b);
            if hi > lo {
                sum += integrate(&g, lo, hi);
            }
            lo = hi;
        }
        sum
    }

    /// ½∮(x dy − y dx) from `a` to `b`: the area term of the loop's part over [a, b].
    fn area_term(&self, a: f64, b: f64) -> f64 {
        self.along(
            |t| {
                let [p, d, _] = self.at(t);
                0.5 * cross2(p, d)
            },
            a,
            b,
        )
    }

    /// ∫ x² dy from `a` to `b`: the turned-volume term of the part over [a, b], with x the
    /// distance from the axis (π times it is the volume by Pappus's theorem and Green's).
    fn turned_term(&self, a: f64, b: f64) -> f64 {
        self.along(
            |t| {
                let [p, d, _] = self.at(t);
                p[0] * p[0] * d[1]
            },
            a,
            b,
        )
    }

    /// The length of the part over [a, b].
    fn length(&self, a: f64, b: f64) -> f64 {
        self.along(|t| len2(self.at(t)[1]), a, b)
    }

    /// `∫ x ds` over the part over [a, b]: 2π times it is the area that part sweeps turned about
    /// the y axis (Pappus's theorem).
    fn turned_length(&self, a: f64, b: f64) -> f64 {
        self.along(|t| self.point(t)[0] * len2(self.at(t)[1]), a, b)
    }

    /// Each `t` in [0, n) where `g(t)` changes sign, from a scan in steps of 1/64 refined by
    /// Brent's method.
    fn roots(&self, g: impl Fn(f64) -> f64) -> Vec<f64> {
        let steps = self.ctrl.len() * 64;
        let h = self.n() / steps as f64;
        (0..steps)
            .filter_map(|i| {
                let (a, b) = (h * i as f64, h * (i + 1) as f64);
                let (ga, gb) = (g(a), g(b));
                ((ga > 0.0) != (gb > 0.0)).then(|| brent(&g, a, b, 1e-15).unwrap())
            })
            .collect()
    }

    /// The first `t` past `from`, going `dir` (±1), where `g` changes sign, within a span of the
    /// loop: a scan in steps of 1/256 refined by Brent's method.
    fn first(&self, g: impl Fn(f64) -> f64, from: f64, dir: f64) -> f64 {
        let h = dir / 256.0;
        let from = from + h * 1e-6;
        let start = g(from) > 0.0;
        for i in 0..1024 {
            let (a, b) = (from + h * i as f64, from + h * (i + 1) as f64);
            if (g(b) > 0.0) != start {
                return brent(&g, a, b, 1e-15).expect("a sign change brackets a root");
            }
        }
        panic!("no root within four spans of {from}");
    }
}

/// The point of the protocol's spline at the same place, for the tests.
#[cfg(test)]
fn protocol_point(lp: &Loop, t: f64) -> P2 {
    Seg::Spline(lp.spline()).eval(t / lp.n()).0
}

/// A blend's section in a plane square to its edge, worked in that plane's coordinates.
#[derive(Clone, Copy, Debug)]
pub(super) enum Cut {
    /// A rolling ball of this radius.
    Round(f64),
    /// A chamfer this far from the edge along the first face and the second.
    Chamfer(f64, f64),
}

impl Cut {
    fn size(self) -> f64 {
        match self {
            Cut::Round(r) | Cut::Chamfer(r, _) => r,
        }
    }
}

/// Where a blend touches the two faces in a plane square to its edge, with its pole: the ball's
/// centre for a round, the edge for a chamfer.
#[derive(Clone, Copy, Debug)]
struct Contacts {
    pole: P2,
    on_first: P2,
    on_second: P2,
    /// The second face's contact as the loop's parameter.
    t_second: f64,
}

/// The farthest a section reaches from its pole: past each of `points` and of the loop's part
/// over [a, b], by a hundredth more.
fn reach(pole: P2, points: &[P2], lp: &Loop, a: f64, b: f64) -> f64 {
    let along = (0..=64)
        .map(|k| len2(sub2(lp.point(a + (b - a) * k as f64 / 64.0), pole)))
        .fold(0.0, f64::max);
    1.01 * points
        .iter()
        .map(|&p| len2(sub2(p, pole)))
        .fold(along, f64::max)
}

/// The arc term `∫ x² dy` along the circle of radius `r` about `c` from `p` to `q` the short way.
fn arc_turned(c: P2, r: f64, p: P2, q: P2) -> f64 {
    let (a, w) = arc_angles(c, p, q);
    integrate(
        |s| {
            let cs = s.pcos();
            let x = c[0] + r * cs;
            x * x * r * cs
        },
        a,
        a + w,
    )
}

/// The arc term `½∮(x dy − y dx)` along the circle of radius `r` about `c` from `p` to `q` the
/// short way, in closed form: `x dy − y dx = r² + r(c₀ cos s + c₁ sin s)` at angle `s`.
fn arc_area(c: P2, r: f64, p: P2, q: P2) -> f64 {
    let (a, w) = arc_angles(c, p, q);
    let b = a + w;
    0.5 * (r * r * w + r * (c[0] * (b.psin() - a.psin()) - c[1] * (b.pcos() - a.pcos())))
}

/// The angle of `p` about `c`, and the turn from it to `q` the short way.
fn arc_angles(c: P2, p: P2, q: P2) -> (f64, f64) {
    let a = (p[1] - c[1]).patan2(p[0] - c[0]);
    let b = (q[1] - c[1]).patan2(q[0] - c[0]);
    let mut w = b - a;
    if w > PI {
        w -= TAU;
    } else if w < -PI {
        w += TAU;
    }
    (a, w)
}

/// `∫ x ds` along the circle of radius `r` about `c` from `p` to `q` the short way, in closed
/// form: `r ∫ (c₀ + r cos s) ds` over the turn, which is positive where x is.
fn arc_length_turned(c: P2, r: f64, p: P2, q: P2) -> f64 {
    let (a, w) = arc_angles(c, p, q);
    let b = a + w;
    (r * (c[0] * w + r * (b.psin() - a.psin()))).abs()
}

/// `∫ x ds` along the straight segment from `p` to `q`.
fn chord_length_turned(p: P2, q: P2) -> f64 {
    len2(sub2(q, p)) * 0.5 * (p[0] + q[0])
}

/// `∫ x² dy` along the straight segment from `p` to `q`, in closed form.
fn chord_turned(p: P2, q: P2) -> f64 {
    let dx = q[0] - p[0];
    (q[1] - p[1]) * (p[0] * p[0] + p[0] * dx + dx * dx / 3.0)
}

/// `½(x dy − y dx)` along the straight segment from `p` to `q`.
fn chord_area(p: P2, q: P2) -> f64 {
    0.5 * cross2(p, q)
}

/// `(a cos φ, a sin φ, b)`: a vector of the meridian turned to the half-plane at φ.
fn turned3(v: P2, phi: f64) -> Vec3 {
    let (s, c) = phi.psin_cos();
    [v[0] * c, v[0] * s, v[1]]
}

// ---------------------------------------------------------------------------------------------
// fillets/turned-spline-rim

/// A ring turned from the bean scaled by 2/7 into ρ ∈ [4, 12], z ∈ [1.8, 6.7] (its control points
/// span ρ from 4 to 12 exactly), cut by the plane through its middle height, which meets its
/// meridian in two points: the rims' circles. Below the plane it is a ring with two convex rims;
/// above, united with a plate whose top is the plane, it stands on two concave feet.
struct TurnedRim {
    meridian: Loop,
    /// The plane's height.
    h: f64,
    /// The meridian's parameter at the outer and the inner rim.
    rims: [f64; 2],
}

/// The plate the half ring above the plane stands on, its top the plane at `h`.
fn rim_plate(h: f64) -> Primitive {
    axis_box([-16.0, -16.0, h - 3.0], [16.0, 16.0, h])
}

impl TurnedRim {
    fn new() -> TurnedRim {
        let meridian = Loop::bean().mapped(|p| [8.0 + p[0] * 2.0 / 7.0, 5.0 + p[1] * 2.0 / 7.0]);
        let heights: Vec<f64> = meridian
            .roots(|t| meridian.at(t)[1][1])
            .into_iter()
            .map(|t| meridian.point(t)[1])
            .collect();
        let lo = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let h = 0.5 * (lo + hi);
        let roots = meridian.roots(|t| meridian.point(t)[1] - h);
        assert_eq!(roots.len(), 2, "the plane meets the meridian twice");
        let rims = if meridian.point(roots[0])[0] > meridian.point(roots[1])[0] {
            [roots[0], roots[1]]
        } else {
            [roots[1], roots[0]]
        };
        TurnedRim { meridian, h, rims }
    }

    fn solid(&self) -> Primitive {
        Primitive::Revolve {
            frame: Frame::at([0.0; 3]),
            profile: self.meridian.profile(),
            angle: TAU,
        }
    }

    /// The meridian's part below the plane, as a parameter range.
    fn below(&self) -> (f64, f64) {
        let (a, b) = (
            self.rims[0].min(self.rims[1]),
            self.rims[0].max(self.rims[1]),
        );
        if self.meridian.point(0.5 * (a + b))[1] < self.h {
            (a, b)
        } else {
            (b, a + self.meridian.n())
        }
    }

    /// The convex ring below the plane, or the concave half ring above it on its plate.
    fn base(&self, convex: bool) -> (Shape, f64) {
        let whole = PI * self.meridian.turned_term(0.0, self.meridian.n());
        let (a, b) = self.below();
        let low = (PI * self.meridian.turned_term(a, b)).abs();
        let (up, down) = (
            halfspace([0.0, 0.0, self.h], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            halfspace([0.0, 0.0, self.h], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
        );
        if convex {
            (Shape::bool(Op::Intersection, self.solid(), down), low)
        } else {
            let half = Shape::bool(Op::Intersection, self.solid(), up);
            (
                Shape::bool(Op::Union, half, rim_plate(self.h)),
                whole.abs() - low + 32.0 * 32.0 * 3.0,
            )
        }
    }

    /// The area of the convex ring below the plane, or of the half ring above it on its plate:
    /// Pappus's theorem, `2π∫ρ ds` round the meridian section's exposed boundary, the spline and
    /// the plane's chord between the rims; the plate's own faces less the ring's footprint.
    fn base_area(&self, convex: bool) -> f64 {
        let m = &self.meridian;
        let (a, b) = self.below();
        let low = m.turned_length(a, b).abs();
        let (r0, r1) = (m.point(self.rims[0])[0], m.point(self.rims[1])[0]);
        let ring = PI * (r0 * r0 - r1 * r1);
        if convex {
            TAU * low + ring
        } else {
            let high = m.turned_length(0.0, m.n()).abs() - low;
            2.0 * 32.0 * 32.0 + 4.0 * 32.0 * 3.0 - ring + TAU * high
        }
    }

    /// The area `cut` at rim `k` adds less the area it takes: the blend's own face, turned from
    /// the ball's arc or the chord, less the turned spline from the rim to its contact and the
    /// plane's ring from the rim to its.
    fn blend_area(&self, k: usize, convex: bool, cut: Cut) -> f64 {
        let c = self.contacts(k, convex, cut);
        let te = self.rims[k];
        let e = self.meridian.point(te);
        let across = match cut {
            Cut::Round(r) => arc_length_turned(c.pole, r, c.on_first, c.on_second),
            Cut::Chamfer(..) => chord_length_turned(c.on_first, c.on_second),
        };
        let spline = self.meridian.turned_length(c.t_second, te).abs();
        let plane = 0.5 * (e[0] * e[0] - c.on_first[0] * c.on_first[0]).abs();
        TAU * (across - spline - plane)
    }

    /// Which way along the meridian from rim `k` its face below (convex) or above (concave) the
    /// plane runs, and which way along the plane from the rim its plane face runs.
    fn sides(&self, k: usize, convex: bool) -> (f64, f64) {
        let m = &self.meridian;
        let t = self.rims[k];
        let rise = m.at(t)[1][1];
        let along = if (rise > 0.0) == convex { -1.0 } else { 1.0 };
        // Inside the loop along the plane is the way its inward normal leans.
        let inside = m.inward(t)[0].signum();
        (along, if convex { inside } else { -inside })
    }

    /// The contacts of `cut` at rim `k`: the first face the plane, the second the turned spline.
    fn contacts(&self, k: usize, convex: bool, cut: Cut) -> Contacts {
        let m = &self.meridian;
        let te = self.rims[k];
        let e = m.point(te);
        let (along, across) = self.sides(k, convex);
        match cut {
            Cut::Round(r) => {
                // The centre is r inside the face on the solid's side (convex) or the space's,
                // and r from the plane.
                let sigma = if convex { 1.0 } else { -1.0 };
                let centre = |t: f64| {
                    let (p, n) = (m.point(t), m.inward(t));
                    [p[0] + sigma * r * n[0], p[1] + sigma * r * n[1]]
                };
                let tc = m.first(|t| centre(t)[1] - (self.h - sigma * r), te, along);
                let c = centre(tc);
                Contacts {
                    pole: c,
                    on_first: [c[0], self.h],
                    on_second: m.point(tc),
                    t_second: tc,
                }
            }
            Cut::Chamfer(d1, d2) => {
                let tc = m.first(|t| len2(sub2(m.point(t), e)) - d2, te, along);
                Contacts {
                    pole: e,
                    on_first: [e[0] + across * d1, self.h],
                    on_second: m.point(tc),
                    t_second: tc,
                }
            }
        }
    }

    /// The volume the blend at rim `k` takes or fills: π times `∮ ρ² dz` round its section, from
    /// the edge out along the plane, across the ball or the chord, and back down the spline.
    fn blend_volume(&self, k: usize, convex: bool, cut: Cut) -> f64 {
        let c = self.contacts(k, convex, cut);
        let te = self.rims[k];
        let e = self.meridian.point(te);
        let across = match cut {
            Cut::Round(r) => arc_turned(c.pole, r, c.on_first, c.on_second),
            Cut::Chamfer(..) => chord_turned(c.on_first, c.on_second),
        };
        let edge_out = chord_turned(e, c.on_first);
        let back = self.meridian.turned_term(c.t_second, te);
        (PI * (edge_out + across + back)).abs()
    }

    /// The region the blend at rim `k` sweeps round the axis.
    fn sweep(&self, k: usize, convex: bool, cut: Cut) -> Sweep {
        let c = self.contacts(k, convex, cut);
        let te = self.rims[k];
        let far = reach(
            c.pole,
            &[self.meridian.point(te), c.on_first, c.on_second],
            &self.meridian,
            c.t_second,
            te,
        );
        let (pole, section, sides) = match cut {
            Cut::Round(r) => {
                let unit = |p: P2| {
                    let v = sub2(p, c.pole);
                    let l = len2(v);
                    [v[0] / l, v[1] / l]
                };
                (
                    c.pole,
                    Section::Round {
                        radius: r,
                        reach: far,
                    },
                    [unit(c.on_first), unit(c.on_second)],
                )
            }
            Cut::Chamfer(..) => (
                c.pole,
                Section::Chord { reach: far },
                [sub2(c.on_first, c.pole), sub2(c.on_second, c.pole)],
            ),
        };
        let spine = Spine::sample(
            |phi| {
                let (s, co) = phi.psin_cos();
                (
                    [pole[0] * co, pole[0] * s, pole[1]],
                    [-pole[0] * s, pole[0] * co, 0.0],
                    sides.map(|v| turned3(v, phi)),
                )
            },
            0.0,
            TAU,
            1024,
            true,
        );
        Sweep {
            spine,
            section,
            fill: !convex,
        }
    }

    /// A point on rim `k`'s circle at `phi`.
    fn rim_point(&self, k: usize, phi: f64) -> Vec3 {
        turned3([self.meridian.point(self.rims[k])[0], self.h], phi)
    }

    /// A point on the plane face (`plane`) or the turned spline face next to rim `k`, at `phi`,
    /// well clear of any blend.
    fn face_point(&self, k: usize, convex: bool, plane: bool, phi: f64) -> Vec3 {
        let m = &self.meridian;
        let rho = |j: usize| m.point(self.rims[j])[0];
        if plane {
            let r = if convex {
                0.5 * (rho(0) + rho(1))
            } else if k == 0 {
                rho(0) + 2.0
            } else {
                rho(1) - 2.0
            };
            return turned3([r, self.h], phi);
        }
        // The spline's lowest point below the plane, or its highest above it.
        let (a, b) = self.below();
        let t = if convex {
            0.5 * (a + b)
        } else {
            0.5 * (b + a + m.n())
        };
        turned3(m.point(t), phi)
    }
}

/// A ring turned from a spline loop, cut through its middle height: both rims, or one, rounded
/// 0.5 or chamfered 0.5, or one chamfered 0.5 along the named face and 0.25 along the other. The
/// concave twin: the half ring above the plane on a plate whose top is the plane, its feet blended
/// alike. The solid stays turned, so the blend's section in the meridian, the ball tangent to the
/// plane and the spline or the chord between the contacts, turns round the axis: its volume by
/// Pappus's theorem, `π∮ρ² dz` round it. Judged by the truth: the section swept round the axis.
/// The ring and its twin are taken in turn, with a round's rims and a chamfer's one distance or
/// two.
pub(super) fn turned_spline_rim(r: &mut Rng, fillet: bool) -> Drawn {
    let ring = TurnedRim::new();
    let [twin, which] = r.turns([2, if fillet { 3 } else { 2 }]);
    let convex = twin == 0;
    let kind = if fillet { 0 } else { 1 + which };
    let (cut, act) = match kind {
        0 => (Cut::Round(0.5), Act::Fillet),
        1 => (Cut::Chamfer(0.5, 0.5), Act::Chamfer),
        _ => (Cut::Chamfer(0.5, 0.25), Act::ChamferTwo),
    };
    let which = if fillet {
        which as u64
    } else {
        r.next_u64() % 3
    };
    let rims: Vec<usize> = match (kind, which) {
        (2, k) => vec![(k % 2) as usize],
        (_, 2) => vec![0, 1],
        (_, k) => vec![k as usize],
    };
    let (base, base_volume) = ring.base(convex);
    // chamfer_two names the face its first distance runs along: the plane or the spline.
    let plane_first = r.next_u64().is_multiple_of(2);
    let oriented = |cut: Cut| match cut {
        Cut::Chamfer(d1, d2) if !plane_first => Cut::Chamfer(d2, d1),
        c => c,
    };
    let mut volume = base_volume;
    let mut area = ring.base_area(convex);
    let mut sweeps = vec![];
    for &k in &rims {
        let v = ring.blend_volume(k, convex, oriented(cut));
        volume += if convex { -v } else { v };
        area += ring.blend_area(k, convex, oriented(cut));
        sweeps.push(ring.sweep(k, convex, oriented(cut)));
    }
    let mut points: Vec<Vec3> = rims
        .iter()
        .map(|&k| ring.rim_point(k, r.range(0.0, TAU)))
        .collect();
    let radii = if kind == 2 {
        points.push(ring.face_point(rims[0], convex, plane_first, r.range(0.0, TAU)));
        vec![0.25]
    } else {
        vec![]
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(act, points, cut.size(), radii))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps,
            cut: vec![],
            join: vec![],
        }),
        variant: Some(if fillet {
            "fillets/turned-spline-rim"
        } else {
            "chamfers/turned-spline-rim"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

// ---------------------------------------------------------------------------------------------
// fillets/spline-against-spline and fillets/spline-walls-at-a-sharp-corner

/// How tall the bean prisms stand.
const PRISM: f64 = 6.0;

/// Two bean prisms' outlines: A the bean, B the bean turned half a turn about (5, 0), so their
/// walls cross at two points, symmetric about it, where A's and B's parameters are `cross`. Their
/// intersection is a lens with two sharp tips.
struct Beans {
    a: Loop,
    b: Loop,
    cross: [P2; 2],
    /// The Gauss–Legendre panels [`Beans::boss_rim`] takes near each tip.
    panels: usize,
}

/// Which way along a loop to go from a crossing to stay on the other loop's inside or outside.
fn heading(lp: &Loop, t: f64, other: &Loop, u: f64, inside: bool) -> f64 {
    let s = dot2(lp.at(t)[1], other.inward(u)).signum();
    if inside { s } else { -s }
}

impl Beans {
    fn new() -> Beans {
        let a = Loop::bean();
        let b = a.mapped(|p| [10.0 - p[0], -p[1]]);
        // Seeds where the two loops' polygons of 320 chords cross, refined by Newton's method.
        let m = 320;
        let pa: Vec<P2> = (0..=m)
            .map(|i| a.point(10.0 * i as f64 / m as f64))
            .collect();
        let pb: Vec<P2> = (0..=m)
            .map(|i| b.point(10.0 * i as f64 / m as f64))
            .collect();
        let mut cross = vec![];
        for i in 0..m {
            for j in 0..m {
                let (p, r) = (pa[i], sub2(pa[i + 1], pa[i]));
                let (q, s) = (pb[j], sub2(pb[j + 1], pb[j]));
                let den = cross2(r, s);
                if den == 0.0 {
                    continue;
                }
                let x = cross2(sub2(q, p), s) / den;
                let y = cross2(sub2(q, p), r) / den;
                if (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y) {
                    let seed = [
                        10.0 * (i as f64 + x) / m as f64,
                        10.0 * (j as f64 + y) / m as f64,
                    ];
                    let t = newton(|v| sub2(a.point(v[0]), b.point(v[1])), seed, 1e-13)
                        .expect("the walls cross");
                    cross.push(t.map(|v| v.rem_euclid(10.0)));
                }
            }
        }
        assert_eq!(cross.len(), 2, "the walls cross twice");
        Beans {
            a,
            b,
            cross: [cross[0], cross[1]],
            panels: 4,
        }
    }

    fn prism(lp: &Loop, z0: f64, height: f64) -> Primitive {
        Primitive::Extrude {
            frame: Frame::at([0.0, 0.0, z0]),
            profile: lp.profile(),
            height,
        }
    }

    /// The parameter range of `lp`'s part inside `other`, between the crossings `ends`, in the
    /// loop's own direction.
    fn inside(lp: &Loop, other: &Loop, ends: [f64; 2]) -> (f64, f64) {
        let (lo, hi) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        if other.profile().contains(lp.point(0.5 * (lo + hi))) {
            (lo, hi)
        } else {
            (hi, lo + lp.n())
        }
    }

    /// A's and B's arcs round the lens, as parameter ranges: counter-clockwise, A's arc ends
    /// where B's begins.
    fn lens_arcs(&self) -> [(f64, f64); 2] {
        let ea = [self.cross[0][0], self.cross[1][0]];
        let eb = [self.cross[0][1], self.cross[1][1]];
        [
            Beans::inside(&self.a, &self.b, ea),
            Beans::inside(&self.b, &self.a, eb),
        ]
    }

    fn lens_area(&self) -> f64 {
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        self.a.area_term(a0, a1) + self.b.area_term(b0, b1)
    }

    fn lens_perimeter(&self) -> f64 {
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        self.a.length(a0, a1) + self.b.length(b0, b1)
    }

    /// The contacts of `cut` at crossing `k` in plan, on A's wall and B's: in the lens's corner
    /// (`lens`, a convex edge of the intersection) or in the empty corner outside both (a
    /// concave edge of the union). For a chamfer, the first distance along A.
    fn plan(&self, k: usize, lens: bool, cut: Cut) -> PlanCut {
        let [ta, tb] = self.cross[k];
        let (a, b) = (&self.a, &self.b);
        let x = a.point(ta);
        let sa = heading(a, ta, b, tb, lens);
        let sb = heading(b, tb, a, ta, lens);
        match cut {
            Cut::Round(r) => {
                let sigma = if lens { 1.0 } else { -1.0 };
                let centre = |lp: &Loop, t: f64| {
                    let (p, n) = (lp.point(t), lp.inward(t));
                    [p[0] + sigma * r * n[0], p[1] + sigma * r * n[1]]
                };
                let (da, db) = (a.at(ta)[1], b.at(tb)[1]);
                let (ua, ub) = (
                    [sa * da[0] / len2(da), sa * da[1] / len2(da)],
                    [sb * db[0] / len2(db), sb * db[1] / len2(db)],
                );
                let theta = dot2(ua, ub).clamp(-1.0, 1.0).pacos();
                let back = r / (0.5 * theta).ptan();
                let seed = [ta + sa * back / len2(da), tb + sb * back / len2(db)];
                let [u, v] = newton(|w| sub2(centre(a, w[0]), centre(b, w[1])), seed, 1e-13)
                    .expect("the ball's centre is found");
                assert!((u - ta) * sa > 0.0 && (v - tb) * sb > 0.0);
                PlanCut {
                    edge: x,
                    pole: centre(a, u),
                    on: [a.point(u), b.point(v)],
                    t: [ta, tb],
                    t_on: [u, v],
                }
            }
            Cut::Chamfer(d1, d2) => {
                let u = a.first(|t| len2(sub2(a.point(t), x)) - d1, ta, sa);
                let v = b.first(|t| len2(sub2(b.point(t), x)) - d2, tb, sb);
                PlanCut {
                    edge: x,
                    pole: x,
                    on: [a.point(u), b.point(v)],
                    t: [ta, tb],
                    t_on: [u, v],
                }
            }
        }
    }

    /// The area of the plan section `cut` takes or fills at crossing `k`, by Green's theorem round
    /// it: from the edge along A, across the ball or the chord, and back along B.
    fn section_area(&self, k: usize, lens: bool, cut: Cut) -> f64 {
        let c = self.plan(k, lens, cut);
        let across = match cut {
            Cut::Round(r) => arc_area(c.pole, r, c.on[0], c.on[1]),
            Cut::Chamfer(..) => chord_area(c.on[0], c.on[1]),
        };
        (self.a.area_term(c.t[0], c.t_on[0]) + across + self.b.area_term(c.t_on[1], c.t[1])).abs()
    }

    /// The change `cut` at crossing `k` makes to the plan's perimeter: the arc or the chord in
    /// place of each wall from the edge to its contact.
    fn perimeter_change(&self, k: usize, lens: bool, cut: Cut) -> f64 {
        let c = self.plan(k, lens, cut);
        let across = match cut {
            Cut::Round(r) => r * arc_angles(c.pole, c.on[0], c.on[1]).1.abs(),
            Cut::Chamfer(..) => len2(sub2(c.on[1], c.on[0])),
        };
        across - self.a.length(c.t[0], c.t_on[0]).abs() - self.b.length(c.t[1], c.t_on[1]).abs()
    }

    /// The region `cut` sweeps up the upright edge at crossing `k`, from the prisms' foot to their
    /// top.
    fn sweep(&self, k: usize, lens: bool, cut: Cut) -> Sweep {
        let c = self.plan(k, lens, cut);
        let far = reach(
            c.pole,
            &[c.edge, c.on[0], c.on[1]],
            &self.a,
            c.t[0],
            c.t_on[0],
        )
        .max(reach(c.pole, &[], &self.b, c.t[1], c.t_on[1]));
        let (section, sides) = match cut {
            Cut::Round(r) => (
                Section::Round {
                    radius: r,
                    reach: far,
                },
                c.on.map(|q| {
                    let v = sub2(q, c.pole);
                    [v[0] / len2(v), v[1] / len2(v), 0.0]
                }),
            ),
            Cut::Chamfer(..) => (
                Section::Chord { reach: far },
                c.on.map(|q| {
                    let v = sub2(q, c.pole);
                    [v[0], v[1], 0.0]
                }),
            ),
        };
        let pole = c.pole;
        Sweep {
            spine: Spine::sample(
                |z| ([pole[0], pole[1], z], [0.0, 0.0, 1.0], sides),
                0.0,
                PRISM,
                4,
                false,
            ),
            section,
            fill: !lens,
        }
    }
}

/// A blend's contacts at a crossing of the two walls in plan.
#[derive(Clone, Copy, Debug)]
struct PlanCut {
    edge: P2,
    /// The ball's centre, or the edge for a chamfer.
    pole: P2,
    /// The contacts on A and on B.
    on: [P2; 2],
    /// The crossing's parameters on A and B, and the contacts'.
    t: [f64; 2],
    t_on: [f64; 2],
}

/// Two bean prisms 6 high, overlapping in plan, united or intersected; one upright edge where
/// their walls cross, spline against spline, rounded 1, chamfered 1, or chamfered 1 along the
/// named wall and 0.5 along the other. The walls are upright and the edge ends on the prisms'
/// flat foot and top, so the result is the prism on the plan the blend leaves: the plan fillet,
/// the circle tangent to both curves found by Newton's method, or the chord between the two
/// points the distances straight from the edge. The change is 6 times the plan section's area,
/// by Green's theorem round it. Judged by the truth. The union and the intersection are taken in
/// turn, and a chamfer's one distance and two.
pub(super) fn spline_against_spline(r: &mut Rng, fillet: bool) -> Drawn {
    let beans = Beans::new();
    let [joined, cut] = r.turns([2, 2]);
    let lens = joined == 1;
    let k = (r.next_u64() % 2) as usize;
    let kind = if fillet { 0 } else { 1 + cut };
    let a_first = r.next_u64().is_multiple_of(2);
    let (cut, act) = match kind {
        0 => (Cut::Round(1.0), Act::Fillet),
        1 => (Cut::Chamfer(1.0, 1.0), Act::Chamfer),
        _ if a_first => (Cut::Chamfer(1.0, 0.5), Act::ChamferTwo),
        _ => (Cut::Chamfer(0.5, 1.0), Act::ChamferTwo),
    };
    let (pa, pb) = (
        Beans::prism(&beans.a, 0.0, PRISM),
        Beans::prism(&beans.b, 0.0, PRISM),
    );
    let area_a = beans.a.area_term(0.0, 10.0);
    let area_b = beans.b.area_term(0.0, 10.0);
    let shared = beans.lens_area();
    let (base, plan_area) = if lens {
        (Shape::bool(Op::Intersection, pa, pb), shared)
    } else {
        (Shape::bool(Op::Union, pa, pb), area_a + area_b - shared)
    };
    let section = beans.section_area(k, lens, cut);
    let change = PRISM * section;
    let volume = PRISM * plan_area + if lens { -change } else { change };
    // The prism on the plan the blend leaves: its two ends and its walls.
    let lens_length = beans.lens_perimeter();
    let perimeter = if lens {
        lens_length
    } else {
        beans.a.length(0.0, 10.0) + beans.b.length(0.0, 10.0) - lens_length
    } + beans.perimeter_change(k, lens, cut);
    let area = 2.0 * (plan_area + if lens { -section } else { section }) + PRISM * perimeter;
    let edge = beans.cross[k];
    let x = beans.a.point(edge[0]);
    let mut points = vec![[x[0], x[1], r.range(1.0, 5.0)]];
    let radii = if kind == 2 {
        // A point on the named wall where it bounds the result, far from the edge.
        let [(a0, a1), (b0, b1)] = beans.lens_arcs();
        let (lp, (t0, t1)) = if a_first {
            (&beans.a, (a0, a1))
        } else {
            (&beans.b, (b0, b1))
        };
        let mid = if lens {
            0.5 * (t0 + t1)
        } else {
            0.5 * (t1 + t0 + lp.n())
        };
        let q = lp.point(mid);
        points.push([q[0], q[1], r.range(1.0, 5.0)]);
        vec![0.5]
    } else {
        vec![]
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(act, points, 1.0, radii))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps: vec![beans.sweep(k, lens, cut)],
            cut: vec![],
            join: vec![],
        }),
        variant: Some(if fillet {
            "fillets/spline-against-spline"
        } else {
            "chamfers/spline-against-spline"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The block the lens is sunk into as a pocket 4 deep, its top at z = 0.
fn pocket_block() -> Primitive {
    axis_box([-8.0, -10.0, -8.0], [18.0, 10.0, 0.0])
}

impl Beans {
    /// What a round of radius `r` along the whole rim of the lens pocket takes off, run by run and
    /// tip by tip: each run `∫(A − κM) ds` with `A = r²(1 − π/4)`, `M = r³(5/6 − π/4)` and κ the
    /// wall's curvature, signed positive where it bulges out of the material (in toward the
    /// lens); each tip `θ·M`, the ball swinging round the tip's upright edge through its turning
    /// angle θ, a horn torus. `(runs, tips)`.
    fn pocket_rim(&self, r: f64) -> (f64, f64) {
        let area = r * r * (1.0 - FRAC_PI_4);
        let moment = r.powi(3) * (5.0 / 6.0 - FRAC_PI_4);
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        let run = |lp: &Loop, t0: f64, t1: f64| {
            // The lens turns left along its boundary, so its curvature is minus the material's.
            lp.along(
                |t| len2(lp.at(t)[1]) * (area + lp.curvature(t) * moment),
                t0,
                t1,
            )
        };
        let runs = run(&self.a, a0, a1) + run(&self.b, b0, b1);
        let tips: f64 = self.tips().iter().map(|&(_, _, theta)| theta).sum();
        (runs, tips * moment)
    }

    /// The lens's two tips: the point, the outward normal's angle where the arc before it ends,
    /// and the turning angle there, to the outward normal of the arc after it.
    fn tips(&self) -> [(P2, f64, f64); 2] {
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        let out = |lp: &Loop, t: f64| {
            let n = lp.inward(t);
            [-n[0], -n[1]]
        };
        let tip = |from: &Loop, t: f64, to: &Loop, u: f64| {
            let (n0, n1) = (out(from, t), out(to, u));
            let start = n0[1].patan2(n0[0]);
            let theta = cross2(n0, n1).patan2(dot2(n0, n1));
            assert!(theta > 0.0, "a lens's tips turn left");
            (from.point(t), start, theta)
        };
        [tip(&self.a, a1, &self.b, b0), tip(&self.b, b1, &self.a, a0)]
    }

    /// The pocket rim's round as sweeps: a run along each wall, its ball's centre `r` out from
    /// the wall and `r` under the top, and at each tip, mitered, what both walls' runs take where
    /// they run on past it ([`Beans::pocket_miter_ends`]), or, swept, the ball swinging round it.
    fn pocket_sweeps(&self, r: f64, corner: CornerOther) -> Vec<Sweep> {
        let section = Section::Round {
            radius: r,
            reach: 1.01 * SQRT_2 * r,
        };
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        let run = |lp: &Loop, t0: f64, t1: f64| {
            let spine = Spine::sample(
                |t| {
                    let [p, d, _] = lp.at(t);
                    let n = lp.inward(t);
                    // The outward offset's derivative is the wall's times 1 + rκ.
                    let grow = 1.0 + r * lp.curvature(t);
                    (
                        [p[0] - r * n[0], p[1] - r * n[1], -r],
                        [d[0] * grow, d[1] * grow, 0.0],
                        [[n[0], n[1], 0.0], [0.0, 0.0, 1.0]],
                    )
                },
                t0,
                t1,
                512,
                false,
            );
            Sweep {
                spine,
                section: section.clone(),
                fill: false,
            }
        };
        let mut sweeps = vec![run(&self.a, a0, a1), run(&self.b, b0, b1)];
        if corner == CornerOther::Miter {
            // Each run on past its tip 2r or so, beyond the feet of all the miter takes: the
            // farthest, where the other run's crease meets the tip's normal, about r·sin θ on.
            let on = |lp: &Loop, tip: f64, end: f64| {
                let far = tip + (end - tip).signum() * 2.0 * r / len2(lp.at(tip)[1]);
                run(lp, tip.min(far), tip.max(far))
            };
            for [(ta, ea), (tb, eb)] in self.pocket_miter_ends(r) {
                let pair = [on(&self.a, ta, ea), on(&self.b, tb, eb)];
                sweeps.push(Sweep {
                    spine: Spine {
                        points: vec![],
                        tangents: vec![],
                        sides: vec![],
                        closed: false,
                    },
                    section: Section::Both(Box::new(pair)),
                    fill: false,
                });
            }
            return sweeps;
        }
        for (x, start, theta) in self.tips() {
            let spine = Spine::sample(
                |phi| {
                    let (s, c) = phi.psin_cos();
                    (
                        [x[0] + r * c, x[1] + r * s, -r],
                        [-r * s, r * c, 0.0],
                        [[-c, -s, 0.0], [0.0, 0.0, 1.0]],
                    )
                },
                start,
                start + theta,
                64,
                false,
            );
            sweeps.push(Sweep {
                spine,
                section: section.clone(),
                fill: false,
            });
        }
        sweeps
    }
}

impl Beans {
    /// At each tip (as [`Beans::tips`] orders them), for wall a and then wall b, the parameter of
    /// the tip and of where that wall's run, gone on past the tip, stops being the shallower of
    /// the two: where the point `r` out from the wall is `r` from the other wall too.
    fn pocket_miter_ends(&self, r: f64) -> [[(f64, f64); 2]; 2] {
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        let end = |lp: &Loop, other: &Loop, tip: f64, seed: f64, dir: f64| {
            let gap = |t: f64| {
                let (p, n) = (lp.point(t), lp.inward(t));
                Beans::distance_near(other, [p[0] - r * n[0], p[1] - r * n[1]], seed) - r
            };
            // The gap is r(cos θ − 1) at the tip and grows; step out until it is past nothing.
            let step = 0.02;
            let mut lo = tip;
            let mut hi = tip + dir * step;
            while gap(hi) < 0.0 {
                lo = hi;
                hi += dir * step;
                assert!((hi - tip).abs() < 2.0, "the miter ends near the tip");
            }
            brent(gap, lo.min(hi), lo.max(hi), 1e-15).expect("the miter ends")
        };
        [
            [
                (a1, end(&self.a, &self.b, a1, b0, 1.0)),
                (b0, end(&self.b, &self.a, b0, a1, -1.0)),
            ],
            [
                (a0, end(&self.a, &self.b, a0, b1, -1.0)),
                (b1, end(&self.b, &self.a, b1, a0, 1.0)),
            ],
        ]
    }

    /// What the round of radius `r` along the lens pocket's rim adds at its two mitered tips to
    /// the runs of [`Beans::pocket_rim`], volume taken and area: past a tip each wall's run goes
    /// on, and the solid keeps what either run alone keeps, so between the tip's two normals it
    /// loses the shallower of the two runs' depths, at each point that of the farther wall's run.
    /// Wall by wall, over the points past its tip farther from it than from the other wall, in
    /// coordinates along it as [`Beans::boss_rim`] lays them out: `∫ |W′| ∫_{δ*}^r h(δ)(1 − κδ)
    /// dδ dt` with κ the material's curvature and δ* where the outward normal meets the points as
    /// far from the other wall ([`run_depth`]), and the face less the top it replaces likewise
    /// ([`run_slope`]). `t = tip + Δs²` takes out the face's square root at the tip.
    fn pocket_miters(&self, r: f64) -> (f64, f64) {
        let cut = Cut::Round(r);
        let ends = self.pocket_miter_ends(r);
        let mut volume = 0.0;
        let mut area = 0.0;
        for tip in ends {
            for (w, (t0, t1)) in tip.into_iter().enumerate() {
                let (lp, other) = if w == 0 {
                    (&self.a, &self.b)
                } else {
                    (&self.b, &self.a)
                };
                let seed = tip[1 - w].0;
                let start = |t: f64| {
                    if t == t0 {
                        return 0.0;
                    }
                    let gap = |d: f64| {
                        let (p, n) = (lp.point(t), lp.inward(t));
                        Beans::distance_near(other, [p[0] - d * n[0], p[1] - d * n[1]], seed) - d
                    };
                    if gap(r) >= 0.0 {
                        r
                    } else {
                        brent(gap, 0.0, r, 1e-15).expect("the crease crosses the normal")
                    }
                };
                let piece = |inner: &dyn Fn(f64, f64) -> f64| {
                    let g = |s: f64| {
                        let t = t0 + (t1 - t0) * s * s;
                        let kappa = -lp.curvature(t);
                        2.0 * (t1 - t0).abs()
                            * s
                            * len2(lp.at(t)[1])
                            * (inner(kappa, r) - inner(kappa, start(t)))
                    };
                    let (lo, hi) = (t0.min(t1), t0.max(t1));
                    let mut cuts = vec![0.0, 1.0];
                    let mut knot = lo.floor() + 1.0;
                    while knot < hi {
                        cuts.push(((knot - t0) / (t1 - t0)).sqrt());
                        knot += 1.0;
                    }
                    cuts.sort_by(f64::total_cmp);
                    cuts.windows(2)
                        .map(|c| integrate(g, c[0], c[1]))
                        .sum::<f64>()
                };
                volume += piece(&|kappa, upper| run_depth(cut, kappa, upper));
                area += piece(&|kappa, upper| run_slope(cut, kappa, upper));
            }
        }
        (volume, area)
    }

    /// The pocket rim's area change with its tips mitered: as [`Beans::pocket_rim_area`] but for
    /// the tips, whose sectors of the top and quarter tori give way to [`Beans::pocket_miters`].
    fn pocket_rim_area_mitered(&self, r: f64) -> f64 {
        let turned: f64 = self.tips().iter().map(|t| t.2).sum();
        let tips = turned * r * r * (FRAC_PI_2 - 1.5);
        self.pocket_rim_area(r) - tips + self.pocket_miters(r).1
    }
}

/// `∫₀ᵁ h(δ)(1 − κδ) dδ` for the depth `h` a run takes at `δ` in from its wall, in closed form,
/// with `w = r − δ` and `c = 1 − κr`: for a round of radius `r`, `h = r − √(r² − w²)` and the
/// antiderivative in `w` is `crw + κrw²/2 − c(w√(r² − w²) + r² asin(w/r))/2 + κ(r² − w²)^{3/2}/3`;
/// for a chamfer `d` (as `r`), `h = w` and it is `cw²/2 + κw³/3`.
fn run_depth(cut: Cut, kappa: f64, upper: f64) -> f64 {
    let r = cut.size();
    let c = 1.0 - kappa * r;
    let g = |w: f64| match cut {
        Cut::Round(_) => {
            let root = (r * r - w * w).max(0.0).sqrt();
            c * r * w + kappa * r * w * w / 2.0
                - 0.5 * c * (w * root + r * r * (w / r).clamp(-1.0, 1.0).pasin())
                + kappa * root.powi(3) / 3.0
        }
        Cut::Chamfer(..) => c * w * w / 2.0 + kappa * w.powi(3) / 3.0,
    };
    g(r) - g(r - upper)
}

/// `∫₀ᵁ (g(δ) − 1)(1 − κδ) dδ` in closed form, where `g` is the area element of a run's face
/// over the plan at `δ` in from its wall: what the face adds less the top it replaces. For a
/// round of radius `r`, `g = r/√(r² − w²)` with `w = r − δ`, and the antiderivative in `w` is
/// `c·r·asin(w/r) − κr√(r² − w²) − cw − κw²/2` for `c = 1 − κr`; for a chamfer as deep as it is
/// wide, `g = √2` and it is `(√2 − 1)(cw + κw²/2)`.
fn run_slope(cut: Cut, kappa: f64, upper: f64) -> f64 {
    let r = cut.size();
    let c = 1.0 - kappa * r;
    let g = |w: f64| match cut {
        Cut::Round(_) => {
            let root = (r * r - w * w).max(0.0).sqrt();
            c * r * (w / r).clamp(-1.0, 1.0).pasin()
                - kappa * r * root
                - c * w
                - kappa * w * w / 2.0
        }
        Cut::Chamfer(..) => (SQRT_2 - 1.0) * (c * w + kappa * w * w / 2.0),
    };
    g(r) - g(r - upper)
}

impl Beans {
    /// What a round of radius `r` along the whole rim of the lens pocket does to the area, as
    /// [`Beans::pocket_rim`] lays it out. The top loses the band `r` wide round the lens, by
    /// Steiner's formula `L·r + π·r²` (the runs' `∫(1 + κδ)` and the tips' sectors, with
    /// `∫κ ds + Σθ = 2π`); the walls lose the strip `r` high, `L·r`; the face is the quarter
    /// circle swept round, `∫ r(1 + κr(1 − cos φ)) dφ ds` on the runs and `θ r²(π/2 − 1)` round each
    /// tip, so `L·r·π/2 + 2π·r²(π/2 − 1)`.
    fn pocket_rim_area(&self, r: f64) -> f64 {
        let l = self.lens_perimeter();
        l * r * (FRAC_PI_2 - 2.0) + r * r * (PI * PI - 3.0 * PI)
    }

    /// The distance from `p` to `lp`'s curve near its parameter `seed`: the foot by Newton's method
    /// on `(p − W(u))·W′(u) = 0`.
    fn distance_near(lp: &Loop, p: P2, seed: f64) -> f64 {
        let mut u = seed;
        for _ in 0..50 {
            let [w, d, dd] = lp.at(u);
            let v = sub2(p, w);
            let f = dot2(v, d);
            let df = dot2(v, dd) - dot2(d, d);
            let step = f / df;
            u -= step;
            if step.abs() < 1e-15 {
                break;
            }
        }
        len2(sub2(p, lp.point(u)))
    }

    /// The volume the boss's top rim loses to a round or chamfer `cut` along both walls in one
    /// call. Each wall's run takes a depth `h(δ)` at `δ` in from it, and goes straight on past
    /// the tips, so the solid loses the deeper of the two runs' depths: at each point of the lens
    /// the depth of the nearer wall's run. Wall by wall, over the lens's points nearer that wall,
    /// in coordinates along it: `∫ |W′| ∫₀^{min(r, δ*)} h(δ)(1 − κδ) dδ dt`, with δ* where the
    /// inward normal meets the points as near the other wall (found by Brent's method), and the
    /// inner integral in closed form. Near a tip δ* grows from nothing as a square root of the
    /// way along, which `t = tip + Δs²` smooths.
    fn boss_rim(&self, cut: Cut) -> f64 {
        self.boss_strips(cut, &|kappa, upper| run_depth(cut, kappa, upper))
    }

    /// What the boss's rim blend does to the area: each run's face added and the top it
    /// replaces taken away, over the same strips as [`Beans::boss_rim`] ([`run_slope`]), and the
    /// strip of each wall the blend's depth high (`r` for a round, `d` for a chamfer) taken away
    /// along the whole lens, since each wall's own run is the deepest there.
    fn boss_rim_area(&self, cut: Cut) -> f64 {
        self.boss_strips(cut, &|kappa, upper| run_slope(cut, kappa, upper))
            - cut.size() * self.lens_perimeter()
    }

    /// `Σ ∫ |W′| inner(κ, min(r, δ*)) dt` over the two walls' strips, as [`Beans::boss_rim`]
    /// lays them out.
    fn boss_strips(&self, cut: Cut, inner: &dyn Fn(f64, f64) -> f64) -> f64 {
        let r = cut.size();
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        let walls = [
            (&self.a, &self.b, a0, a1, [b1, b0]),
            (&self.b, &self.a, b0, b1, [a1, a0]),
        ];
        walls
            .into_iter()
            .map(|(lp, other, t0, t1, other_tips)| {
                // The other wall's parameter at the tip each end of this arc meets.
                let near_seed = |t: f64| {
                    if (t - t0).abs() < (t - t1).abs() {
                        other_tips[0]
                    } else {
                        other_tips[1]
                    }
                };
                let at = |t: f64, d: f64| {
                    let (p, n) = (lp.point(t), lp.inward(t));
                    [p[0] + d * n[0], p[1] + d * n[1]]
                };
                let gap = |t: f64, d: f64| Beans::distance_near(other, at(t, d), near_seed(t)) - d;
                let limit = |t: f64| {
                    if gap(t, r) >= 0.0 {
                        r
                    } else {
                        brent(|d| gap(t, d), 0.0, r, 1e-15).expect("the bisector crosses")
                    }
                };
                let inner = |t: f64, upper: f64| len2(lp.at(t)[1]) * inner(lp.curvature(t), upper);
                // Where the bisector leaves the strip r wide, near each tip.
                let crossings: Vec<f64> = {
                    let steps = 256;
                    let h = (t1 - t0) / steps as f64;
                    (0..steps)
                        .filter_map(|i| {
                            let (x, y) = (t0 + h * i as f64, t0 + h * (i + 1) as f64);
                            let (gx, gy) = (gap(x.max(t0 + 1e-9), r), gap(y.min(t1 - 1e-9), r));
                            ((gx >= 0.0) != (gy >= 0.0)).then(|| {
                                brent(|t| gap(t, r), x.max(t0 + 1e-9), y.min(t1 - 1e-9), 1e-15)
                                    .unwrap()
                            })
                        })
                        .collect()
                };
                assert_eq!(
                    crossings.len(),
                    2,
                    "the bisector leaves the strip once near each tip"
                );
                let (c0, c1) = (crossings[0], crossings[1]);
                // The tips' pieces with t = tip + Δs², and the full strip between.
                let tip = |from: f64, to: f64| {
                    let g = |s: f64| {
                        let t = from + (to - from) * s * s;
                        2.0 * (to - from).abs() * s * inner(t, limit(t))
                    };
                    // Split at the knots between, where the wall's curvature bends.
                    let (lo, hi) = (from.min(to), from.max(to));
                    let mut ends = vec![0.0, 1.0];
                    let mut k = lo.floor() + 1.0;
                    while k < hi {
                        ends.push(((k - from) / (to - from)).sqrt());
                        k += 1.0;
                    }
                    ends.sort_by(f64::total_cmp);
                    ends.windows(2)
                        .map(|w| swept::gauss(&g, w[0], w[1], self.panels))
                        .sum::<f64>()
                };
                tip(t0, c0) + lp.along(|t| inner(t, r), c0, c1) + tip(t1, c1)
            })
            .sum()
    }
}

/// The block the lens stands on as a boss, its top at z = 0 and the boss's at z = 4.
const BOSS_TOP: f64 = 4.0;

/// The lens where the two bean prisms overlap, sunk as a pocket 4 deep into a block, or standing
/// on it as a boss 4 high; its top rim blended in one call naming both walls' top edges. The walls
/// meet at two sharp tips.
///
/// The pocket's rim rounded `r` (1, or 0.5 to 1.5): at a tip the upright edge is concave and the
/// rim edges convex, so the corner is mitered: each wall's round runs on past the tip and the two
/// are trimmed against each other along a crease, the tip's upright edge carrying on between
/// them. Run by run the round takes `∫(A − κM) ds`, and at the tips what
/// [`Beans::pocket_miters`] works. (Were the corner swept, the ball swinging round the tip's
/// edge, each tip would take `θ·M`, and the whole, with the lens's turning `∫κ ds + Σθ = 2π`
/// (Hopf's Umlaufsatz), `L·A + 2π·M` for the lens's perimeter `L`.)
///
/// The boss's rim rounded or chamfered 1: at a tip all three edges are convex, so each run goes
/// straight on and the two are trimmed against each other, the tip's upright edge carrying on as
/// a crease; the volume as [`Beans::boss_rim`] works it. The area as
/// [`Beans::pocket_rim_area_mitered`] and [`Beans::boss_rim_area`] work it. Judged by the truth:
/// the pocket's runs and what both take past each tip, or the boss's two runs along the whole of
/// each bean. A round's pocket and boss are taken in turn.
pub(super) fn spline_walls_at_a_sharp_corner(r: &mut Rng, fillet: bool) -> Drawn {
    let beans = Beans::new();
    let kind = if fillet { r.turn(2) } else { 2 };
    let radius = if kind > 0 || r.next_u64().is_multiple_of(2) {
        1.0
    } else {
        r.range(0.5, 1.5)
    };
    let [(a0, a1), (b0, b1)] = beans.lens_arcs();
    let top = if kind == 0 { 0.0 } else { BOSS_TOP };
    let on = |lp: &Loop, t0: f64, t1: f64, s: f64| {
        let q = lp.point(t0 + (t1 - t0) * s);
        [q[0], q[1], top]
    };
    let points = vec![
        on(&beans.a, a0, a1, r.range(0.3, 0.7)),
        on(&beans.b, b0, b1, r.range(0.3, 0.7)),
    ];
    let block = 26.0 * 20.0 * 8.0;
    // The block's area; the lens's walls 4 high, its top or floor taking the place of as much of
    // the block's top.
    let block_area = 2.0 * (26.0 * 20.0 + 26.0 * 8.0 + 20.0 * 8.0) + 4.0 * beans.lens_perimeter();
    let (base, volume, sweeps, act, area) = if kind == 0 {
        let lens = Shape::bool(
            Op::Intersection,
            Beans::prism(&beans.a, -4.0, 5.0),
            Beans::prism(&beans.b, -4.0, 5.0),
        );
        let (runs, _) = beans.pocket_rim(radius);
        let (tips, _) = beans.pocket_miters(radius);
        (
            Shape::bool(Op::Difference, pocket_block(), lens),
            block - 4.0 * beans.lens_area() - runs - tips,
            beans.pocket_sweeps(radius, CornerOther::Miter),
            Act::Fillet,
            block_area + beans.pocket_rim_area_mitered(radius),
        )
    } else {
        let lens = Shape::bool(
            Op::Intersection,
            Beans::prism(&beans.a, -1.0, BOSS_TOP + 1.0),
            Beans::prism(&beans.b, -1.0, BOSS_TOP + 1.0),
        );
        let (cut, act) = if kind == 1 {
            (Cut::Round(1.0), Act::Fillet)
        } else {
            (Cut::Chamfer(1.0, 1.0), Act::Chamfer)
        };
        (
            Shape::bool(Op::Union, pocket_block(), lens),
            block + BOSS_TOP * beans.lens_area() - beans.boss_rim(cut),
            beans.boss_sweeps(cut),
            act,
            block_area + beans.boss_rim_area(cut),
        )
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(act, points, radius, vec![]))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps,
            cut: vec![],
            join: vec![],
        }),
        variant: Some(if fillet {
            "fillets/spline-walls-at-a-sharp-corner"
        } else {
            "chamfers/spline-walls-at-a-sharp-corner"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

impl Beans {
    /// The boss rim's runs as sweeps, each along the whole of its bean: a round's ball centre `r`
    /// in from the wall and `r` under the top, or a chamfer's edge along the top.
    fn boss_sweeps(&self, cut: Cut) -> Vec<Sweep> {
        let r = cut.size();
        [&self.a, &self.b]
            .into_iter()
            .map(|lp| {
                let (section, depth) = match cut {
                    Cut::Round(_) => (
                        Section::Round {
                            radius: r,
                            reach: 1.01 * SQRT_2 * r,
                        },
                        r,
                    ),
                    Cut::Chamfer(..) => (Section::Chord { reach: 1.01 * r }, 0.0),
                };
                let spine = Spine::sample(
                    |t| {
                        let [p, d, _] = lp.at(t);
                        let n = lp.inward(t);
                        let off = depth;
                        let grow = 1.0 - off * lp.curvature(t);
                        let point = [p[0] + off * n[0], p[1] + off * n[1], BOSS_TOP - off];
                        let sides = match cut {
                            Cut::Round(_) => [[-n[0], -n[1], 0.0], [0.0, 0.0, 1.0]],
                            Cut::Chamfer(..) => [[0.0, 0.0, -r], [r * n[0], r * n[1], 0.0]],
                        };
                        (point, [d[0] * grow, d[1] * grow, 0.0], sides)
                    },
                    0.0,
                    lp.n(),
                    512,
                    true,
                );
                Sweep {
                    spine,
                    section,
                    fill: false,
                }
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------
// fillets/across-a-repeated-knot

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

/// The slab's side, 20 mm each way.
const SIDE: f64 = 20.0;

/// The cubic B-spline basis on the clamped `knots` at `u`, worked as the polynomials of knot span
/// `span` (so a span's pieces run on smoothly past its ends), and their first two derivatives:
/// the Cox–de Boor recursion with the derivative formula of L. Piegl and W. Tiller, *The NURBS
/// Book*, 2nd ed., 1997, §2.3. `(first control point, [values, d/du, d²/du²])`.
fn span_basis(knots: &[f64], span: usize, u: f64) -> (usize, [[f64; 4]; 3]) {
    // Degree-k functions N_{span−k+i, k}, i = 0..=k, from the degree below.
    let ratio = |a: f64, b: f64| if b > a { 1.0 / (b - a) } else { 0.0 };
    let mut levels: Vec<Vec<f64>> = vec![vec![1.0]];
    for k in 1..=3 {
        let prev = &levels[k - 1];
        let mut next = vec![0.0; k + 1];
        for i in 0..=k {
            let j = span + i - k;
            // N_{j,k} = (u − t_j)/(t_{j+k} − t_j) N_{j,k−1} + (t_{j+k+1} − u)/(t_{j+k+1} − t_{j+1}) N_{j+1,k−1}.
            let left = if i >= 1 { prev[i - 1] } else { 0.0 };
            let right = if i < k { prev[i] } else { 0.0 };
            next[i] = (u - knots[j]) * ratio(knots[j], knots[j + k]) * left
                + (knots[j + k + 1] - u) * ratio(knots[j + 1], knots[j + k + 1]) * right;
        }
        levels.push(next);
    }
    // dN_{j,p} = p (N_{j,p−1}/(t_{j+p} − t_j) − N_{j+1,p−1}/(t_{j+p+1} − t_{j+1})), applied to
    // the degree-2 functions for the first derivative, and to their derivatives for the second.
    let deriv = |lower: &[f64], p: usize| {
        let mut out = [0.0; 4];
        for (i, o) in out.iter_mut().enumerate().take(p + 1) {
            let j = span + i - p;
            let left = if i >= 1 { lower[i - 1] } else { 0.0 };
            let right = if i < p { lower[i] } else { 0.0 };
            *o = p as f64
                * (left * ratio(knots[j], knots[j + p])
                    - right * ratio(knots[j + 1], knots[j + p + 1]));
        }
        out
    };
    let d1 = deriv(&levels[2], 3);
    // The second derivative: the first derivative's formula on the degree-2 functions'
    // derivatives, which are the degree-1 functions' differences.
    let d_two = deriv(&levels[1], 2);
    let d2 = deriv(&d_two[..3], 3);
    let mut n = [0.0; 4];
    n.copy_from_slice(&levels[3]);
    (span - 3, [n, d1, d2])
}

/// A slab whose top curves both ways: clamped cubic along x on `knots`, a single cubic span along
/// y. Its first two columns of heights are equal, and its last two, so the top is level along x
/// at the side faces x = 0 and x = 20; and across y it rises from the front face and then curves
/// down, so the top's section across the front edge is convex.
#[derive(Clone, Debug)]
struct KnotSlab {
    knots: Vec<f64>,
    heights: Vec<[f64; 4]>,
}

/// The heights' rise along y, the same in every column.
const ACROSS: [f64; 4] = [5.0, 6.5, 7.0, 6.5];

impl KnotSlab {
    /// The slab with the interior knots `inner` along x, and column offsets along x that turn
    /// both ways.
    fn new(inner: &[f64]) -> KnotSlab {
        let mut knots = vec![0.0; 4];
        knots.extend_from_slice(inner);
        knots.extend_from_slice(&[1.0; 4]);
        let m = knots.len() - 4;
        let wave = [1.0, -0.5, 0.6, -0.2];
        let heights = (0..m)
            .map(|i| {
                // Equal first and last pairs of columns.
                let w = if i < 2 || i + 2 >= m {
                    0.0
                } else {
                    wave[(i - 2) % wave.len()]
                };
                ACROSS.map(|h| h + w)
            })
            .collect();
        KnotSlab { knots, heights }
    }

    /// The same top with the knot `at` inserted along x: Boehm's insertion, as in L. Piegl and
    /// W. Tiller, *The NURBS Book*, 2nd ed., 1997, §5.2, which leaves the surface as it was.
    fn inserted(&self, at: f64) -> KnotSlab {
        let t = &self.knots;
        let k = self.span_of(at);
        let mut heights = Vec::with_capacity(self.heights.len() + 1);
        for i in 0..=self.heights.len() {
            heights.push(if i + 3 <= k {
                self.heights[i]
            } else if i > k {
                self.heights[i - 1]
            } else {
                let a = (at - t[i]) / (t[i + 3] - t[i]);
                [0, 1, 2, 3].map(|j| a * self.heights[i][j] + (1.0 - a) * self.heights[i - 1][j])
            });
        }
        let mut knots = t.clone();
        knots.insert(k + 1, at);
        KnotSlab { knots, heights }
    }

    fn primitive(&self) -> Primitive {
        Primitive::Slab {
            frame: Frame::at([0.0; 3]),
            size: [SIDE, SIDE],
            knots_u: self.knots.clone(),
            knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            heights: self.heights.iter().map(|h| h.to_vec()).collect(),
        }
    }

    /// The slab's volume: `400 Σ hᵢⱼ ∫Nᵢ ∫Bⱼ`, with `∫Nᵢ = (tᵢ₊₄ − tᵢ)/4` and `∫Bⱼ = 1/4`.
    fn volume(&self) -> f64 {
        SIDE * SIDE
            * self
                .heights
                .iter()
                .enumerate()
                .map(|(i, h)| {
                    (self.knots[i + 4] - self.knots[i]) / 4.0 * h.iter().sum::<f64>() / 4.0
                })
                .sum::<f64>()
    }

    /// The knot span holding `u`, the last one for u = 1.
    fn span_of(&self, u: f64) -> usize {
        let m = self.knots.len() - 4;
        (3..m).rev().find(|&k| self.knots[k] <= u).unwrap_or(3)
    }

    /// The top's height and its derivatives in x and y (`[f, fx, fy, fxx, fxy, fyy]`) at
    /// `(x, y)`, on the polynomials of knot span `span`.
    fn top_in(&self, span: usize, x: f64, y: f64) -> [f64; 6] {
        let (u, v) = (x / SIDE, y / SIDE);
        let (first, [n, nu, nuu]) = span_basis(&self.knots, span, u);
        let w = 1.0 - v;
        let b = [w * w * w, 3.0 * v * w * w, 3.0 * v * v * w, v * v * v];
        let bv = [
            -3.0 * w * w,
            3.0 * w * w - 6.0 * v * w,
            6.0 * v * w - 3.0 * v * v,
            3.0 * v * v,
        ];
        let bvv = [6.0 * w, 18.0 * v - 12.0, 6.0 - 18.0 * v, 6.0 * v];
        let mut out = [0.0; 6];
        for a in 0..4 {
            for (c, h) in self.heights[first + a].iter().enumerate() {
                out[0] += n[a] * b[c] * h;
                out[1] += nu[a] * b[c] * h;
                out[2] += n[a] * bv[c] * h;
                out[3] += nuu[a] * b[c] * h;
                out[4] += nu[a] * bv[c] * h;
                out[5] += n[a] * bvv[c] * h;
            }
        }
        let (s, s2) = (1.0 / SIDE, 1.0 / (SIDE * SIDE));
        [
            out[0],
            out[1] * s,
            out[2] * s,
            out[3] * s2,
            out[4] * s2,
            out[5] * s2,
        ]
    }

    /// The top at `(x, y)` on the span that holds it.
    fn top(&self, x: f64, y: f64) -> [f64; 6] {
        self.top_in(self.span_of((x / SIDE).clamp(0.0, 1.0)), x, y)
    }

    /// The top's upward unit normal at `(x, y)` on span `span`.
    fn normal_in(&self, span: usize, x: f64, y: f64) -> Vec3 {
        let f = self.top_in(span, x, y);
        unit3([-f[1], -f[2], 1.0])
    }

    /// The distinct interior knots' x, and the spans between them: `(x0, x1, span)`.
    fn pieces(&self) -> Vec<(f64, f64, usize)> {
        let m = self.knots.len() - 4;
        (3..m)
            .filter(|&k| self.knots[k + 1] > self.knots[k])
            .map(|k| (self.knots[k] * SIDE, self.knots[k + 1] * SIDE, k))
            .collect()
    }

    /// The front top edge's point at `x`, on span `span`.
    fn edge_in(&self, span: usize, x: f64) -> Vec3 {
        [x, 0.0, self.top_in(span, x, 0.0)[0]]
    }

    /// The centre of the ball of radius `r` touching the front face y = 0 and the top at the
    /// contact over `x`, on span `span`: `(centre, contact)`. The contact's y solves
    /// `y + r f_y / √(1 + f_x² + f_y²) = r`, by Brent's method.
    fn ball_in(&self, span: usize, x: f64, r: f64) -> (Vec3, Vec3) {
        let at = |y: f64| {
            let n = self.normal_in(span, x, y);
            let s = [x, y, self.top_in(span, x, y)[0]];
            (sub3(s, mul3(n, r)), s)
        };
        let y = brent(|y| at(y).0[1] - r, 0.0, 3.0 * r, 1e-15).expect("the ball touches the top");
        at(y)
    }

    /// The point where a ray from `p` along unit `e` leaves the solid through the top, between
    /// `lo` and `hi` along it, by Brent's method on the height over the top divided by the
    /// distance (so that a ray from a point of the top finds the far crossing).
    fn exit(&self, p: Vec3, e: Vec3, lo: f64, hi: f64) -> f64 {
        let h = |t: f64| {
            let q = add3(p, mul3(e, t));
            (q[2] - self.top(q[0], q[1])[0]) / t
        };
        if h(lo) >= 0.0 {
            // A ray from the edge along the top's tangent, within rounding: it leaves at once.
            return lo;
        }
        brent(h, lo, hi, 1e-15).unwrap_or_else(|| panic!("the ray from {p:?} along {e:?} stays in"))
    }

    /// The x of the front top edge's point in the plane through `c` square to unit `t`, within
    /// `2r` of `c` along x.
    fn edge_in_plane(&self, c: Vec3, t: Vec3, r: f64) -> f64 {
        brent(
            |q| dot3(sub3(self.edge_in(self.span_of(q / SIDE), q), c), t),
            c[0] - 2.0 * r,
            c[0] + 2.0 * r,
            1e-15,
        )
        .expect("the section plane meets the edge")
    }

    /// The round's section at the contact over `x` on `span`: the spine's point, the section's
    /// area and its first moment about the centre, over the wedge from the front face's contact
    /// to the top's, past the ball and inside the solid. In polar coordinates about the centre,
    /// split where the ray passes the edge: before it the ray leaves through the front face, in
    /// closed form; after it, through the top, by root-finding.
    fn round_section(
        &self,
        span: usize,
        x: f64,
        r: f64,
        tangent: Vec3,
        panels: usize,
    ) -> (f64, Vec3) {
        let (c, s) = self.ball_in(span, x, r);
        let t = unit3(tangent);
        let a = [0.0, -1.0, 0.0];
        let mut b = cross3(t, a);
        let m = unit3(sub3(s, c));
        if dot3(b, m) < 0.0 {
            b = mul3(b, -1.0);
        }
        let angle = |v: Vec3| dot3(v, b).patan2(dot3(v, a));
        let xe = self.edge_in_plane(c, t, r);
        let e = sub3([xe, 0.0, self.top(xe, 0.0)[0]], c);
        let (ae, am) = (angle(e), angle(m));
        let dir = |al: f64| {
            let (sn, cs) = al.psin_cos();
            add3(mul3(a, cs), mul3(b, sn))
        };
        let reach = 2.0 * dot3(e, e).sqrt();
        let terms = |al: f64, rho: f64| {
            let d = dir(al);
            let w = [0.5 * (rho * rho - r * r), (rho.powi(3) - r.powi(3)) / 3.0];
            [w[0], w[1] * d[0], w[1] * d[1], w[1] * d[2]]
        };
        let front = |al: f64| terms(al, -r / dir(al)[1]);
        let hit = |al: f64| self.exit(c, dir(al), 0.5 * r, reach);
        let top = |al: f64| terms(al, hit(al));
        let mut sum = gauss4(&front, 0.0, ae, panels);
        let x_at = |al: f64| c[0] + hit(al) * dir(al)[0];
        for (lo, hi) in self.knot_splits(x_at, ae, am) {
            let part = gauss4(&top, lo, hi, panels);
            for k in 0..4 {
                sum[k] += part[k];
            }
        }
        (sum[0], [sum[1], sum[2], sum[3]])
    }

    /// [lo, hi] cut where `x_at`, the x of the point a ray leaves through the top, crosses an
    /// interior knot line, across which the top is less smooth: Brent's method on each sign
    /// change, the ends taken a hair inside.
    fn knot_splits(&self, x_at: impl Fn(f64) -> f64, lo: f64, hi: f64) -> Vec<(f64, f64)> {
        let hair = 1e-6 * (hi - lo);
        let (xl, xh) = (x_at(lo + hair), x_at(hi - hair));
        let mut cuts: Vec<f64> = self
            .pieces()
            .iter()
            .skip(1)
            .map(|&(x0, _, _)| x0)
            .filter(|&k| (xl - k) * (xh - k) < 0.0)
            .filter_map(|k| brent(|a| x_at(a) - k, lo + hair, hi - hair, 1e-15))
            .collect();
        cuts.sort_by(f64::total_cmp);
        let mut ends = vec![lo];
        ends.extend(cuts);
        ends.push(hi);
        ends.windows(2).map(|w| (w[0], w[1])).collect()
    }

    /// The chamfer's contacts at the edge's point over `x` on span `span`, each `d` straight from
    /// the edge in the plane square to it: down the front face, and on the top, by Newton's
    /// method. `(edge, on the front, on the top)`.
    fn chamfer_contacts(&self, span: usize, x: f64, d: [f64; 2]) -> (Vec3, Vec3, Vec3) {
        let e = self.edge_in(span, x);
        let fx = self.top_in(span, x, 0.0)[1];
        let t = unit3([1.0, 0.0, fx]);
        let p = add3(e, mul3(unit3([fx, 0.0, -1.0]), d[0]));
        let on_top = |w: [f64; 2]| [w[0], w[1], self.top(w[0], w[1])[0]];
        let q = newton(
            |w| {
                let v = sub3(on_top(w), e);
                [dot3(v, t), dot3(v, v).sqrt() - d[1]]
            },
            [x, 0.95 * d[1]],
            1e-13,
        )
        .expect("the chamfer's top contact is found");
        (e, p, on_top(q))
    }

    /// The chamfer's section at the edge's point over `x`: its area and first moment about the
    /// edge, in polar coordinates about the edge from the front face's contact. Up to the top's
    /// contact the ray meets the chord; past it, to the top's tangent at the edge, it leaves
    /// through the top, which bulges past the chord.
    fn chamfer_section(&self, span: usize, x: f64, d: [f64; 2], panels: usize) -> (f64, Vec3) {
        let (e, p, q) = self.chamfer_contacts(span, x, d);
        let f = self.top_in(span, x, 0.0);
        let t = unit3([1.0, 0.0, f[1]]);
        let a = unit3(sub3(p, e));
        let b = cross3(t, a);
        let b = if dot3(b, sub3(q, e)) < 0.0 {
            mul3(b, -1.0)
        } else {
            b
        };
        let angle = |v: Vec3| dot3(v, b).patan2(dot3(v, a));
        // The top's tangent at the edge, in the section plane, pointing into the top.
        let n = unit3([-f[1], -f[2], 1.0]);
        let mut tau = cross3(t, n);
        if tau[1] < 0.0 {
            tau = mul3(tau, -1.0);
        }
        let (aq, at) = (angle(sub3(q, e)), angle(tau));
        assert!(aq < at, "the top bulges past the chord");
        let dir = |al: f64| {
            let (sn, cs) = al.psin_cos();
            add3(mul3(a, cs), mul3(b, sn))
        };
        let (pp, qq) = (sub3(p, e), sub3(q, e));
        let terms = |al: f64, rho: f64| {
            let dd = dir(al);
            let w = rho.powi(3) / 3.0;
            [0.5 * rho * rho, w * dd[0], w * dd[1], w * dd[2]]
        };
        // The ray meets the chord p + s(q − p) where its cross product with the chord vanishes.
        let chord = |al: f64| {
            let dd = dir(al);
            let k = sub3(qq, pp);
            let along = |v: Vec3| [dot3(v, a), dot3(v, b)];
            let (dd2, k2, p2) = (along(dd), along(k), along(pp));
            terms(al, cross2(p2, k2) / cross2(dd2, k2))
        };
        let far = 2.0 * d[0].max(d[1]);
        let hit = |al: f64| self.exit(e, dir(al), 1e-7, far);
        let top = |al: f64| terms(al, hit(al));
        let mut sum = gauss4(&chord, 0.0, aq, panels);
        let x_at = |al: f64| e[0] + hit(al) * dir(al)[0];
        for (lo, hi) in self.knot_splits(x_at, aq, at) {
            let part = gauss4(&top, lo, hi, panels);
            for k in 0..4 {
                sum[k] += part[k];
            }
        }
        (sum[0], [sum[1], sum[2], sum[3]])
    }

    /// The round's spine at the contact over `x` on `span`, and its first two derivatives in x,
    /// by five-point central differences on the span's own polynomials (which run on smoothly
    /// past the span's ends).
    fn round_spine(&self, span: usize, x: f64, r: f64) -> [Vec3; 3] {
        let h = 1e-3;
        let c = |k: f64| self.ball_in(span, x + k * h, r).0;
        let (m2, m1, z, p1, p2) = (c(-2.0), c(-1.0), c(0.0), c(1.0), c(2.0));
        let d1 = mul3(
            add3(sub3(mul3(p1, 8.0), mul3(m1, 8.0)), sub3(m2, p2)),
            1.0 / (12.0 * h),
        );
        let d2 = mul3(
            add3(
                add3(mul3(add3(p1, m1), 16.0), mul3(z, -30.0)),
                mul3(add3(p2, m2), -1.0),
            ),
            1.0 / (12.0 * h * h),
        );
        [z, d1, d2]
    }

    /// The volume `cut` takes along the whole front top edge, by the tube formula along the
    /// ball's centre curve (or, for a chamfer, the edge), each knot span by itself: there the top
    /// is C¹ only, and the curve's curvature jumps where the contact crosses the knot line.
    /// Eight-point Gauss–Legendre on `panels` panels along each span and round each section.
    fn blend_volume(&self, cut: Cut, panels: usize) -> f64 {
        self.pieces()
            .into_iter()
            .map(|(x0, x1, span)| {
                let g = |x: f64| {
                    let (d1, d2, (area, moment)) = match cut {
                        Cut::Round(r) => {
                            let [_, d1, d2] = self.round_spine(span, x, r);
                            (d1, d2, self.round_section(span, x, r, d1, panels))
                        }
                        Cut::Chamfer(a, b) => {
                            let f = self.top_in(span, x, 0.0);
                            (
                                [1.0, 0.0, f[1]],
                                [0.0, 0.0, f[3]],
                                self.chamfer_section(span, x, [a, b], panels),
                            )
                        }
                    };
                    let speed = dot3(d1, d1).sqrt();
                    area * speed - dot3(moment, d2) / speed
                };
                // Where the section's far end crosses a knot line its area bends: split there.
                let far = |x: f64| match cut {
                    Cut::Round(r) => {
                        let [c, d1, _] = self.round_spine(span, x, r);
                        self.edge_in_plane(c, unit3(d1), r)
                    }
                    Cut::Chamfer(a, b) => self.chamfer_contacts(span, x, [a, b]).2[0],
                };
                let (f0, f1) = (far(x0), far(x1));
                let mut ends = vec![x0];
                for k in self.pieces().iter().skip(1).map(|p| p.0) {
                    if (f0 - k) * (f1 - k) < 0.0
                        && let Some(x) = brent(|x| far(x) - k, x0, x1, 1e-15)
                    {
                        ends.push(x);
                    }
                }
                ends.push(x1);
                ends.sort_by(f64::total_cmp);
                ends.windows(2)
                    .map(|w| swept::gauss(&g, w[0], w[1], panels))
                    .sum::<f64>()
            })
            .sum()
    }

    /// The top's area element `√(1 + f_x² + f_y²)` at `(x, y)` on span `span`.
    fn stretch_in(&self, span: usize, x: f64, y: f64) -> f64 {
        let f = self.top_in(span, x, y);
        (1.0 + f[1] * f[1] + f[2] * f[2]).sqrt()
    }

    /// The slab's area: the bottom, the front and back faces (`∫ f dx`, polynomial on each knot
    /// span) and the side faces, exact by Gauss–Legendre; the top by Gauss–Legendre on `panels`
    /// panels each way on each knot span.
    fn area(&self, panels: usize) -> f64 {
        let mut sum = SIDE * SIDE;
        for (x0, x1, span) in self.pieces() {
            sum += swept::gauss(
                &|x| {
                    swept::gauss(&|y| self.stretch_in(span, x, y), 0.0, SIDE, panels)
                        + self.top_in(span, x, 0.0)[0]
                        + self.top_in(span, x, SIDE)[0]
                },
                x0,
                x1,
                panels,
            );
        }
        sum + swept::gauss(
            &|y| self.top(0.0, y)[0] + self.top(SIDE, y)[0],
            0.0,
            SIDE,
            panels,
        )
    }

    /// The chamfer's contacts over `x` on `span`, as [`Self::chamfer_contacts`], with their
    /// derivatives in x: the front's from the top's second derivative, the top's by implicit
    /// differentiation of the two conditions that place it (in the plane square to the edge,
    /// `d[1]` from it). `[edge, front, top, d front/dx, d top/dx]`.
    fn chamfer_motion(&self, span: usize, x: f64, d: [f64; 2]) -> [Vec3; 5] {
        let (e, p, q) = self.chamfer_contacts(span, x, d);
        let f = self.top_in(span, x, 0.0);
        let k = 1.0 / (1.0 + f[1] * f[1]).sqrt();
        let de = [1.0, 0.0, f[1]];
        let t = mul3(de, k);
        let dt = mul3([-f[1], 0.0, 1.0], f[3] * k * k * k);
        let dp = add3(de, mul3([1.0, 0.0, f[1]], d[0] * f[3] * k * k * k));
        let g = self.top(q[0], q[1]);
        let (t0, t1) = ([1.0, 0.0, g[1]], [0.0, 1.0, g[2]]);
        let v = sub3(q, e);
        let rho = dot3(v, v).sqrt();
        let j = [
            [dot3(t0, t), dot3(t1, t)],
            [dot3(v, t0) / rho, dot3(v, t1) / rho],
        ];
        let fx = [-dot3(de, t) + dot3(v, dt), -dot3(v, de) / rho];
        let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        let w = [
            -(j[1][1] * fx[0] - j[0][1] * fx[1]) / det,
            -(-j[1][0] * fx[0] + j[0][0] * fx[1]) / det,
        ];
        [e, p, q, dp, add3(mul3(t0, w[0]), mul3(t1, w[1]))]
    }

    /// What `cut` along the whole front top edge does to the slab's area: the blend's face added,
    /// and taken away the strips of the front face and the top between the edge and the
    /// contacts, and the section's area at each side face (the blend's section there lies in
    /// it). Over each knot span, split where the chamfer's top contact crosses a knot line, by
    /// eight-point Gauss–Legendre on `panels` panels.
    ///
    /// A round's face is the arc of the ball between its contacts swept along the centre curve
    /// `c(x)`: its area element is `r (|c′| − r w·c″/|c′|) dθ dx` for the unit `w` from the centre
    /// square to `c′` (the tube's, A. Gray, *Tubes*, 2nd ed., 2004, ch. 3), and `∫w dθ` over the
    /// arc is in closed form. A chamfer's face is ruled between its contacts; its area is
    /// `∫∫ |(p′ + s(q′ − p′)) × (q − p)| ds dx`. The front face keeps `∫ z dx` below the front
    /// contact curve (Green's theorem in its plane), and the top loses the strip
    /// `0 ≤ y ≤ y(x)` between the edge and the top's contact curve, with its area element.
    fn blend_area(&self, cut: Cut, panels: usize) -> f64 {
        let front_edge = |(x0, x1, span): (f64, f64, usize)| {
            swept::gauss(&|x| self.top_in(span, x, 0.0)[0], x0, x1, panels)
        };
        let mut sum = -self.pieces().into_iter().map(front_edge).sum::<f64>();
        for (x0, x1, span) in self.pieces() {
            let g = |x: f64| match cut {
                Cut::Round(r) => {
                    let [c, d1, d2] = self.round_spine(span, x, r);
                    let (_, s) = self.ball_in(span, x, r);
                    let a = [0.0, -1.0, 0.0];
                    let m = unit3(sub3(s, c));
                    let theta = dot3(cross3(m, a), cross3(m, a)).sqrt().patan2(dot3(m, a));
                    let b = unit3(sub3(m, mul3(a, dot3(m, a))));
                    let (sn, cs) = theta.psin_cos();
                    let w = add3(mul3(a, sn), mul3(b, 1.0 - cs));
                    let speed = dot3(d1, d1).sqrt();
                    let face = r * theta * speed - r * r * dot3(w, d2) / speed;
                    // The front contact c + r a runs as the centre does in x and z.
                    let top = swept::gauss(&|y| self.stretch_in(span, x, y), 0.0, s[1], panels);
                    face + c[2] * d1[0] - top
                }
                Cut::Chamfer(d0, d1) => {
                    let [_, p, q, dp, dq] = self.chamfer_motion(span, x, [d0, d1]);
                    let pq = sub3(q, p);
                    let face = swept::gauss(
                        &|u| {
                            let n = cross3(add3(dp, mul3(sub3(dq, dp), u)), pq);
                            dot3(n, n).sqrt()
                        },
                        0.0,
                        1.0,
                        panels,
                    );
                    let qs = self.span_of(q[0] / SIDE);
                    let top = swept::gauss(&|y| self.stretch_in(qs, q[0], y), 0.0, q[1], panels);
                    face + p[2] * dp[0] - top * dq[0]
                }
            };
            let mut ends = vec![x0, x1];
            if let Cut::Chamfer(d0, d1) = cut {
                let far = |x: f64| self.chamfer_contacts(span, x, [d0, d1]).2[0];
                let (f0, f1) = (far(x0), far(x1));
                for k in self.pieces().iter().skip(1).map(|p| p.0) {
                    if (f0 - k) * (f1 - k) < 0.0
                        && let Some(x) = brent(|x| far(x) - k, x0, x1, 1e-15)
                    {
                        ends.push(x);
                    }
                }
            }
            ends.sort_by(f64::total_cmp);
            sum += ends
                .windows(2)
                .map(|w| swept::gauss(&g, w[0], w[1], panels))
                .sum::<f64>();
        }
        let section = |x: f64| {
            let span = self.span_of(x / SIDE);
            match cut {
                Cut::Round(r) => {
                    let [_, d1, _] = self.round_spine(span, x, r);
                    self.round_section(span, x, r, d1, panels).0
                }
                Cut::Chamfer(a, b) => self.chamfer_section(span, x, [a, b], panels).0,
            }
        };
        sum - section(0.0) - section(SIDE)
    }

    /// Points just either side (`KNOT_SIDE` along x) of each interior knot line, with their
    /// outward unit normals from the top's own derivatives. On the top, beside the blend at
    /// y = 5: the top's normal. On a round, the middle of the ball's arc between its contacts at
    /// the contact over x: that arc lies square to the centre curve, and its normal there is
    /// the unit sum of the front face's and the top's normals at the contacts. Across a knot
    /// line the top is C¹ at least, so either side's normals agree to within the step; a
    /// chamfer's face is cut square to the edge, whose turning jumps at a doubled knot, so it has
    /// no points here.
    fn knot_normals(&self, cut: Cut) -> Vec<(Vec3, Option<Vec3>)> {
        let mut out = Vec::new();
        for k in self.pieces().iter().skip(1).map(|p| p.0) {
            for x in [k - KNOT_SIDE, k + KNOT_SIDE] {
                let span = self.span_of(x / SIDE);
                let y = 5.0;
                out.push((
                    [x, y, self.top_in(span, x, y)[0]],
                    Some(self.normal_in(span, x, y)),
                ));
                if let Cut::Round(r) = cut {
                    let (c, s) = self.ball_in(span, x, r);
                    let n = unit3(add3(unit3(sub3(s, c)), [0.0, -1.0, 0.0]));
                    out.push((add3(c, mul3(n, r)), Some(n)));
                }
            }
        }
        out
    }

    /// The blend as sweeps, one a knot span.
    fn sweeps(&self, cut: Cut) -> Vec<Sweep> {
        self.pieces()
            .into_iter()
            .map(|(x0, x1, span)| match cut {
                Cut::Round(r) => {
                    let far = 1.05
                        * (0..=16)
                            .map(|k| {
                                let x = x0 + (x1 - x0) * k as f64 / 16.0;
                                let c = self.ball_in(span, x, r).0;
                                let e = self.edge_in(span, c[0]);
                                dot3(sub3(e, c), sub3(e, c)).sqrt()
                            })
                            .fold(r, f64::max);
                    Sweep {
                        spine: Spine::sample(
                            |x| {
                                let [c, d1, _] = self.round_spine(span, x, r);
                                let s = self.ball_in(span, x, r).1;
                                (c, d1, [[0.0, -1.0, 0.0], unit3(sub3(s, c))])
                            },
                            x0,
                            x1,
                            128,
                            false,
                        ),
                        section: Section::Round {
                            radius: r,
                            reach: far,
                        },
                        fill: false,
                    }
                }
                Cut::Chamfer(d1, d2) => Sweep {
                    spine: Spine::sample(
                        |x| {
                            let (e, p, q) = self.chamfer_contacts(span, x, [d1, d2]);
                            let f = self.top_in(span, x, 0.0);
                            (e, [1.0, 0.0, f[1]], [sub3(p, e), sub3(q, e)])
                        },
                        x0,
                        x1,
                        128,
                        false,
                    ),
                    section: Section::Chord {
                        reach: 1.05 * d1.max(d2),
                    },
                    fill: false,
                },
            })
            .collect()
    }
}

/// `∫ f` over [a, b] for a four-valued `f`, by eight-point Gauss–Legendre on `panels` equal
/// panels.
fn gauss4(f: &dyn Fn(f64) -> [f64; 4], a: f64, b: f64, panels: usize) -> [f64; 4] {
    let mut sum = [0.0; 4];
    let h = (b - a) / panels as f64;
    for i in 0..panels {
        let m = a + h * (i as f64 + 0.5);
        for (x, w) in GAUSS8 {
            for t in [m - 0.5 * h * x, m + 0.5 * h * x] {
                let v = f(t);
                for k in 0..4 {
                    sum[k] += 0.5 * h * w * v[k];
                }
            }
        }
    }
    sum
}

/// Eight-point Gauss–Legendre nodes on [−1, 1] about the middle, and their weights; the other
/// four are their mirror images.
const GAUSS8: [(f64, f64); 4] = [
    (0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_5),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_3),
];

/// How far either side of a knot line `across-a-repeated-knot` asks for the normal, mm along x.
const KNOT_SIDE: f64 = 5e-4;

/// The slab of `across-a-repeated-knot`: knots along x at 0.5 twice (0), at 0.25, 0.5 and 0.75
/// (1), or at 0.5 with knots inserted a hair (10⁻⁴) in from each end (2).
fn knot_slab(kind: u64) -> KnotSlab {
    match kind {
        0 => KnotSlab::new(&[0.5, 0.5]),
        1 => KnotSlab::new(&[0.25, 0.5, 0.75]),
        _ => KnotSlab::new(&[0.5]).inserted(1e-4).inserted(1.0 - 1e-4),
    }
}

/// A slab 20 × 20 whose top curves both ways, its knots along x at 0.5 twice (so the top is only
/// C¹ across x = 10), or at 0.25, 0.5 and 0.75 once each, or at 0.5 with knots inserted a hair
/// (10⁻⁴) in from each end. Its front top edge rounded 1 or chamfered 1 along its whole length, named across the
/// knot line or anywhere. The top is level along x at the side faces, so the blend's section
/// there lies in the side face and the blend runs the edge's length exactly. The volume by the
/// tube formula along the ball's centre curve (or the edge), its section in polar coordinates
/// about the centre (or the edge), each knot span by itself; the area by the blend's face less
/// the strips it takes from the faces it meets. Judged by the truth, and by the
/// normals just either side of each knot line on the top and on a round, which must agree. The
/// three slabs are taken in turn.
pub(super) fn across_a_repeated_knot(r: &mut Rng, fillet: bool) -> Drawn {
    let slab = knot_slab(r.turn(3) as u64);
    let cut = if fillet {
        Cut::Round(1.0)
    } else {
        Cut::Chamfer(1.0, 1.0)
    };
    let taken = slab.blend_volume(cut, 4);
    let x = if r.next_u64().is_multiple_of(2) {
        10.0
    } else {
        r.range(2.0, 18.0)
    };
    let base: Shape = slab.primitive().into();
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let exact = Exact {
        result_volume: Some(slab.volume() - taken),
        result_area: Some(slab.area(4) + slab.blend_area(cut, 4)),
        chain: Some(vec![Step::Act(blend(
            act,
            vec![[x, 0.0, slab.top(x, 0.0)[0]]],
            1.0,
            vec![],
        ))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps: slab.sweeps(cut),
            cut: vec![],
            join: vec![],
        }),
        normals: Some(Normals {
            op: None,
            points: slab.knot_normals(cut),
        }),
        variant: Some(if fillet {
            "fillets/across-a-repeated-knot"
        } else {
            "chamfers/across-a-repeated-knot"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

// ---------------------------------------------------------------------------------------------
// fillets/ends-on-a-spline-face, on a curved top

/// The heights of a slab 20 × 20 whose single bicubic span curves both ways, all between 5 and 8.
const CURVED: [[f64; 4]; 4] = [
    [5.0, 6.0, 7.0, 6.0],
    [6.0, 8.0, 7.0, 5.0],
    [7.0, 7.0, 6.0, 6.0],
    [6.0, 5.0, 6.0, 7.0],
];

fn curved_slab() -> KnotSlab {
    KnotSlab {
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        heights: CURVED.to_vec(),
    }
}

/// A post standing on the curved slab: its section square to its axis `d` the square
/// `[0, 4]²` in `ex`, `ey` from `origin` (under the top), running along `d` to `length`.
#[derive(Clone, Copy, Debug)]
struct Post {
    origin: Vec3,
    ex: Vec3,
    ey: Vec3,
    d: Vec3,
    length: f64,
}

impl Post {
    /// An upright post on the plan `[x0, x0 + 4] × [y0, y0 + 4]`, from z = 1 to 15.
    fn upright(x0: f64, y0: f64) -> Post {
        Post {
            origin: [x0, y0, 1.0],
            ex: [1.0, 0.0, 0.0],
            ey: [0.0, 1.0, 0.0],
            d: [0.0, 0.0, 1.0],
            length: 14.0,
        }
    }

    /// The post on [8, 12]² leaning `lean` toward +x about its foot's edge line through (8, ·, 1),
    /// its top's middle at z = 15.
    fn leaning(lean: f64) -> Post {
        let (s, c) = lean.psin_cos();
        Post {
            origin: [8.0, 8.0, 1.0],
            ex: [c, 0.0, -s],
            ey: [0.0, 1.0, 0.0],
            d: [s, 0.0, c],
            length: (14.0 + 2.0 * s) / c,
        }
    }

    fn at(&self, a: f64, b: f64, s: f64) -> Vec3 {
        add3(
            add3(self.origin, mul3(self.ex, a)),
            add3(mul3(self.ey, b), mul3(self.d, s)),
        )
    }

    fn primitive(&self) -> Primitive {
        Primitive::Box {
            frame: Frame {
                origin: self.origin,
                x: self.ex,
                y: self.ey,
                z: self.d,
            },
            size: [4.0, 4.0, self.length],
        }
    }

    /// How far along the post's line through `(a, b)` it leaves the slab through its top: Brent's
    /// method on the height over the top, in closed form for an upright post.
    fn foot(&self, slab: &KnotSlab, a: f64, b: f64) -> f64 {
        if self.d[2] == 1.0 {
            let p = self.at(a, b, 0.0);
            return slab.top(p[0], p[1])[0] - p[2];
        }
        brent(
            |s| {
                let p = self.at(a, b, s);
                p[2] - slab.top(p[0], p[1])[0]
            },
            0.0,
            self.length,
            1e-15,
        )
        .expect("the post's line meets the top")
    }

    /// The length of the post's line through `(a, b)` above the slab's top.
    fn above(&self, slab: &KnotSlab, a: f64, b: f64) -> f64 {
        self.length - self.foot(slab, a, b)
    }
}

/// `∫∫ g` over the region a blend of size `s` takes at the corner `(a0, b0)` of a square section,
/// `out` the signs from the corner out of it: past the ball (the circle of radius `s` about
/// `corner − out·s`), or the chord's corner triangle. For the round, with `u = s sin φ` the
/// circle's square root becomes smooth. Eight-point Gauss–Legendre on `panels` panels each way.
fn over_corner(
    g: &impl Fn(f64, f64) -> f64,
    corner: P2,
    out: P2,
    fillet: bool,
    s: f64,
    panels: usize,
) -> f64 {
    let c = [corner[0] - out[0] * s, corner[1] - out[1] * s];
    let at = |u: f64, v: f64| g(c[0] + out[0] * u, c[1] + out[1] * v);
    if fillet {
        swept::gauss(
            &|phi: f64| {
                let (sn, cs) = phi.psin_cos();
                let u = s * sn;
                s * cs * swept::gauss(&|v| at(u, v), s * cs, s, panels)
            },
            0.0,
            FRAC_PI_2,
            panels,
        )
    } else {
        swept::gauss(
            &|u: f64| swept::gauss(&|v| at(u, v), s - u, s, panels),
            0.0,
            s,
            panels,
        )
    }
}

/// `∫∫ g` over the square `[0, 4]²`, by eight-point Gauss–Legendre on `panels` panels each way.
fn over_square(g: &impl Fn(f64, f64) -> f64, panels: usize) -> f64 {
    swept::gauss(
        &|a: f64| swept::gauss(&|b| g(a, b), 0.0, 4.0, panels),
        0.0,
        4.0,
        panels,
    )
}

/// One case of `ends-on-a-spline-face` on the curved slab: the post (0), the pit (1), the post
/// flush with the slab's front face (2) or the post leaning 10° (3), its edge at the section's
/// corner `corner` (with `out` the signs out of the section) blended at `s`. `(base, want,
/// volume, area, a point of the edge)`.
///
/// The area is the slab's, less the part of the top the blended post stands on (or the pit
/// opens), with the post's (or pit's) sides and its top (or floor), the blended section: the
/// sides are ruled along the axis, so they hold `∮ (length above the top) ds` round the
/// section's boundary, and the part of the top holds `∫∫ |N| / |N·d| dA` over the section,
/// `N = (−f_x, −f_y, 1)` the top's normal where the axis `d` through the point meets it (the
/// area's projection along `d`).
fn curved_post_case(
    kind: usize,
    corner: P2,
    out: P2,
    fillet: bool,
    s: f64,
    panels: usize,
) -> (Shape, Shape, f64, f64, Vec3) {
    let slab = curved_slab();
    let prim: Shape = slab.primitive().into();
    let slab_volume = slab.volume();
    let post = match kind {
        2 => Post::upright(8.0, 0.0),
        3 => Post::leaning(10f64.to_radians()),
        _ => Post::upright(8.0, 8.0),
    };
    // The region the blend takes or fills, as the section's corner piece along the post's axis.
    let c = [corner[0] - out[0] * s, corner[1] - out[1] * s];
    let lo = [c[0].min(corner[0]), c[1].min(corner[1])];
    let far = 30.0;
    let quad = Primitive::Box {
        frame: Frame {
            origin: post.at(lo[0], lo[1], -far),
            x: post.ex,
            y: post.ey,
            z: post.d,
        },
        size: [s, s, 2.0 * far + post.length],
    };
    let region: Shape = if fillet {
        Shape::bool(
            Op::Difference,
            quad,
            rod(
                post.at(c[0], c[1], -far - 1.0),
                post.at(c[0], c[1], far + 1.0 + post.length),
                s,
            ),
        )
    } else {
        let mid = post.at(
            corner[0] - out[0] * s / 2.0,
            corner[1] - out[1] * s / 2.0,
            0.0,
        );
        let n = unit3(add3(mul3(post.ex, out[0]), mul3(post.ey, out[1])));
        Shape::bool(Op::Intersection, quad, halfspace(mid, n, post.d))
    };
    let edge_point = post.at(
        corner[0],
        corner[1],
        0.5 * (post.foot(&slab, corner[0], corner[1]) + post.length),
    );
    // The top's area over the section's point (a, b), per unit of the section's area. The pit is
    // the upright post's section.
    let shaft = if kind == 1 {
        Post::upright(8.0, 8.0)
    } else {
        post
    };
    let stretch = |a: f64, b: f64| {
        let p = shaft.at(a, b, shaft.foot(&slab, a, b));
        let f = slab.top(p[0], p[1]);
        let n = [-f[1], -f[2], 1.0];
        dot3(n, n).sqrt() / dot3(n, shaft.d).abs()
    };
    let corner_area = if fillet {
        s * s * (1.0 - FRAC_PI_4)
    } else {
        s * s / 2.0
    };
    let trace =
        over_square(&stretch, panels) - over_corner(&stretch, corner, out, fillet, s, panels);
    let faces = |side: &dyn Fn(f64, f64) -> f64| {
        slab.area(panels) - trace
            + (16.0 - corner_area)
            + round_section(side, corner, out, fillet, s, panels)
    };
    if kind == 1 {
        let pit = axis_box([8.0, 8.0, 2.0], [12.0, 12.0, 20.0]);
        let base = Shape::bool(Op::Difference, prim.clone(), pit.clone());
        let fill = Shape::bool(
            Op::Intersection,
            region,
            Shape::bool(Op::Intersection, prim.clone(), pit),
        );
        let depth = |a: f64, b: f64| slab.top(8.0 + a, 8.0 + b)[0] - 2.0;
        let volume = slab_volume - over_square(&depth, panels)
            + over_corner(&depth, corner, out, fillet, s, panels);
        let area = faces(&depth);
        let point = [
            8.0 + corner[0],
            8.0 + corner[1],
            0.5 * (2.0 + slab.top(8.0 + corner[0], 8.0 + corner[1])[0]),
        ];
        return (
            base.clone(),
            Shape::bool(Op::Union, base, fill),
            volume,
            area,
            point,
        );
    }
    let above = |a: f64, b: f64| post.above(&slab, a, b);
    let base = Shape::bool(Op::Union, prim.clone(), post.primitive());
    let want = Shape::bool(
        Op::Union,
        prim,
        Shape::bool(Op::Difference, post.primitive(), region),
    );
    let volume = slab_volume + over_square(&above, panels)
        - over_corner(&above, corner, out, fillet, s, panels);
    (base, want, volume, faces(&above), edge_point)
}

/// `∮ g ds` round the boundary of the square `[0, 4]²` with its corner `corner` blended at `s`
/// (`out` the signs from the corner out of it): the square's four sides less the two legs the
/// blend cuts off, with the quarter circle about `corner − out·s` or the chord. Eight-point
/// Gauss–Legendre on `panels` panels along each piece.
fn round_section(
    g: &dyn Fn(f64, f64) -> f64,
    corner: P2,
    out: P2,
    fillet: bool,
    s: f64,
    panels: usize,
) -> f64 {
    let along = |f: &dyn Fn(f64) -> f64, len: f64| swept::gauss(&|t| f(t), 0.0, len, panels);
    let sides = along(&|t| g(t, 0.0) + g(t, 4.0) + g(0.0, t) + g(4.0, t), 4.0);
    let legs = along(
        &|t| g(corner[0] - out[0] * t, corner[1]) + g(corner[0], corner[1] - out[1] * t),
        s,
    );
    let c = [corner[0] - out[0] * s, corner[1] - out[1] * s];
    let cut = if fillet {
        along(
            &|phi| {
                let (sn, cs) = phi.psin_cos();
                s * g(c[0] + out[0] * s * cs, c[1] + out[1] * s * sn)
            },
            FRAC_PI_2,
        )
    } else {
        along(
            &|t| SQRT_2 * g(corner[0] - out[0] * (s - t), corner[1] - out[1] * t),
            s,
        )
    };
    sides - legs + cut
}

/// `ends-on-a-spline-face` on a slab whose top curves both ways: an upright post on it, a pit in
/// it, a post flush with its front face, or a post leaning 10°, one edge along the post's axis
/// rounded or chamfered. The blend runs on and is cut by the top, so it takes or fills the
/// section's corner piece along the axis, from the top to the post's top (or the pit's floor):
/// `∫∫ (length above the top) dA` over that piece, the length in closed form for an upright post
/// and by Brent's method along a leaning one; the area as [`curved_post_case`] says. The result
/// is a boolean of primitives. The four kinds are taken in turn, each at the size 1 and at a drawn
/// one.
pub(super) fn ends_on_a_curved_spline_face(r: &mut Rng, fillet: bool) -> Drawn {
    let [kind, drawn] = r.turns([4, 2]);
    let i = (r.next_u64() % 4) as usize;
    // Corners in the section's own coordinates; the flush post's edge at (12, 0) is its corner
    // (4, 0), where the top and the front face meet.
    let (corner, out) = if kind == 2 && r.next_u64().is_multiple_of(2) {
        ([4.0, 0.0], [1.0, -1.0])
    } else {
        let a = if i.is_multiple_of(2) { 0.0 } else { 4.0 };
        let b = if i / 2 == 0 { 0.0 } else { 4.0 };
        (
            [a, b],
            [
                if a == 0.0 { -1.0 } else { 1.0 },
                if b == 0.0 { -1.0 } else { 1.0 },
            ],
        )
    };
    let s = if drawn == 0 { 1.0 } else { r.range(0.5, 1.8) };
    let (base, want, volume, area, point) = curved_post_case(kind, corner, out, fillet, s, 4);
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(act, vec![point], s, vec![]))]),
        variant: Some(if fillet {
            "fillets/ends-on-a-spline-face"
        } else {
            "chamfers/ends-on-a-spline-face"
        }),
        ..Default::default()
    };
    (base, want, exact)
}

// ---------------------------------------------------------------------------------------------
// fillets/curved-slab-top-with-boss-and-hole

/// A piece of a plane section's boundary: `λ ↦ (point, derivative)` for λ over [0, 1].
type Piece<'a> = Box<dyn Fn(f64) -> (Vec3, Vec3) + 'a>;

/// The area and the first moment about `pole` of the plane region whose boundary runs through
/// `pieces` in turn, in the plane square to `t`: the fan of triangles from the pole, `A = ½∮ (p ×
/// p′)·t` and `M = ⅓∮ p (p × p′)·t` with `p` measured from the pole (Green's theorem). Turned to a
/// positive area whichever way round the pieces run. Eight-point Gauss–Legendre on `panels`
/// panels along each piece.
fn green(pole: Vec3, t: Vec3, pieces: &[Piece], panels: usize) -> (f64, Vec3) {
    let mut sum = [0.0; 4];
    for piece in pieces {
        let part = gauss4(
            &|l| {
                let (q, d) = piece(l);
                let p = sub3(q, pole);
                let w = dot3(cross3(p, d), t);
                [0.5 * w, p[0] * w / 3.0, p[1] * w / 3.0, p[2] * w / 3.0]
            },
            0.0,
            1.0,
            panels,
        );
        for k in 0..4 {
            sum[k] += part[k];
        }
    }
    let s = sum[0].signum();
    (s * sum[0], [s * sum[1], s * sum[2], s * sum[3]])
}

/// The trace of the face `face` (a function negative on one side of it and its gradient) in the
/// plane square to `t`, from `from` to `to`, both on the face and in that plane: over the chord
/// between them, the point a distance μ across it, square to it in the plane, where the face
/// is, by Brent's method; its derivative from `F(chord + μ·across) = 0`, `μ′ = −∇F·(to −
/// from) / ∇F·across`. The trace must cross each line across the chord once within half the
/// chord's length.
fn trace<'a>(
    face: &'a (dyn Fn(Vec3) -> (f64, Vec3) + 'a),
    from: Vec3,
    to: Vec3,
    t: Vec3,
) -> Piece<'a> {
    let chord = sub3(to, from);
    let across = unit3(cross3(t, chord));
    let w = 0.5 * dot3(chord, chord).sqrt();
    Box::new(move |l: f64| {
        let base = add3(from, mul3(chord, l));
        let at = |mu: f64| face(add3(base, mul3(across, mu))).0;
        let mu = brent(at, -w, w, 1e-15).expect("the face crosses the line across the chord");
        let p = add3(base, mul3(across, mu));
        let g = face(p).1;
        let dmu = -dot3(g, chord) / dot3(g, across);
        (p, add3(chord, mul3(across, dmu)))
    })
}

/// The straight piece from `a` to `b`.
fn segment<'a>(a: Vec3, b: Vec3) -> Piece<'a> {
    Box::new(move |l: f64| (add3(a, mul3(sub3(b, a), l)), sub3(b, a)))
}

/// The arc of the circle about `c` through `a` and `b`, both `r` from it, the short way.
fn arc<'a>(c: Vec3, r: f64, a: Vec3, b: Vec3) -> Piece<'a> {
    let u = unit3(sub3(a, c));
    let q = sub3(b, c);
    let v = unit3(sub3(q, mul3(u, dot3(q, u))));
    let angle = dot3(q, v).patan2(dot3(q, u));
    Box::new(move |l: f64| {
        let (s, co) = (angle * l).psin_cos();
        (
            add3(c, mul3(add3(mul3(u, co), mul3(v, s)), r)),
            mul3(add3(mul3(u, -s), mul3(v, co)), r * angle),
        )
    })
}

/// The radius of the boss and the hole.
const RIM: f64 = 3.0;

/// The slab of `curved-slab-top-with-boss-and-hole`: a single bicubic span whose first two
/// columns of heights along x are equal, and its last two, so the top is level along x at the
/// side faces, and curves both ways between.
const LEVEL_ENDS: [[f64; 4]; 4] = [
    [5.0, 6.5, 7.0, 6.5],
    [5.0, 6.5, 7.0, 6.5],
    [6.0, 7.5, 7.0, 6.0],
    [6.0, 7.5, 7.0, 6.0],
];

fn level_ends_slab() -> KnotSlab {
    KnotSlab {
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        heights: LEVEL_ENDS.to_vec(),
    }
}

/// An upright cylinder of radius [`RIM`] about `axis` meeting the slab's top: a boss standing
/// through it from z = 1 to 12 (its foot a concave edge), or a hole through the slab (its rim a
/// convex one).
#[derive(Clone, Copy, Debug)]
struct Rim {
    axis: P2,
    boss: bool,
}

/// The boss's axis and the hole's.
const BOSS_AT: P2 = [5.5, 13.0];
const HOLE_AT: P2 = [14.5, 9.0];

/// The round's ball at one place round a rim: its centre and that curve's first two
/// derivatives, its contacts with the cylinder and the top.
#[derive(Clone, Copy, Debug)]
struct RimBall {
    centre: [Vec3; 3],
    on_cylinder: Vec3,
    on_top: Vec3,
    /// The top's (or cap's) contact's derivative along the curve.
    on_top_d: Vec3,
}

/// How a chamfer's contact `x = X(w)` moves along its edge `e`, where it solves `(x − e)·e′ = 0`
/// and `|x − e| = d`: `dw` by implicit differentiation of the two, with `xw` the partial
/// derivatives of `X` and `e1`, `e2` the edge's first two derivatives.
fn contact_motion(x: Vec3, xw: [Vec3; 2], e: Vec3, e1: Vec3, e2: Vec3) -> [f64; 2] {
    let v = sub3(x, e);
    let rho = dot3(v, v).sqrt();
    let j = [
        [dot3(xw[0], e1), dot3(xw[1], e1)],
        [dot3(v, xw[0]) / rho, dot3(v, xw[1]) / rho],
    ];
    let f = [-dot3(e1, e1) + dot3(v, e2), -dot3(v, e1) / rho];
    let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
    [
        -(j[1][1] * f[0] - j[0][1] * f[1]) / det,
        -(-j[1][0] * f[0] + j[0][0] * f[1]) / det,
    ]
}

/// A round's face, per unit of its centre curve's parameter: the arc of the ball of radius `r`
/// from the unit `a` to the unit `m` (both square to `c1`) swept along the centre curve with
/// derivatives `c1`, `c2`. Its area element is `r (|c′| − r w·c″/|c′|) dθ` for the unit `w` from
/// the centre square to `c′` (the tube's, A. Gray, *Tubes*, 2nd ed., 2004, ch. 3), and `∫w dθ`
/// over the arc is `sin Θ a + (1 − cos Θ) n`, `n` the unit square to `a` toward `m`.
fn round_face(r: f64, a: Vec3, m: Vec3, c1: Vec3, c2: Vec3) -> f64 {
    let theta = dot3(cross3(a, m), cross3(a, m)).sqrt().patan2(dot3(a, m));
    let n = unit3(sub3(m, mul3(a, dot3(m, a))));
    let (sn, cs) = theta.psin_cos();
    let w = add3(mul3(a, sn), mul3(n, 1.0 - cs));
    let speed = dot3(c1, c1).sqrt();
    r * theta * speed - r * r * dot3(w, c2) / speed
}

/// A chamfer's ruled face from `p` to `q`, per unit of the edge's parameter, with the contacts'
/// derivatives `dp`, `dq`: `∫₀¹ |(p′ + s(q′ − p′)) × (q − p)| ds`, by Gauss–Legendre on
/// `panels` panels.
fn ruled_face(p: Vec3, q: Vec3, dp: Vec3, dq: Vec3, panels: usize) -> f64 {
    let pq = sub3(q, p);
    swept::gauss(
        &|u| {
            let n = cross3(add3(dp, mul3(sub3(dq, dp), u)), pq);
            dot3(n, n).sqrt()
        },
        0.0,
        1.0,
        panels,
    )
}

impl Rim {
    /// +1 where the ball rolls above the top (the boss's foot, outside the solid), −1 below it
    /// (the hole's rim, inside).
    fn sigma(&self) -> f64 {
        if self.boss { 1.0 } else { -1.0 }
    }

    fn primitive(&self) -> Primitive {
        let (z0, z1) = if self.boss { (1.0, 12.0) } else { (-1.0, 10.0) };
        rod(
            [self.axis[0], self.axis[1], z0],
            [self.axis[0], self.axis[1], z1],
            RIM,
        )
    }

    /// The cylinder as a face: the distance from its axis less its radius, and its gradient.
    fn cylinder(&self, p: Vec3) -> (f64, Vec3) {
        let (dx, dy) = (p[0] - self.axis[0], p[1] - self.axis[1]);
        let l = dx.hypot(dy);
        (l - RIM, [dx / l, dy / l, 0.0])
    }

    /// The edge's point at azimuth `phi` and its first two derivatives in `phi`.
    fn edge(&self, slab: &KnotSlab, phi: f64) -> [Vec3; 3] {
        let (s, c) = phi.psin_cos();
        let (x, y) = (self.axis[0] + RIM * c, self.axis[1] + RIM * s);
        let f = slab.top(x, y);
        let (dx, dy) = (-RIM * s, RIM * c);
        [
            [x, y, f[0]],
            [dx, dy, f[1] * dx + f[2] * dy],
            [
                -RIM * c,
                -RIM * s,
                f[3] * dx * dx + 2.0 * f[4] * dx * dy + f[5] * dy * dy
                    - f[1] * RIM * c
                    - f[2] * RIM * s,
            ],
        ]
    }

    /// The ball of radius `r` whose centre lies at azimuth `psi`, `RIM + r` from the axis, and `r`
    /// from the top along its normal, above it or below as [`Rim::sigma`] says: the top's contact
    /// `(x, y)` by Newton's method. The centre's derivatives in closed form: its plan is a circle,
    /// and its height's derivative is `f_x x_c′ + f_y y_c′`, since the curve runs square to the
    /// top's normal at the contact; the contact's own derivative, which the second derivative
    /// needs, from differentiating `(x, y) + σr g(x, y) = centre's plan` with `g` the normal's
    /// plan, `−(f_x, f_y)/√(1 + f_x² + f_y²)`.
    fn ball(&self, slab: &KnotSlab, r: f64, psi: f64) -> RimBall {
        let sg = self.sigma();
        let rho = RIM + r;
        let (s, c) = psi.psin_cos();
        let plan = [self.axis[0] + rho * c, self.axis[1] + rho * s];
        let d1 = [-rho * s, rho * c];
        let d2 = [-rho * c, -rho * s];
        let offset = |w: [f64; 2]| {
            let f = slab.top(w[0], w[1]);
            let n = (1.0 + f[1] * f[1] + f[2] * f[2]).sqrt();
            [
                w[0] - sg * r * f[1] / n - plan[0],
                w[1] - sg * r * f[2] / n - plan[1],
            ]
        };
        let [x, y] = newton(offset, plan, 1e-13).expect("the ball touches the top");
        let f = slab.top(x, y);
        let n = (1.0 + f[1] * f[1] + f[2] * f[2]).sqrt();
        let lean = (f[1] * f[3] + f[2] * f[4], f[1] * f[4] + f[2] * f[5]);
        // ∂g/∂x and ∂g/∂y.
        let gx = [
            -f[3] / n + f[1] * lean.0 / n.powi(3),
            -f[4] / n + f[2] * lean.0 / n.powi(3),
        ];
        let gy = [
            -f[4] / n + f[1] * lean.1 / n.powi(3),
            -f[5] / n + f[2] * lean.1 / n.powi(3),
        ];
        let j = [
            [1.0 + sg * r * gx[0], sg * r * gy[0]],
            [sg * r * gx[1], 1.0 + sg * r * gy[1]],
        ];
        let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        let xp = (j[1][1] * d1[0] - j[0][1] * d1[1]) / det;
        let yp = (j[0][0] * d1[1] - j[1][0] * d1[0]) / det;
        let z = f[0] + sg * r / n;
        let zp = f[1] * d1[0] + f[2] * d1[1];
        let zpp = (f[3] * xp + f[4] * yp) * d1[0]
            + (f[4] * xp + f[5] * yp) * d1[1]
            + f[1] * d2[0]
            + f[2] * d2[1];
        RimBall {
            centre: [
                [plan[0], plan[1], z],
                [d1[0], d1[1], zp],
                [d2[0], d2[1], zpp],
            ],
            on_cylinder: [self.axis[0] + RIM * c, self.axis[1] + RIM * s, z],
            on_top: [x, y, f[0]],
            on_top_d: [xp, yp, f[1] * xp + f[2] * yp],
        }
    }

    /// The edge's azimuth where it crosses the plane through `c` square to `t`, near `psi`.
    fn edge_in_plane(&self, slab: &KnotSlab, c: Vec3, t: Vec3, psi: f64) -> f64 {
        brent(
            |phi| dot3(sub3(self.edge(slab, phi)[0], c), t),
            psi - 0.5,
            psi + 0.5,
            1e-15,
        )
        .expect("the section plane meets the edge")
    }

    /// The chamfer's contacts at the edge's point at azimuth `phi`, `d[0]` along the cylinder
    /// (up the boss, down the hole) and `d[1]` along the top, each straight from the edge in the
    /// plane square to it, by Newton's method. `(edge, on the cylinder, on the top)`.
    fn chamfer_contacts(&self, slab: &KnotSlab, phi: f64, d: [f64; 2]) -> (Vec3, Vec3, Vec3) {
        let [e, t, _] = self.edge(slab, phi);
        let on_cylinder = |w: [f64; 2]| {
            let (s, c) = w[0].psin_cos();
            [self.axis[0] + RIM * c, self.axis[1] + RIM * s, w[1]]
        };
        let p = newton(
            |w| {
                let v = sub3(on_cylinder(w), e);
                [dot3(v, t), dot3(v, v).sqrt() - d[0]]
            },
            [phi, e[2] + self.sigma() * d[0]],
            1e-13,
        )
        .expect("the chamfer's cylinder contact is found");
        let on_top = |w: [f64; 2]| [w[0], w[1], slab.top(w[0], w[1])[0]];
        let (s, c) = phi.psin_cos();
        let q = newton(
            |w| {
                let v = sub3(on_top(w), e);
                [dot3(v, t), dot3(v, v).sqrt() - d[1]]
            },
            [e[0] + d[1] * c, e[1] + d[1] * s],
            1e-13,
        )
        .expect("the chamfer's top contact is found");
        (e, on_cylinder(p), on_top(q))
    }

    /// The section `cut` takes or fills at the spine's place `at` (the ball's azimuth for a
    /// round, the edge's for a chamfer): the spine's first two derivatives, the section's area
    /// and its first moment about the spine, by [`green`] round its boundary: from the edge along
    /// the cylinder's trace to its contact, across the ball or the chord to the top's, and back
    /// along the top's trace.
    fn section(
        &self,
        slab: &KnotSlab,
        cut: Cut,
        at: f64,
        panels: usize,
    ) -> (Vec3, Vec3, f64, Vec3) {
        let cylinder = |p: Vec3| self.cylinder(p);
        let top = |p: Vec3| {
            let f = slab.top(p[0], p[1]);
            (p[2] - f[0], [-f[1], -f[2], 1.0])
        };
        match cut {
            Cut::Round(r) => {
                let b = self.ball(slab, r, at);
                let [c, d1, d2] = b.centre;
                let t = unit3(d1);
                let e = self.edge(slab, self.edge_in_plane(slab, c, t, at))[0];
                let pieces = [
                    trace(&cylinder, e, b.on_cylinder, t),
                    arc(c, r, b.on_cylinder, b.on_top),
                    trace(&top, b.on_top, e, t),
                ];
                let (area, moment) = green(c, t, &pieces, panels);
                (d1, d2, area, moment)
            }
            Cut::Chamfer(dc, dt) => {
                let [_, d1, d2] = self.edge(slab, at);
                let t = unit3(d1);
                let (e, p, q) = self.chamfer_contacts(slab, at, [dc, dt]);
                let pieces = [
                    trace(&cylinder, e, p, t),
                    segment(p, q),
                    trace(&top, q, e, t),
                ];
                let (area, moment) = green(e, t, &pieces, panels);
                (d1, d2, area, moment)
            }
        }
    }

    /// The volume `cut` takes off the hole's rim or adds to the boss's foot, all the way round:
    /// the tube formula along the spine, a closed curve, by the trapezoidal rule on `steps`
    /// equal steps of its azimuth, which for a smooth periodic integrand converges geometrically
    /// (P. J. Davis and P. Rabinowitz, *Methods of Numerical Integration*, 2nd ed., 1984, §2.9).
    fn blend_volume(&self, slab: &KnotSlab, cut: Cut, steps: usize, panels: usize) -> f64 {
        let h = TAU / steps as f64;
        (0..steps)
            .map(|k| {
                let (d1, d2, area, moment) = self.section(slab, cut, h * k as f64, panels);
                let speed = dot3(d1, d1).sqrt();
                area * speed - dot3(moment, d2) / speed
            })
            .sum::<f64>()
            * h
    }

    /// The chamfer's contacts at azimuth `phi`, as [`Rim::chamfer_contacts`], and their
    /// derivatives in `phi`: `[edge, on the cylinder, on the top, d/dφ of each contact]`. Each
    /// contact `X(w)` solves `(X − e)·e′ = 0` and `|X − e| = d` for the edge `e(φ)`; its motion
    /// by implicit differentiation of the two.
    fn chamfer_motion(&self, slab: &KnotSlab, phi: f64, d: [f64; 2]) -> [Vec3; 5] {
        let [e, e1, e2] = self.edge(slab, phi);
        let (_, p, q) = self.chamfer_contacts(slab, phi, d);
        let along = |x: Vec3, xw: [Vec3; 2]| {
            let w = contact_motion(x, xw, e, e1, e2);
            add3(mul3(xw[0], w[0]), mul3(xw[1], w[1]))
        };
        let (dx, dy) = (p[0] - self.axis[0], p[1] - self.axis[1]);
        let dp = along(p, [[-dy, dx, 0.0], [0.0, 0.0, 1.0]]);
        let g = slab.top(q[0], q[1]);
        let dq = along(q, [[1.0, 0.0, g[1]], [0.0, 1.0, g[2]]]);
        [e, p, q, dp, dq]
    }

    /// The top's area over the plan between the rim's circle and the top contact `q`'s curve, per
    /// unit of the curve's parameter: `φ′ ∫ ρ √(1 + f_x² + f_y²) dρ` from `RIM` out to `q`, in
    /// polar coordinates `(ρ, φ)` about the axis, with `dq` the plan's derivative.
    fn top_strip(&self, slab: &KnotSlab, q: Vec3, dq: P2, panels: usize) -> f64 {
        let v = [q[0] - self.axis[0], q[1] - self.axis[1]];
        let rho = len2(v);
        let turn = cross2(v, dq) / (rho * rho);
        let (s, c) = (v[1] / rho, v[0] / rho);
        turn * swept::gauss(
            &|w: f64| {
                let f = slab.top(self.axis[0] + w * c, self.axis[1] + w * s);
                w * (1.0 + f[1] * f[1] + f[2] * f[2]).sqrt()
            },
            RIM,
            rho,
            panels,
        )
    }

    /// What `cut` round the whole rim does to the area: the blend's face added, and the strips of
    /// the cylinder and the top between the edge and the contacts taken away (the boss's foot
    /// covers them; the hole's rim takes them off). By the trapezoidal rule on `steps` steps of
    /// the spine's parameter, as [`Rim::blend_volume`], and Gauss–Legendre on `panels` panels
    /// across each strip and face.
    ///
    /// A round's face is the arc of the ball between its contacts swept along the centre curve
    /// `c(ψ)`: its area element is `r (|c′| − r w·c″/|c′|) dθ dψ` for the unit `w` from the
    /// centre square to `c′` (the tube's, A. Gray, *Tubes*, 2nd ed., 2004, ch. 3), and `∫w dθ`
    /// over the arc is in closed form. A chamfer's face is ruled between its contacts:
    /// `∫∫ |(p′ + s(q′ − p′)) × (q − p)| ds dφ`. On the cylinder, unrolled, the strip lies between
    /// the edge's curve and the contact's: `RIM |∮ z dφ − ∮ z dθ|` by Green's theorem.
    fn blend_area(&self, slab: &KnotSlab, cut: Cut, steps: usize, panels: usize) -> f64 {
        let h = TAU / steps as f64;
        let (mut face, mut edge_z, mut contact_z, mut top) = (0.0, 0.0, 0.0, 0.0);
        for k in 0..steps {
            let at = h * k as f64;
            edge_z += self.edge(slab, at)[0][2];
            match cut {
                Cut::Round(r) => {
                    let b = self.ball(slab, r, at);
                    let [c, d1, d2] = b.centre;
                    let a = unit3(sub3(b.on_cylinder, c));
                    let m = unit3(sub3(b.on_top, c));
                    face += round_face(r, a, m, d1, d2);
                    // The cylinder's contact is at the ball's own azimuth.
                    contact_z += c[2];
                    let dq = b.on_top_d;
                    top += self.top_strip(slab, b.on_top, [dq[0], dq[1]], panels);
                }
                Cut::Chamfer(dc, dt) => {
                    let [_, p, q, dp, dq] = self.chamfer_motion(slab, at, [dc, dt]);
                    face += ruled_face(p, q, dp, dq, panels);
                    let (dx, dy) = (p[0] - self.axis[0], p[1] - self.axis[1]);
                    contact_z += p[2] * cross2([dx, dy], [dp[0], dp[1]]) / (RIM * RIM);
                    top += self.top_strip(slab, q, [dq[0], dq[1]], panels);
                }
            }
        }
        h * (face - top - RIM * (contact_z - edge_z).abs())
    }

    /// The slab's area the cylinder changes: the boss's side above the top and its top disc,
    /// less the top under it; or the hole's wall, less the top and the bottom over its disc.
    fn base_area(&self, slab: &KnotSlab) -> f64 {
        let side = integrate(
            |phi| {
                let z = self.edge(slab, phi)[0][2];
                RIM * if self.boss { 12.0 - z } else { z }
            },
            0.0,
            TAU,
        );
        let under = integrate2(
            |rho, phi| {
                let (s, c) = phi.psin_cos();
                let f = slab.top(self.axis[0] + rho * c, self.axis[1] + rho * s);
                rho * (1.0 + f[1] * f[1] + f[2] * f[2]).sqrt()
            },
            [0.0, RIM],
            [0.0, TAU],
        );
        let disc = PI * RIM * RIM;
        side - under + if self.boss { disc } else { -disc }
    }

    /// The volume between the top and the boss's top, z = 12, over the boss's disc, or under the
    /// top over the hole's: in polar coordinates about the axis, to rounding.
    fn plug_volume(&self, slab: &KnotSlab) -> f64 {
        integrate2(
            |rho, phi| {
                let (s, c) = phi.psin_cos();
                let f = slab.top(self.axis[0] + rho * c, self.axis[1] + rho * s)[0];
                rho * if self.boss { 12.0 - f } else { f }
            },
            [0.0, RIM],
            [0.0, TAU],
        )
    }

    /// The blend round the rim as a sweep along its spine.
    fn sweep(&self, slab: &KnotSlab, cut: Cut) -> Sweep {
        let pieces = 256;
        match cut {
            Cut::Round(r) => {
                let far = 1.05
                    * (0..64)
                        .map(|k| {
                            let psi = TAU * k as f64 / 64.0;
                            let c = self.ball(slab, r, psi).centre;
                            let e = self
                                .edge(slab, self.edge_in_plane(slab, c[0], unit3(c[1]), psi))[0];
                            dot3(sub3(e, c[0]), sub3(e, c[0])).sqrt()
                        })
                        .fold(r, f64::max);
                Sweep {
                    spine: Spine::sample(
                        |psi| {
                            let b = self.ball(slab, r, psi);
                            let c = b.centre[0];
                            (
                                c,
                                b.centre[1],
                                [unit3(sub3(b.on_cylinder, c)), unit3(sub3(b.on_top, c))],
                            )
                        },
                        0.0,
                        TAU,
                        pieces,
                        true,
                    ),
                    section: Section::Round {
                        radius: r,
                        reach: far,
                    },
                    fill: self.boss,
                }
            }
            Cut::Chamfer(dc, dt) => Sweep {
                spine: Spine::sample(
                    |phi| {
                        let (e, p, q) = self.chamfer_contacts(slab, phi, [dc, dt]);
                        (e, self.edge(slab, phi)[1], [sub3(p, e), sub3(q, e)])
                    },
                    0.0,
                    TAU,
                    pieces,
                    true,
                ),
                section: Section::Chord {
                    reach: 1.05 * dc.max(dt),
                },
                fill: self.boss,
            },
        }
    }
}

/// The case's base: the slab with the boss standing through its top and the hole through it.
fn boss_and_hole_base(slab: &KnotSlab) -> Shape {
    let boss = Rim {
        axis: BOSS_AT,
        boss: true,
    };
    let hole = Rim {
        axis: HOLE_AT,
        boss: false,
    };
    Shape::bool(
        Op::Difference,
        Shape::bool(Op::Union, slab.primitive(), boss.primitive()),
        hole.primitive(),
    )
}

/// A slab 20 × 20 whose top curves both ways (level along x at its side faces), a cylinder r 3
/// standing through its top as a boss, and a hole r 3 through it. The boss's foot is a concave
/// spline–cylinder edge, the hole's rim a convex one, and the slab's front top edge a spline–plane
/// edge, which runs on at its ends and is cut by the side faces. One of them, or all three in one
/// call, rounded 1 or chamfered 1; or one chamfered 1 along the named face and 0.5 along the other.
/// Round each rim the volume is the tube formula along the ball's centre curve (or the edge, for a
/// chamfer), a closed curve, by the trapezoidal rule; each section by Green's theorem round its
/// boundary, the faces' traces found by root-finding. The front edge's as in
/// `across-a-repeated-knot`. The area as [`Rim::blend_area`] and [`KnotSlab::blend_area`] work
/// it, on the slab's own with the cylinders' sides and discs. Judged by the truth. Each act's
/// choices of edges are taken in turn.
pub(super) fn curved_slab_top_with_boss_and_hole(r: &mut Rng, fillet: bool) -> Drawn {
    let slab = level_ends_slab();
    let rims = [
        Rim {
            axis: BOSS_AT,
            boss: true,
        },
        Rim {
            axis: HOLE_AT,
            boss: false,
        },
    ];
    // Which edges: the boss's foot (0), the hole's rim (1), the front edge (2), or all three (3,
    // not for chamfer_two, which takes one edge).
    let (kind, which) = match r.turn(if fillet { 4 } else { 7 }) {
        k if fillet => (0, k),
        k if k < 4 => (1, k),
        k => (2, k - 4),
    };
    let named_first = r.next_u64().is_multiple_of(2);
    // The first distance runs along the cylinder or the front face, the second along the top.
    let (cut, act) = match kind {
        0 => (Cut::Round(1.0), Act::Fillet),
        1 => (Cut::Chamfer(1.0, 1.0), Act::Chamfer),
        _ if named_first => (Cut::Chamfer(1.0, 0.5), Act::ChamferTwo),
        _ => (Cut::Chamfer(0.5, 1.0), Act::ChamferTwo),
    };
    let edges: Vec<usize> = if which == 3 {
        vec![0, 1, 2]
    } else {
        vec![which]
    };
    let base = boss_and_hole_base(&slab);
    let mut volume = slab.volume() + rims[0].plug_volume(&slab) - rims[1].plug_volume(&slab);
    let mut area = slab.area(4) + rims[0].base_area(&slab) + rims[1].base_area(&slab);
    let mut sweeps = vec![];
    let mut points = vec![];
    for &e in &edges {
        if e == 2 {
            volume -= slab.blend_volume(cut, 4);
            area += slab.blend_area(cut, 4);
            sweeps.extend(slab.sweeps(cut));
            let x = r.range(2.0, 18.0);
            points.push([x, 0.0, slab.top(x, 0.0)[0]]);
        } else {
            let rim = rims[e];
            let v = rim.blend_volume(&slab, cut, 64, 2);
            volume += if rim.boss { v } else { -v };
            area += rim.blend_area(&slab, cut, 64, 2);
            sweeps.push(rim.sweep(&slab, cut));
            points.push(rim.edge(&slab, r.range(0.0, TAU))[0]);
        }
    }
    let radii = if kind == 2 {
        // A point on the face the first distance runs along, far from the edge: the cylinder or
        // the front face, or else the top.
        let x = r.range(3.0, 17.0);
        let phi = r.range(0.0, TAU);
        let (s, c) = phi.psin_cos();
        let point = match (edges[0], named_first) {
            (2, true) => [x, 0.0, 2.0],
            (0, true) => [BOSS_AT[0] + RIM * c, BOSS_AT[1] + RIM * s, 11.0],
            (1, true) => [HOLE_AT[0] + RIM * c, HOLE_AT[1] + RIM * s, 2.0],
            _ => [10.0, 4.0, slab.top(10.0, 4.0)[0]],
        };
        points.push(point);
        vec![0.5]
    } else {
        vec![]
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(act, points, 1.0, radii))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps,
            cut: vec![],
            join: vec![],
        }),
        variant: Some(if fillet {
            "fillets/curved-slab-top-with-boss-and-hole"
        } else {
            "chamfers/curved-slab-top-with-boss-and-hole"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

// ---------------------------------------------------------------------------------------------
// fillets/loft-and-sweep-caps

/// How far above the loft's foot its side's rulings meet: the loft from the bean at z = 0 to its
/// copy scaled by 0.6 at z = 10 is the cone over the bean from the apex (0, 0, 25).
const APEX: f64 = 25.0;
const LOFT_HEIGHT: f64 = 10.0;
const LOFT_SCALE: f64 = 0.6;

fn cross_of(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    dot3(a, cross3(b, c))
}

/// A cap rim of the loft: its foot (`top` false), on its own or on a plate (`convex` false), or
/// its top.
#[derive(Clone, Copy, Debug)]
struct LoftRim {
    top: bool,
    convex: bool,
}

/// The round's ball at one ruling of the loft's side: its centre and that curve's first two
/// derivatives, and its contacts with the cap's plane and with the side.
#[derive(Clone, Copy, Debug)]
struct LoftBall {
    centre: [Vec3; 3],
    on_plane: Vec3,
    on_side: Vec3,
}

impl LoftRim {
    /// The cap plane's height.
    fn height(&self) -> f64 {
        if self.top { LOFT_HEIGHT } else { 0.0 }
    }

    /// The rim's level along the rulings, from the apex (0) to the foot (1).
    fn level(&self) -> f64 {
        if self.top { LOFT_SCALE } else { 1.0 }
    }

    /// The point of the side on the ruling through the bean's point at `t`, at level `l`.
    fn on_ruling(bean: &Loop, t: f64, l: f64) -> Vec3 {
        let q = bean.point(t);
        [l * q[0], l * q[1], APEX * (1.0 - l)]
    }

    /// The rim's point over the bean's parameter `t`.
    fn edge(&self, bean: &Loop, t: f64) -> [Vec3; 3] {
        let [q, d, dd] = bean.at(t);
        let l = self.level();
        [
            [l * q[0], l * q[1], self.height()],
            [l * d[0], l * d[1], 0.0],
            [l * dd[0], l * dd[1], 0.0],
        ]
    }

    /// The ball of radius `r` touching the cap's plane and the side along the ruling through the
    /// bean's point at `t`. The side is a cone, so its tangent plane is the same all along that
    /// ruling, and the ball's centre is where three planes meet: the cap's plane moved `r` into
    /// the solid (or the space above the plate), the tangent plane moved `r` the same way, and
    /// the plane through the ruling square to the tangent plane, in which the contact lies. With
    /// `D = Q − A` along the ruling from the apex `A` to the bean's point `Q`, and `ν = D × Q′`
    /// the tangent plane's normal (outward, the bean running counter-clockwise), the planes are
    /// `z = h ± r`, `ν·(c − A) = ±r|ν|` and `(ν × D)·(c − A) = 0`; differentiating them in `t`
    /// gives the centre's derivatives, from the bean's first three.
    fn ball(&self, bean: &Loop, r: f64, t: f64) -> LoftBall {
        let [q, d, dd] = bean.at(t);
        let ddd = bean.third(t);
        let apex = [0.0, 0.0, APEX];
        let big_d = [q[0], q[1], -APEX];
        let (q1, q2, q3) = (
            [d[0], d[1], 0.0],
            [dd[0], dd[1], 0.0],
            [ddd[0], ddd[1], 0.0],
        );
        let nu = cross3(big_d, q1);
        let nu1 = cross3(big_d, q2);
        let nu2 = add3(cross3(q1, q2), cross3(big_d, q3));
        let m = cross3(nu, big_d);
        let m1 = add3(cross3(nu1, big_d), cross3(nu, q1));
        let m2 = add3(
            add3(cross3(nu2, big_d), mul3(cross3(nu1, q1), 2.0)),
            cross3(nu, q2),
        );
        let len = dot3(nu, nu).sqrt();
        let len1 = dot3(nu, nu1) / len;
        let len2_ = (dot3(nu1, nu1) + dot3(nu, nu2)) / len - dot3(nu, nu1).powi(2) / len.powi(3);
        // Into the solid from the side, or out of it over the plate.
        let side = if self.convex { -1.0 } else { 1.0 };
        let up = if self.top { -1.0 } else { 1.0 };
        let z = [0.0, 0.0, 1.0];
        let rows = [z, nu, m];
        let solve = |b: [f64; 3]| {
            let det = cross_of(rows[0], rows[1], rows[2]);
            let c = add3(
                add3(
                    mul3(cross3(rows[1], rows[2]), b[0]),
                    mul3(cross3(rows[2], rows[0]), b[1]),
                ),
                mul3(cross3(rows[0], rows[1]), b[2]),
            );
            mul3(c, 1.0 / det)
        };
        let b0 = [
            self.height() + up * r,
            dot3(nu, apex) + side * r * len,
            dot3(m, apex),
        ];
        let c = solve(b0);
        // K′c′ = b′ − K′c and K c″ = b″ − 2K′c′ − K″c, the first row's derivatives nothing.
        let b1 = [
            0.0,
            dot3(nu1, apex) + side * r * len1 - dot3(nu1, c),
            dot3(m1, apex) - dot3(m1, c),
        ];
        let c1 = solve(b1);
        let b2 = [
            0.0,
            dot3(nu2, apex) + side * r * len2_ - 2.0 * dot3(nu1, c1) - dot3(nu2, c),
            dot3(m2, apex) - 2.0 * dot3(m1, c1) - dot3(m2, c),
        ];
        let c2 = solve(b2);
        let n = mul3(nu, 1.0 / len);
        LoftBall {
            centre: [c, c1, c2],
            on_plane: [c[0], c[1], self.height()],
            on_side: sub3(c, mul3(n, side * r)),
        }
    }

    /// The side's trace in the upright plane through `pole` square to the level unit `t`, from
    /// level `l0` to level `l1`, as pieces split where the trace crosses a ruling through a knot
    /// of the bean: at level `l` the trace is on the ruling whose `τ` solves `l q(τ)·t = pole·t`,
    /// found by Brent's method near `near`, and its derivative follows from that relation.
    fn trace<'a>(
        bean: &'a Loop,
        pole: Vec3,
        t: Vec3,
        l0: f64,
        l1: f64,
        near: [f64; 2],
    ) -> Vec<Piece<'a>> {
        let target = pole[0] * t[0] + pole[1] * t[1];
        let along = move |tau: f64| {
            let q = bean.point(tau);
            q[0] * t[0] + q[1] * t[1]
        };
        let (lo, hi) = (near[0].min(near[1]) - 0.25, near[0].max(near[1]) + 0.25);
        let tau_at = move |l: f64| {
            brent(|tau| l * along(tau) - target, lo, hi, 1e-15)
                .expect("the plane meets a ruling at this level")
        };
        // The levels where the trace crosses a knot's ruling, in order from l0 to l1.
        let (t0, t1) = (tau_at(l0), tau_at(l1));
        let mut levels = vec![l0];
        let mut k = t0.min(t1).floor() + 1.0;
        while k < t0.max(t1) {
            levels.push(target / along(k));
            k += 1.0;
        }
        levels.push(l1);
        if l1 < l0 {
            levels[1..].sort_by(|a, b| b.total_cmp(a));
        } else {
            levels[1..].sort_by(f64::total_cmp);
        }
        let mut pieces: Vec<Piece<'a>> = vec![];
        for w in levels.windows(2) {
            let (a, b) = (w[0], w[1]);
            pieces.push(Box::new(move |s: f64| {
                let l = a + (b - a) * s;
                let tau = tau_at(l);
                let [q, d, _] = bean.at(tau);
                let qt = q[0] * t[0] + q[1] * t[1];
                let dt = d[0] * t[0] + d[1] * t[1];
                let dtau = -qt / (l * dt);
                let x = [l * q[0], l * q[1], APEX * (1.0 - l)];
                let dx = [q[0] + l * d[0] * dtau, q[1] + l * d[1] * dtau, -APEX];
                (x, mul3(dx, b - a))
            }));
        }
        pieces
    }

    /// The rim's parameter where it crosses the upright plane through `c` square to `t`, near
    /// `near`.
    fn edge_in_plane(&self, bean: &Loop, c: Vec3, t: Vec3, near: f64) -> f64 {
        brent(
            |s| dot3(sub3(self.edge(bean, s)[0], c), t),
            near - 0.5,
            near + 0.5,
            1e-15,
        )
        .expect("the section plane meets the rim")
    }

    /// The chamfer's contacts at the rim's point over `t`, `d[0]` along the cap's plane (into the
    /// cap, or out over the plate) and `d[1]` along the side, each straight from the rim in the
    /// plane square to it: the side's by Brent's method on its trace's level. `(edge, on the
    /// plane, on the side, the side contact's level)`.
    fn chamfer_contacts(&self, bean: &Loop, t: f64, d: [f64; 2]) -> (Vec3, Vec3, Vec3, f64) {
        let [e, d1, _] = self.edge(bean, t);
        let tt = unit3(d1);
        // The bean's inward normal is the tangent turned left.
        let inward = [-tt[1], tt[0], 0.0];
        let into = if self.convex { 1.0 } else { -1.0 };
        let p = add3(e, mul3(inward, into * d[0]));
        let l0 = self.level();
        let target = e[0] * tt[0] + e[1] * tt[1];
        let tau_at = |l: f64| {
            brent(
                |tau| {
                    let q = bean.point(tau);
                    l * (q[0] * tt[0] + q[1] * tt[1]) - target
                },
                t - 0.25,
                t + 0.25,
                1e-15,
            )
            .expect("the plane meets a ruling at this level")
        };
        let at = |l: f64| LoftRim::on_ruling(bean, tau_at(l), l);
        // Up the side from the foot, down it from the top: a level 2d/25 away is past the
        // contact, since the side is no flatter than its rulings.
        let way = if self.top { 1.0 } else { -1.0 };
        let far = l0 + way * 2.0 * d[1] / APEX;
        let l = brent(
            |l| {
                let v = sub3(at(l), e);
                dot3(v, v).sqrt() - d[1]
            },
            l0 + way * 1e-12,
            far,
            1e-15,
        )
        .expect("the chamfer's side contact is found");
        (e, p, at(l), l)
    }

    /// The section `cut` takes or fills at the bean's parameter `t`: the spine's first two
    /// derivatives, the section's area and its first moment about the spine, by [`green`] round
    /// its boundary: from the rim along the cap's plane to its contact, across the ball or the
    /// chord to the side's, and back along the side's trace.
    fn section(&self, bean: &Loop, cut: Cut, t: f64, panels: usize) -> (Vec3, Vec3, f64, Vec3) {
        match cut {
            Cut::Round(r) => {
                let b = self.ball(bean, r, t);
                let [c, d1, d2] = b.centre;
                let tt = unit3(d1);
                let te = self.edge_in_plane(bean, c, tt, t);
                let e = self.edge(bean, te)[0];
                let l_side = (APEX - b.on_side[2]) / APEX;
                let mut pieces = vec![segment(e, b.on_plane), arc(c, r, b.on_plane, b.on_side)];
                pieces.extend(LoftRim::trace(bean, c, tt, l_side, self.level(), [t, te]));
                let (area, moment) = green(c, tt, &pieces, panels);
                (d1, d2, area, moment)
            }
            Cut::Chamfer(dp, ds) => {
                let [_, d1, d2] = self.edge(bean, t);
                let tt = unit3(d1);
                let (e, p, s, l) = self.chamfer_contacts(bean, t, [dp, ds]);
                let mut pieces = vec![segment(e, p), segment(p, s)];
                pieces.extend(LoftRim::trace(bean, e, tt, l, self.level(), [t, t]));
                let (area, moment) = green(e, tt, &pieces, panels);
                (d1, d2, area, moment)
            }
        }
    }

    /// The ruling parameter at the far end of the side's trace in the section at `t`: the rim's
    /// for a round, the side contact's for a chamfer. Where it crosses a knot the section's
    /// integrals bend, so the tube formula is split there.
    fn far(&self, bean: &Loop, cut: Cut, t: f64) -> f64 {
        match cut {
            Cut::Round(r) => {
                let c = self.ball(bean, r, t).centre;
                self.edge_in_plane(bean, c[0], unit3(c[1]), t)
            }
            Cut::Chamfer(dp, ds) => {
                let (_, _, s, l) = self.chamfer_contacts(bean, t, [dp, ds]);
                let [_, d1, _] = self.edge(bean, t);
                let tt = unit3(d1);
                let target = s[0] * tt[0] + s[1] * tt[1];
                brent(
                    |tau| {
                        let q = bean.point(tau);
                        l * (q[0] * tt[0] + q[1] * tt[1]) - target
                    },
                    t - 0.25,
                    t + 0.25,
                    1e-15,
                )
                .expect("the side contact lies on a ruling")
            }
        }
    }

    /// The volume `cut` takes off the rim, or fills at the foot on the plate, all the way round:
    /// the tube formula along the spine, knot span by knot span and split again where the far end
    /// of the section's trace crosses a knot's ruling, by eight-point Gauss–Legendre on `panels`
    /// panels each.
    fn blend_volume(&self, bean: &Loop, cut: Cut, panels: usize) -> f64 {
        let g = |t: f64| {
            let (d1, d2, area, moment) = self.section(bean, cut, t, panels);
            let speed = dot3(d1, d1).sqrt();
            area * speed - dot3(moment, d2) / speed
        };
        (0..10)
            .map(|k| {
                let (a, b) = (k as f64, k as f64 + 1.0);
                let far = |t: f64| self.far(bean, cut, t);
                let (fa, fb) = (far(a), far(b));
                let mut ends = vec![a];
                let mut j = fa.min(fb).floor() + 1.0;
                while j < fa.max(fb) {
                    if let Some(x) = brent(|t| far(t) - j, a, b, 1e-15) {
                        ends.push(x);
                    }
                    j += 1.0;
                }
                ends.push(b);
                ends.sort_by(f64::total_cmp);
                ends.windows(2)
                    .map(|w| swept::gauss(&g, w[0], w[1], panels))
                    .sum::<f64>()
            })
            .sum()
    }

    /// The places along the rim where `cut`'s integrals bend: each knot of the bean, and where
    /// the far end of the section's trace crosses a knot's ruling.
    fn splits(&self, bean: &Loop, cut: Cut) -> Vec<f64> {
        let far = |t: f64| self.far(bean, cut, t);
        let mut ends = vec![];
        for k in 0..10 {
            let (a, b) = (k as f64, k as f64 + 1.0);
            let (fa, fb) = (far(a), far(b));
            ends.push(a);
            let mut j = fa.min(fb).floor() + 1.0;
            while j < fa.max(fb) {
                if let Some(x) = brent(|t| far(t) - j, a, b, 1e-15) {
                    ends.push(x);
                }
                j += 1.0;
            }
        }
        ends.push(10.0);
        ends.sort_by(f64::total_cmp);
        ends
    }

    /// The side's area element per unit of the bean's parameter and of level: the side is
    /// `A + l(Q(τ) − A)`, so its partials are `Q − A` and `l Q′`, and the element is `l |ν(τ)|`
    /// with `ν = (Q − A) × Q′`.
    fn side_element(bean: &Loop, tau: f64) -> f64 {
        let [q, d, _] = bean.at(tau);
        let nu = cross3([q[0], q[1], -APEX], [d[0], d[1], 0.0]);
        dot3(nu, nu).sqrt()
    }

    /// The loft's area: its foot, its top (0.36 of the foot), and its side, `(1 − 0.36)/2 ∫|ν|`.
    /// On the plate, the plate's area less the foot in place of the foot.
    fn base_area(bean: &Loop, convex: bool) -> f64 {
        let foot = bean.area_term(0.0, bean.n());
        let s = LOFT_SCALE;
        let side = (1.0 - s * s) / 2.0 * bean.along(|t| LoftRim::side_element(bean, t), 0.0, 10.0);
        let loft = foot * (1.0 + s * s) + side;
        if convex {
            loft
        } else {
            loft - 2.0 * foot + 2.0 * (40.0 * 40.0 + 2.0 * 40.0 * 3.0)
        }
    }

    /// The chamfer's contacts at the rim's point over `t` with their derivatives in `t`, as
    /// [`LoftRim::chamfer_contacts`]: the plane's from the rim's turning, the side's by implicit
    /// differentiation in the side's own coordinates `(τ, l)`. `([edge, on the plane, on the side,
    /// d plane/dt, d side/dt], [τ, l, dτ/dt])`.
    fn chamfer_motion(&self, bean: &Loop, t: f64, d: [f64; 2]) -> ([Vec3; 5], [f64; 3]) {
        let [e, e1, e2] = self.edge(bean, t);
        let (_, p, s, l) = self.chamfer_contacts(bean, t, d);
        let tau = self.far(bean, Cut::Chamfer(d[0], d[1]), t);
        let speed = dot3(e1, e1).sqrt();
        let tt = mul3(e1, 1.0 / speed);
        let dtt = mul3(sub3(e2, mul3(tt, dot3(e2, tt))), 1.0 / speed);
        let into = if self.convex { 1.0 } else { -1.0 };
        let dp = add3(e1, mul3([-dtt[1], dtt[0], 0.0], into * d[0]));
        let [q, dq, _] = bean.at(tau);
        let xw = [[l * dq[0], l * dq[1], 0.0], [q[0], q[1], -APEX]];
        let w = contact_motion(s, xw, e, e1, e2);
        let ds = add3(mul3(xw[0], w[0]), mul3(xw[1], w[1]));
        ([e, p, s, dp, ds], [tau, l, w[0]])
    }

    /// What `cut` round the whole rim does to the area: the blend's face added, and the strips of
    /// the cap's plane (or the plate's top) and of the side between the rim and the contacts
    /// taken away. The plane's strip by Green's theorem, between the rim, `l²` times the bean, and
    /// the contact's curve; the side's by `∫ τ′ ∫ l|ν(τ)| dl dt` between the rim's level and the
    /// contact's, for the contact on the ruling `τ` at level `l` (for a round, `τ = t`). By
    /// Gauss–Legendre on `panels` panels between [`LoftRim::splits`].
    fn blend_area(&self, bean: &Loop, cut: Cut, panels: usize) -> f64 {
        let l0 = self.level();
        let g = |t: f64| -> [f64; 3] {
            match cut {
                Cut::Round(r) => {
                    let b = self.ball(bean, r, t);
                    let [c, c1, c2] = b.centre;
                    let a = unit3(sub3(b.on_plane, c));
                    let m = unit3(sub3(b.on_side, c));
                    let l = (APEX - b.on_side[2]) / APEX;
                    [
                        round_face(r, a, m, c1, c2),
                        0.5 * (c[0] * c1[1] - c[1] * c1[0]),
                        LoftRim::side_element(bean, t) * (l0 * l0 - l * l) / 2.0,
                    ]
                }
                Cut::Chamfer(dp, ds) => {
                    let ([_, p, s, p1, s1], [tau, l, tau1]) =
                        self.chamfer_motion(bean, t, [dp, ds]);
                    [
                        ruled_face(p, s, p1, s1, panels),
                        0.5 * (p[0] * p1[1] - p[1] * p1[0]),
                        tau1 * LoftRim::side_element(bean, tau) * (l0 * l0 - l * l) / 2.0,
                    ]
                }
            }
        };
        let mut sum = [0.0; 3];
        for w in self.splits(bean, cut).windows(2) {
            for (k, x) in sum.iter_mut().enumerate() {
                *x += swept::gauss(&|t| g(t)[k], w[0], w[1], panels);
            }
        }
        let rim = l0 * l0 * bean.area_term(0.0, bean.n());
        sum[0] - (rim - sum[1]).abs() - sum[2].abs()
    }

    /// The blend round the rim as a sweep, sampled 64 times a knot span so that its samples
    /// fall on the knots, where the spine's curvature jumps.
    fn sweep(&self, bean: &Loop, cut: Cut) -> Sweep {
        let pieces = 640;
        match cut {
            Cut::Round(r) => {
                let far = 1.05
                    * (0..80)
                        .map(|k| {
                            let t = 10.0 * k as f64 / 80.0;
                            let c = self.ball(bean, r, t).centre;
                            let e =
                                self.edge(bean, self.edge_in_plane(bean, c[0], unit3(c[1]), t))[0];
                            dot3(sub3(e, c[0]), sub3(e, c[0])).sqrt()
                        })
                        .fold(r, f64::max);
                Sweep {
                    spine: Spine::sample(
                        |t| {
                            let b = self.ball(bean, r, t);
                            let c = b.centre[0];
                            (
                                c,
                                b.centre[1],
                                [unit3(sub3(b.on_plane, c)), unit3(sub3(b.on_side, c))],
                            )
                        },
                        0.0,
                        10.0,
                        pieces,
                        true,
                    ),
                    section: Section::Round {
                        radius: r,
                        reach: far,
                    },
                    fill: !self.convex,
                }
            }
            Cut::Chamfer(dp, ds) => Sweep {
                spine: Spine::sample(
                    |t| {
                        let (e, p, s, _) = self.chamfer_contacts(bean, t, [dp, ds]);
                        (e, self.edge(bean, t)[1], [sub3(p, e), sub3(s, e)])
                    },
                    0.0,
                    10.0,
                    pieces,
                    true,
                ),
                section: Section::Chord {
                    reach: 1.05 * dp.max(ds),
                },
                fill: !self.convex,
            },
        }
    }
}

/// The loft from the bean (scale 0.6, height 10), and the plate its foot stands on in the concave
/// twin, its top the loft's foot.
fn loft_base(bean: &Loop, convex: bool) -> (Shape, f64) {
    let loft = Primitive::Loft {
        frame: Frame::at([0.0; 3]),
        profile: bean.profile(),
        scale: LOFT_SCALE,
        height: LOFT_HEIGHT,
        top: bean.profile().scaled(LOFT_SCALE),
    };
    let s = LOFT_SCALE;
    let volume = bean.area_term(0.0, bean.n()) * LOFT_HEIGHT * (1.0 + s + s * s) / 3.0;
    if convex {
        (loft.into(), volume)
    } else {
        (
            Shape::bool(Op::Union, loft, loft_plate()),
            volume + 40.0 * 40.0 * 3.0,
        )
    }
}

fn loft_plate() -> Primitive {
    axis_box([-20.0, -20.0, -3.0], [20.0, 20.0, 0.0])
}

/// A cap family's case, taken in turn: the act (0 a round, 1 a chamfer, 2 `chamfer_two`), whether
/// the solid stands alone rather than as the concave twin, and its caps: the first (0), the
/// second (1) or both (2). A round or a chamfer takes each of the three and the twin, and
/// `chamfer_two`, which names one cap, the first, the second and the twin.
fn cap_turn(r: &Rng, fillet: bool) -> (u64, bool, usize) {
    let (kind, k) = match r.turn(if fillet { 4 } else { 7 }) {
        k if fillet => (0, k),
        k if k < 4 => (1, k),
        k => (2, k - 4),
    };
    let twin = if kind == 2 { 2 } else { 3 };
    (kind, k != twin, k.min(2))
}

/// The cap rims of a loft from the bean (scale 0.6, height 10): the foot's, the top's or both,
/// rounded 0.5, chamfered 0.5, or chamfered 0.5 along the named face and 0.25 along the other;
/// and the concave twin, the loft on a plate with its foot blended alike. The side is the cone
/// over the bean from the apex (0, 0, 25), so the ball's centre is where three planes meet, in
/// closed form with its derivatives. The volume by the tube formula along the ball's centre
/// curve (or the rim), each section by Green's theorem round its boundary, the side's trace in
/// it found ruling by ruling. The area as [`LoftRim::blend_area`] works it. Judged by the truth.
/// The rims and the twin are taken in turn, as [`cap_turn`] says.
pub(super) fn loft_caps(r: &mut Rng, fillet: bool) -> Drawn {
    let bean = Loop::bean();
    let (kind, convex, which) = cap_turn(r, fillet);
    let plane_first = r.next_u64().is_multiple_of(2);
    let (cut, act) = match kind {
        0 => (Cut::Round(0.5), Act::Fillet),
        1 => (Cut::Chamfer(0.5, 0.5), Act::Chamfer),
        _ if plane_first => (Cut::Chamfer(0.5, 0.25), Act::ChamferTwo),
        _ => (Cut::Chamfer(0.25, 0.5), Act::ChamferTwo),
    };
    let rims: Vec<LoftRim> = match (convex, which) {
        (false, _) => vec![LoftRim { top: false, convex }],
        (true, k @ 0..=1) => vec![LoftRim {
            top: k == 1,
            convex,
        }],
        _ => vec![
            LoftRim { top: false, convex },
            LoftRim { top: true, convex },
        ],
    };
    let (base, mut volume) = loft_base(&bean, convex);
    let mut area = LoftRim::base_area(&bean, convex);
    let mut sweeps = vec![];
    let mut points = vec![];
    for rim in &rims {
        let v = rim.blend_volume(&bean, cut, 4);
        volume += if convex { -v } else { v };
        area += rim.blend_area(&bean, cut, 4);
        sweeps.push(rim.sweep(&bean, cut));
        points.push(rim.edge(&bean, r.range(0.0, 10.0))[0]);
    }
    let radii = if kind == 2 {
        // A point on the face the first distance runs along, far from the rim: the cap (or the
        // plate's top), or the side halfway up.
        let point = match (rims[0].top, convex, plane_first) {
            (false, true, true) => [0.0, -4.0, 0.0],
            (true, _, true) => [0.0, -2.4, LOFT_HEIGHT],
            (false, false, true) => [19.0, 19.0, 0.0],
            _ => LoftRim::on_ruling(&bean, r.range(0.0, 10.0), 0.8),
        };
        points.push(point);
        vec![0.25]
    } else {
        vec![]
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(act, points, 0.5, radii))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps,
            cut: vec![],
            join: vec![],
        }),
        variant: Some(if fillet {
            "fillets/loft-and-sweep-caps"
        } else {
            "chamfers/loft-and-sweep-caps"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The pipe's radius: a disc swept along [`PIPE_PATH`].
const PIPE: f64 = 2.0;

/// The pipe's path, a cubic Bézier from the origin heading up z, its least radius of curvature
/// over 8.
const PIPE_PATH: [Vec3; 4] = [
    [0.0, 0.0, 0.0],
    [0.0, 0.0, 5.0],
    [2.0, 1.0, 10.0],
    [6.0, 2.0, 12.0],
];

/// A cubic Bézier, evaluated as its polynomial, which runs on past its ends.
#[derive(Clone, Copy, Debug)]
struct Bezier {
    ctrl: [Vec3; 4],
}

impl Bezier {
    /// The point and its first two derivatives at `s`.
    fn at(&self, s: f64) -> [Vec3; 3] {
        let c = self.ctrl;
        let v = 1.0 - s;
        let b = [v * v * v, 3.0 * s * v * v, 3.0 * s * s * v, s * s * s];
        let d = [sub3(c[1], c[0]), sub3(c[2], c[1]), sub3(c[3], c[2])].map(|x| mul3(x, 3.0));
        let dd = [sub3(d[1], d[0]), sub3(d[2], d[1])].map(|x| mul3(x, 2.0));
        let mut out = [[0.0; 3]; 3];
        for k in 0..4 {
            out[0] = add3(out[0], mul3(c[k], b[k]));
        }
        let b2 = [v * v, 2.0 * s * v, s * s];
        for k in 0..3 {
            out[1] = add3(out[1], mul3(d[k], b2[k]));
        }
        out[2] = add3(mul3(dd[0], v), mul3(dd[1], s));
        out
    }

    fn reversed(&self) -> Bezier {
        let c = self.ctrl;
        Bezier {
            ctrl: [c[3], c[2], c[1], c[0]],
        }
    }

    /// The parameter of the path's point nearest `p`, near `seed`: Newton's method on
    /// `(p − P(s))·P′(s) = 0`.
    fn nearest(&self, p: Vec3, seed: f64) -> f64 {
        let mut s = seed;
        for _ in 0..50 {
            let [q, d, dd] = self.at(s);
            let v = sub3(p, q);
            let step = dot3(v, d) / (dot3(v, dd) - dot3(d, d));
            s -= step;
            if step.abs() < 1e-15 {
                break;
            }
        }
        s
    }

    fn length(&self) -> f64 {
        integrate(
            |s| {
                let d = self.at(s)[1];
                dot3(d, d).sqrt()
            },
            0.0,
            1.0,
        )
    }

    fn primitive(&self) -> Primitive {
        Primitive::SweepPath {
            frame: Frame::at([0.0; 3]),
            profile: Profile {
                loops: vec![circle([0.0, 0.0], PIPE, true)],
            },
            path: brep_protocol::path::PathCurve::new(
                3,
                vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
                self.ctrl.to_vec(),
            ),
            twist: 0.0,
        }
    }
}

/// Where a blend touches the pipe's side, as a function of the place round the rim: the path's
/// parameter `s` of the nearest point, the unit `u` from it to the contact, and their
/// derivatives `s1`, `u1`.
#[derive(Clone, Copy, Debug)]
struct SideContact {
    s: f64,
    s1: f64,
    u: Vec3,
    u1: Vec3,
}

/// A cap rim of the pipe, at the start of `path` (the pipe's own start, or its end with the path
/// reversed): convex, or the start's foot on a plate (`convex` false).
#[derive(Clone, Copy, Debug)]
struct PipeCap {
    path: Bezier,
    convex: bool,
}

impl PipeCap {
    /// The cap's centre, its normal into the pipe, and two directions square to it.
    fn frame(&self) -> [Vec3; 4] {
        let [p, d, _] = self.path.at(0.0);
        let t = unit3(d);
        let x = unit3(cross3([0.0, 1.0, 0.0], t));
        [p, t, x, cross3(t, x)]
    }

    /// The pipe's side as a face: the distance from the path less the radius, and its gradient.
    fn side(&self, p: Vec3) -> (f64, Vec3) {
        let s = self.path.nearest(p, 0.0);
        let v = sub3(p, self.path.at(s)[0]);
        let l = dot3(v, v).sqrt();
        (l - PIPE, mul3(v, 1.0 / l))
    }

    /// The rim's point at `phi` and its first two derivatives: a circle.
    fn edge(&self, phi: f64) -> [Vec3; 3] {
        let [o, _, x, y] = self.frame();
        let (s, c) = phi.psin_cos();
        [
            add3(o, add3(mul3(x, PIPE * c), mul3(y, PIPE * s))),
            add3(mul3(x, -PIPE * s), mul3(y, PIPE * c)),
            add3(mul3(x, -PIPE * c), mul3(y, -PIPE * s)),
        ]
    }

    /// The ball of radius `r` touching the cap's plane and the pipe's side, its centre in the
    /// direction `theta` about the axis: in the plane `r` from the cap, `R(θ)` out from the axis
    /// where it lies `ρ = 2 ∓ r` from the path, by Brent's method. With `u` the unit from the
    /// path's nearest point to the centre, the curve runs square to `u`, so `R′ = −R u·e⊥ / u·e`;
    /// differentiating `u·c′ = 0` again, with the nearest point's own derivative, gives `R″`.
    /// Its `on_cylinder` is the side's contact, its `on_top` the cap's.
    fn ball(&self, r: f64, theta: f64) -> RimBall {
        self.ball_on_side(r, theta).0
    }

    /// [`PipeCap::ball`], with where its side contact lies: the path's parameter `σ` of the
    /// nearest point and the unit `u` from it, and their derivatives along the rim.
    fn ball_on_side(&self, r: f64, theta: f64) -> (RimBall, SideContact) {
        let [o, t, x, y] = self.frame();
        let rho = if self.convex { PIPE - r } else { PIPE + r };
        let (sn, cs) = theta.psin_cos();
        let e = add3(mul3(x, cs), mul3(y, sn));
        let ep = add3(mul3(x, -sn), mul3(y, cs));
        let hub = add3(o, mul3(t, r));
        let dist = |big: f64| {
            let c = add3(hub, mul3(e, big));
            let s = self.path.nearest(c, 0.0);
            let v = sub3(c, self.path.at(s)[0]);
            dot3(v, v).sqrt() - rho
        };
        let big = brent(dist, 0.5 * rho, 1.5 * rho, 1e-15).expect("the ball touches the side");
        let c = add3(hub, mul3(e, big));
        let s = self.path.nearest(c, 0.0);
        let [p, d, dd] = self.path.at(s);
        let u = mul3(sub3(c, p), 1.0 / rho);
        let (ue, uep) = (dot3(u, e), dot3(u, ep));
        let big1 = -big * uep / ue;
        let c1 = add3(mul3(e, big1), mul3(ep, big));
        let s1 = dot3(c1, d) / (dot3(d, d) - dot3(sub3(c, p), dd));
        let u1 = mul3(sub3(c1, mul3(d, s1)), 1.0 / rho);
        let big2 = (-dot3(u1, c1) - 2.0 * big1 * uep + big * ue) / ue;
        let c2 = add3(mul3(e, big2 - big), mul3(ep, 2.0 * big1));
        (
            RimBall {
                centre: [c, c1, c2],
                on_cylinder: add3(p, mul3(u, PIPE)),
                on_top: sub3(c, mul3(t, r)),
                // The cap is a plane square to t, so its contact moves as the centre does.
                on_top_d: c1,
            },
            SideContact { s, s1, u, u1 },
        )
    }

    /// The chamfer's side contact at the rim's point at `phi` as a [`SideContact`]: in the plane
    /// square to the rim it lies `d[1]` from the rim's point at the angle `β` from the cap, which
    /// keeps it on the side, `|q − P(σ)| = 2`; `β′` by implicit differentiation of that, whose
    /// gradient in `q` is `u`.
    fn chamfer_side(&self, phi: f64, d: [f64; 2]) -> (Vec3, Vec3, SideContact) {
        let [_, t, x, y] = self.frame();
        let [_, e1, _] = self.edge(phi);
        let (_, _, q) = self.chamfer_contacts(phi, d);
        let (sn, cs) = phi.psin_cos();
        let out = add3(mul3(x, cs), mul3(y, sn));
        let out1 = add3(mul3(x, -sn), mul3(y, cs));
        let e = self.edge(phi)[0];
        let v = mul3(sub3(q, e), 1.0 / d[1]);
        let (a, b) = (dot3(v, out), dot3(v, t));
        let q_phi = add3(e1, mul3(out1, d[1] * a));
        let q_beta = mul3(add3(mul3(out, -b), mul3(t, a)), d[1]);
        let s = self.path.nearest(q, 0.0);
        let [p, pd, pdd] = self.path.at(s);
        let u = mul3(sub3(q, p), 1.0 / PIPE);
        let beta1 = -dot3(u, q_phi) / dot3(u, q_beta);
        let q1 = add3(q_phi, mul3(q_beta, beta1));
        let s1 = dot3(q1, pd) / (dot3(pd, pd) - dot3(sub3(q, p), pdd));
        let u1 = mul3(sub3(q1, mul3(pd, s1)), 1.0 / PIPE);
        (q, q1, SideContact { s, s1, u, u1 })
    }

    /// The side's strip between the rim and the contact's curve, per unit of the rim's
    /// parameter: the side over `(θ, λ)` as `X = P(λσ) + 2w`, `w` the unit along `u` square to
    /// the path at `λσ`, which runs from the rim (λ = 0) to the contact (λ = 1);
    /// `∫₀¹ |X_θ × X_λ| dλ` from its partials, by Gauss–Legendre on `panels` panels.
    fn side_strip(&self, k: &SideContact, panels: usize) -> f64 {
        swept::gauss(
            &|lam: f64| {
                let sigma = lam * k.s;
                let [_, pd, pdd] = self.path.at(sigma);
                let speed = dot3(pd, pd).sqrt();
                let tt = mul3(pd, 1.0 / speed);
                // dT/ds along the path.
                let dt = mul3(sub3(pdd, mul3(tt, dot3(pdd, tt))), 1.0 / speed);
                let v = sub3(k.u, mul3(tt, dot3(k.u, tt)));
                let len = dot3(v, v).sqrt();
                let w = mul3(v, 1.0 / len);
                // v's derivatives for T moving by `dtt` and u by `du`.
                let dv = |dtt: Vec3, du: Vec3| {
                    sub3(
                        du,
                        add3(
                            mul3(tt, dot3(du, tt) + dot3(k.u, dtt)),
                            mul3(dtt, dot3(k.u, tt)),
                        ),
                    )
                };
                let dw = |dv: Vec3| mul3(sub3(dv, mul3(w, dot3(dv, w))), 1.0 / len);
                let w_lam = dw(dv(mul3(dt, k.s), [0.0; 3]));
                let w_theta = dw(dv(mul3(dt, lam * k.s1), k.u1));
                let x_lam = add3(mul3(pd, k.s), mul3(w_lam, PIPE));
                let x_theta = add3(mul3(pd, lam * k.s1), mul3(w_theta, PIPE));
                let n = cross3(x_theta, x_lam);
                dot3(n, n).sqrt()
            },
            0.0,
            1.0,
            panels,
        )
    }

    /// What `cut` round the cap's rim does to the area: the blend's face added, and the strips of
    /// the cap's plane (or the plate's top) and of the side between the rim and the contacts
    /// taken away. The plane's strip between the rim's circle and the contact's curve, by Green's
    /// theorem in the cap's frame (for a chamfer, a circle 2 ∓ d across); the side's as
    /// [`PipeCap::side_strip`]. By the trapezoidal rule on `steps` steps round the rim.
    fn blend_area(&self, cut: Cut, steps: usize, panels: usize) -> f64 {
        let [o, _, x, y] = self.frame();
        let h = TAU / steps as f64;
        let (mut face, mut green, mut side) = (0.0, 0.0, 0.0);
        for i in 0..steps {
            let at = h * i as f64;
            match cut {
                Cut::Round(r) => {
                    let (b, k) = self.ball_on_side(r, at);
                    let [c, c1, c2] = b.centre;
                    let a = unit3(sub3(b.on_top, c));
                    let m = unit3(sub3(b.on_cylinder, c));
                    face += round_face(r, a, m, c1, c2);
                    let v = sub3(c, o);
                    green += 0.5 * (dot3(v, x) * dot3(c1, y) - dot3(v, y) * dot3(c1, x));
                    side += self.side_strip(&k, panels);
                }
                Cut::Chamfer(dp, ds) => {
                    let (_, p, _) = self.chamfer_contacts(at, [dp, ds]);
                    let (q, q1, k) = self.chamfer_side(at, [dp, ds]);
                    let [_, e1, _] = self.edge(at);
                    let into = if self.convex { -1.0 } else { 1.0 };
                    let p1 = mul3(e1, (PIPE + into * dp) / PIPE);
                    face += ruled_face(p, q, p1, q1, panels);
                    side += self.side_strip(&k, panels);
                }
            }
        }
        let plane = match cut {
            Cut::Round(_) => (PI * PIPE * PIPE - h * green).abs(),
            Cut::Chamfer(dp, _) => {
                let into = if self.convex { -1.0 } else { 1.0 };
                PI * (PIPE * PIPE - (PIPE + into * dp).powi(2)).abs()
            }
        };
        h * (face - side) - plane
    }

    /// The rim's angle where it crosses the plane through `c` square to `t`, near `near`.
    fn edge_in_plane(&self, c: Vec3, t: Vec3, near: f64) -> f64 {
        brent(
            |phi| dot3(sub3(self.edge(phi)[0], c), t),
            near - 0.5,
            near + 0.5,
            1e-15,
        )
        .expect("the section plane meets the rim")
    }

    /// The chamfer's contacts at the rim's point at `phi`, `d[0]` along the cap's plane (into
    /// the cap, or out over the plate) and `d[1]` along the side, each straight from the rim in
    /// the plane square to it: the side's by Brent's method on its direction from the rim.
    /// `(edge, on the plane, on the side)`.
    fn chamfer_contacts(&self, phi: f64, d: [f64; 2]) -> (Vec3, Vec3, Vec3) {
        let [_, t, x, y] = self.frame();
        let e = self.edge(phi)[0];
        let (sn, cs) = phi.psin_cos();
        let out = add3(mul3(x, cs), mul3(y, sn));
        let into = if self.convex { -1.0 } else { 1.0 };
        let p = add3(e, mul3(out, into * d[0]));
        let at = |beta: f64| {
            let (b, a) = beta.psin_cos();
            add3(e, mul3(add3(mul3(out, a), mul3(t, b)), d[1]))
        };
        let beta = brent(|b| self.side(at(b)).0, FRAC_PI_4, 3.0 * FRAC_PI_4, 1e-15)
            .expect("the chamfer's side contact is found");
        (e, p, at(beta))
    }

    /// As [`Rim::section`], round the pipe's cap rim.
    fn section(&self, cut: Cut, at: f64, panels: usize) -> (Vec3, Vec3, f64, Vec3) {
        let side = |p: Vec3| self.side(p);
        match cut {
            Cut::Round(r) => {
                let b = self.ball(r, at);
                let [c, d1, d2] = b.centre;
                let t = unit3(d1);
                let e = self.edge(self.edge_in_plane(c, t, at))[0];
                let pieces = [
                    segment(e, b.on_top),
                    arc(c, r, b.on_top, b.on_cylinder),
                    trace(&side, b.on_cylinder, e, t),
                ];
                let (area, moment) = green(c, t, &pieces, panels);
                (d1, d2, area, moment)
            }
            Cut::Chamfer(dp, ds) => {
                let [_, d1, d2] = self.edge(at);
                let t = unit3(d1);
                let (e, p, q) = self.chamfer_contacts(at, [dp, ds]);
                let pieces = [segment(e, p), segment(p, q), trace(&side, q, e, t)];
                let (area, moment) = green(e, t, &pieces, panels);
                (d1, d2, area, moment)
            }
        }
    }

    /// The volume `cut` takes off the rim, or fills at the foot: the tube formula round the
    /// closed spine by the trapezoidal rule, as [`Rim::blend_volume`].
    fn blend_volume(&self, cut: Cut, steps: usize, panels: usize) -> f64 {
        let h = TAU / steps as f64;
        (0..steps)
            .map(|k| {
                let (d1, d2, area, moment) = self.section(cut, h * k as f64, panels);
                let speed = dot3(d1, d1).sqrt();
                area * speed - dot3(moment, d2) / speed
            })
            .sum::<f64>()
            * h
    }

    fn sweep(&self, cut: Cut) -> Sweep {
        let pieces = 256;
        match cut {
            Cut::Round(r) => {
                let far = 1.05
                    * (0..64)
                        .map(|k| {
                            let th = TAU * k as f64 / 64.0;
                            let c = self.ball(r, th).centre;
                            let e = self.edge(self.edge_in_plane(c[0], unit3(c[1]), th))[0];
                            dot3(sub3(e, c[0]), sub3(e, c[0])).sqrt()
                        })
                        .fold(r, f64::max);
                Sweep {
                    spine: Spine::sample(
                        |th| {
                            let b = self.ball(r, th);
                            let c = b.centre[0];
                            (
                                c,
                                b.centre[1],
                                [unit3(sub3(b.on_top, c)), unit3(sub3(b.on_cylinder, c))],
                            )
                        },
                        0.0,
                        TAU,
                        pieces,
                        true,
                    ),
                    section: Section::Round {
                        radius: r,
                        reach: far,
                    },
                    fill: !self.convex,
                }
            }
            Cut::Chamfer(dp, ds) => Sweep {
                spine: Spine::sample(
                    |phi| {
                        let (e, p, q) = self.chamfer_contacts(phi, [dp, ds]);
                        (e, self.edge(phi)[1], [sub3(p, e), sub3(q, e)])
                    },
                    0.0,
                    TAU,
                    pieces,
                    true,
                ),
                section: Section::Chord {
                    reach: 1.05 * dp.max(ds),
                },
                fill: !self.convex,
            },
        }
    }
}

fn pipe_plate() -> Primitive {
    axis_box([-6.0, -6.0, -3.0], [6.0, 6.0, 0.0])
}

/// The cap rims of a `sweep_path` of a disc r 2 along a cubic Bézier: the start's, the end's or
/// both, rounded 0.5, chamfered 0.5, or chamfered 0.5 along the named face and 0.25 along the
/// other; and the concave twin, the pipe standing on a plate with its foot blended alike. The cap
/// is a plane and the side the pipe's, so each section is bounded by a straight trace, the ball
/// or the chord, and the side's trace, found by root-finding on the distance from the path; the
/// volume by the tube formula round the closed spine, as for a rim on the curved slab; the area
/// as [`PipeCap::blend_area`] works it. Judged by the truth. The caps and the twin are taken in
/// turn, as [`cap_turn`] says.
pub(super) fn sweep_path_caps(r: &mut Rng, fillet: bool) -> Drawn {
    let path = Bezier { ctrl: PIPE_PATH };
    let (kind, convex, which) = cap_turn(r, fillet);
    let plane_first = r.next_u64().is_multiple_of(2);
    let (cut, act) = match kind {
        0 => (Cut::Round(0.5), Act::Fillet),
        1 => (Cut::Chamfer(0.5, 0.5), Act::Chamfer),
        _ if plane_first => (Cut::Chamfer(0.5, 0.25), Act::ChamferTwo),
        _ => (Cut::Chamfer(0.25, 0.5), Act::ChamferTwo),
    };
    let start = PipeCap { path, convex };
    let end = PipeCap {
        path: path.reversed(),
        convex,
    };
    let caps: Vec<PipeCap> = match (convex, which) {
        (false, _) | (true, 0) => vec![start],
        (true, 1) => vec![end],
        _ => vec![start, end],
    };
    let pipe = PI * PIPE * PIPE * path.length();
    let (base, mut volume) = if convex {
        (path.primitive().into(), pipe)
    } else {
        (
            Shape::bool(Op::Union, path.primitive(), pipe_plate()),
            pipe + 12.0 * 12.0 * 3.0,
        )
    };
    // The pipe's side, 2π·2 times the path's length (the tube's area), and its caps; on the
    // plate, the plate's area in place of the start's cap and as much of the plate's top.
    let mut area = TAU * PIPE * path.length()
        + if convex {
            TAU * PIPE * PIPE
        } else {
            2.0 * (12.0 * 12.0 + 2.0 * 12.0 * 3.0)
        };
    let mut sweeps = vec![];
    let mut points = vec![];
    for cap in &caps {
        let v = cap.blend_volume(cut, 64, 2);
        volume += if convex { -v } else { v };
        area += cap.blend_area(cut, 64, 2);
        sweeps.push(cap.sweep(cut));
        points.push(cap.edge(r.range(0.0, TAU))[0]);
    }
    let radii = if kind == 2 {
        // A point on the face the first distance runs along, far from the rim: the cap's centre
        // (or the plate's top), or the side halfway along.
        let point = match (convex, plane_first) {
            (true, true) => caps[0].frame()[0],
            (false, true) => [5.0, 5.0, 0.0],
            _ => {
                let [p, d, _] = path.at(0.5);
                add3(p, mul3(unit3(cross3(d, [0.0, 1.0, 0.0])), PIPE))
            }
        };
        points.push(point);
        vec![0.25]
    } else {
        vec![]
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(act, points, 0.5, radii))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps,
            cut: vec![],
            join: vec![],
        }),
        variant: Some(if fillet {
            "fillets/loft-and-sweep-caps"
        } else {
            "chamfers/loft-and-sweep-caps"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The signed distance from a loop's curve, positive inside it: the nearest of 640 samples
/// refined by Newton's method.
struct SignedDistance<'a> {
    lp: &'a Loop,
    samples: Vec<(f64, P2)>,
}

impl<'a> SignedDistance<'a> {
    fn new(lp: &'a Loop) -> SignedDistance<'a> {
        let n = 640;
        let samples = (0..n)
            .map(|i| {
                let t = lp.n() * i as f64 / n as f64;
                (t, lp.point(t))
            })
            .collect();
        SignedDistance { lp, samples }
    }

    fn at(&self, p: P2) -> f64 {
        let seed = self
            .samples
            .iter()
            .min_by(|a, b| len2(sub2(a.1, p)).total_cmp(&len2(sub2(b.1, p))))
            .expect("samples")
            .0;
        let mut u = seed;
        for _ in 0..50 {
            let [w, d, dd] = self.lp.at(u);
            let v = sub2(p, w);
            let step = dot2(v, d) / (dot2(v, dd) - dot2(d, d));
            u -= step;
            if step.abs() < 1e-15 {
                break;
            }
        }
        let v = sub2(p, self.lp.point(u));
        len2(v) * dot2(v, self.lp.inward(u)).signum()
    }
}

impl Beans {
    /// One wall's top edge round the lens chamfered unevenly, `d[0]` down the wall and `d[1]`
    /// across the top, on the pocket's rim (`pocket`) or the boss's. The cut runs on along the
    /// wall's spline past each tip and is cut there by the other wall: in plan it takes the strip
    /// `d[1]` wide beside the wall (out of the lens for the pocket, into it for the boss) where it
    /// lies inside the other bean, the depth there `d[0](1 − δ/d[1])` at `δ` from the wall. The
    /// wall's parameter range the strip covers, run on past each tip as far as the strip meets
    /// the other bean, and along each ray square to the wall the part inside the other bean:
    /// `(t0, t1, side, lp, other)`.
    fn uneven(&self, along_a: bool, pocket: bool) -> (f64, f64, f64, &Loop, &Loop) {
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        let (lp, other, t0, t1) = if along_a {
            (&self.a, &self.b, a0, a1)
        } else {
            (&self.b, &self.a, b0, b1)
        };
        (
            t0 - 0.3,
            t1 + 0.3,
            if pocket { -1.0 } else { 1.0 },
            lp,
            other,
        )
    }

    /// Along the ray from the wall at `t` into the strip, the part of [0, `width`] inside the
    /// other bean, as `(lo, hi)`, empty where `lo ≥ hi`: at most one crossing within it, found by
    /// Brent's method.
    fn inside_other(lp: &Loop, sd: &SignedDistance, side: f64, t: f64, width: f64) -> (f64, f64) {
        let (p, n) = (lp.point(t), lp.inward(t));
        let f = |d: f64| sd.at([p[0] + side * d * n[0], p[1] + side * d * n[1]]);
        let (f0, f1) = (f(0.0), f(width));
        match (f0 >= 0.0, f1 >= 0.0) {
            (true, true) => (0.0, width),
            (false, false) => (width, width),
            (true, false) => (0.0, brent(f, 0.0, width, 1e-15).expect("a crossing")),
            (false, true) => (brent(f, 0.0, width, 1e-15).expect("a crossing"), width),
        }
    }

    /// The volume the uneven chamfer takes: `∫ |W′| ∫ h(δ)(1 − σκδ) dδ dt` over the strip's
    /// part inside the other bean, the inner integral in closed form ([`run_depth`]), the outer
    /// by Gauss–Legendre on `panels` panels between the knots and the places where the strip's
    /// far side crosses the other wall, where its part inside bends.
    fn uneven_volume(&self, along_a: bool, pocket: bool, d: [f64; 2], panels: usize) -> f64 {
        let cut = Cut::Chamfer(d[1], d[1]);
        let scale = d[0] / d[1];
        self.uneven_strip(along_a, pocket, d, panels, &|kappa, lo, hi| {
            scale * (run_depth(cut, kappa, hi) - run_depth(cut, kappa, lo))
        })
    }

    /// The uneven chamfer's strip in plan, inside the other bean: `∫ |W′| ∫ (1 − σκδ) dδ dt`.
    fn uneven_plan(&self, along_a: bool, pocket: bool, d: [f64; 2], panels: usize) -> f64 {
        self.uneven_strip(along_a, pocket, d, panels, &|kappa, lo, hi| {
            (hi - lo) - kappa * (hi * hi - lo * lo) / 2.0
        })
    }

    /// The other wall's face where the uneven chamfer's strip meets it: `∫ h ds` along the other
    /// loop from each tip, on the strip's side of the wall, until it is `d[1]` from the wall,
    /// with `h = d[0](1 − δ/d[1])` the depth at `δ` from the wall (the other bean's distance from
    /// it, by Newton's method from the nearest of its samples). For the pocket the cut is walled
    /// off there by a new face; for the boss it takes as much of the other wall's face.
    fn uneven_other_wall(&self, along_a: bool, pocket: bool, d: [f64; 2], panels: usize) -> f64 {
        let (_, _, side, lp, other) = self.uneven(along_a, pocket);
        let sd = SignedDistance::new(lp);
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        let (o0, o1) = if along_a { (b0, b1) } else { (a0, a1) };
        let delta = |u: f64| side * sd.at(other.point(u));
        // From each end of the other's lens arc: along it into the lens for the boss, away from
        // it for the pocket.
        let ends = if pocket {
            [(o0, -1.0), (o1, 1.0)]
        } else {
            [(o0, 1.0), (o1, -1.0)]
        };
        ends.into_iter()
            .map(|(from, dir)| {
                let to = other.first(|u| delta(u) - d[1], from, dir);
                let (lo, hi) = (from.min(to), from.max(to));
                let g = |u: f64| len2(other.at(u)[1]) * d[0] * (1.0 - delta(u) / d[1]);
                let mut cuts = vec![lo, hi];
                let mut k = lo.floor() + 1.0;
                while k < hi {
                    cuts.push(k);
                    k += 1.0;
                }
                cuts.sort_by(f64::total_cmp);
                cuts.windows(2)
                    .map(|w| swept::gauss(&g, w[0], w[1], panels))
                    .sum::<f64>()
            })
            .sum()
    }

    /// What the uneven chamfer does to the area: its face, `√(1 + (d[0]/d[1])²)` times the strip
    /// in plan, in place of the strip of the top; the wall's own face `d[0]` high along the lens
    /// taken away; and the other wall's face where the strip meets it, added for the pocket and
    /// taken away for the boss.
    fn uneven_area(&self, along_a: bool, pocket: bool, d: [f64; 2], panels: usize) -> f64 {
        let [(a0, a1), (b0, b1)] = self.lens_arcs();
        let wall = if along_a {
            self.a.length(a0, a1)
        } else {
            self.b.length(b0, b1)
        };
        let slope = (1.0 + (d[0] / d[1]) * (d[0] / d[1])).sqrt();
        let other = self.uneven_other_wall(along_a, pocket, d, panels);
        (slope - 1.0) * self.uneven_plan(along_a, pocket, d, panels) - d[0] * wall
            + if pocket { other } else { -other }
    }

    /// `∫ |W′| inner(σκ, lo, hi) dt` over the uneven chamfer's strip, `[lo, hi]` the part of
    /// the ray across it inside the other bean.
    fn uneven_strip(
        &self,
        along_a: bool,
        pocket: bool,
        d: [f64; 2],
        panels: usize,
        inner: &dyn Fn(f64, f64, f64) -> f64,
    ) -> f64 {
        let (t0, t1, side, lp, other) = self.uneven(along_a, pocket);
        let sd = SignedDistance::new(other);
        let g = |t: f64| {
            let (lo, hi) = Beans::inside_other(lp, &sd, side, t, d[1]);
            if lo >= hi {
                return 0.0;
            }
            len2(lp.at(t)[1]) * inner(side * lp.curvature(t), lo, hi)
        };
        let far = |t: f64| {
            let (p, n) = (lp.point(t), lp.inward(t));
            sd.at([p[0] + side * d[1] * n[0], p[1] + side * d[1] * n[1]])
        };
        let near = |t: f64| sd.at(lp.point(t));
        let mut ends = vec![t0, t1];
        let steps = 512;
        let h = (t1 - t0) / steps as f64;
        for i in 0..steps {
            let (x, y) = (t0 + h * i as f64, t0 + h * (i + 1) as f64);
            for f in [&far as &dyn Fn(f64) -> f64, &near] {
                if (f(x) >= 0.0) != (f(y) >= 0.0) {
                    ends.push(brent(f, x, y, 1e-15).expect("a crossing"));
                }
            }
        }
        let mut k = t0.floor() + 1.0;
        while k < t1 {
            ends.push(k);
            k += 1.0;
        }
        ends.sort_by(f64::total_cmp);
        ends.windows(2)
            .map(|w| swept::gauss(&g, w[0], w[1], panels))
            .sum()
    }

    /// The uneven chamfer as a sweep along the wall's top edge, its section the triangle down
    /// the wall and across the top, run on past the tips; for the pocket, the points outside
    /// both beans, which it does not take, are joined back.
    fn uneven_sweep(&self, along_a: bool, pocket: bool, d: [f64; 2]) -> Sweep {
        let (t0, t1, side, lp, _) = self.uneven(along_a, pocket);
        let top = if pocket { 0.0 } else { BOSS_TOP };
        Sweep {
            spine: Spine::sample(
                |t| {
                    let [p, dp, _] = lp.at(t);
                    let n = lp.inward(t);
                    (
                        [p[0], p[1], top],
                        [dp[0], dp[1], 0.0],
                        [
                            [0.0, 0.0, -d[0]],
                            [side * d[1] * n[0], side * d[1] * n[1], 0.0],
                        ],
                    )
                },
                t0,
                t1,
                512,
                false,
            ),
            section: Section::Ruled,
            fill: false,
        }
    }
}

/// `spline-walls-at-a-sharp-corner` with `chamfer_two`: one wall's top edge round the lens, on
/// the pocket's rim or the boss's, chamfered 1 along the named face and 0.5 along the other. The
/// edge ends at the tips, where the cut runs on and is cut by the other wall. The area as
/// [`Beans::uneven_area`] works it. The pocket and the boss are taken in turn.
pub(super) fn spline_walls_chamfer_two(r: &mut Rng) -> Drawn {
    let beans = Beans::new();
    let pocket = r.turn(2) == 0;
    let along_a = r.next_u64().is_multiple_of(2);
    let wall_first = r.next_u64().is_multiple_of(2);
    let d = if wall_first { [1.0, 0.5] } else { [0.5, 1.0] };
    let [(a0, a1), (b0, b1)] = beans.lens_arcs();
    let (lp, t0, t1) = if along_a {
        (&beans.a, a0, a1)
    } else {
        (&beans.b, b0, b1)
    };
    let top = if pocket { 0.0 } else { BOSS_TOP };
    let block = 26.0 * 20.0 * 8.0;
    let (base, volume, join) = if pocket {
        let lens = Shape::bool(
            Op::Intersection,
            Beans::prism(&beans.a, -4.0, 5.0),
            Beans::prism(&beans.b, -4.0, 5.0),
        );
        let either = Shape::bool(
            Op::Union,
            Beans::prism(&beans.a, -9.0, 10.0),
            Beans::prism(&beans.b, -9.0, 10.0),
        );
        (
            Shape::bool(Op::Difference, pocket_block(), lens),
            block - 4.0 * beans.lens_area(),
            vec![Shape::bool(Op::Difference, pocket_block(), either)],
        )
    } else {
        let lens = Shape::bool(
            Op::Intersection,
            Beans::prism(&beans.a, -1.0, BOSS_TOP + 1.0),
            Beans::prism(&beans.b, -1.0, BOSS_TOP + 1.0),
        );
        (
            Shape::bool(Op::Union, pocket_block(), lens),
            block + BOSS_TOP * beans.lens_area(),
            vec![],
        )
    };
    let volume = volume - beans.uneven_volume(along_a, pocket, d, 4);
    let area = 2.0 * (26.0 * 20.0 + 26.0 * 8.0 + 20.0 * 8.0)
        + 4.0 * beans.lens_perimeter()
        + beans.uneven_area(along_a, pocket, d, 4);
    let edge = lp.point(t0 + (t1 - t0) * r.range(0.3, 0.7));
    let face = if wall_first {
        let q = lp.point(t0 + (t1 - t0) * r.range(0.3, 0.7));
        [q[0], q[1], top - 2.0]
    } else if pocket {
        [-6.0, -8.0, 0.0]
    } else {
        [5.0, 0.0, BOSS_TOP]
    };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(blend(
            Act::ChamferTwo,
            vec![[edge[0], edge[1], top], face],
            1.0,
            vec![0.5],
        ))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps: vec![beans.uneven_sweep(along_a, pocket, d)],
            cut: vec![],
            join,
        }),
        variant: Some("chamfers/spline-walls-at-a-sharp-corner"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loop_is_the_protocols_spline() {
        let bean = Loop::bean();
        for k in 0..97 {
            let t = 10.0 * (k as f64 + 0.3) / 97.0;
            let (a, b) = (bean.point(t), protocol_point(&bean, t));
            assert!(len2(sub2(a, b)) < 1e-12, "{t}: {a:?} against {b:?}");
            // The derivatives against central differences.
            let h = 1e-5;
            let [_, d, dd] = bean.at(t);
            let (up, down) = (bean.at(t + h), bean.at(t - h));
            for i in 0..2 {
                assert!((d[i] - (up[0][i] - down[0][i]) / (2.0 * h)).abs() < 1e-7);
                let fd = (up[1][i] - down[1][i]) / (2.0 * h);
                // A knot within the step makes the difference an O(h) estimate.
                assert!((dd[i] - fd).abs() < 1e-4, "{t} {i}: {} against {fd}", dd[i]);
            }
        }
    }

    #[test]
    fn the_beans_area_and_turned_volume_meet_the_protocols() {
        let bean = Loop::bean();
        let area = bean.area_term(0.0, 10.0);
        assert!((area - bean.profile().area()).abs() < 1e-9, "{area}");
        let ring = TurnedRim::new();
        let v = PI * ring.meridian.turned_term(0.0, 10.0);
        let pappus = TAU * ring.meridian.profile().moment();
        assert!((v - pappus).abs() < 1e-9 * v, "{v} against {pappus}");
        // A loop's terms over its whole parameter add up from its parts.
        let parts = bean.area_term(0.0, 3.7) + bean.area_term(3.7, 10.0);
        assert!((parts - area).abs() < 1e-11);
    }

    #[test]
    fn the_turned_rims_balls_touch_both_faces_and_nothing_else() {
        let ring = TurnedRim::new();
        let m = &ring.meridian;
        for convex in [true, false] {
            for k in 0..2 {
                let r = 0.5;
                let c = ring.contacts(k, convex, Cut::Round(r));
                let off = len2(sub2(c.pole, c.on_second));
                assert!((off - r).abs() < 1e-12, "{off}");
                let tangent = m.at(c.t_second)[1];
                assert!(dot2(tangent, sub2(c.pole, c.on_second)).abs() < 1e-12);
                let sigma = if convex { 1.0 } else { -1.0 };
                assert!((c.pole[1] - (ring.h - sigma * r)).abs() < 1e-12);
                // No point of the meridian comes nearer the centre than the ball's radius.
                let nearest = (0..20000)
                    .map(|i| len2(sub2(m.point(i as f64 / 2000.0), c.pole)))
                    .fold(f64::INFINITY, f64::min);
                assert!(nearest > r - 1e-6, "{nearest}");
                // The plane's contact lies on the plane face, toward the face's side.
                let (_, across) = ring.sides(k, convex);
                let e = m.point(ring.rims[k]);
                assert!((c.on_first[0] - e[0]) * across > 0.0);
                // A chamfer's contacts lie their distances straight from the edge.
                let ch = ring.contacts(k, convex, Cut::Chamfer(0.5, 0.25));
                assert!((len2(sub2(ch.on_first, e)) - 0.5).abs() < 1e-12);
                assert!((len2(sub2(ch.on_second, e)) - 0.25).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn the_turned_rims_truth_takes_what_its_volume_says() {
        // The swept section in the meridian at φ = 0, on a fine grid about the edge: 2π∫∫ρ dA
        // over the points the blend changes, against Pappus by Green's theorem.
        let ring = TurnedRim::new();
        for convex in [true, false] {
            let (base, _) = ring.base(convex);
            for k in 0..2 {
                for cut in [
                    Cut::Round(0.5),
                    Cut::Chamfer(0.5, 0.5),
                    Cut::Chamfer(0.25, 0.5),
                ] {
                    let w = ring.sweep(k, convex, cut);
                    let e = ring.meridian.point(ring.rims[k]);
                    let n = 160;
                    let step = 2.4 / n as f64;
                    let mut sum = 0.0;
                    for i in 0..n {
                        for j in 0..n {
                            let p = [
                                e[0] - 1.2 + step * (i as f64 + 0.5),
                                0.0,
                                e[1] - 1.2 + step * (j as f64 + 0.5),
                            ];
                            let inside = crate::oracle::contains(&base, p);
                            if inside != w.fill && w.holds(p) {
                                sum += p[0] * step * step;
                            }
                        }
                    }
                    let sampled = TAU * sum;
                    let v = ring.blend_volume(k, convex, cut);
                    assert!(
                        (sampled - v).abs() < 0.02 * v,
                        "{convex} {k} {cut:?}: {v} against {sampled}"
                    );
                }
            }
        }
    }
    #[test]
    fn the_lens_is_what_both_beans_hold() {
        // The lens's area by Green's theorem, against a grid of the points both profiles hold.
        let beans = Beans::new();
        let (pa, pb) = (beans.a.profile(), beans.b.profile());
        let n = 300;
        let (x0, y0, w, h) = (-4.0, -6.0, 18.0, 12.0);
        let cell = (w / n as f64) * (h / n as f64);
        let mut sum = 0.0;
        for i in 0..n {
            for j in 0..n {
                let p = [
                    x0 + w * (i as f64 + 0.5) / n as f64,
                    y0 + h * (j as f64 + 0.5) / n as f64,
                ];
                if pa.contains(p) && pb.contains(p) {
                    sum += cell;
                }
            }
        }
        let lens = beans.lens_area();
        assert!((sum - lens).abs() < 0.01 * lens, "{lens} against {sum}");
        // The tips are the crossings, and the arcs meet there.
        let [(a0, a1), (b0, b1)] = beans.lens_arcs();
        assert!(len2(sub2(beans.a.point(a1), beans.b.point(b0))) < 1e-12);
        assert!(len2(sub2(beans.b.point(b1), beans.a.point(a0))) < 1e-12);
    }

    #[test]
    fn the_pocket_rim_takes_its_runs_and_tips_as_steiner_says() {
        // The draft's form, run by run and tip by tip, against L·A + 2π·M: the lens turns
        // once round, ∫κ ds + Σθ = 2π.
        let beans = Beans::new();
        let [(a0, a1), (b0, b1)] = beans.lens_arcs();
        let turn =
            |lp: &Loop, t0: f64, t1: f64| lp.along(|t| lp.curvature(t) * len2(lp.at(t)[1]), t0, t1);
        let tips: f64 = beans.tips().iter().map(|t| t.2).sum();
        let total = turn(&beans.a, a0, a1) + turn(&beans.b, b0, b1) + tips;
        assert!((total - TAU).abs() < 1e-10, "{total}");
        for r in [0.5, 1.0, 1.5] {
            let (runs, corners) = beans.pocket_rim(r);
            let steiner = beans.lens_perimeter() * r * r * (1.0 - FRAC_PI_4)
                + TAU * r.powi(3) * (5.0 / 6.0 - FRAC_PI_4);
            assert!((runs + corners - steiner).abs() < 1e-10, "{r}");
        }
    }

    #[test]
    fn the_spline_pairs_sections_meet_their_truth() {
        // The plan section on a grid at mid-height, against Green's theorem.
        let beans = Beans::new();
        for lens in [true, false] {
            let base = Shape::bool(
                if lens { Op::Intersection } else { Op::Union },
                Beans::prism(&beans.a, 0.0, PRISM),
                Beans::prism(&beans.b, 0.0, PRISM),
            );
            for k in 0..2 {
                for cut in [Cut::Round(1.0), Cut::Chamfer(1.0, 0.5)] {
                    let w = beans.sweep(k, lens, cut);
                    let c = beans.plan(k, lens, cut);
                    // The ball's centre is r from both walls, square to each.
                    if let Cut::Round(r) = cut {
                        for (lp, t, q) in [
                            (&beans.a, c.t_on[0], c.on[0]),
                            (&beans.b, c.t_on[1], c.on[1]),
                        ] {
                            let v = sub2(c.pole, q);
                            assert!((len2(v) - r).abs() < 1e-12);
                            assert!(dot2(v, lp.at(t)[1]).abs() < 1e-10);
                        }
                    }
                    let n = 200;
                    let step = 4.0 / n as f64;
                    let mut sum = 0.0;
                    for i in 0..n {
                        for j in 0..n {
                            let p = [
                                c.edge[0] - 2.0 + step * (i as f64 + 0.5),
                                c.edge[1] - 2.0 + step * (j as f64 + 0.5),
                                3.0,
                            ];
                            let inside = crate::oracle::contains(&base, p);
                            if inside != w.fill && w.holds(p) {
                                sum += step * step;
                            }
                        }
                    }
                    let area = beans.section_area(k, lens, cut);
                    assert!(
                        (sum - area).abs() < 0.03 * area,
                        "{lens} {k} {cut:?}: {area} against {sum}"
                    );
                }
            }
        }
    }
    #[test]
    fn the_pocket_rims_truth_takes_what_its_volume_says() {
        // A grid over the band the round can reach, against L·A + 2π·M swept, or the runs and
        // the miters mitered.
        let beans = Beans::new();
        let r = 1.0;
        let lens = Shape::bool(
            Op::Intersection,
            Beans::prism(&beans.a, -4.0, 5.0),
            Beans::prism(&beans.b, -4.0, 5.0),
        );
        let base = Shape::bool(Op::Difference, pocket_block(), lens);
        for corner in [CornerOther::Miter, CornerOther::Sweep] {
            let truth = Truth {
                base: base.clone(),
                sweeps: beans.pocket_sweeps(r, corner),
                cut: vec![],
                join: vec![],
            };
            let (lo, hi) = ([-5.0, -8.0, -1.0], [15.0, 8.0, 0.0]);
            let n = [160, 128, 10];
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
            let mut sum = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for k in 0..n[2] {
                        let idx = [i, j, k];
                        let p = [0, 1, 2]
                            .map(|d| lo[d] + (hi[d] - lo[d]) * (idx[d] as f64 + 0.5) / n[d] as f64);
                        if crate::oracle::contains(&base, p) && !truth.contains(p) {
                            sum += cell;
                        }
                    }
                }
            }
            let want = match corner {
                CornerOther::Miter => beans.pocket_rim(r).0 + beans.pocket_miters(r).0,
                CornerOther::Sweep => {
                    beans.lens_perimeter() * r * r * (1.0 - FRAC_PI_4)
                        + TAU * r.powi(3) * (5.0 / 6.0 - FRAC_PI_4)
                }
            };
            assert!(
                (sum - want).abs() < 0.03 * want,
                "{corner:?}: {want} against {sum}"
            );
        }
    }

    /// The miters at the lens pocket's tips a second way, in polar coordinates about each tip
    /// between its two outward normals: along each ray the depth taken is `h(max(δa, δb))` for
    /// the distances `δ` to the two walls run on past the tip, out to where the larger reaches
    /// `r`, split where they cross; the face less the top it replaces is `(g(max) − 1)` there,
    /// `ρ = u²` taking out its square root at the tip. Then a fine grid about each tip of what
    /// both runs' sweeps hold in the material against the volume, and the area by both against
    /// the tips' sectors and tori they replace, whose sum by Steiner's formula is known.
    #[test]
    fn the_pocket_rims_miters_meet_a_polar_quadrature() {
        let beans = Beans::new();
        for r in [0.5, 1.0, 1.5] {
            let h = |d: f64| r - (r * r - (r - d) * (r - d)).max(0.0).sqrt();
            let g = |d: f64| r / (r * r - (r - d) * (r - d)).max(0.0).sqrt();
            let ends = beans.pocket_miter_ends(r);
            let (mut vol, mut area) = (0.0, 0.0);
            for (k, (x, start, theta)) in beans.tips().into_iter().enumerate() {
                let [(ta, _), (tb, _)] = ends[k];
                let depths = |phi: f64, rho: f64| {
                    let p = [x[0] + rho * phi.cos(), x[1] + rho * phi.sin()];
                    (
                        Beans::distance_near(&beans.a, p, ta),
                        Beans::distance_near(&beans.b, p, tb),
                    )
                };
                let ray = |phi: f64| {
                    let most = |rho: f64| {
                        let (da, db) = depths(phi, rho);
                        da.max(db) - r
                    };
                    let far = brent(most, 1e-9, 3.0 * r, 1e-15).expect("the ray leaves the miter");
                    let diff = |rho: f64| {
                        let (da, db) = depths(phi, rho);
                        da - db
                    };
                    let mut cuts = vec![0.0, far.sqrt()];
                    let steps = 64;
                    for i in 1..steps {
                        let (p, q) = (
                            far * (i as f64 / steps as f64),
                            far * ((i + 1) as f64 / steps as f64),
                        );
                        if (diff(p) > 0.0) != (diff(q) > 0.0) {
                            cuts.push(brent(diff, p, q, 1e-15).unwrap().sqrt());
                        }
                    }
                    cuts.sort_by(f64::total_cmp);
                    let mut out = [0.0; 2];
                    for c in cuts.windows(2) {
                        let f = |u: f64| {
                            let rho = u * u;
                            let (da, db) = depths(phi, rho);
                            let m = da.max(db).min(r);
                            [h(m) * rho * 2.0 * u, (g(m) - 1.0) * rho * 2.0 * u]
                        };
                        out[0] += swept::gauss(&|u| f(u)[0], c[0], c[1], 48);
                        out[1] += swept::gauss(&|u| f(u)[1], c[0], c[1], 48);
                    }
                    out
                };
                let mid = start + theta / 2.0;
                for (lo, hi) in [(start, mid), (mid, start + theta)] {
                    vol += swept::gauss(&|phi| ray(phi)[0], lo, hi, 160);
                    area += swept::gauss(&|phi| ray(phi)[1], lo, hi, 160);
                }
            }
            let (v, a) = beans.pocket_miters(r);
            assert!((v - vol).abs() < 1e-8 * v, "{r}: {v} against {vol}");
            assert!((a - area).abs() < 1e-8 * a.abs(), "{r}: {a} against {area}");
            // Against the plane corner's, 2 tan(θ/2)·M a tip, to the walls' curvature.
            let moment = r.powi(3) * (5.0 / 6.0 - FRAC_PI_4);
            let plane: f64 = beans
                .tips()
                .iter()
                .map(|t| 2.0 * (t.2 / 2.0).tan() * moment)
                .sum();
            assert!((v - plane).abs() < 0.05 * plane, "{r}: {v} against {plane}");
            // The area by both ways round the tips.
            let swept = beans.pocket_rim_area(r);
            let turned: f64 = beans.tips().iter().map(|t| t.2).sum();
            let mitered = beans.pocket_rim_area_mitered(r);
            let d = mitered - swept - (a - turned * r * r * (FRAC_PI_2 - 1.5));
            assert!(d.abs() < 1e-12, "{r}: {d}");
        }
        // What both runs' sweeps hold in the material near each tip, on a grid in plan, each
        // column's depth by bisection: what they hold under the top is a column down from it.
        // Along the tip's normals the depth steps from up to r to nothing, which costs the count
        // about a cell's width along them: 1.5% at most.
        let r = 1.0;
        let lens = Shape::bool(
            Op::Intersection,
            Beans::prism(&beans.a, -4.0, 5.0),
            Beans::prism(&beans.b, -4.0, 5.0),
        );
        let base = Shape::bool(Op::Difference, pocket_block(), lens);
        let pairs: Vec<Sweep> = beans
            .pocket_sweeps(r, CornerOther::Miter)
            .into_iter()
            .filter(|w| matches!(w.section, Section::Both(_)))
            .collect();
        assert_eq!(pairs.len(), 2);
        let mut sum = 0.0;
        for (x, _, _) in beans.tips() {
            let n = 200;
            let step = 3.0 / n as f64;
            for i in 0..n {
                for j in 0..n {
                    let q = [
                        x[0] - 1.5 + step * (i as f64 + 0.5),
                        x[1] - 1.5 + step * (j as f64 + 0.5),
                    ];
                    let held = |z: f64| {
                        let p = [q[0], q[1], z];
                        pairs.iter().any(|w| w.holds(p)) && crate::oracle::contains(&base, p)
                    };
                    if !held(-1e-9) {
                        continue;
                    }
                    let (mut a, mut b) = (-1e-9, -r);
                    for _ in 0..30 {
                        let m = 0.5 * (a + b);
                        if held(m) {
                            a = m;
                        } else {
                            b = m;
                        }
                    }
                    sum += step * step * -0.5 * (a + b);
                }
            }
        }
        let want = beans.pocket_miters(r).0;
        assert!((sum - want).abs() < 0.015 * want, "{want} against {sum}");
    }
    #[test]
    fn the_knot_slabs_top_is_the_protocols() {
        for inner in [
            &[0.5, 0.5][..],
            &[0.25, 0.5, 0.75],
            &[1e-4, 0.5, 1.0 - 1e-4],
        ] {
            let slab = KnotSlab::new(inner);
            let prim = slab.primitive();
            let field = prim.height_field().unwrap();
            for k in 0..53 {
                let (x, y) = (
                    20.0 * (k as f64 + 0.4) / 53.0,
                    20.0 * ((k * 7) % 53) as f64 / 53.0,
                );
                let (f, fu, fv) = field.eval(x / SIDE, y / SIDE);
                let ours = slab.top(x, y);
                assert!((ours[0] - f).abs() < 1e-12, "{x} {y}");
                assert!((ours[1] - fu / SIDE).abs() < 1e-12);
                assert!((ours[2] - fv / SIDE).abs() < 1e-12);
                // Second derivatives against differences of the first, on one span.
                let span = slab.span_of(x / SIDE);
                let h = 1e-5;
                let (up, down) = (slab.top_in(span, x + h, y), slab.top_in(span, x - h, y));
                assert!((ours[3] - (up[1] - down[1]) / (2.0 * h)).abs() < 1e-7);
                assert!((ours[4] - (up[2] - down[2]) / (2.0 * h)).abs() < 1e-7);
                let (up, down) = (slab.top_in(span, x, y + h), slab.top_in(span, x, y - h));
                assert!((ours[5] - (up[2] - down[2]) / (2.0 * h)).abs() < 1e-7);
            }
            // The volume against the protocol's own quadrature of the height field.
            let v = SIDE * SIDE * field.integrate(|f, _, _, _, _| f);
            assert!(
                (slab.volume() - v).abs() < 1e-9,
                "{} against {v}",
                slab.volume()
            );
            // Level along x at the side faces.
            for y in [0.0, 1.0, 2.0] {
                assert!(slab.top(0.0, y)[1].abs() < 1e-12 && slab.top(20.0, y)[1].abs() < 1e-12);
            }
        }
        // C¹ only across a doubled knot: the second derivative jumps there.
        let slab = KnotSlab::new(&[0.5, 0.5]);
        let (l, r) = (slab.top_in(3, 10.0, 0.0), slab.top_in(5, 10.0, 0.0));
        assert!((l[1] - r[1]).abs() < 1e-12 && (l[3] - r[3]).abs() > 1e-3);
    }

    #[test]
    fn the_knot_slabs_truth_takes_its_sections() {
        // The truth's slice x = const on a fine grid, against the section square to the spine,
        // where the spine runs nearly along x.
        let slab = knot_slab(0);
        let base: Shape = slab.primitive().into();
        for cut in [
            Cut::Round(1.0),
            Cut::Chamfer(1.0, 1.0),
            Cut::Chamfer(1.0, 0.5),
        ] {
            let sweeps = slab.sweeps(cut);
            for x in [0.3, 5.3, 15.0] {
                let top = slab.top(x, 0.0)[0];
                let n = 200;
                let (dy, dz) = (1.6 / n as f64, 2.0 / n as f64);
                let mut sum = 0.0;
                for j in 0..n {
                    for k in 0..n {
                        let p = [x, dy * (j as f64 + 0.5), top - 1.6 + dz * (k as f64 + 0.5)];
                        if crate::oracle::contains(&base, p) && sweeps.iter().any(|w| w.holds(p)) {
                            sum += dy * dz;
                        }
                    }
                }
                let span = slab.span_of(x / SIDE);
                let area = match cut {
                    Cut::Round(r) => {
                        let [_, d1, _] = slab.round_spine(span, x, r);
                        slab.round_section(span, x, r, d1, 4).0
                    }
                    Cut::Chamfer(a, b) => slab.chamfer_section(span, x, [a, b], 4).0,
                };
                assert!(
                    (sum - area).abs() < 0.01 * area,
                    "{cut:?} {x}: {area} against {sum}"
                );
            }
        }
    }

    #[test]
    fn the_knot_slabs_volumes_have_converged() {
        // Four times the panels along the edge and round each section move a chamfer's volume
        // by no more than rounding, and a round's by no more than its spine's differences
        // (five-point, step 10⁻³) leave in its curvature.
        for kind in 0..3 {
            let slab = knot_slab(kind);
            for (cut, tol) in [(Cut::Round(1.0), 1e-8), (Cut::Chamfer(1.0, 1.0), 1e-11)] {
                let coarse = slab.blend_volume(cut, 4);
                let fine = slab.blend_volume(cut, 16);
                assert!(
                    (coarse - fine).abs() < tol,
                    "{cut:?}: {coarse} against {fine}"
                );
            }
        }
        // Inserting knots leaves the top, and so the blend, as it was.
        let (plain, hair) = (KnotSlab::new(&[0.5]), knot_slab(2));
        for x in [0.0, 1e-3, 3.0, 19.9999] {
            assert!((plain.top(x, 0.7)[0] - hair.top(x, 0.7)[0]).abs() < 1e-12);
        }
        let (a, b) = (
            plain.blend_volume(Cut::Round(1.0), 4),
            hair.blend_volume(Cut::Round(1.0), 4),
        );
        assert!((a - b).abs() < 1e-8, "{a} against {b}");
    }

    /// The area of the mesh of triangles on the grid of points `rows`, each row a curve
    /// across the surface sampled at the same count.
    fn mesh_area(rows: &[Vec<Vec3>]) -> f64 {
        let tri = |a: Vec3, b: Vec3, c: Vec3| {
            let n = cross3(sub3(b, a), sub3(c, a));
            0.5 * dot3(n, n).sqrt()
        };
        rows.windows(2)
            .map(|w| {
                (0..w[0].len() - 1)
                    .map(|j| {
                        tri(w[0][j], w[1][j], w[1][j + 1]) + tri(w[0][j], w[1][j + 1], w[0][j + 1])
                    })
                    .sum::<f64>()
            })
            .sum()
    }

    /// The area `cut` adds to the knot slab, from flat triangles on the blend's face and the top's
    /// strip and from the polygon of the front face's strip, on `n` steps along each knot span
    /// and `m` across; the side faces' sections as the suite works them.
    fn knot_blend_area_by_mesh(slab: &KnotSlab, cut: Cut, n: usize, m: usize) -> f64 {
        let (mut face, mut top, mut front) = (Vec::new(), Vec::new(), Vec::new());
        for (x0, x1, span) in slab.pieces() {
            for i in 0..=n {
                let x = x0 + (x1 - x0) * i as f64 / n as f64;
                let (rim, strip_x, strip_y, foot) = match cut {
                    Cut::Round(r) => {
                        let (c, s) = slab.ball_in(span, x, r);
                        let a = [0.0, -1.0, 0.0];
                        let mm = unit3(sub3(s, c));
                        let theta = dot3(mm, a).acos();
                        let b = unit3(sub3(mm, mul3(a, dot3(mm, a))));
                        let arc = (0..=m)
                            .map(|j| {
                                let (sn, cs) = (theta * j as f64 / m as f64).sin_cos();
                                add3(c, mul3(add3(mul3(a, cs), mul3(b, sn)), r))
                            })
                            .collect::<Vec<_>>();
                        (arc, x, s[1], add3(c, mul3(a, r)))
                    }
                    Cut::Chamfer(d0, d1) => {
                        let (_, p, q) = slab.chamfer_contacts(span, x, [d0, d1]);
                        let rule = (0..=m)
                            .map(|j| add3(p, mul3(sub3(q, p), j as f64 / m as f64)))
                            .collect::<Vec<_>>();
                        (rule, q[0], q[1], p)
                    }
                };
                face.push(rim);
                top.push(
                    (0..=m)
                        .map(|j| {
                            let y = strip_y * j as f64 / m as f64;
                            [strip_x, y, slab.top(strip_x, y)[0]]
                        })
                        .collect::<Vec<_>>(),
                );
                front.push((x, foot));
            }
        }
        // The front strip: the shoelace round the edge one way and the contacts back.
        let mut ring: Vec<[f64; 2]> = front
            .iter()
            .map(|&(x, _)| [x, slab.top(x, 0.0)[0]])
            .collect();
        ring.extend(front.iter().rev().map(|&(_, p)| [p[0], p[2]]));
        let strip = 0.5
            * (0..ring.len())
                .map(|i| cross2(ring[i], ring[(i + 1) % ring.len()]))
                .sum::<f64>()
                .abs();
        let section = |x: f64| {
            let span = slab.span_of(x / SIDE);
            match cut {
                Cut::Round(r) => {
                    let [_, d1, _] = slab.round_spine(span, x, r);
                    slab.round_section(span, x, r, d1, 4).0
                }
                Cut::Chamfer(a, b) => slab.chamfer_section(span, x, [a, b], 4).0,
            }
        };
        mesh_area(&face) - mesh_area(&top) - strip - section(0.0) - section(SIDE)
    }

    #[test]
    fn the_knot_slabs_areas_meet_a_mesh_of_the_faces() {
        for kind in 0..3 {
            let slab = knot_slab(kind);
            // The slab by itself: a mesh of the top on a fine grid, and the plain faces.
            let rows = (0..=400)
                .map(|i| {
                    let x = SIDE * i as f64 / 400.0;
                    (0..=100)
                        .map(|j| {
                            let y = SIDE * j as f64 / 100.0;
                            [x, y, slab.top(x, y)[0]]
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let sides = integrate(|x| slab.top(x, 0.0)[0] + slab.top(x, SIDE)[0], 0.0, SIDE)
                + integrate(|y| slab.top(0.0, y)[0] + slab.top(SIDE, y)[0], 0.0, SIDE);
            let by_mesh = mesh_area(&rows) + sides + SIDE * SIDE;
            let ours = slab.area(4);
            assert!((ours - by_mesh).abs() < 1e-3, "{ours} against {by_mesh}");
            assert!((ours - slab.area(16)).abs() < 1e-10);
            for cut in [
                Cut::Round(1.0),
                Cut::Chamfer(1.0, 1.0),
                Cut::Chamfer(1.0, 0.5),
            ] {
                let ours = slab.blend_area(cut, 4);
                // Richardson's extrapolation of the mesh along the edge and across it, whose
                // error falls as the square of each step.
                let (coarse, along, fine) = (
                    knot_blend_area_by_mesh(&slab, cut, 200, 32),
                    knot_blend_area_by_mesh(&slab, cut, 400, 32),
                    knot_blend_area_by_mesh(&slab, cut, 400, 64),
                );
                let by_mesh = fine + (along - coarse) / 3.0 + (fine - along) / 3.0;
                assert!(
                    (ours - by_mesh).abs() < 2e-6,
                    "{kind} {cut:?}: {ours} against {by_mesh} ({coarse}, {along}, {fine})"
                );
                let finer = slab.blend_area(cut, 16);
                assert!((ours - finer).abs() < 1e-8, "{ours} against {finer}");
            }
        }
    }

    #[test]
    fn the_knot_slabs_normals_agree_across_each_knot_line() {
        for kind in 0..3 {
            let slab = knot_slab(kind);
            let base: Shape = slab.primitive().into();
            let lines = slab.pieces().len() - 1;
            for (cut, per) in [(Cut::Round(1.0), 2), (Cut::Chamfer(1.0, 1.0), 1)] {
                let pts = slab.knot_normals(cut);
                assert_eq!(pts.len(), 2 * per * lines);
                let truth = Truth {
                    base: base.clone(),
                    sweeps: slab.sweeps(cut),
                    cut: vec![],
                    join: vec![],
                };
                for (p, n) in &pts {
                    let n = n.unwrap();
                    assert!((dot3(n, n) - 1.0).abs() < 1e-12);
                    // A point of the result's boundary, the normal pointing out of it.
                    let h = 1e-5;
                    assert!(truth.contains(sub3(*p, mul3(n, h))), "{cut:?} {p:?}");
                    assert!(!truth.contains(add3(*p, mul3(n, h))), "{cut:?} {p:?}");
                }
                // Each knot line's points: the left side's first, then the right side's.
                for line in pts.chunks(2 * per) {
                    for j in 0..per {
                        let (l, r) = (line[j], line[per + j]);
                        let gap = sub3(l.1.unwrap(), r.1.unwrap());
                        assert!(dot3(gap, gap).sqrt() < 2e-3, "{l:?} against {r:?}");
                        let apart = sub3(l.0, r.0);
                        assert!(dot3(apart, apart).sqrt() < 4.0 * KNOT_SIDE);
                    }
                }
                // On a round, the point is on the ball at the contact over x, its normal square
                // to the centre curve's tangent (by differences) and at equal angles to the
                // contacts' normals.
                if let Cut::Round(r) = cut {
                    let knots = slab
                        .pieces()
                        .iter()
                        .skip(1)
                        .map(|p| p.0)
                        .collect::<Vec<_>>();
                    for (i, &(p, n)) in pts.iter().skip(1).step_by(2).enumerate() {
                        let side = if i % 2 == 0 { -KNOT_SIDE } else { KNOT_SIDE };
                        let x = knots[i / 2] + side;
                        let span = slab.span_of(x / SIDE);
                        let (c, s) = slab.ball_in(span, x, r);
                        let n = n.unwrap();
                        let v = sub3(p, c);
                        assert!((dot3(v, v).sqrt() - r).abs() < 1e-12);
                        let [_, d1, _] = slab.round_spine(span, x, r);
                        assert!(dot3(unit3(d1), n).abs() < 1e-8, "{x}");
                        let m = unit3(sub3(s, c));
                        assert!((dot3(n, m) + n[1]).abs() < 1e-12 && dot3(n, m) > 0.5);
                    }
                }
            }
        }
    }

    #[test]
    fn the_knot_slabs_ball_touches_both_faces() {
        let slab = KnotSlab::new(&[0.25, 0.5, 0.75]);
        for k in 0..11 {
            let x = 2.0 * k as f64;
            let span = slab.span_of((x / SIDE).min(0.999_999));
            let (c, s) = slab.ball_in(span, x, 1.0);
            assert!((c[1] - 1.0).abs() < 1e-12);
            let v = sub3(c, s);
            assert!((dot3(v, v).sqrt() - 1.0).abs() < 1e-12);
            let n = slab.normal_in(span, s[0], s[1]);
            assert!((dot3(v, n) + 1.0).abs() < 1e-12);
            // The section's integrals have converged: a finer rule agrees.
            let [_, d1, _] = slab.round_spine(span, x, 1.0);
            let (a, m) = slab.round_section(span, x, 1.0, d1, 4);
            assert!(a > 0.0 && dot3(m, m) > 0.0);
        }
    }
    #[test]
    fn a_runs_depth_integral_is_its_closed_form() {
        for cut in [Cut::Round(1.0), Cut::Chamfer(0.7, 0.7)] {
            let r = cut.size();
            for (kappa, upper) in [(0.0, r), (0.3, 0.4 * r), (-0.2, 0.9 * r)] {
                let h = |d: f64| match cut {
                    Cut::Round(_) => r - (r * r - (r - d) * (r - d)).sqrt(),
                    Cut::Chamfer(..) => r - d,
                };
                // The round's depth has a square root at δ = 0: δ = r(1 − cos φ) smooths it.
                let quad = integrate(
                    |phi| {
                        let d = r * (1.0 - phi.pcos());
                        h(d) * (1.0 - kappa * d) * r * phi.psin()
                    },
                    0.0,
                    (1.0 - upper / r).pacos(),
                );
                let closed = run_depth(cut, kappa, upper);
                assert!(
                    (quad - closed).abs() < 1e-13,
                    "{cut:?} {kappa}: {closed} against {quad}"
                );
            }
        }
        // The full strip of a straight wall: the section's area.
        assert!((run_depth(Cut::Round(2.0), 0.0, 2.0) - 4.0 * (1.0 - FRAC_PI_4)).abs() < 1e-14);
    }

    #[test]
    fn the_boss_rims_truth_takes_what_its_volume_says() {
        let beans = Beans::new();
        let lens = Shape::bool(
            Op::Intersection,
            Beans::prism(&beans.a, -1.0, BOSS_TOP + 1.0),
            Beans::prism(&beans.b, -1.0, BOSS_TOP + 1.0),
        );
        let base = Shape::bool(Op::Union, pocket_block(), lens);
        for cut in [Cut::Round(1.0), Cut::Chamfer(1.0, 1.0)] {
            let truth = Truth {
                base: base.clone(),
                sweeps: beans.boss_sweeps(cut),
                cut: vec![],
                join: vec![],
            };
            let (lo, hi) = ([-4.0, -6.0, BOSS_TOP - 1.0], [14.0, 6.0, BOSS_TOP]);
            let n = [150, 100, 12];
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
            let mut sum = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for k in 0..n[2] {
                        let idx = [i, j, k];
                        let p = [0, 1, 2]
                            .map(|d| lo[d] + (hi[d] - lo[d]) * (idx[d] as f64 + 0.5) / n[d] as f64);
                        if crate::oracle::contains(&base, p) && !truth.contains(p) {
                            sum += cell;
                        }
                    }
                }
            }
            let want = beans.boss_rim(cut);
            assert!(
                (sum - want).abs() < 0.02 * want,
                "{cut:?}: {want} against {sum}"
            );
        }
    }
    #[test]
    fn the_pocket_rims_area_meets_its_runs_and_tips() {
        // Run by run and tip by tip, without Steiner's formula or the lens's turning: the band of
        // the top from the runs' offsets and the tips' sectors, and the face from the surface's
        // own partial derivatives.
        let beans = Beans::new();
        let [(a0, a1), (b0, b1)] = beans.lens_arcs();
        for r in [0.5, 1.0, 1.5] {
            let mut band = 0.0;
            let mut face = 0.0;
            for (lp, t0, t1) in [(&beans.a, a0, a1), (&beans.b, b0, b1)] {
                band += lp.along(
                    |t| len2(lp.at(t)[1]) * (r + lp.curvature(t) * r * r / 2.0),
                    t0,
                    t1,
                );
                let mut lo = t0;
                while lo < t1 {
                    let hi = (lo.floor() + 1.0).min(t1);
                    face += swept::surface_area(
                        |t, phi| {
                            let [_, d, _] = lp.at(t);
                            let n = lp.inward(t);
                            let grow = 1.0 + lp.curvature(t) * r * (1.0 - phi.pcos());
                            let (sn, cs) = phi.psin_cos();
                            (
                                [d[0] * grow, d[1] * grow, 0.0],
                                [-r * sn * n[0], -r * sn * n[1], r * cs],
                            )
                        },
                        [lo, hi],
                        [0.0, FRAC_PI_2],
                    );
                    lo = hi;
                }
            }
            for (_, start, theta) in beans.tips() {
                band += theta * r * r / 2.0;
                face += swept::surface_area(
                    |psi, phi| {
                        let (s, c) = psi.psin_cos();
                        let (sn, cs) = phi.psin_cos();
                        let rho = r * (1.0 - cs);
                        ([-rho * s, rho * c, 0.0], [r * sn * c, r * sn * s, r * cs])
                    },
                    [start, start + theta],
                    [0.0, FRAC_PI_2],
                );
            }
            let l = beans.lens_perimeter();
            let want = face - band - l * r;
            let ours = beans.pocket_rim_area(r);
            assert!((ours - want).abs() < 1e-9, "{r}: {ours} against {want}");
        }
    }

    /// The lens's box, widened by `pad`.
    fn lens_box(beans: &Beans, pad: f64) -> ([f64; 2], [f64; 2]) {
        let [(a0, a1), (b0, b1)] = beans.lens_arcs();
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for (lp, t0, t1) in [(&beans.a, a0, a1), (&beans.b, b0, b1)] {
            for i in 0..=400 {
                let p = lp.point(t0 + (t1 - t0) * i as f64 / 400.0);
                for k in 0..2 {
                    lo[k] = lo[k].min(p[k] - pad);
                    hi[k] = hi[k].max(p[k] + pad);
                }
            }
        }
        (lo, hi)
    }

    /// The area of the plan points in the box `(lo, hi)` that `keep` holds, counted at the
    /// middles of an `n × n` grid.
    fn plan_count(lo: [f64; 2], hi: [f64; 2], n: usize, keep: impl Fn(P2) -> bool) -> f64 {
        let (dx, dy) = ((hi[0] - lo[0]) / n as f64, (hi[1] - lo[1]) / n as f64);
        let mut count = 0;
        for i in 0..n {
            for j in 0..n {
                if keep([lo[0] + dx * (i as f64 + 0.5), lo[1] + dy * (j as f64 + 0.5)]) {
                    count += 1;
                }
            }
        }
        count as f64 * dx * dy
    }

    #[test]
    fn the_boss_rims_area_terms_meet_quadrature_and_a_count() {
        // Each run's slope term against quadrature of its integrand.
        for cut in [Cut::Round(1.0), Cut::Chamfer(0.7, 0.7)] {
            let r = cut.size();
            for (kappa, upper) in [(0.0, r), (0.3, 0.4 * r), (-0.2, 0.9 * r)] {
                // δ = r(1 − cos φ) smooths the round's square root at δ = 0.
                let quad = integrate(
                    |phi| {
                        let d = r * (1.0 - phi.pcos());
                        let g = match cut {
                            Cut::Round(_) => r / (r * r - (r - d) * (r - d)).sqrt(),
                            Cut::Chamfer(..) => SQRT_2,
                        };
                        (g - 1.0) * (1.0 - kappa * d) * r * phi.psin()
                    },
                    1e-300,
                    (1.0 - upper / r).pacos(),
                );
                let closed = run_slope(cut, kappa, upper);
                assert!(
                    (quad - closed).abs() < 1e-12,
                    "{cut:?} {kappa}: {closed} against {quad}"
                );
            }
        }
        // The strips' plan, as the area sums them, against a count of the lens's points within
        // r of its nearer wall.
        let beans = Beans::new();
        let (sa, sb) = (SignedDistance::new(&beans.a), SignedDistance::new(&beans.b));
        let (lo, hi) = lens_box(&beans, 0.0);
        let r = 1.0;
        let count = plan_count(lo, hi, 400, |p| {
            let (da, db) = (sa.at(p), sb.at(p));
            da > 0.0 && db > 0.0 && da.min(db) < r
        });
        let plan = beans.boss_strips(Cut::Round(r), &|kappa, upper| {
            upper - kappa * upper * upper / 2.0
        });
        assert!(
            (plan - count).abs() < 0.005 * plan,
            "{plan} against {count}"
        );
    }

    #[test]
    fn the_uneven_lens_chamfers_area_terms_meet_a_count_and_a_polyline() {
        let beans = Beans::new();
        for pocket in [true, false] {
            for along_a in [true, false] {
                let d = [1.0, 0.5];
                let (_, _, side, lp, other) = beans.uneven(along_a, pocket);
                let (sl, so) = (SignedDistance::new(lp), SignedDistance::new(other));
                let (lo, hi) = lens_box(&beans, 1.0);
                let count = plan_count(lo, hi, 400, |p| {
                    let delta = side * sl.at(p);
                    delta > 0.0 && delta < d[1] && so.at(p) > 0.0
                });
                let plan = beans.uneven_plan(along_a, pocket, d, 4);
                assert!(
                    (plan - count).abs() < 0.01 * plan,
                    "{pocket} {along_a}: {plan} against {count}"
                );
                // The other wall's face: its points within the strip, `0 < δ < d[1]` from the
                // wall on the strip's side, as a fine polyline with the depth at each chord's
                // middle; the depth jumps from nothing to `d[0]` where the other wall crosses the
                // wall, so a chord across it counts its part on the strip's side, found linearly.
                let n = 20000;
                let mut sum = 0.0;
                let delta = |u: f64| side * sl.at(other.point(u));
                let depth = |x: f64| d[0] * (1.0 - x / d[1]);
                let mut last = delta(0.0);
                for i in 0..n {
                    let (u, v) = (
                        other.n() * i as f64 / n as f64,
                        other.n() * (i + 1) as f64 / n as f64,
                    );
                    let next = delta(v);
                    let chord = len2(sub2(other.point(v), other.point(u)));
                    let mid = delta(0.5 * (u + v));
                    if last > 0.0 && next > 0.0 && mid < d[1] {
                        sum += chord * depth(mid);
                    } else if (last > 0.0) != (next > 0.0) && last.abs().max(next.abs()) < d[1] {
                        let inside = last.max(next);
                        let part = inside / (inside - last.min(next));
                        sum += part * chord * depth(0.5 * inside);
                    }
                    last = next;
                }
                let ours = beans.uneven_other_wall(along_a, pocket, d, 4);
                assert!(
                    (ours - sum).abs() < 1e-4 * ours.max(1e-3),
                    "{pocket} {along_a}: {ours} against {sum}"
                );
            }
        }
    }

    #[test]
    fn the_boss_rims_volume_has_converged() {
        // Four times the panels near the tips move nothing past rounding.
        let mut beans = Beans::new();
        for cut in [Cut::Round(1.0), Cut::Chamfer(1.0, 1.0)] {
            beans.panels = 4;
            let coarse = beans.boss_rim(cut);
            beans.panels = 16;
            let fine = beans.boss_rim(cut);
            assert!(
                (coarse - fine).abs() < 1e-12,
                "{cut:?}: {coarse} against {fine}"
            );
            // Trimming the runs at the tips takes less than two runs round a smooth outline of
            // the same length would, L·A − 2π·M, and more than the runs alone leave.
            let l = beans.lens_perimeter();
            let (area, moment) = match cut {
                Cut::Round(r) => (
                    r * r * (1.0 - FRAC_PI_4),
                    r.powi(3) * (5.0 / 6.0 - FRAC_PI_4),
                ),
                Cut::Chamfer(d, _) => (d * d / 2.0, d.powi(3) / 6.0),
            };
            assert!(
                coarse < l * area && coarse > l * area - TAU * moment - 1.0,
                "{coarse}"
            );
        }
    }
    /// The boundary of the square `[0, 4]²` with its corner `corner` blended at `s`, as a closed
    /// polygon counter-clockwise, about `per` points a unit of length, with a point at each end of
    /// each smooth piece.
    fn blended_section(corner: P2, out: P2, fillet: bool, s: f64, per: f64) -> Vec<P2> {
        let square = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
        let mut pts: Vec<P2> = Vec::new();
        let line = |pts: &mut Vec<P2>, a: P2, b: P2| {
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let n = ((len * per).ceil() as usize).max(1);
            for i in 0..n {
                let t = i as f64 / n as f64;
                pts.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
            }
        };
        let c = [corner[0] - out[0] * s, corner[1] - out[1] * s];
        let k = (0..4).find(|&k| square[k] == corner).expect("a corner");
        // Start just past the blended corner, on its outgoing side.
        let next = square[(k + 1) % 4];
        let toward = |p: P2, q: P2, d: f64| {
            let l = (q[0] - p[0]).hypot(q[1] - p[1]);
            [p[0] + (q[0] - p[0]) * d / l, p[1] + (q[1] - p[1]) * d / l]
        };
        let start = toward(corner, next, s);
        let prev = square[(k + 3) % 4];
        let end = toward(corner, prev, s);
        line(&mut pts, start, next);
        for j in 1..3 {
            line(&mut pts, square[(k + j) % 4], square[(k + j + 1) % 4]);
        }
        line(&mut pts, prev, end);
        if fillet {
            let a0 = (end[1] - c[1]).atan2(end[0] - c[0]);
            let mut a1 = (start[1] - c[1]).atan2(start[0] - c[0]);
            while a1 < a0 {
                a1 += TAU;
            }
            let n = ((s * (a1 - a0) * per).ceil() as usize).max(1);
            for i in 0..n {
                let a = a0 + (a1 - a0) * i as f64 / n as f64;
                pts.push([c[0] + s * a.cos(), c[1] + s * a.sin()]);
            }
        } else {
            line(&mut pts, end, start);
        }
        pts
    }

    /// A triangle's area.
    fn tri(a: Vec3, b: Vec3, c: Vec3) -> f64 {
        let n = cross3(sub3(b, a), sub3(c, a));
        0.5 * dot3(n, n).sqrt()
    }

    /// The slab's faces as flat triangles, at `per` points a unit of length: its top on a grid,
    /// its sides by the trapezoid rule.
    fn meshed_slab_area(per: f64) -> f64 {
        let slab = curved_slab();
        let n = (20.0 * per) as usize;
        let h = 20.0 / n as f64;
        let top = |x: f64, y: f64| [x, y, slab.top(x, y)[0]];
        // The front and back faces at x, and the side faces at y = x.
        let sides = |t: f64| {
            [top(t, 0.0), top(t, 20.0), top(0.0, t), top(20.0, t)]
                .iter()
                .map(|p| p[2])
                .sum::<f64>()
        };
        let mut area = 400.0;
        for i in 0..n {
            for j in 0..n {
                let (x, y) = (i as f64 * h, j as f64 * h);
                let (p, q) = (top(x, y), top(x + h, y + h));
                area += tri(p, top(x + h, y), q) + tri(p, q, top(x, y + h));
            }
            let t = i as f64 * h;
            area += 0.5 * h * (sides(t) + sides(t + h));
        }
        area
    }

    /// What the post (or the pit) changes of the slab's faces, as flat triangles at `per` points
    /// a unit of length: less the top's trace under the post (or over the pit), as a fan of rings
    /// from the section's middle to its boundary polygon carried along the axis to the top, with
    /// the sides as the strips between rulings, and the cap by the shoelace sum.
    fn meshed_post_change(kind: usize, corner: P2, out: P2, fillet: bool, s: f64, per: f64) -> f64 {
        let slab = curved_slab();
        let mut area = 0.0;
        let post = match kind {
            2 => Post::upright(8.0, 0.0),
            3 => Post::leaning(10f64.to_radians()),
            _ => Post::upright(8.0, 8.0),
        };
        let poly = blended_section(corner, out, fillet, s, per);
        let m = poly.len();
        let rings = (2.0 * per) as usize;
        let mid = [2.0, 2.0];
        let on_top = |a: f64, b: f64| post.at(a, b, post.foot(&slab, a, b));
        let grid: Vec<Vec<Vec3>> = (0..=rings)
            .map(|j| {
                let rho = j as f64 / rings as f64;
                poly.iter()
                    .map(|p| {
                        on_top(
                            mid[0] + rho * (p[0] - mid[0]),
                            mid[1] + rho * (p[1] - mid[1]),
                        )
                    })
                    .collect()
            })
            .collect();
        for j in 0..rings {
            for k in 0..m {
                let l = (k + 1) % m;
                area -= tri(grid[j][k], grid[j + 1][k], grid[j + 1][l]);
                area -= tri(grid[j][k], grid[j + 1][l], grid[j][l]);
            }
        }
        // The far end of each ruling: the post's top, or the pit's floor z = 2.
        let far = |k: usize| {
            let [a, b] = poly[k];
            if kind == 1 {
                post.at(a, b, 1.0)
            } else {
                post.at(a, b, post.length)
            }
        };
        for k in 0..m {
            let l = (k + 1) % m;
            let (p, q) = (grid[rings][k], grid[rings][l]);
            area += tri(p, q, far(l)) + tri(p, far(l), far(k));
            area += 0.5 * (poly[k][0] * poly[l][1] - poly[l][0] * poly[k][1]);
        }
        area
    }

    /// Each kind of post and the pit, rounded and chamfered at a corner inside the slab and at one
    /// on the post's side: the stated area against the faces as flat triangles at two sizes, their
    /// error's leading h² term taken out (Richardson), to a part in 10⁹; and the stated area has
    /// converged in its panels.
    #[test]
    fn a_curved_slabs_posts_area_meets_its_mesh() {
        let slab = [meshed_slab_area(12.0), meshed_slab_area(24.0)];
        for kind in 0..4 {
            for (corner, out) in [([4.0, 4.0], [1.0, 1.0]), ([4.0, 0.0], [1.0, -1.0])] {
                for (fillet, s) in [(true, 1.3), (false, 1.8)] {
                    let area = curved_post_case(kind, corner, out, fillet, s, 4).3;
                    let fine = curved_post_case(kind, corner, out, fillet, s, 8).3;
                    assert!((area - fine).abs() < 1e-10 * area, "{area} {fine}");
                    let coarse = slab[0] + meshed_post_change(kind, corner, out, fillet, s, 12.0);
                    let finer = slab[1] + meshed_post_change(kind, corner, out, fillet, s, 24.0);
                    let mesh = (4.0 * finer - coarse) / 3.0;
                    assert!(
                        (area - mesh).abs() < 1e-9 * area,
                        "{kind} {corner:?} {fillet}: {area} against {mesh} ({coarse}, {finer})"
                    );
                }
            }
        }
    }

    #[test]
    fn a_curved_slabs_posts_have_converged_and_meet_the_plane_slabs_forms() {
        // Twice the panels move nothing past rounding.
        for kind in 0..4 {
            for fillet in [true, false] {
                let (corner, out) = ([4.0, 4.0], [1.0, 1.0]);
                let v4 = curved_post_case(kind, corner, out, fillet, 1.3, 4).2;
                let v8 = curved_post_case(kind, corner, out, fillet, 1.3, 8).2;
                assert!(
                    (v4 - v8).abs() < 1e-10,
                    "{kind} {fillet}: {v4} against {v8}"
                );
            }
        }
        // On a flat top 7 high (every height 7) the upright post above it is 16 × 8, and the
        // round takes 8(1 − π/4)s², the chamfer 8s²/2.
        let flat = |a: f64, b: f64| {
            let _ = (a, b);
            8.0
        };
        let s: f64 = 1.3;
        let round = over_corner(&flat, [4.0, 0.0], [1.0, -1.0], true, s, 4);
        let chamfer = over_corner(&flat, [0.0, 4.0], [-1.0, 1.0], false, s, 4);
        assert!((round - 8.0 * (1.0 - FRAC_PI_4) * s * s).abs() < 1e-13);
        assert!((chamfer - 4.0 * s * s).abs() < 1e-13);
        assert!((over_square(&flat, 4) - 128.0).abs() < 1e-12);
        // A leaning post's line is as long above the top as the brute walk along it says.
        let post = Post::leaning(10f64.to_radians());
        let slab = curved_slab();
        let foot = post.foot(&slab, 1.0, 2.0);
        let p = post.at(1.0, 2.0, foot);
        assert!((p[2] - slab.top(p[0], p[1])[0]).abs() < 1e-12);
        // Its top's middle is at z = 15.
        assert!((post.at(2.0, 2.0, post.length)[2] - 15.0).abs() < 1e-12);
    }
    #[test]
    fn the_rims_balls_touch_the_cylinder_and_the_top() {
        let slab = level_ends_slab();
        for boss in [true, false] {
            let rim = Rim {
                axis: if boss { BOSS_AT } else { HOLE_AT },
                boss,
            };
            for k in 0..7 {
                let psi = 0.9 * k as f64;
                let b = rim.ball(&slab, 1.0, psi);
                let [c, d1, d2] = b.centre;
                // One from the cylinder, outside it, and one from the top along its normal.
                assert!((rim.cylinder(c).0 - 1.0).abs() < 1e-12);
                let v = sub3(c, b.on_top);
                assert!((dot3(v, v).sqrt() - 1.0).abs() < 1e-12);
                let n = slab.normal_in(3, b.on_top[0], b.on_top[1]);
                assert!((dot3(v, n) - rim.sigma()).abs() < 1e-12);
                // The derivatives against central differences of the centre.
                let h = 1e-4;
                let (up, down) = (rim.ball(&slab, 1.0, psi + h), rim.ball(&slab, 1.0, psi - h));
                for i in 0..3 {
                    let fd = (up.centre[0][i] - down.centre[0][i]) / (2.0 * h);
                    assert!((d1[i] - fd).abs() < 1e-7, "{i}: {} against {fd}", d1[i]);
                    let fd2 = (up.centre[1][i] - down.centre[1][i]) / (2.0 * h);
                    assert!((d2[i] - fd2).abs() < 1e-7, "{i}: {} against {fd2}", d2[i]);
                }
                // The spine runs square to both contacts.
                assert!(dot3(d1, sub3(b.on_cylinder, c)).abs() < 1e-10);
                assert!(dot3(d1, v).abs() < 1e-10);
                // The edge's derivatives likewise.
                let [_, e1, e2] = rim.edge(&slab, psi);
                let (eu, ed) = (rim.edge(&slab, psi + h), rim.edge(&slab, psi - h));
                for i in 0..3 {
                    assert!((e1[i] - (eu[0][i] - ed[0][i]) / (2.0 * h)).abs() < 1e-7);
                    assert!((e2[i] - (eu[1][i] - ed[1][i]) / (2.0 * h)).abs() < 1e-7);
                }
            }
        }
    }

    #[test]
    fn green_gives_a_triangles_and_a_quarter_discs_area_and_moment() {
        let t = [0.0, 0.0, 1.0];
        let (o, a, b) = ([1.0, 2.0, 3.0], [4.0, 2.0, 3.0], [1.0, 6.0, 3.0]);
        let pieces = [segment(o, a), segment(a, b), segment(b, o)];
        let (area, m) = green(o, t, &pieces, 1);
        assert!((area - 6.0).abs() < 1e-13);
        // The centroid (1, 4/3) from o, times the area.
        assert!((m[0] - 6.0).abs() < 1e-13 && (m[1] - 8.0).abs() < 1e-13 && m[2].abs() < 1e-13);
        let pieces = [
            segment(o, a),
            arc(o, 3.0, a, [1.0, 5.0, 3.0]),
            segment([1.0, 5.0, 3.0], o),
        ];
        let (area, m) = green(o, t, &pieces, 4);
        assert!((area - 2.25 * PI).abs() < 1e-13, "{area}");
        assert!(
            (m[0] - 9.0).abs() < 1e-13 && (m[1] - 9.0).abs() < 1e-13,
            "{m:?}"
        );
    }

    /// The area `cut` round a rim adds to the slab, from flat triangles on the blend's face and
    /// the top's strip and the trapezoidal rule on the cylinder unrolled, on `n` steps round the
    /// rim and `m` across.
    fn rim_blend_area_by_mesh(slab: &KnotSlab, rim: Rim, cut: Cut, n: usize, m: usize) -> f64 {
        let (mut face, mut top) = (Vec::new(), Vec::new());
        let (mut edge, mut contact) = (Vec::new(), Vec::new());
        let azimuth = |p: Vec3| (p[1] - rim.axis[1]).patan2(p[0] - rim.axis[0]);
        for i in 0..=n {
            let at = TAU * i as f64 / n as f64;
            let (across, p, q) = match cut {
                Cut::Round(r) => {
                    let b = rim.ball(slab, r, at);
                    let c = b.centre[0];
                    let a = unit3(sub3(b.on_cylinder, c));
                    let mm = unit3(sub3(b.on_top, c));
                    let theta = dot3(a, mm).acos();
                    let w = unit3(sub3(mm, mul3(a, dot3(mm, a))));
                    let arc = (0..=m)
                        .map(|j| {
                            let (sn, cs) = (theta * j as f64 / m as f64).sin_cos();
                            add3(c, mul3(add3(mul3(a, cs), mul3(w, sn)), r))
                        })
                        .collect::<Vec<_>>();
                    (arc, b.on_cylinder, b.on_top)
                }
                Cut::Chamfer(dc, dt) => {
                    let (_, p, q) = rim.chamfer_contacts(slab, at, [dc, dt]);
                    let rule = (0..=m)
                        .map(|j| add3(p, mul3(sub3(q, p), j as f64 / m as f64)))
                        .collect::<Vec<_>>();
                    (rule, p, q)
                }
            };
            face.push(across);
            let (phi, out) = (azimuth(q), (q[0] - rim.axis[0]).hypot(q[1] - rim.axis[1]));
            let (s, c) = phi.sin_cos();
            top.push(
                (0..=m)
                    .map(|j| {
                        let w = RIM + (out - RIM) * j as f64 / m as f64;
                        let (x, y) = (rim.axis[0] + w * c, rim.axis[1] + w * s);
                        [x, y, slab.top(x, y)[0]]
                    })
                    .collect::<Vec<_>>(),
            );
            edge.push((at, rim.edge(slab, at)[0][2]));
            contact.push((azimuth(p), p[2]));
        }
        // ∮ z dθ by the trapezoidal rule, the angle's steps taken the short way round.
        let loop_z = |pts: &[(f64, f64)]| {
            pts.windows(2)
                .map(|w| {
                    let step = (w[1].0 - w[0].0 + PI).rem_euclid(TAU) - PI;
                    0.5 * (w[0].1 + w[1].1) * step
                })
                .sum::<f64>()
        };
        let cylinder = RIM * (loop_z(&contact) - loop_z(&edge)).abs();
        mesh_area(&face) - mesh_area(&top) - cylinder
    }

    #[test]
    fn the_rims_areas_meet_a_mesh_of_the_faces() {
        let slab = level_ends_slab();
        for boss in [true, false] {
            let rim = Rim {
                axis: if boss { BOSS_AT } else { HOLE_AT },
                boss,
            };
            for cut in [
                Cut::Round(1.0),
                Cut::Chamfer(1.0, 1.0),
                Cut::Chamfer(0.5, 1.0),
            ] {
                let ours = rim.blend_area(&slab, cut, 64, 2);
                let finer = rim.blend_area(&slab, cut, 128, 4);
                assert!(
                    (ours - finer).abs() < 1e-10,
                    "{cut:?}: {ours} against {finer}"
                );
                let (coarse, along, fine) = (
                    rim_blend_area_by_mesh(&slab, rim, cut, 200, 16),
                    rim_blend_area_by_mesh(&slab, rim, cut, 400, 16),
                    rim_blend_area_by_mesh(&slab, rim, cut, 400, 32),
                );
                let by_mesh = fine + (along - coarse) / 3.0 + (fine - along) / 3.0;
                assert!(
                    (ours - by_mesh).abs() < 1e-5,
                    "{boss} {cut:?}: {ours} against {by_mesh} ({coarse}, {along}, {fine})"
                );
            }
        }
    }

    #[test]
    fn the_rims_volumes_have_converged() {
        // Twice the steps round the rim and twice the panels along each piece of the section
        // move the volume by no more than rounding.
        let slab = level_ends_slab();
        for boss in [true, false] {
            let rim = Rim {
                axis: if boss { BOSS_AT } else { HOLE_AT },
                boss,
            };
            for cut in [
                Cut::Round(1.0),
                Cut::Chamfer(1.0, 1.0),
                Cut::Chamfer(0.5, 1.0),
            ] {
                let coarse = rim.blend_volume(&slab, cut, 64, 2);
                let fine = rim.blend_volume(&slab, cut, 128, 4);
                assert!(
                    (coarse - fine).abs() < 1e-11 * coarse,
                    "{boss} {cut:?}: {coarse} against {fine}"
                );
            }
        }
    }

    #[test]
    fn the_rims_truth_takes_what_its_volume_says() {
        // A grid over the ring the blend can reach, against the tube formula.
        let slab = level_ends_slab();
        let base = boss_and_hole_base(&slab);
        for boss in [true, false] {
            let rim = Rim {
                axis: if boss { BOSS_AT } else { HOLE_AT },
                boss,
            };
            for cut in [Cut::Round(1.0), Cut::Chamfer(1.0, 0.5)] {
                let sweep = rim.sweep(&slab, cut);
                let want = rim.blend_volume(&slab, cut, 64, 2);
                let a = rim.axis;
                let (lo, hi) = ([a[0] - 4.5, a[1] - 4.5, 3.5], [a[0] + 4.5, a[1] + 4.5, 9.0]);
                let n = [90, 90, 55];
                let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
                let mut sum = 0.0;
                for i in 0..n[0] {
                    for j in 0..n[1] {
                        for k in 0..n[2] {
                            let idx = [i, j, k];
                            let p = [0, 1, 2].map(|d| {
                                lo[d] + (hi[d] - lo[d]) * (idx[d] as f64 + 0.5) / n[d] as f64
                            });
                            if crate::oracle::contains(&base, p) != boss && sweep.holds(p) {
                                sum += cell;
                            }
                        }
                    }
                }
                assert!(
                    (sum - want).abs() < 0.03 * want,
                    "{boss} {cut:?}: {want} against {sum}"
                );
            }
        }
    }
    /// The rims `loft-and-sweep-caps` blends: the foot, the foot on its plate, and the top.
    const LOFT_RIMS: [LoftRim; 3] = [
        LoftRim {
            top: false,
            convex: true,
        },
        LoftRim {
            top: false,
            convex: false,
        },
        LoftRim {
            top: true,
            convex: true,
        },
    ];

    #[test]
    fn the_lofts_balls_touch_the_cap_and_the_side() {
        let bean = Loop::bean();
        for rim in LOFT_RIMS {
            for k in 0..23 {
                let t = 10.0 * (k as f64 + 0.37) / 23.0;
                let b = rim.ball(&bean, 0.5, t);
                let [c, d1, d2] = b.centre;
                // r from the cap's plane, and r from the side along its normal at a point of the
                // ruling through the bean's point at t.
                assert!(((c[2] - rim.height()).abs() - 0.5).abs() < 1e-12);
                let v = sub3(c, b.on_side);
                assert!((dot3(v, v).sqrt() - 0.5).abs() < 1e-12);
                let l = (APEX - b.on_side[2]) / APEX;
                let on = LoftRim::on_ruling(&bean, t, l);
                assert!(dot3(sub3(on, b.on_side), sub3(on, b.on_side)).sqrt() < 1e-12);
                let q = bean.at(t);
                let along = [q[0][0], q[0][1], -APEX];
                assert!(
                    dot3(v, along).abs() < 1e-12 && dot3(v, [q[1][0], q[1][1], 0.0]).abs() < 1e-12
                );
                // The derivatives against central differences, away from the knots.
                let h = 1e-5;
                let (up, down) = (rim.ball(&bean, 0.5, t + h), rim.ball(&bean, 0.5, t - h));
                for i in 0..3 {
                    let fd = (up.centre[0][i] - down.centre[0][i]) / (2.0 * h);
                    assert!((d1[i] - fd).abs() < 1e-7, "{i}: {} against {fd}", d1[i]);
                    let fd2 = (up.centre[1][i] - down.centre[1][i]) / (2.0 * h);
                    assert!((d2[i] - fd2).abs() < 1e-6, "{i}: {} against {fd2}", d2[i]);
                }
                // The spine runs square to both contacts.
                assert!(dot3(d1, v).abs() < 1e-10 && d1[2].abs() < 1e-12);
            }
        }
    }

    #[test]
    fn the_lofts_side_traces_lie_on_the_side_and_in_the_section() {
        let bean = Loop::bean();
        let t = 3.9;
        let rim = LOFT_RIMS[0];
        let tt = unit3(rim.edge(&bean, t)[1]);
        let e = rim.edge(&bean, t)[0];
        for piece in LoftRim::trace(&bean, e, tt, 0.9, 1.0, [t, t]) {
            for k in 0..=8 {
                let (p, d) = piece(k as f64 / 8.0);
                assert!(dot3(sub3(p, e), tt).abs() < 1e-12);
                // On the ruling through the bean's point it projects to.
                let l = (APEX - p[2]) / APEX;
                let q = [p[0] / l, p[1] / l];
                let s = Beans::distance_near(&bean, q, t);
                assert!(s < 1e-11, "{s}");
                // Its derivative in the plane.
                assert!(dot3(d, tt).abs() < 1e-10);
            }
        }
    }

    /// The area `cut` round a loft's rim adds, from flat triangles on the blend's face and the
    /// side's strip and the polygons of the plane's, on `n` steps round the rim and `m` across.
    fn loft_blend_area_by_mesh(bean: &Loop, rim: LoftRim, cut: Cut, n: usize, m: usize) -> f64 {
        let (mut face, mut side) = (Vec::new(), Vec::new());
        let (mut edge, mut contact) = (Vec::new(), Vec::new());
        let l0 = rim.level();
        for i in 0..=n {
            let t = 10.0 * i as f64 / n as f64;
            let (across, p, tau, l) = match cut {
                Cut::Round(r) => {
                    let b = rim.ball(bean, r, t);
                    let c = b.centre[0];
                    let a = unit3(sub3(b.on_plane, c));
                    let mm = unit3(sub3(b.on_side, c));
                    let theta = dot3(a, mm).acos();
                    let w = unit3(sub3(mm, mul3(a, dot3(mm, a))));
                    let arc = (0..=m)
                        .map(|j| {
                            let (sn, cs) = (theta * j as f64 / m as f64).sin_cos();
                            add3(c, mul3(add3(mul3(a, cs), mul3(w, sn)), r))
                        })
                        .collect::<Vec<_>>();
                    (arc, b.on_plane, t, (APEX - b.on_side[2]) / APEX)
                }
                Cut::Chamfer(dp, ds) => {
                    let (_, p, q, l) = rim.chamfer_contacts(bean, t, [dp, ds]);
                    let rule = (0..=m)
                        .map(|j| add3(p, mul3(sub3(q, p), j as f64 / m as f64)))
                        .collect::<Vec<_>>();
                    (rule, p, rim.far(bean, cut, t), l)
                }
            };
            face.push(across);
            side.push(
                (0..=m)
                    .map(|j| LoftRim::on_ruling(bean, tau, l0 + (l - l0) * j as f64 / m as f64))
                    .collect::<Vec<_>>(),
            );
            edge.push(rim.edge(bean, t)[0]);
            contact.push(p);
        }
        let shoelace = |pts: &[Vec3]| {
            0.5 * pts
                .windows(2)
                .map(|w| w[0][0] * w[1][1] - w[0][1] * w[1][0])
                .sum::<f64>()
        };
        let plane = (shoelace(&edge) - shoelace(&contact)).abs();
        mesh_area(&face) - mesh_area(&side) - plane
    }

    #[test]
    fn the_lofts_areas_meet_a_mesh_of_the_faces() {
        let bean = Loop::bean();
        for rim in LOFT_RIMS {
            for cut in [
                Cut::Round(0.5),
                Cut::Chamfer(0.5, 0.5),
                Cut::Chamfer(0.25, 0.5),
            ] {
                let ours = rim.blend_area(&bean, cut, 4);
                let finer = rim.blend_area(&bean, cut, 8);
                assert!(
                    (ours - finer).abs() < 1e-10,
                    "{rim:?} {cut:?}: {ours} against {finer}"
                );
                let (coarse, along, fine) = (
                    loft_blend_area_by_mesh(&bean, rim, cut, 1600, 16),
                    loft_blend_area_by_mesh(&bean, rim, cut, 3200, 16),
                    loft_blend_area_by_mesh(&bean, rim, cut, 3200, 32),
                );
                let by_mesh = fine + (along - coarse) / 3.0 + (fine - along) / 3.0;
                assert!(
                    (ours - by_mesh).abs() < 1e-5,
                    "{rim:?} {cut:?}: {ours} against {by_mesh} ({coarse}, {along}, {fine})"
                );
            }
        }
        // The loft's own area: the side against a mesh of its rulings.
        let rows = (0..=2000)
            .map(|i| {
                let t = 10.0 * i as f64 / 2000.0;
                vec![
                    LoftRim::on_ruling(&bean, t, 1.0),
                    LoftRim::on_ruling(&bean, t, LOFT_SCALE),
                ]
            })
            .collect::<Vec<_>>();
        let foot = bean.area_term(0.0, 10.0);
        let want = mesh_area(&rows) + foot * (1.0 + LOFT_SCALE * LOFT_SCALE);
        let ours = LoftRim::base_area(&bean, true);
        assert!((ours - want).abs() < 1e-3, "{ours} against {want}");
    }

    #[test]
    fn the_lofts_volumes_have_converged() {
        // Twice the panels along the rim and along each piece of the section move the volume
        // by no more than rounding.
        let bean = Loop::bean();
        for rim in LOFT_RIMS {
            for cut in [
                Cut::Round(0.5),
                Cut::Chamfer(0.5, 0.5),
                Cut::Chamfer(0.25, 0.5),
            ] {
                let coarse = rim.blend_volume(&bean, cut, 4);
                let fine = rim.blend_volume(&bean, cut, 8);
                assert!(
                    (coarse - fine).abs() < 1e-11 * coarse,
                    "{rim:?} {cut:?}: {coarse} against {fine}"
                );
            }
        }
    }

    #[test]
    fn the_lofts_truth_takes_its_sections() {
        // The truth's section square to the spine on a fine grid, against Green's theorem.
        let bean = Loop::bean();
        for rim in LOFT_RIMS {
            let base = loft_base(&bean, rim.convex).0;
            for cut in [Cut::Round(0.5), Cut::Chamfer(0.5, 0.25)] {
                let sweep = rim.sweep(&bean, cut);
                for t in [0.4, 7.7] {
                    let (d1, _, area, _) = rim.section(&bean, cut, t, 4);
                    let pole = match cut {
                        Cut::Round(r) => rim.ball(&bean, r, t).centre[0],
                        Cut::Chamfer(..) => rim.edge(&bean, t)[0],
                    };
                    let tt = unit3(d1);
                    let across = [-tt[1], tt[0], 0.0];
                    let n = 500;
                    let h = 2.0 / n as f64;
                    let mut sum = 0.0;
                    for j in 0..n {
                        for k in 0..n {
                            let (u, w) = (h * (j as f64 + 0.5) - 1.0, h * (k as f64 + 0.5) - 1.0);
                            let p = add3(pole, add3(mul3(across, u), [0.0, 0.0, w]));
                            if crate::oracle::contains(&base, p) == rim.convex && sweep.holds(p) {
                                sum += h * h;
                            }
                        }
                    }
                    assert!(
                        (sum - area).abs() < 0.015 * area,
                        "{rim:?} {cut:?} {t}: {area} against {sum}"
                    );
                }
            }
        }
    }
    /// The pipe's caps: its start, its start on the plate, and its end.
    fn pipe_caps() -> [PipeCap; 3] {
        let path = Bezier { ctrl: PIPE_PATH };
        [
            PipeCap { path, convex: true },
            PipeCap {
                path,
                convex: false,
            },
            PipeCap {
                path: path.reversed(),
                convex: true,
            },
        ]
    }

    #[test]
    fn the_pipes_balls_touch_the_cap_and_the_side() {
        for cap in pipe_caps() {
            let [o, t, ..] = cap.frame();
            for k in 0..7 {
                let th = 0.9 * k as f64;
                let b = cap.ball(0.5, th);
                let [c, d1, d2] = b.centre;
                assert!((dot3(sub3(c, o), t) - 0.5).abs() < 1e-12);
                let rho = if cap.convex { 1.5 } else { 2.5 };
                assert!((cap.side(c).0 + PIPE - rho).abs() < 1e-12);
                assert!(cap.side(b.on_cylinder).0.abs() < 1e-12);
                let h = 1e-4;
                let (up, down) = (cap.ball(0.5, th + h), cap.ball(0.5, th - h));
                for i in 0..3 {
                    let fd = (up.centre[0][i] - down.centre[0][i]) / (2.0 * h);
                    assert!((d1[i] - fd).abs() < 1e-7, "{i}: {} against {fd}", d1[i]);
                    let fd2 = (up.centre[1][i] - down.centre[1][i]) / (2.0 * h);
                    assert!((d2[i] - fd2).abs() < 1e-7, "{i}: {} against {fd2}", d2[i]);
                }
                assert!(dot3(d1, t).abs() < 1e-12);
                assert!(dot3(d1, sub3(b.on_cylinder, c)).abs() < 1e-10);
            }
        }
    }

    /// The area `cut` round a pipe's cap rim adds, from flat triangles on the blend's face and
    /// the side's strip and the polygons of the cap plane's, on `n` steps round the rim and `m`
    /// across.
    fn pipe_blend_area_by_mesh(cap: PipeCap, cut: Cut, n: usize, m: usize) -> f64 {
        let [o, _, x, y] = cap.frame();
        let (mut face, mut side) = (Vec::new(), Vec::new());
        let (mut edge, mut contact) = (Vec::new(), Vec::new());
        for i in 0..=n {
            let at = TAU * i as f64 / n as f64;
            let (across, p, k) = match cut {
                Cut::Round(r) => {
                    let (b, k) = cap.ball_on_side(r, at);
                    let c = b.centre[0];
                    let a = unit3(sub3(b.on_top, c));
                    let mm = unit3(sub3(b.on_cylinder, c));
                    let theta = dot3(a, mm).acos();
                    let w = unit3(sub3(mm, mul3(a, dot3(mm, a))));
                    let arc = (0..=m)
                        .map(|j| {
                            let (sn, cs) = (theta * j as f64 / m as f64).sin_cos();
                            add3(c, mul3(add3(mul3(a, cs), mul3(w, sn)), r))
                        })
                        .collect::<Vec<_>>();
                    (arc, b.on_top, k)
                }
                Cut::Chamfer(dp, ds) => {
                    let (_, p, q) = cap.chamfer_contacts(at, [dp, ds]);
                    let (_, _, k) = cap.chamfer_side(at, [dp, ds]);
                    let rule = (0..=m)
                        .map(|j| add3(p, mul3(sub3(q, p), j as f64 / m as f64)))
                        .collect::<Vec<_>>();
                    (rule, p, k)
                }
            };
            face.push(across);
            side.push(
                (0..=m)
                    .map(|j| {
                        let lam = j as f64 / m as f64;
                        let [pp, pd, _] = cap.path.at(lam * k.s);
                        let tt = unit3(pd);
                        let w = unit3(sub3(k.u, mul3(tt, dot3(k.u, tt))));
                        add3(pp, mul3(w, PIPE))
                    })
                    .collect::<Vec<_>>(),
            );
            let flat = |q: Vec3| [dot3(sub3(q, o), x), dot3(sub3(q, o), y)];
            edge.push(flat(cap.edge(at)[0]));
            contact.push(flat(p));
        }
        let shoelace = |pts: &[P2]| 0.5 * pts.windows(2).map(|w| cross2(w[0], w[1])).sum::<f64>();
        let plane = (shoelace(&edge) - shoelace(&contact)).abs();
        mesh_area(&face) - mesh_area(&side) - plane
    }

    #[test]
    fn the_pipes_areas_meet_a_mesh_of_the_faces() {
        for cap in pipe_caps() {
            for cut in [
                Cut::Round(0.5),
                Cut::Chamfer(0.5, 0.5),
                Cut::Chamfer(0.25, 0.5),
            ] {
                let ours = cap.blend_area(cut, 64, 2);
                let finer = cap.blend_area(cut, 128, 4);
                assert!(
                    (ours - finer).abs() < 1e-10,
                    "{cap:?} {cut:?}: {ours} against {finer}"
                );
                let (coarse, along, fine) = (
                    pipe_blend_area_by_mesh(cap, cut, 400, 16),
                    pipe_blend_area_by_mesh(cap, cut, 800, 16),
                    pipe_blend_area_by_mesh(cap, cut, 800, 32),
                );
                let by_mesh = fine + (along - coarse) / 3.0 + (fine - along) / 3.0;
                assert!(
                    (ours - by_mesh).abs() < 1e-6,
                    "{cap:?} {cut:?}: {ours} against {by_mesh} ({coarse}, {along}, {fine})"
                );
            }
        }
    }

    #[test]
    fn the_pipes_volumes_have_converged() {
        for cap in pipe_caps() {
            for cut in [
                Cut::Round(0.5),
                Cut::Chamfer(0.5, 0.5),
                Cut::Chamfer(0.25, 0.5),
            ] {
                let coarse = cap.blend_volume(cut, 64, 2);
                let fine = cap.blend_volume(cut, 128, 4);
                assert!(
                    (coarse - fine).abs() < 1e-11 * coarse,
                    "{cap:?} {cut:?}: {coarse} against {fine}"
                );
            }
        }
    }

    #[test]
    fn the_pipes_truth_takes_what_its_volume_says() {
        // A grid over the band round the rim, against the tube formula.
        for cap in pipe_caps() {
            let base: Shape = if cap.convex {
                cap.path.primitive().into()
            } else {
                Shape::bool(Op::Union, cap.path.primitive(), pipe_plate())
            };
            let [o, t, x, y] = cap.frame();
            for cut in [Cut::Round(0.5), Cut::Chamfer(0.5, 0.25)] {
                let sweep = cap.sweep(cut);
                let want = cap.blend_volume(cut, 64, 2);
                // In the cap's own frame: across it ±2.6, along the axis from −0.1 to 0.6, where
                // the blend can reach, 1.3 to 2.7 from the axis.
                let n = [104, 104, 28];
                let (lo, hi) = ([-2.6, -2.6, -0.1], [2.6, 2.6, 0.6]);
                let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
                let mut sum = 0.0;
                for i in 0..n[0] {
                    for j in 0..n[1] {
                        for k in 0..n[2] {
                            let idx = [i, j, k];
                            let w = [0, 1, 2].map(|d| {
                                lo[d] + (hi[d] - lo[d]) * (idx[d] as f64 + 0.5) / n[d] as f64
                            });
                            let rho = w[0].hypot(w[1]);
                            if !(1.3..=2.7).contains(&rho) {
                                continue;
                            }
                            let p =
                                add3(o, add3(add3(mul3(x, w[0]), mul3(y, w[1])), mul3(t, w[2])));
                            if crate::oracle::contains(&base, p) == cap.convex && sweep.holds(p) {
                                sum += cell;
                            }
                        }
                    }
                }
                assert!(
                    (sum - want).abs() < 0.03 * want,
                    "{cap:?} {cut:?}: {want} against {sum}"
                );
            }
        }
    }
    #[test]
    fn the_uneven_lens_chamfers_strip_crosses_the_other_wall_once() {
        // Along every ray across the strip, the other bean's signed distance changes sign at most
        // once, as the volume assumes.
        let beans = Beans::new();
        for along_a in [true, false] {
            for pocket in [true, false] {
                let (t0, t1, side, lp, other) = beans.uneven(along_a, pocket);
                let sd = SignedDistance::new(other);
                for i in 0..=200 {
                    let t = t0 + (t1 - t0) * i as f64 / 200.0;
                    let (p, n) = (lp.point(t), lp.inward(t));
                    let signs: Vec<bool> = (0..=32)
                        .map(|k| {
                            let d = k as f64 / 32.0;
                            sd.at([p[0] + side * d * n[0], p[1] + side * d * n[1]]) >= 0.0
                        })
                        .collect();
                    let changes = signs.windows(2).filter(|w| w[0] != w[1]).count();
                    assert!(changes <= 1, "{t}: {signs:?}");
                }
            }
        }
    }

    #[test]
    fn the_uneven_lens_chamfers_truth_takes_what_its_volume_says() {
        let beans = Beans::new();
        for pocket in [true, false] {
            for d in [[1.0, 0.5], [0.5, 1.0]] {
                let along_a = d[0] > d[1];
                let block = pocket_block();
                let lens_low = Shape::bool(
                    Op::Intersection,
                    Beans::prism(&beans.a, -4.0, 5.0),
                    Beans::prism(&beans.b, -4.0, 5.0),
                );
                let lens_high = Shape::bool(
                    Op::Intersection,
                    Beans::prism(&beans.a, -1.0, BOSS_TOP + 1.0),
                    Beans::prism(&beans.b, -1.0, BOSS_TOP + 1.0),
                );
                let either = Shape::bool(
                    Op::Union,
                    Beans::prism(&beans.a, -9.0, 10.0),
                    Beans::prism(&beans.b, -9.0, 10.0),
                );
                let (base, join, top) = if pocket {
                    (
                        Shape::bool(Op::Difference, block.clone(), lens_low),
                        vec![Shape::bool(Op::Difference, block.clone(), either)],
                        0.0,
                    )
                } else {
                    (
                        Shape::bool(Op::Union, block.clone(), lens_high),
                        vec![],
                        BOSS_TOP,
                    )
                };
                let truth = Truth {
                    base: base.clone(),
                    sweeps: vec![beans.uneven_sweep(along_a, pocket, d)],
                    cut: vec![],
                    join,
                };
                let want = beans.uneven_volume(along_a, pocket, d, 4);
                // Midpoints over the strip in its own coordinates, along the wall, across it
                // and down, each weighted by the area the offset sweeps. (A grid over the whole
                // lens, 380 × 280 × 20, agrees as well, but takes minutes.)
                let (t0, t1, side, lp, _) = beans.uneven(along_a, pocket);
                // Counts across and down that put no midpoint on the cut itself.
                let n = [600, 13, 11];
                let h = [
                    (t1 - t0) / n[0] as f64,
                    d[1] / n[1] as f64,
                    d[0] / n[2] as f64,
                ];
                let mut sum = 0.0;
                for i in 0..n[0] {
                    let t = t0 + h[0] * (i as f64 + 0.5);
                    let (w, nn) = (lp.point(t), lp.inward(t));
                    let (speed, kappa) = (len2(lp.at(t)[1]), lp.curvature(t));
                    for j in 0..n[1] {
                        let dd = h[1] * (j as f64 + 0.5);
                        for k in 0..n[2] {
                            let z = top - h[2] * (k as f64 + 0.5);
                            let p = [w[0] + side * dd * nn[0], w[1] + side * dd * nn[1], z];
                            if crate::oracle::contains(&base, p) && !truth.contains(p) {
                                sum += speed * (1.0 - side * kappa * dd) * h[0] * h[1] * h[2];
                            }
                        }
                    }
                }
                assert!(
                    (sum - want).abs() < 0.03 * want,
                    "{pocket} {d:?}: {want} against {sum}"
                );
                // Converged: four times the panels agree to rounding.
                let fine = beans.uneven_volume(along_a, pocket, d, 16);
                assert!((fine - want).abs() < 1e-11 * want, "{want} against {fine}");
            }
        }
    }
    #[test]
    fn the_turned_rims_and_spline_prisms_areas_meet_the_protocols() {
        // Unblended, the areas are the protocol's own: the whole ring turned, and each prism.
        let ring = TurnedRim::new();
        let m = &ring.meridian;
        let whole = TAU * m.turned_length(0.0, m.n());
        let solid = ring.solid().area();
        assert!(
            (whole - solid).abs() < 1e-9 * solid,
            "{whole} against {solid}"
        );
        let beans = Beans::new();
        let prism = Beans::prism(&beans.a, 0.0, PRISM).area();
        let mine = 2.0 * beans.a.area_term(0.0, 10.0) + PRISM * beans.a.length(0.0, 10.0);
        assert!(
            (mine - prism).abs() < 1e-9 * prism,
            "{mine} against {prism}"
        );
        // A small blend changes the area as at a straight edge between planes meeting at the
        // edge's angle θ: by `s(π − θ) − 2s·cot(θ/2)` along it for a round of s, whose contacts
        // are `s·cot(θ/2)` from the edge; by `2s sin(θ/2) − 2s` for a chamfer of s. Round the
        // rim that is 2πρ times it.
        let s = 1e-5;
        for convex in [true, false] {
            for k in 0..2 {
                let c = ring.contacts(k, convex, Cut::Round(s));
                let e = m.point(ring.rims[k]);
                let half = (s / len2(sub2(e, c.on_first))).patan();
                let theta = 2.0 * half;
                let round = TAU * e[0] * (s * (PI - theta) - 2.0 * s / half.ptan());
                let got = ring.blend_area(k, convex, Cut::Round(s));
                assert!(
                    (got - round).abs() < 1e-3 * round.abs(),
                    "{got} against {round}"
                );
                let chamfer = TAU * e[0] * (2.0 * s * half.psin() - 2.0 * s);
                let got = ring.blend_area(k, convex, Cut::Chamfer(s, s));
                assert!(
                    (got - chamfer).abs() < 1e-3 * chamfer.abs(),
                    "{got} against {chamfer}"
                );
            }
            for k in 0..2 {
                let c = beans.plan(k, convex, Cut::Round(s));
                let half = (s / len2(sub2(c.edge, c.on[0]))).patan();
                let theta = 2.0 * half;
                let round = s * (PI - theta) - 2.0 * s / half.ptan();
                let got = beans.perimeter_change(k, convex, Cut::Round(s));
                assert!(
                    (got - round).abs() < 1e-3 * round.abs(),
                    "{got} against {round}"
                );
                let chamfer = 2.0 * s * half.psin() - 2.0 * s;
                let got = beans.perimeter_change(k, convex, Cut::Chamfer(s, s));
                assert!(
                    (got - chamfer).abs() < 1e-3 * chamfer.abs(),
                    "{got} against {chamfer}"
                );
            }
        }
    }
}
