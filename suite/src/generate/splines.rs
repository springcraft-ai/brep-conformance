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
use crate::swept::{Section, Spine, Sweep, Truth, brent, integrate, newton};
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
    #[cfg(test)]
    fn length(&self, a: f64, b: f64) -> f64 {
        self.along(|t| len2(self.at(t)[1]), a, b)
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
pub(super) fn turned_spline_rim(r: &mut Rng) -> Drawn {
    let ring = TurnedRim::new();
    let convex = r.next_u64().is_multiple_of(2);
    let kind = r.next_u64() % 3;
    let (cut, act) = match kind {
        0 => (Cut::Round(0.5), Act::Fillet),
        1 => (Cut::Chamfer(0.5, 0.5), Act::Chamfer),
        _ => (Cut::Chamfer(0.5, 0.25), Act::ChamferTwo),
    };
    let rims: Vec<usize> = match (kind, r.next_u64() % 3) {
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
    let mut sweeps = vec![];
    for &k in &rims {
        let v = ring.blend_volume(k, convex, oriented(cut));
        volume += if convex { -v } else { v };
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
        chain: Some(vec![Step::Act(blend(act, points, cut.size(), radii))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps,
            cut: vec![],
            join: vec![],
        }),
        variant: Some("fillets/turned-spline-rim"),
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

    #[cfg(test)]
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
/// by Green's theorem round it. Judged by the truth.
pub(super) fn spline_against_spline(r: &mut Rng) -> Drawn {
    let beans = Beans::new();
    let lens = r.next_u64().is_multiple_of(2);
    let k = (r.next_u64() % 2) as usize;
    let kind = r.next_u64() % 3;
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
    let change = PRISM * beans.section_area(k, lens, cut);
    let volume = PRISM * plan_area + if lens { -change } else { change };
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
        chain: Some(vec![Step::Act(blend(act, points, 1.0, radii))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps: vec![beans.sweep(k, lens, cut)],
            cut: vec![],
            join: vec![],
        }),
        variant: Some("fillets/spline-against-spline"),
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
    /// the wall and `r` under the top, and the ball swinging round each tip.
    fn pocket_sweeps(&self, r: f64) -> Vec<Sweep> {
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

/// The lens where the two bean prisms overlap, sunk as a pocket 4 deep into a block, its rim
/// rounded `r` (1, or 0.5 to 1.5) in one call naming both walls' top edges. The walls meet at two
/// sharp tips, where the upright edge is concave and the two rim edges convex: the ball swings
/// round the tip's edge, a horn torus. Run by run and tip by tip the round takes `∫(A − κM) ds +
/// Σθ·M`, which with the lens's turning, `∫κ ds + Σθ = 2π` (Hopf's Umlaufsatz), is `L·A + 2π·M`
/// for the lens's perimeter `L`. Judged by the truth.
pub(super) fn spline_walls_at_a_sharp_corner(r: &mut Rng) -> Drawn {
    let beans = Beans::new();
    let radius = if r.next_u64().is_multiple_of(2) {
        1.0
    } else {
        r.range(0.5, 1.5)
    };
    let lens = Shape::bool(
        Op::Intersection,
        Beans::prism(&beans.a, -4.0, 5.0),
        Beans::prism(&beans.b, -4.0, 5.0),
    );
    let base = Shape::bool(Op::Difference, pocket_block(), lens);
    let (runs, tips) = beans.pocket_rim(radius);
    let taken = runs + tips;
    let volume = 26.0 * 20.0 * 8.0 - 4.0 * beans.lens_area() - taken;
    let [(a0, a1), (b0, b1)] = beans.lens_arcs();
    let on = |lp: &Loop, t0: f64, t1: f64, s: f64| {
        let q = lp.point(t0 + (t1 - t0) * s);
        [q[0], q[1], 0.0]
    };
    let points = vec![
        on(&beans.a, a0, a1, r.range(0.3, 0.7)),
        on(&beans.b, b0, b1, r.range(0.3, 0.7)),
    ];
    let exact = Exact {
        result_volume: Some(volume),
        chain: Some(vec![Step::Act(blend(Act::Fillet, points, radius, vec![]))]),
        truth: Some(Truth {
            base: base.clone(),
            sweeps: beans.pocket_sweeps(radius),
            cut: vec![],
            join: vec![],
        }),
        variant: Some("fillets/spline-walls-at-a-sharp-corner"),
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
        // A grid over the band the round can reach, against L·A + 2π·M.
        let beans = Beans::new();
        let r = 1.0;
        let lens = Shape::bool(
            Op::Intersection,
            Beans::prism(&beans.a, -4.0, 5.0),
            Beans::prism(&beans.b, -4.0, 5.0),
        );
        let base = Shape::bool(Op::Difference, pocket_block(), lens);
        let truth = Truth {
            base: base.clone(),
            sweeps: beans.pocket_sweeps(r),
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
        let want = beans.lens_perimeter() * r * r * (1.0 - FRAC_PI_4)
            + TAU * r.powi(3) * (5.0 / 6.0 - FRAC_PI_4);
        assert!((sum - want).abs() < 0.03 * want, "{want} against {sum}");
    }
}
