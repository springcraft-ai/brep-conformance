//! Rolling-ball rounds and ruled chamfers along the edge where two analytic faces cross, for any
//! pair of planes, balls, cylinders, cones and tori: the ball's centre curve found by Newton's
//! method on the two faces' exact signed distances, offset by the radius; the section the blend
//! takes off or fills found in polar coordinates about the centre (or, for a chamfer, about the
//! edge) from where each ray crosses the faces; and the volume by the tube formula along the curve
//! (A. Gray, *Tubes*, 2nd ed., 2004, ch. 1–2).

use super::kinds::{Loop, On};
use crate::model::{Shape, Vec3};
use crate::portable::Portable;
use crate::swept::{self, Section, Spine, Sweep, Truth};
use std::cell::RefCell;
use std::f64::consts::{PI, TAU};

pub(super) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(super) fn mul(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub(super) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(super) fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

pub(super) fn unit(a: Vec3) -> Vec3 {
    mul(a, 1.0 / norm(a))
}

/// The part of `d` square to unit `a`.
pub(super) fn off_axis(d: Vec3, a: Vec3) -> Vec3 {
    sub(d, mul(a, dot(d, a)))
}

/// An analytic face, as the boundary of the solid it bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surf {
    /// The half-space below the plane through `o` with outward unit normal `n`.
    Plane { o: Vec3, n: Vec3 },
    /// The ball of `radius` about `o`.
    Sphere { o: Vec3, radius: f64 },
    /// The infinite cylinder of `radius` about the line through `o` along unit `a`.
    Cylinder { o: Vec3, a: Vec3, radius: f64 },
    /// The cone with apex `o` opening along unit `a` at half-angle `half`.
    Cone { o: Vec3, a: Vec3, half: f64 },
    /// The ring about the line through `o` along unit `a`.
    Torus {
        o: Vec3,
        a: Vec3,
        major: f64,
        minor: f64,
    },
    /// The general cylinder over `lp`, drawn in the plane through `o` with axes `x` and `y`,
    /// along their cross product: an extrusion's side.
    Prism { o: Vec3, x: Vec3, y: Vec3, lp: Loop },
    /// The surface `lp` sweeps turning about the line through `o` along unit `z`, drawn with x
    /// the distance from the line and y the height along it: a revolution's side.
    Turned { o: Vec3, z: Vec3, lp: Loop },
}

impl Surf {
    /// A point's coordinates in the plane the loop of a prism or a turned face is drawn in, and
    /// the directions in space of that plane's axes there.
    fn drawn(&self, p: Vec3) -> ([f64; 2], Vec3, Vec3) {
        match *self {
            Surf::Prism { o, x, y, .. } => {
                let d = sub(p, o);
                ([dot(d, x), dot(d, y)], x, y)
            }
            Surf::Turned { o, z, .. } => {
                let d = sub(p, o);
                let h = dot(d, z);
                let out = off_axis(d, z);
                let rho = norm(out);
                ([rho, h], mul(out, 1.0 / rho), z)
            }
            _ => unreachable!("a face drawn from a loop"),
        }
    }

    /// The loop of a prism or a turned face.
    pub(super) fn lp(&self) -> Option<&Loop> {
        match self {
            Surf::Prism { lp, .. } | Surf::Turned { lp, .. } => Some(lp),
            _ => None,
        }
    }
}

impl Surf {
    /// The exact signed distance, negative inside.
    pub fn dist(&self, p: Vec3) -> f64 {
        match *self {
            Surf::Plane { o, n } => swept::distance::plane(p, o, n),
            Surf::Sphere { o, radius } => swept::distance::sphere(p, o, radius),
            Surf::Cylinder { o, a, radius } => swept::distance::cylinder(p, o, a, radius),
            Surf::Cone { o, a, half } => swept::distance::cone(p, o, a, half),
            Surf::Torus { o, a, major, minor } => swept::distance::torus(p, o, a, major, minor),
            Surf::Prism { ref lp, .. } | Surf::Turned { ref lp, .. } => {
                lp.foot(self.drawn(p).0).dist
            }
        }
    }

    /// The signed distance's gradient: the outward unit normal of the nearest point.
    pub fn grad(&self, p: Vec3) -> Vec3 {
        match *self {
            Surf::Plane { n, .. } => n,
            Surf::Sphere { o, .. } => unit(sub(p, o)),
            Surf::Cylinder { o, a, .. } => unit(off_axis(sub(p, o), a)),
            Surf::Cone { o, a, half } => {
                let radial = unit(off_axis(sub(p, o), a));
                let (s, c) = half.psin_cos();
                sub(mul(radial, c), mul(a, s))
            }
            Surf::Torus { o, a, major, .. } => {
                let d = sub(p, o);
                let radial = unit(off_axis(d, a));
                let ring = add(o, mul(radial, major));
                unit(sub(p, ring))
            }
            Surf::Prism { ref lp, .. } | Surf::Turned { ref lp, .. } => {
                let (q, x, y) = self.drawn(p);
                let n = lp.foot(q).normal;
                add(mul(x, n[0]), mul(y, n[1]))
            }
        }
    }

    /// The gradient's derivative along `v`, by central differences of the exact gradient.
    fn hess(&self, p: Vec3, v: Vec3) -> Vec3 {
        let h = 1e-5;
        mul(
            sub(self.grad(add(p, mul(v, h))), self.grad(sub(p, mul(v, h)))),
            0.5 / h,
        )
    }

    /// Where on its loop a point lies, if it lies on a face drawn from a loop: a ray from it
    /// drops that root. Found once for all the rays from one point.
    pub(super) fn on(&self, p: Vec3) -> On {
        self.lp().and_then(|lp| lp.start_on(self.drawn(p).0))
    }

    /// Where the ray `p + t u`, `t` in (0, `far`], crosses a face drawn from a loop, in order,
    /// with the loop's normal there and the frame of the loop's plane at the crossing's start.
    fn loop_hits(&self, p: Vec3, u: Vec3, far: f64, on: On) -> Vec<(f64, [f64; 2], usize)> {
        let hits = match *self {
            Surf::Prism { o, x, y, ref lp } => {
                let d = sub(p, o);
                let w = [dot(u, x), dot(u, y)];
                if w[0].hypot(w[1]) <= 1e-12 * norm(u) {
                    return vec![];
                }
                lp.line([dot(d, x), dot(d, y)], w, far, on)
            }
            Surf::Turned { o, z, ref lp } => lp.turned(sub(p, o), u, z, far, on),
            _ => unreachable!("a face drawn from a loop"),
        };
        hits.into_iter().filter(|h| h.0 > 1e-10 * far).collect()
    }

    /// Where the ray `p + t u`, `t` in (0, `far`], crosses the face, in order, with the face's
    /// outward unit normal there.
    pub(super) fn hits(&self, p: Vec3, u: Vec3, far: f64) -> Vec<(f64, Vec3)> {
        match *self {
            Surf::Prism { x, y, .. } => self
                .loop_hits(p, u, far, self.on(p))
                .into_iter()
                .map(|(t, n, _)| (t, add(mul(x, n[0]), mul(y, n[1]))))
                .collect(),
            Surf::Turned { .. } => self
                .loop_hits(p, u, far, self.on(p))
                .into_iter()
                .map(|(t, n, _)| {
                    let (_, out, up) = self.drawn(add(p, mul(u, t)));
                    (t, add(mul(out, n[0]), mul(up, n[1])))
                })
                .collect(),
            _ => self
                .crossings(p, u, far)
                .into_iter()
                .map(|t| (t, self.grad(add(p, mul(u, t)))))
                .collect(),
        }
    }

    /// Where the ray `p + t u`, `t` in (0, `far`], crosses the face, in order, `on` being where
    /// `p` lies on the face's loop if the face has one, as [`Surf::on`] finds it.
    pub(super) fn crossings_on(&self, p: Vec3, u: Vec3, far: f64, on: On) -> Vec<f64> {
        if self.lp().is_some() {
            return self
                .loop_hits(p, u, far, on)
                .into_iter()
                .map(|h| h.0)
                .collect();
        }
        self.crossings(p, u, far)
    }

    /// Where the ray `p + t u`, `t` in (0, `far`], crosses the face, in order.
    pub(super) fn crossings(&self, p: Vec3, u: Vec3, far: f64) -> Vec<f64> {
        if self.lp().is_some() {
            return self.crossings_on(p, u, far, self.on(p));
        }
        // From a point on the face the constant term is zero but for rounding, and is dropped,
        // so a ray grazing the face finds its other crossing to rounding.
        let on_face = self.dist(p).abs() < 1e-9;
        let quad = |qa: f64, qb: f64, qc: f64| -> Vec<f64> {
            let qc = if on_face { 0.0 } else { qc };
            if qa.abs() < 1e-300 {
                return if qb == 0.0 { vec![] } else { vec![-qc / qb] };
            }
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < 0.0 {
                return vec![];
            }
            let s = disc.sqrt();
            // The root of the larger magnitude first, the other from the product, to keep both
            // to rounding.
            let q = -0.5 * (qb + s.copysign(qb));
            let mut r = if q == 0.0 {
                vec![0.0]
            } else {
                vec![q / qa, qc / q]
            };
            r.sort_by(f64::total_cmp);
            r
        };
        let roots = match *self {
            Surf::Plane { o, n } => quad(0.0, dot(u, n), dot(sub(p, o), n)),
            Surf::Sphere { o, radius } => {
                let d = sub(p, o);
                quad(dot(u, u), 2.0 * dot(d, u), dot(d, d) - radius * radius)
            }
            Surf::Cylinder { o, a, radius } => {
                let (d, w) = (off_axis(sub(p, o), a), off_axis(u, a));
                quad(dot(w, w), 2.0 * dot(d, w), dot(d, d) - radius * radius)
            }
            Surf::Cone { o, a, half } => {
                let t2 = half.ptan().powi(2);
                let d = sub(p, o);
                let (da, ua) = (dot(d, a), dot(u, a));
                let (dw, uw) = (off_axis(d, a), off_axis(u, a));
                quad(
                    dot(uw, uw) - t2 * ua * ua,
                    2.0 * (dot(dw, uw) - t2 * da * ua),
                    dot(dw, dw) - t2 * da * da,
                )
                .into_iter()
                .filter(|t| da + t * ua >= 0.0)
                .collect()
            }
            Surf::Torus { o, a, major, minor } => {
                // The quartic (|d|² + R² − r²)² = 4R²|d⊥|² along the ray. From a point on the face
                // its constant term is zero but for rounding, and is dropped.
                let d = sub(p, o);
                let (dw, uw) = (off_axis(d, a), off_axis(u, a));
                let (al, be, ga) = (dot(u, u), 2.0 * dot(d, u), dot(d, d));
                let (al2, be2, ga2) = (dot(uw, uw), 2.0 * dot(dw, uw), dot(dw, dw));
                let g2 = ga + major * major - minor * minor;
                let r4 = 4.0 * major * major;
                let mut c = vec![
                    g2 * g2 - r4 * ga2,
                    2.0 * be * g2 - r4 * be2,
                    be * be + 2.0 * al * g2 - r4 * al2,
                    2.0 * al * be,
                    al * al,
                ];
                if on_face {
                    c.remove(0);
                }
                poly_roots(&c, 0.0, far)
            }
            Surf::Prism { .. } | Surf::Turned { .. } => unreachable!("told above"),
        };
        // A crossing at the ray's start, as from a point on the face, is no crossing.
        roots
            .into_iter()
            .filter(|&t| t > 1e-10 * far && t <= far)
            .collect()
    }
}

/// How the two solids combine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// A ∪ B: the edge concave, the blend filling.
    Union,
    /// A ∩ B: the edge convex. Only the tests' lens draws it so far.
    #[cfg_attr(not(test), allow(dead_code))]
    Intersection,
    /// A − B: the edge convex, B's face inside A.
    Difference,
}

/// Two faces crossing in a closed edge that winds once round the line through `o` along `e3`,
/// each half-plane about that line meeting it once.
#[derive(Clone, Debug)]
pub struct Pair {
    pub a: Surf,
    pub b: Surf,
    pub join: Join,
    pub o: Vec3,
    pub e1: Vec3,
    pub e2: Vec3,
    pub e3: Vec3,
    /// The edge's (or ball centre's) distance from the line and height along it at angle 0, to
    /// start Newton's method.
    pub start: [f64; 2],
    /// Whether the pair is its own mirror image across the plane of `e1` and `e3`, so half the
    /// way round, twice, is the whole.
    pub mirror: bool,
}

/// Which side of a face a ray's first stretch lies on: inside or not, or, for a ray from a point
/// on the face, inside where the ray heads against the face's outward normal.
/// The reach, as a share of the stretch, within which a ray from a point on a loop face ignores
/// the face: the crossings there are its own start found again while it grazes.
const GRAZE: f64 = 1e-5;

#[derive(Clone, Copy, Debug)]
enum Start {
    Inside(bool),
    Normal(Vec3),
}

/// The section's area and first moment about its pole, and the place along the spine.
type Section4 = (f64, Vec3);

impl Pair {
    /// The signs of A's and B's distances inside the material: the ball's centre is at `r` times
    /// these from each face.
    fn signs(&self) -> (f64, f64) {
        match self.join {
            Join::Union => (1.0, 1.0),
            Join::Intersection => (-1.0, -1.0),
            Join::Difference => (-1.0, 1.0),
        }
    }

    fn at(&self, t: f64, rz: [f64; 2]) -> Vec3 {
        let (s, c) = t.psin_cos();
        let u = add(mul(self.e1, c), mul(self.e2, s));
        add(add(self.o, mul(u, rz[0])), mul(self.e3, rz[1]))
    }

    /// The curve at `r` from both faces on the blend's side (the edge itself at 0), sampled by
    /// continuation round the line, to start Newton's method anywhere.
    pub(super) fn table(&self, r: f64) -> Vec<[f64; 2]> {
        let (sa, sb) = self.signs();
        let n = 512;
        let mut out = Vec::with_capacity(n + 1);
        let solve = |t: f64, r: f64, x: [f64; 2]| {
            swept::newton(
                |rz| {
                    let p = self.at(t, rz);
                    [self.a.dist(p) - sa * r, self.b.dist(p) - sb * r]
                },
                x,
                1e-12,
            )
        };
        // Out from the edge to `r` at the first angle, then round the line.
        let mut x = self.start;
        for k in 1..=16 {
            x = solve(0.0, r * k as f64 / 16.0, x).expect("the offset faces cross off the edge");
        }
        for i in 0..=n {
            let t = TAU * i as f64 / n as f64;
            x = solve(t, r, x).expect("the offset faces cross at every angle round the line");
            out.push(x);
        }
        out
    }

    /// The point at angle `t` and its first and second derivatives in `t`.
    pub(super) fn curve(&self, t: f64, r: f64, table: &[[f64; 2]]) -> (Vec3, Vec3, Vec3) {
        let (sa, sb) = self.signs();
        let n = table.len() - 1;
        let k = ((t.rem_euclid(TAU) / TAU * n as f64).round() as usize).min(n);
        let rz = swept::newton(
            |rz| {
                let p = self.at(t, rz);
                [self.a.dist(p) - sa * r, self.b.dist(p) - sb * r]
            },
            table[k],
            1e-13,
        )
        .expect("Newton's method from the nearest sample");
        let c = self.at(t, rz);
        let (s, co) = t.psin_cos();
        let (u, w) = (
            add(mul(self.e1, co), mul(self.e2, s)),
            add(mul(self.e1, -s), mul(self.e2, co)),
        );
        let (na, nb) = (self.a.grad(c), self.b.grad(c));
        let m = cross(na, nb);
        let rel = sub(c, self.o);
        // The curve stays in the half-plane: (c − o)·w = 0, so c′·w = (c − o)·u.
        let (num, den) = (dot(rel, u), dot(m, w));
        let lam = num / den;
        let d1 = mul(m, lam);
        let m1 = add(cross(self.a.hess(c, d1), nb), cross(na, self.b.hess(c, d1)));
        let num1 = dot(d1, u) + dot(rel, w);
        let den1 = dot(m1, w) - dot(m, u);
        let lam1 = (num1 * den - num * den1) / (den * den);
        let d2 = add(mul(m, lam1), mul(m1, lam));
        (c, d1, d2)
    }

    /// The unit directions from a ball's centre at `c` to its contacts with A and with B.
    fn ball_sides(&self, c: Vec3) -> [Vec3; 2] {
        let (sa, sb) = self.signs();
        [mul(self.a.grad(c), -sa), mul(self.b.grad(c), -sb)]
    }

    /// Along the ray from `p` in `u`, between `from` and `to`: the area and first-moment weights
    /// of the stretches the region holds, `(∫ t dt, ∫ t² dt)` over them. A face drawn from a loop
    /// is told by the side the ray starts on, `starts`, changed at each of its crossings; an
    /// analytic face by its distance.
    fn ray(
        &self,
        p: Vec3,
        u: Vec3,
        from: f64,
        to: f64,
        starts: [Start; 2],
        on: [On; 2],
    ) -> (f64, f64) {
        let mut cuts = vec![from];
        let faces = [&self.a, &self.b];
        let marks = [0, 1].map(|k| faces[k].crossings_on(p, u, to, on[k]));
        for m in &marks {
            cuts.extend(m.iter().copied().filter(|&t| t > from));
        }
        cuts.push(to);
        cuts.sort_by(f64::total_cmp);
        // From a point on a face drawn from a loop, the side a little way out, [`GRAZE`] of the
        // reach, by the face's distance there, and the crossings past it: a ray nearly along the
        // face crosses it again so close to its start that whether it does is no better than
        // rounding, and where that is in doubt both sides hold almost nothing of the ray.
        let (mut first, mut near) = ([false; 2], [0.0; 2]);
        for k in 0..2 {
            match starts[k] {
                Start::Inside(i) => first[k] = i,
                Start::Normal(_) if faces[k].lp().is_some() => {
                    near[k] = GRAZE * to;
                    first[k] = faces[k].dist(add(p, mul(u, near[k]))) <= 0.0;
                }
                Start::Normal(n) => first[k] = dot(n, u) < 0.0,
            }
        }
        let inside = |k: usize, mid: f64| {
            if faces[k].lp().is_none() {
                return faces[k].dist(add(p, mul(u, mid))) <= 0.0;
            }
            first[k] != (marks[k].iter().filter(|&&t| t > near[k] && t < mid).count() % 2 == 1)
        };
        let (mut a, mut m) = (0.0, 0.0);
        for w in cuts.windows(2) {
            let (lo, hi) = (w[0], w[1]);
            let mid = 0.5 * (lo + hi);
            let (ia, ib) = (inside(0, mid), inside(1, mid));
            let holds = match self.join {
                Join::Union => ia || ib,
                Join::Intersection => ia && ib,
                Join::Difference => ia && !ib,
            };
            if hi > lo && holds != (self.join == Join::Union) {
                a += 0.5 * (hi * hi - lo * lo);
                m += (hi * hi * hi - lo * lo * lo) / 3.0;
            }
        }
        (a, m)
    }

    /// The area and first moment of the region along rays from `p` between the unit directions
    /// `x` and `y` (square to each other), over the angles `breaks`, each piece smooth; rays from
    /// `from` to `to`, and only short of the chord `a + b = 1` in the coordinates of `chord`.
    /// Unless `whole`, only the number of pieces, with an area and moment of zero.
    #[allow(clippy::too_many_arguments)]
    fn polar(
        &self,
        p: Vec3,
        x: Vec3,
        y: Vec3,
        breaks: &[f64],
        from: f64,
        to: f64,
        chord: Option<(Vec3, Vec3)>,
        starts: [Start; 2],
        whole: bool,
    ) -> (Section4, usize) {
        let dir = |t: f64| {
            let (s, c) = t.psin_cos();
            add(mul(x, c), mul(y, s))
        };
        let on = [self.a.on(p), self.b.on(p)];
        let reach = |u: Vec3| match chord {
            // The ray meets the chord where (a, b) of t·u has a + b = 1.
            Some((cx, cy)) => {
                let (a, b) = coords(u, cx, cy);
                let s = a + b;
                if s > 0.0 { (1.0 / s).min(to) } else { to }
            }
            None => to,
        };
        // How many times the ray crosses each face within its stretch: where that changes, the
        // ray grazes a face or a crossing passes an end, and the integrand has a kink there.
        let count = |t: f64| {
            let u = dir(t);
            let far = reach(u);
            let faces = [&self.a, &self.b];
            [0, 1].map(|k| {
                // A ray from a point on a loop face finds the face again just past its start
                // where it grazes; `ray` ignores those crossings, and so does the count.
                let skip = match starts[k] {
                    Start::Normal(_) if faces[k].lp().is_some() => GRAZE * far,
                    _ => 1e-7 * far,
                };
                faces[k]
                    .crossings_on(p, u, far, on[k])
                    .into_iter()
                    .filter(|&x| x > from + skip && x < far * (1.0 - 1e-9))
                    .count()
            })
        };
        let mut cuts = vec![breaks[0]];
        for w in breaks.windows(2) {
            let n = 12;
            let at = |i: usize| w[0] + (w[1] - w[0]) * i as f64 / n as f64;
            let mut last = count(at(1).min(w[0] + 1e-9 * (w[1] - w[0]).max(1e-300)));
            for i in 1..=n {
                let (lo, hi) = (at(i - 1), at(i));
                let next = count(if i == n {
                    hi - 1e-9 * (w[1] - w[0])
                } else {
                    hi
                });
                if next != last {
                    // Bisect to the change.
                    let (mut l, mut h) = (lo, hi);
                    for _ in 0..44 {
                        let mid = 0.5 * (l + h);
                        if count(mid) == last {
                            l = mid;
                        } else {
                            h = mid;
                        }
                    }
                    cuts.push(0.5 * (l + h));
                }
                last = next;
            }
            cuts.push(w[1]);
        }
        if !whole {
            return ((0.0, [0.0; 3]), cuts.len());
        }
        let mut area = 0.0;
        let mut moment = [0.0; 3];
        for w in cuts.windows(2) {
            // A face straight in the section has its contact on its tangent, and the two angles
            // differ only by rounding; the rays between them graze the face.
            if w[1] - w[0] < 1e-9 {
                continue;
            }
            // t = w0 + (w1 − w0)(3s² − 2s³) is flat at both ends, so a square-root kink where a
            // ray grazes a face becomes smooth in s.
            let h = w[1] - w[0];
            let f = |s: f64| {
                let t = w[0] + h * s * s * (3.0 - 2.0 * s);
                let jac = h * 6.0 * s * (1.0 - s);
                let u = dir(t);
                let (a, m) = self.ray(p, u, from, reach(u), starts, on);
                [a * jac, m * u[0] * jac, m * u[1] * jac, m * u[2] * jac]
            };
            // Between two splits a ten-millionth of the section's turn apart, by a ray nearly
            // along a face drawn from a loop, whose crossing by the start is no better than its
            // rounding: one rule, its error under that width times the ray's area.
            let [ar, mx, my, mz] = if h < 1e-7 * (breaks[breaks.len() - 1] - breaks[0])
                && (self.a.lp().is_some() || self.b.lp().is_some())
            {
                let g = |k: usize| move |s: f64| f(s)[k];
                [0, 1, 2, 3].map(|k| swept::gauss(&g(k), 0.0, 1.0, 1))
            } else {
                integrate4(f, 0.0, 1.0)
            };
            area += ar;
            moment = [moment[0] + mx, moment[1] + my, moment[2] + mz];
        }
        ((area, moment), cuts.len())
    }

    /// A round's section at angle `t` about its centre, split where the rays pass the edge.
    fn round_section(&self, c: Vec3, r: f64, reach: f64, whole: bool) -> (Section4, usize) {
        let [da, db] = self.ball_sides(c);
        let k = dot(da, db);
        let y = unit(sub(db, mul(da, k)));
        let theta = k.pacos();
        // The ray through the edge meets A and B at once: where the region's far end along the
        // ray changes face.
        let far_face = |t: f64| {
            let (s, co) = t.psin_cos();
            let u = add(mul(da, co), mul(y, s));
            let ta = self
                .a
                .crossings(c, u, reach)
                .into_iter()
                .find(|&x| x > r * 0.999);
            let tb = self
                .b
                .crossings(c, u, reach)
                .into_iter()
                .find(|&x| x > r * 0.999);
            ta.unwrap_or(f64::INFINITY) - tb.unwrap_or(f64::INFINITY)
        };
        let edge = swept::brent(far_face, 1e-3 * theta, theta * (1.0 - 1e-3), 1e-15)
            .expect("a ray from the ball's centre passes the edge");
        let (sa, sb) = self.signs();
        let starts = [Start::Inside(sa < 0.0), Start::Inside(sb < 0.0)];
        self.polar(c, da, y, &[0.0, edge, theta], r, reach, None, starts, whole)
    }

    /// The range of angles to integrate over, and how many times it goes into the whole.
    fn span(&self) -> (f64, f64) {
        if self.mirror {
            (TAU / 2.0, 2.0)
        } else {
            (TAU, 1.0)
        }
    }

    /// The edge's point at angle `t` round the line.
    pub fn edge_point(&self, t: f64) -> Vec3 {
        self.curve(t, 0.0, &self.table(0.0)).0
    }

    /// How far a round of `r`'s section reaches from the ball's centre. Each ray of the section,
    /// between the ball's two contacts, holds the region the round takes or fills from the ball
    /// out to the first face it meets; past that it leaves the region, and it may meet it again
    /// farther on, as a ray across a bore does at the bore's far wall. The region goes farthest
    /// along the ray through the edge, found as [`Pair::round_section`] finds it. The reach is a
    /// quarter past the farthest the region goes, over sections all round the line, and short of
    /// the nearest point where a ray meets the region again: the section's volume and its truth
    /// then hold the whole region and nothing else. It is no fixed share of `r`: off a curved face
    /// the ball's centre can stand farther from the edge than three times its radius.
    pub fn round_reach(&self, r: f64) -> f64 {
        let table = self.table(r);
        let (end, _) = self.span();
        let (sa, sb) = self.signs();
        // Whether the region the round takes or fills holds `p`: the material a convex round
        // takes, the space a concave one fills.
        let held = |p: Vec3| self.a.dist(p) * sa >= 0.0 && self.b.dist(p) * sb >= 0.0;
        // Far enough to meet both faces again from anywhere near the blend.
        let bound = 1e3 * r.max(1.0);
        // Along the ray from `c` in `u`: where it leaves the region, and where it meets it again.
        let walk = |c: Vec3, u: Vec3| {
            let mut cuts: Vec<f64> = [&self.a, &self.b]
                .iter()
                .flat_map(|f| f.crossings(c, u, bound))
                .filter(|&x| x > r * (1.0 + 1e-9))
                .collect();
            cuts.push(bound);
            cuts.sort_by(f64::total_cmp);
            let (mut lo, mut out) = (r, None);
            for &hi in &cuts {
                let inside = held(add(c, mul(u, 0.5 * (lo + hi))));
                match (out, inside) {
                    (None, false) => out = Some(lo),
                    (Some(o), true) => return (o, lo),
                    _ => {}
                }
                lo = hi;
            }
            (out.unwrap_or(bound), f64::INFINITY)
        };
        let first = |f: &Surf, c: Vec3, u: Vec3| {
            f.crossings(c, u, bound)
                .into_iter()
                .find(|&x| x > r * 0.999)
                .unwrap_or(f64::INFINITY)
        };
        let (mut far, mut back) = (0.0_f64, f64::INFINITY);
        for i in 0..64 {
            let t = end * (i as f64 + 0.5) / 64.0;
            let (c, ..) = self.curve(t, r, &table);
            let [da, db] = self.ball_sides(c);
            let k = dot(da, db);
            let y = unit(sub(db, mul(da, k)));
            let theta = k.pacos();
            let dir = |a: f64| {
                let (s, co) = a.psin_cos();
                add(mul(da, co), mul(y, s))
            };
            let edge = swept::brent(
                |a| first(&self.a, c, dir(a)) - first(&self.b, c, dir(a)),
                1e-3 * theta,
                theta * (1.0 - 1e-3),
                1e-15,
            );
            let angles = (1..32).map(|j| theta * j as f64 / 32.0).chain(edge);
            for a in angles {
                let (out, again) = walk(c, dir(a));
                far = far.max(out);
                back = back.min(again);
            }
        }
        assert!(
            far < back,
            "the round's region, out to {far}, meets itself again at {back}"
        );
        (1.25 * far).min(0.5 * (far + back))
    }

    /// The volume a round of radius `r` takes or fills: the tube formula over its centre curve.
    pub fn round_volume(&self, r: f64, reach: f64) -> f64 {
        let table = self.table(r);
        self.tube(|t, whole| {
            let (c, d1, d2) = self.curve(t, r, &table);
            let ((a, m), pieces) = self.round_section(c, r, reach, whole);
            (d1, d2, a, m, pieces)
        })
    }

    /// The tube formula round the line over the section `f(t, whole)`, `(c′, c″, area, moment,
    /// pieces)`, the area and moment only if `whole` (the pieces alone place the splits), split where the section's number of smooth pieces changes: a ray there begins
    /// to graze a face or a crossing passes a ray's end, and the integrand's curvature jumps.
    fn tube(&self, f: impl Fn(f64, bool) -> (Vec3, Vec3, f64, Vec3, usize)) -> f64 {
        let (end, times) = self.span();
        let n = 32;
        let at = |i: usize| end * i as f64 / n as f64;
        let pieces = |t: f64| f(t, false).4;
        let mut breaks = vec![0.0];
        let mut last = pieces(at(0));
        for i in 1..=n {
            let next = pieces(at(i));
            if next != last {
                let (mut l, mut h) = (at(i - 1), at(i));
                // Near is enough: the adaptive rule closes in on a kink left inside a piece.
                for _ in 0..20 {
                    let mid = 0.5 * (l + h);
                    if pieces(mid) == last {
                        l = mid;
                    } else {
                        h = mid;
                    }
                }
                breaks.push(0.5 * (l + h));
            }
            last = next;
        }
        breaks.push(end);
        let g = |t: f64| {
            let (d1, d2, a, m, _) = f(t, true);
            let speed = norm(d1);
            a * speed - dot(m, d2) / speed
        };
        // To 10⁻⁹ of the volume, or of 1 mm³: ten-thousandths of what the suite's tolerance
        // moves it by.
        let size = end * g(0.5 * end).abs();
        let density = 1e-9 * size.max(1.0) / end;
        times
            * breaks
                .windows(2)
                .map(|w| doubling(&g, w[0], w[1], density))
                .sum::<f64>()
    }

    /// The edge point at `t` and its contacts `da` along A's face and `db` along B's, each the
    /// straight distance from the edge in the plane square to it.
    fn contacts(&self, q: Vec3, tangent: Vec3, da: f64, db: f64) -> (Vec3, Vec3) {
        let tng = unit(tangent);
        let (na, nb) = (self.a.grad(q), self.b.grad(q));
        // Each face's part of the boundary lies outside the other solid for a union, inside it
        // for an intersection; for A − B, A's outside B and B's inside A.
        let (out_a, out_b) = match self.join {
            Join::Union => (1.0, 1.0),
            Join::Intersection => (-1.0, -1.0),
            Join::Difference => (1.0, -1.0),
        };
        let along = |n: Vec3, other: Vec3, side: f64| {
            let t = unit(cross(tng, n));
            if dot(t, other) * side > 0.0 {
                t
            } else {
                mul(t, -1.0)
            }
        };
        let (ta, tb) = (along(na, nb, out_a), along(nb, na, out_b));
        let foot = |s: Surf, t: Vec3, d: f64| {
            let x = swept::newton(
                |v: [f64; 3]| {
                    let p = add(q, v);
                    [s.dist(p), dot(v, tng), dot(v, v) - d * d]
                },
                mul(t, d),
                1e-13,
            )
            .expect("the contact on its face");
            add(q, x)
        };
        (foot(self.a, ta, da), foot(self.b, tb, db))
    }

    /// A ruled chamfer's section about the edge point `q`: between the faces' tangents there,
    /// out to the chord between the contacts, with the slivers between the faces and the chord.
    fn chamfer_section(
        &self,
        q: Vec3,
        tangent: Vec3,
        da: f64,
        db: f64,
        whole: bool,
    ) -> (Section4, usize) {
        let (pa, pb) = self.contacts(q, tangent, da, db);
        let tng = unit(tangent);
        let (cx, cy) = (sub(pa, q), sub(pb, q));
        let x = unit(off_axis(cx, tng));
        let y = unit(off_axis(sub(cy, mul(x, dot(cy, x))), tng));
        let angle = |v: Vec3| dot(v, y).patan2(dot(v, x));
        // The faces' tangent directions at the edge, square to it, bound the region at the pole.
        let (na, nb) = (self.a.grad(q), self.b.grad(q));
        let face_dir = |n: Vec3, toward: Vec3| {
            let t = unit(cross(tng, n));
            if dot(t, toward) > 0.0 {
                t
            } else {
                mul(t, -1.0)
            }
        };
        let (ta, tb) = (face_dir(na, cx), face_dir(nb, cy));
        let mut breaks = vec![0.0, angle(cy), angle(ta), angle(tb)];
        breaks.sort_by(f64::total_cmp);
        let reach = 1.5 * da.max(db);
        let starts = [Start::Normal(na), Start::Normal(nb)];
        self.polar(q, x, y, &breaks, 0.0, reach, Some((cx, cy)), starts, whole)
    }

    /// The volume a ruled chamfer `da` along A and `db` along B takes or fills.
    pub fn chamfer_volume(&self, da: f64, db: f64) -> f64 {
        let table = self.table(0.0);
        self.tube(|t, whole| {
            let (q, d1, d2) = self.curve(t, 0.0, &table);
            let ((a, m), pieces) = self.chamfer_section(q, d1, da, db, whole);
            (d1, d2, a, m, pieces)
        })
    }

    /// The truth for a round of `r` (`chamfer` None) or a chamfer, on `base`.
    pub fn truth(&self, base: Shape, r: f64, chamfer: Option<(f64, f64)>, reach: f64) -> Truth {
        let size = chamfer.map_or(r, |_| 0.0);
        let table = self.table(size);
        let found = RefCell::new(Vec::new());
        let spine = Spine::sample(
            |t| {
                let (c, d1, _) = self.curve(t, size, &table);
                let sides = match chamfer {
                    None => self.ball_sides(c),
                    Some((da, db)) => {
                        let (pa, pb) = self.contacts(c, d1, da, db);
                        found.borrow_mut().push(norm(sub(pa, c)));
                        [sub(pa, c), sub(pb, c)]
                    }
                };
                (c, d1, sides)
            },
            0.0,
            TAU,
            512,
            true,
        );
        let section = match chamfer {
            None => Section::Round { radius: r, reach },
            Some((da, db)) => Section::Chord {
                reach: 1.001 * da.max(db),
            },
        };
        Truth {
            base,
            sweeps: vec![Sweep {
                spine,
                section,
                fill: self.join == Join::Union,
            }],
            cut: vec![],
            join: vec![],
        }
    }
}

impl Pair {
    /// The table of the curve a blend's contacts hang from: the ball's centres for a round, the
    /// edge for a chamfer.
    pub(super) fn blend_table(&self, blend: Blend) -> Vec<[f64; 2]> {
        match blend {
            Blend::Round(r) => self.table(r),
            Blend::Chamfer(..) => self.table(0.0),
        }
    }

    /// Where the blend meets A's face and B's at `t` round the line.
    pub(super) fn contacts_at(&self, blend: Blend, t: f64, table: &[[f64; 2]]) -> [Vec3; 2] {
        match blend {
            Blend::Round(r) => {
                let (c, _, _) = self.curve(t, r, table);
                self.ball_sides(c).map(|d| add(c, mul(d, r)))
            }
            Blend::Chamfer(da, db) => {
                let (q, d1, _) = self.curve(t, 0.0, table);
                let (pa, pb) = self.contacts(q, d1, da, db);
                [pa, pb]
            }
        }
    }

    /// The contacts at `t` and their derivatives in `t`, by the five-point central difference
    /// (error of the fourth order in the step, M. Abramowitz and I. A. Stegun, *Handbook of
    /// Mathematical Functions*, 1964, 25.3.6).
    pub(super) fn contacts_moving(
        &self,
        blend: Blend,
        t: f64,
        table: &[[f64; 2]],
    ) -> ([Vec3; 2], [Vec3; 2]) {
        // Truncation of the order h⁴ and rounding of the contacts' Newton tolerance over h both
        // stay under 10⁻¹⁰ of the speed at this step.
        let h = 3e-3;
        let at = |k: f64| self.contacts_at(blend, t + k * h, table);
        let (m2, m1, p1, p2) = (at(-2.0), at(-1.0), at(1.0), at(2.0));
        let d = |i: usize| {
            mul(
                sub(mul(sub(p1[i], m1[i]), 8.0), sub(p2[i], m2[i])),
                1.0 / (12.0 * h),
            )
        };
        (self.contacts_at(blend, t, table), [d(0), d(1)])
    }

    /// The blend face's area. A round's is the envelope of its ball, the arc between the contacts
    /// swept along the centre curve: `∫ r(|c′|Θ − r w·c″/|c′|) dt`, with Θ the arc's angle and w
    /// the integral of the unit direction over it (Gray's tube, as for the volume); a chamfer's
    /// is the ruled face between its contact curves, `∫∫ |X_t × X_λ| dλ dt`.
    pub(super) fn blend_area(&self, blend: Blend) -> f64 {
        let table = self.blend_table(blend);
        let (end, times) = self.span();
        let g = |t: f64| match blend {
            Blend::Round(r) => {
                let (c, d1, d2) = self.curve(t, r, &table);
                let [da, db] = self.ball_sides(c);
                let k = dot(da, db);
                let y = unit(sub(db, mul(da, k)));
                let theta = k.pacos();
                let (sn, co) = theta.psin_cos();
                let w = add(mul(da, sn), mul(y, 1.0 - co));
                let speed = norm(d1);
                r * (speed * theta - r * dot(w, d2) / speed)
            }
            Blend::Chamfer(..) => {
                let ([pa, pb], [va, vb]) = self.contacts_moving(blend, t, &table);
                let across = sub(pb, pa);
                swept::gauss(
                    &|l: f64| norm(cross(add(va, mul(sub(vb, va), l)), across)),
                    0.0,
                    1.0,
                    2,
                )
            }
        };
        // To 10⁻¹⁰ of the area, or of 1 mm², per unit of the range: above the derivatives'
        // rounding, and far below the suite's tolerance.
        let size = end * g(0.5 * end).abs();
        let density = 1e-10 * size.max(1.0) / end;
        times * doubling(&g, 0.0, end, density)
    }
}

impl Pair {
    /// The area of the patch of ring face `k` (0 for A, 1 for B) that the blend's contact curve
    /// on it encloses, on the side of the crossing. The ring's face in its own angles, θ round
    /// its axis and φ round its tube, has `dA = m(R + m cos φ) dθ dφ`; by Green's theorem the
    /// patch's area is `|∮ F(φ) dθ|` round the curve, with `F(φ) = m(R φ + m sin φ)`, φ taken
    /// within a half-turn of the patch's middle so that it runs on smoothly. The curve goes once
    /// round the line and not round the ring's axis or its tube. A mirror pair's other half is
    /// the first's image across the plane of `e1` and `e3`, run backwards.
    pub(super) fn ring_patch(&self, k: usize, blend: Blend) -> f64 {
        let face = if k == 0 { &self.a } else { &self.b };
        let &Surf::Torus { o, a, major, minor } = face else {
            unreachable!("a ring's patch on a face that is not a ring")
        };
        let table = self.blend_table(blend);
        let (end, _) = self.span();
        let n = cross(self.e1, self.e3);
        let image = |p: Vec3| sub(p, mul(n, 2.0 * dot(sub(p, self.o), n)));
        let flip = |v: Vec3| sub(v, mul(n, 2.0 * dot(v, n)));
        // A frame on the ring: x and y across its axis.
        let x = unit(off_axis(sub(self.edge_point(0.0), o), a));
        let y = cross(a, x);
        let angles = |p: Vec3, v: Vec3| {
            let d = sub(p, o);
            let (px, py, pz) = (dot(d, x), dot(d, y), dot(d, a));
            let rr = px * px + py * py;
            let theta_dot = (px * dot(v, y) - py * dot(v, x)) / rr;
            (rr.sqrt() - major, pz, theta_dot)
        };
        // The patch's middle in φ, from the mean of the curve's directions round the tube.
        let mut mean = [0.0; 2];
        for i in 0..16 {
            let q = self.contacts_at(blend, end * (i as f64 + 0.5) / 16.0, &table)[k];
            let (w, h, _) = angles(q, [0.0; 3]);
            let l = w.hypot(h);
            mean = [mean[0] + w / l, mean[1] + h / l];
        }
        let mid = mean[1].patan2(mean[0]);
        let f = |w: f64, h: f64| {
            let (sm, cm) = mid.psin_cos();
            // φ − mid, in (−π, π].
            let rel = (h * cm - w * sm).patan2(w * cm + h * sm);
            let phi = mid + rel;
            minor * (major * rel + minor * phi.psin())
        };
        let g = |t: f64| {
            let (ps, vs) = self.contacts_moving(blend, t, &table);
            let (p, v) = (ps[k], vs[k]);
            let (w, h, td) = angles(p, v);
            let mut sum = f(w, h) * td;
            if self.mirror {
                let (w, h, td) = angles(image(p), mul(flip(v), -1.0));
                sum += f(w, h) * td;
            }
            sum
        };
        let size = 2.0 * PI * PI * major * minor;
        doubling(&g, 0.0, end, 1e-12 * size / end).abs()
    }
}

/// `d` as `a x + b y` in the plane of `x` and `y`, by least squares.
fn coords(d: Vec3, x: Vec3, y: Vec3) -> (f64, f64) {
    let (xx, xy, yy) = (dot(x, x), dot(x, y), dot(y, y));
    let (dx, dy) = (dot(d, x), dot(d, y));
    let det = xx * yy - xy * xy;
    ((dx * yy - dy * xy) / det, (dy * xx - dx * xy) / det)
}

/// Four integrals of a smooth integrand at once, by eight-point Gauss–Legendre on panels doubled
/// until all four agree to a part in 10¹² of the largest (or of the width, for a sliver).
fn integrate4(f: impl Fn(f64) -> [f64; 4], a: f64, b: f64) -> [f64; 4] {
    if b <= a {
        return [0.0; 4];
    }
    const G8: [(f64, f64); 4] = [
        (0.183_434_642_495_649_8, 0.362_683_783_378_362),
        (0.525_532_409_916_329, 0.313_706_645_877_887_3),
        (0.796_666_477_413_626_7, 0.222_381_034_453_374_5),
        (0.960_289_856_497_536_3, 0.101_228_536_290_376_3),
    ];
    let run = |n: usize| {
        let h = (b - a) / n as f64;
        let mut sum = [0.0; 4];
        for i in 0..n {
            let m = a + h * (i as f64 + 0.5);
            for &(x, w) in &G8 {
                for t in [m - 0.5 * h * x, m + 0.5 * h * x] {
                    let v = f(t);
                    for k in 0..4 {
                        sum[k] += 0.5 * h * w * v[k];
                    }
                }
            }
        }
        sum
    };
    let mut n = 1;
    let mut last = run(n);
    while n < 1 << 12 {
        n *= 2;
        let next = run(n);
        let scale = next.iter().fold(b - a, |m, v| m.max(v.abs()));
        if (0..4).all(|k| (next[k] - last[k]).abs() <= 1e-11 * scale) {
            return next;
        }
        last = next;
    }
    panic!("the section did not converge over [{a}, {b}]: {last:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    const Z: Vec3 = [0.0, 0.0, 1.0];
    const X: Vec3 = [1.0, 0.0, 0.0];
    const Y: Vec3 = [0.0, 1.0, 0.0];

    /// The patch of each ring's face that the other holds, by Green's theorem round the sharp
    /// edge, against the same patch by a direct double integral in the ring's angles: for each
    /// θ the span of φ the other ring holds, by bisection, and `∫ m(R + m cos φ) dφ` over it in
    /// closed form.
    #[test]
    fn a_ring_s_patch_meets_a_direct_quadrature() {
        let pair = ring_pair(true);
        let (major, minor) = (10.0, 3.0);
        for k in 0..2 {
            let (own, other) = if k == 0 {
                (&pair.a, &pair.b)
            } else {
                (&pair.b, &pair.a)
            };
            let &Surf::Torus { o, a, .. } = own else {
                unreachable!()
            };
            // The ring's angles measured from the direction of the crossing, near the x axis.
            let x = unit(off_axis(sub([8.0, 0.0, 0.0], o), a));
            let y = cross(a, x);
            let point = |theta: f64, phi: f64| {
                let (st, ct) = theta.psin_cos();
                let (sp, cp) = phi.psin_cos();
                let out = add(mul(x, ct), mul(y, st));
                add(o, add(mul(out, major + minor * cp), mul(a, minor * sp)))
            };
            let held = |theta: f64, phi: f64| other.dist(point(theta, phi)) < 0.0;
            let f = |phi: f64| minor * (major * phi + minor * phi.psin());
            let span = |theta: f64| {
                // The tube's inner side, φ = π, faces the crossing; the span is about it.
                if !held(theta, PI) {
                    return 0.0;
                }
                let edge = |dir: f64| {
                    let (mut i, mut out) = (PI, PI + dir * PI * 0.999);
                    for _ in 0..60 {
                        let m = 0.5 * (i + out);
                        if held(theta, m) {
                            i = m;
                        } else {
                            out = m;
                        }
                    }
                    0.5 * (i + out)
                };
                f(edge(1.0)) - f(edge(-1.0))
            };
            let direct = smoothed_over_support(&span, 1.0, 1e-11);
            let green = pair.ring_patch(k, Blend::Round(0.0));
            assert!(
                (green - direct).abs() < 1e-8 * direct,
                "{k}: {green} {direct}"
            );
        }
    }

    /// The contact on the united rings' faces lies outside the sharp edge's patch; cut, outside
    /// it on the first ring and inside it on the second.
    #[test]
    fn the_rings_contacts_enclose_their_patches() {
        for union in [true, false] {
            let pair = ring_pair(union);
            let sharp = pair.ring_patch(0, Blend::Round(0.0));
            for blend in [Blend::Round(1.0), Blend::Chamfer(1.0, 0.5)] {
                let (a, b) = (pair.ring_patch(0, blend), pair.ring_patch(1, blend));
                assert!(a > sharp + 1.0, "{union} {blend:?}: {a} {sharp}");
                assert!(
                    (b > sharp + 1.0) == union && (b - sharp).abs() > 1.0,
                    "{b} {sharp}"
                );
            }
        }
    }

    fn balls(join: Join, start: [f64; 2]) -> Pair {
        Pair {
            a: Surf::Sphere {
                o: [0.0, 0.0, -3.0],
                radius: 5.0,
            },
            b: Surf::Sphere {
                o: [0.0, 0.0, 3.0],
                radius: 5.0,
            },
            join,
            o: [0.0; 3],
            e1: X,
            e2: Y,
            e3: Z,
            start,
            mirror: true,
        }
    }

    /// Two balls of radius 5 six apart, whose blends the turned meridian gives exactly: the
    /// draft's worked volumes less the solids' own, by the general solver.
    #[test]
    fn two_balls_blend_as_their_meridian_says() {
        let union = balls(Join::Union, [4.0, 0.0]);
        let v = union.round_volume(1.0, 3.0);
        assert!((v - (940.043906 - 938.289006)).abs() < 2e-6, "{v}");
        let v = union.chamfer_volume(1.0, 1.0);
        assert!((v - (949.473221 - 938.289006)).abs() < 2e-6, "{v}");
        let lens = balls(Join::Intersection, [4.0, 0.0]);
        let v = lens.round_volume(1.0, 3.0);
        assert!((v - (108.908545 - 104.156958)).abs() < 2e-6, "{v}");
        let v = lens.chamfer_volume(1.0, 1.0);
        assert!((v - (108.908545 - 97.028142)).abs() < 2e-6, "{v}");
    }

    /// The pipe tee by the general solver against the tee's own closed-form spine.
    /// A rod of radius ρ through a ball of radius R on its axis, its rim chamfered d along each
    /// face: the section is the triangle on the edge and the two contacts, less (united) or with
    /// (bored) the ball's circular segment under the chord along its face; Pappus turns it.
    #[test]
    fn a_coaxial_rod_and_ball_chamfer_as_pappus_says() {
        let (big, rho, d) = (10.0f64, 4.0f64, 1.5f64);
        let h = (big * big - rho * rho).sqrt();
        let phi = h.patan2(rho);
        let theta = 2.0 * (d / (2.0 * big)).pasin();
        let pa = [big * (phi - theta).pcos(), big * (phi - theta).psin()];
        let seg = 0.5 * big * big * (theta - theta.psin());
        // The segment's centroid lies on the bisector of its arc, this far from the centre.
        let rc = 4.0 * big * (0.5 * theta).psin().powi(3) / (3.0 * (theta - theta.psin()));
        let seg_x = rc * (phi - 0.5 * theta).pcos();
        for (join, up) in [(Join::Union, 1.0), (Join::Difference, -1.0)] {
            let pb = [rho, h + up * d];
            let tri = 0.5 * ((pa[0] - rho) * (pb[1] - h) - (pb[0] - rho) * (pa[1] - h)).abs();
            let tri_x = (rho + pa[0] + pb[0]) / 3.0;
            let want = TAU * (tri * tri_x - up * seg * seg_x);
            let pair = Pair {
                a: Surf::Sphere {
                    o: [0.0; 3],
                    radius: big,
                },
                b: Surf::Cylinder {
                    o: [0.0; 3],
                    a: Z,
                    radius: rho,
                },
                join,
                o: [0.0; 3],
                e1: X,
                e2: Y,
                e3: Z,
                start: [rho, h],
                mirror: true,
            };
            let v = pair.chamfer_volume(d, d);
            assert!(
                (v - want).abs() < 1e-8 * want,
                "{join:?}: {v} against {want}"
            );
        }
    }

    /// The cone through a cone draws in every blend and join, the blend a small part of the base.
    #[test]
    fn a_cone_through_a_cone_draws_every_blend() {
        for union in [true, false] {
            for blend in [
                Blend::Round(1.0),
                Blend::Chamfer(1.0, 1.0),
                Blend::Chamfer(1.0, 0.5),
            ] {
                let started = std::time::Instant::now();
                let (_, _, exact) = cone_through_a_cone(union, blend, 1.0);
                let v = exact.result_volume.unwrap();
                let a = exact.result_area.unwrap();
                eprintln!("{union} {blend:?}: {v}, {a} in {:?}", started.elapsed());
                assert!(a > 250.0 && a < 520.0, "{a}");
                assert!(v > 200.0 && v < 600.0, "{v}");
            }
        }
    }

    /// Every off-axis placement draws with its area, each in about a second or less.
    #[test]
    fn the_blind_cone_round_stays_on_the_frustum() {
        let mut rng = crate::generate::Rng::new(1);
        rng.at_case(4); // first pair, cut rather than united
        let (_, _, exact) = analytic_pairs_off_axis(&mut rng, true);
        let sweep = &exact.truth.unwrap().sweeps[0];
        assert!(!sweep.fill);
        let Section::Round { radius, reach } = sweep.section else {
            panic!("expected a round");
        };
        let spine = &sweep.spine;
        for (&centre, sides) in spine.points.iter().zip(&spine.sides) {
            let [x, y, z] = add(centre, mul(sides[1], radius));
            assert!((6.0..=12.0).contains(&z), "cone contact at z = {z}");
            assert!((3.0 * x.hypot(y) + z - 18.0).abs() < 1e-10);
            // The truth tests the whole sector out to `reach`. Its lowest
            // ray points at the cone: starting there the arc rises toward
            // the bar (positive initial slope), spanning less than π.
            assert!(sides[0][2] > 0.0 && sides[1][2] < 0.0);
            assert!(sides[0][2] > sides[1][2] * dot(sides[0], sides[1]));
            assert!(centre[2] + reach * sides[1][2] > 6.0);
        }
    }

    #[test]
    fn the_off_axis_pairs_draw_with_their_areas() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let started = std::time::Instant::now();
            let mut r = crate::generate::Rng::new(seed);
            r.at_case(seed as usize / 2);
            let (base, _, exact) = analytic_pairs_off_axis(&mut r, seed % 2 == 0);
            let key = format!("{base:?}").chars().take(60).collect::<String>();
            if !seen.insert(key) {
                continue;
            }
            let (v, a) = (exact.result_volume.unwrap(), exact.result_area.unwrap());
            eprintln!("{seed}: {v:.6} {a:.6} in {:?}", started.elapsed());
            assert!(a > 0.0 && v > 0.0);
        }
    }

    #[test]
    fn the_general_solver_keeps_the_tee() {
        for (rho, union) in [(1.8, true), (3.0, false)] {
            let tee = super::super::curved::Tee {
                big: 6.0,
                rho,
                r: 1.0,
                union,
            };
            let pair = Pair {
                a: Surf::Cylinder {
                    o: [0.0; 3],
                    a: X,
                    radius: 6.0,
                },
                b: Surf::Cylinder {
                    o: [0.0; 3],
                    a: Z,
                    radius: rho,
                },
                join: if union { Join::Union } else { Join::Difference },
                o: [0.0; 3],
                e1: X,
                e2: Y,
                e3: Z,
                start: [rho, 6.0],
                mirror: true,
            };
            let v = pair.round_volume(1.0, 3.0);
            let want = tee.swept_volume();
            assert!((v - want).abs() < 1e-8 * want, "{v} {want}");
        }
    }

    /// A round off curved faces reaches past three times its radius. The rim of the bore of
    /// radius 3, 4 off the centre of a ball of radius 10, rounded 1: at angle 0 the ball's centre
    /// is (8, 0, √17) and the rim (7, 0, √51), 3.17 from it. The round's volume, out to the reach
    /// [`Pair::round_reach`] finds, is an independent working's: rays in the plane square to the
    /// centres' path from contact to contact, out to the first face, the Jacobian exact, the ray
    /// in closed form, the wedge by Gauss–Legendre split at the rim's ray and the angle round by
    /// the periodic midpoint rule, converged to 1e-11 between grids (issue #204); and the
    /// divergence theorem by radial and by axial flux, which agree to 1e-12 (issue #203). Cut off
    /// at 3, it was 6.2e-3 short. The bore of the cone into the bar goes farther still, to 4.06, and
    /// its volume holds past the reach.
    #[test]
    fn a_round_off_curved_faces_reaches_past_three_radii() {
        let ball = Pair {
            a: Surf::Sphere {
                o: [0.0; 3],
                radius: 10.0,
            },
            b: Surf::Cylinder {
                o: [4.0, 0.0, 0.0],
                a: Z,
                radius: 3.0,
            },
            join: Join::Difference,
            o: [4.0, 0.0, 0.0],
            e1: X,
            e2: Y,
            e3: Z,
            start: [3.0, 51f64.sqrt()],
            mirror: true,
        };
        let rim = norm(sub([7.0, 0.0, 51f64.sqrt()], [8.0, 0.0, 17f64.sqrt()]));
        let reach = ball.round_reach(1.0);
        assert!(reach > rim && rim > 3.17, "{reach} {rim}");
        let v = ball.round_volume(1.0, reach);
        assert!((v - 17.353_666_979).abs() < 1e-8, "{v}");
        let cone = Pair {
            a: Surf::Cylinder {
                o: [0.0; 3],
                a: X,
                radius: 8.0,
            },
            b: Surf::Cone {
                o: [0.0, 0.0, 18.0],
                a: [0.0, 0.0, -1.0],
                half: (1.0f64 / 3.0).patan(),
            },
            join: Join::Difference,
            o: [0.0; 3],
            e1: X,
            e2: Y,
            e3: Z,
            start: [10.0 / 3.0, 8.0],
            mirror: true,
        };
        let reach = cone.round_reach(1.0);
        assert!(reach > 1.2 * 4.0, "{reach}");
        let (v, past) = (
            cone.round_volume(1.0, reach),
            cone.round_volume(1.0, 0.9 * reach),
        );
        assert!((v - past).abs() < 1e-8 * v, "{v} {past}");
    }
}

/// What a case of a pair blends: a round of `r`, or a chamfer `d` along A and `d2` along B.
#[derive(Clone, Copy, Debug)]
pub(super) enum Blend {
    Round(f64),
    Chamfer(f64, f64),
}

/// The blend's volume, its truth on `base`, and its feature, named at `t` round the line; a
/// chamfer with unequal distances names A's face by `face`.
fn blended(
    pair: &Pair,
    base: &Shape,
    blend: Blend,
    t: f64,
    face: Vec3,
) -> (f64, Truth, crate::generate::Feature) {
    use crate::generate::{Act, Feature};
    let edge = pair.edge_point(t);
    let (volume, truth, feature) = match blend {
        Blend::Round(r) => {
            let reach = pair.round_reach(r);
            (
                pair.round_volume(r, reach),
                pair.truth(base.clone(), r, None, reach),
                Feature {
                    act: Act::Fillet,
                    points: vec![edge],
                    size: r,
                    pull: None,
                    radii: vec![],
                    matrix: None,
                },
            )
        }
        Blend::Chamfer(d, d2) => {
            let (act, points, radii) = if d == d2 {
                (Act::Chamfer, vec![edge], vec![])
            } else {
                (Act::ChamferTwo, vec![edge, face], vec![d2])
            };
            (
                pair.chamfer_volume(d, d2),
                pair.truth(base.clone(), 0.0, Some((d, d2)), 0.0),
                Feature {
                    act,
                    points,
                    size: d,
                    pull: None,
                    radii,
                    matrix: None,
                },
            )
        }
    };
    (volume, truth, feature)
}

/// The test an analytic pair's case belongs to: a round's under fillets, a chamfer's under
/// chamfers.
fn off_axis_test(blend: Blend) -> &'static str {
    match blend {
        Blend::Round(_) => "fillets/analytic-pairs-off-axis",
        Blend::Chamfer(..) => "chamfers/analytic-pairs-off-axis",
    }
}

/// A drawn case: the base, the truth, the result's volume and the feature as a one-step chain.
pub(super) fn case(
    pair: &Pair,
    base: Shape,
    base_volume: f64,
    blend: Blend,
    t: f64,
    face: Vec3,
    variant: &'static str,
) -> crate::generate::Drawn {
    use crate::generate::{Exact, Step};
    let (v, truth, feature) = blended(pair, &base, blend, t, face);
    let volume = if pair.join == Join::Union {
        base_volume + v
    } else {
        base_volume - v
    };
    let exact = Exact {
        result_volume: Some(volume),
        chain: Some(vec![Step::Act(feature)]),
        truth: Some(truth),
        variant: Some(variant),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// ∫∫ over the disc of radius `rad` about `(cx, 0)` in the xy plane of `f(x, y)`, in polar
/// coordinates about the disc's centre.
fn over_disc(f: impl Fn(f64, f64) -> f64, cx: f64, rad: f64) -> f64 {
    swept::integrate2(
        |s, phi| {
            let (sn, co) = phi.psin_cos();
            s * f(cx + s * co, s * sn)
        },
        [0.0, rad],
        [0.0, TAU],
    )
}

/// Curved faces against curved faces, off any common axis, by the draft's placements: a rod of
/// radius 3 through a ball of radius 10, its axis 4 from the centre, and a rod of radius 2 through
/// the tube of a ring (major 10, minor 3) square to its plane; and the cones of [`cone_on_a_bar`]
/// and [`cone_through_a_cone`]. Each united (concave) or bored (convex), its upper edge rounded 1,
/// chamfered 1 or chamfered 1 along the ball, ring or cone and 0.5 along the rod or the other
/// cone; the bore through the ring at 0.3 of those, which leaves the ball room in the tube,
/// and the blind cone in the bar rounded at 0.3 to stay above its floor. Judged
/// by the truth; the volume by the tube formula. The four solids are taken in turn, each with a
/// round united and bored, or with a chamfer's one distance and two.
pub(super) fn analytic_pairs_off_axis(
    r: &mut crate::generate::Rng,
    fillet: bool,
) -> crate::generate::Drawn {
    use crate::generate::{Op, Primitive};
    use crate::model::Frame;
    let [solid, other] = r.turns([4, 2]);
    let union = if fillet {
        other == 0
    } else {
        r.next_u64().is_multiple_of(2)
    };
    let scaled = |k: f64, pick: usize| match pick {
        0 => Blend::Round(k),
        1 => Blend::Chamfer(k, k),
        _ => Blend::Chamfer(k, 0.5 * k),
    };
    let pick = if fillet { 0 } else { 1 + other };
    let mut blend = scaled(1.0, pick);
    let t = r.range(0.0, TAU);
    let join = if union { Join::Union } else { Join::Difference };
    match solid {
        0 => {
            // The cone contact is lowest across the bar (x = 0). At the
            // floor's rim the centre is (ρ,z) = (4,6) + r (3,1)/√10.
            // There ρ² + z² = (8 − r)² gives r = 12/(16 + 36/√10).
            // Leave room for the truth's rays past the contact as well:
            // the pair has no floor to stop them.
            if fillet && !union {
                blend = Blend::Round(0.3);
            }
            return cone_on_a_bar(union, blend, t);
        }
        1 => return cone_through_a_cone(union, blend, t),
        _ => {}
    }
    let (a, ball, rod, axis, start, shared, face) = if solid == 2 {
        let shared = over_disc(|x, y| 2.0 * (100.0 - x * x - y * y).sqrt(), 4.0, 3.0);
        (
            Surf::Sphere {
                o: [0.0; 3],
                radius: 10.0,
            },
            Primitive::Sphere {
                frame: Frame::at([0.0; 3]),
                radius: 10.0,
            },
            super::rod([4.0, 0.0, -14.0], [4.0, 0.0, 14.0], 3.0),
            ([4.0, 0.0, 0.0], 3.0),
            [3.0, 51f64.sqrt()],
            shared,
            [-6.0, 0.0, 8.0],
        )
    } else {
        let shared = over_disc(
            |x, y| {
                let rho = x.hypot(y) - 10.0;
                2.0 * (9.0 - rho * rho).sqrt()
            },
            10.0,
            2.0,
        );
        (
            Surf::Torus {
                o: [0.0; 3],
                a: [0.0, 0.0, 1.0],
                major: 10.0,
                minor: 3.0,
            },
            Primitive::Torus {
                frame: Frame::at([0.0; 3]),
                major: 10.0,
                minor: 3.0,
            },
            super::rod([10.0, 0.0, -6.0], [10.0, 0.0, 6.0], 2.0),
            ([10.0, 0.0, 0.0], 2.0),
            [2.0, 5f64.sqrt()],
            shared,
            [-10.0, 0.0, 3.0],
        )
    };
    let (cx, rad) = (axis.0[0], axis.1);
    if !union && cx == 10.0 {
        // The bore's offset by r stays inside the tube's by r only while 2 + r < 3 − r.
        blend = scaled(0.3, pick);
    }
    let pair = Pair {
        a,
        b: Surf::Cylinder {
            o: axis.0,
            a: [0.0, 0.0, 1.0],
            radius: rad,
        },
        join,
        o: [cx, 0.0, 0.0],
        e1: [1.0, 0.0, 0.0],
        e2: [0.0, 1.0, 0.0],
        e3: [0.0, 0.0, 1.0],
        start,
        mirror: true,
    };
    let rod_volume = rod.volume();
    let (base, base_volume) = if union {
        (
            Shape::bool(Op::Union, ball.clone(), rod.clone()),
            ball.volume() + rod_volume - shared,
        )
    } else {
        (
            Shape::bool(Op::Difference, ball.clone(), rod.clone()),
            ball.volume() - shared,
        )
    };
    let mut drawn = case(
        &pair,
        base,
        base_volume,
        blend,
        t,
        face,
        off_axis_test(blend),
    );
    // The rod passes through, so the lower edge, the upper's mirror across z = 0, stays sharp:
    // the faces inside it are those inside the upper edge, and the rod's side between them runs
    // from the upper edge's height down, as if its inner end were at z = 0.
    let placed = super::matrix::Placed {
        pair,
        body: ball,
        tool: rod,
        reach: super::matrix::Reach::Rod {
            radius: rad,
            from: 0.0,
            to: 0.0,
        },
        face,
        least: 0.0,
        kinds: (if cx == 10.0 { "torus" } else { "sphere" }, "cylinder"),
    };
    let (body_area, rod_area) = (placed.body.area(), placed.tool.area());
    let rod_area = if union { rod_area } else { 0.0 };
    let sharp = super::matrix::faces(&placed, Blend::Round(0.0));
    let area = body_area
        + rod_area
        + super::matrix::faces(&placed, blend)
        + sharp
        + placed.pair.blend_area(blend);
    drawn.2.result_area = Some(area);
    drawn
}

/// The cone of `analytic-pairs-off-axis`: a frustum from radius 4 at z = 6 to 2 at z = 12 standing
/// in a bar of radius 8 along x, or a hole of that shape into the bar. The frustum's part in the
/// bar, `∫∫ (min(cone, bar) − 6) dA` over its foot, in polar coordinates about its axis, split
/// where the cone's side passes under the bar's top.
fn cone_on_a_bar(union: bool, blend: Blend, t: f64) -> crate::generate::Drawn {
    use crate::generate::{Op, Primitive};
    use crate::model::Frame;
    let (big, len) = (8.0, 30.0);
    let side = |s: f64| (18.0 - 3.0 * s).min(12.0);
    let bar_top = |y: f64| (big * big - y * y).sqrt();
    let shared = swept::integrate(
        |phi| {
            let sn = phi.psin();
            let cross = swept::brent(|s| (18.0 - 3.0 * s) - bar_top(s * sn), 2.0, 4.0, 1e-15)
                .expect("the cone's side passes under the bar's top");
            let under = swept::integrate(|s| (bar_top(s * sn) - 6.0) * s, 0.0, cross);
            let past = swept::integrate(|s| (side(s) - 6.0) * s, cross, 4.0);
            under + past
        },
        0.0,
        TAU,
    );
    let bar = super::rod([-len / 2.0, 0.0, 0.0], [len / 2.0, 0.0, 0.0], big);
    let cone = Primitive::Cone {
        frame: Frame::at([0.0, 0.0, 6.0]),
        bottom: 4.0,
        top: 2.0,
        height: 6.0,
    };
    let frustum = std::f64::consts::PI * 6.0 / 3.0 * (16.0 + 8.0 + 4.0);
    let bar_volume = bar.volume();
    let (base, base_volume) = if union {
        (
            Shape::bool(Op::Union, bar.clone(), cone.clone()),
            bar_volume + frustum - shared,
        )
    } else {
        (
            Shape::bool(Op::Difference, bar.clone(), cone.clone()),
            bar_volume - shared,
        )
    };
    let pair = Pair {
        a: Surf::Cylinder {
            o: [0.0; 3],
            a: [1.0, 0.0, 0.0],
            radius: big,
        },
        b: Surf::Cone {
            o: [0.0, 0.0, 18.0],
            a: [0.0, 0.0, -1.0],
            half: (1.0f64 / 3.0).patan(),
        },
        join: if union { Join::Union } else { Join::Difference },
        o: [0.0; 3],
        e1: [1.0, 0.0, 0.0],
        e2: [0.0, 1.0, 0.0],
        e3: [0.0, 0.0, 1.0],
        start: [10.0 / 3.0, 8.0],
        mirror: true,
    };
    let face = [12.0, 0.0, big];
    let mut drawn = case(
        &pair,
        base,
        base_volume,
        blend,
        t,
        face,
        off_axis_test(blend),
    );
    let placed = super::matrix::Placed {
        pair,
        body: bar,
        tool: cone,
        reach: super::matrix::Reach::Frustum {
            tan: 1.0 / 3.0,
            apex: 18.0,
            from: 6.0,
            to: 12.0,
        },
        face,
        least: 0.0,
        kinds: ("cylinder", "cone"),
    };
    drawn.2.result_area = Some(super::matrix::result_area(&placed, blend));
    drawn
}

fn cone_through_a_cone(union: bool, blend: Blend, t: f64) -> crate::generate::Drawn {
    use crate::generate::{Op, Primitive};
    use crate::model::Frame;
    let half = 0.5f64.patan();
    let (sl, cl) = (3f64.sqrt() / 2.0, 0.5);
    let apex = [0.0, 0.0, 3.0];
    let axis = [sl, 0.0, cl];
    let e1 = [cl, 0.0, -sl];
    let a = Surf::Cone {
        o: [0.0, 0.0, 10.0],
        a: [0.0, 0.0, -1.0],
        half,
    };
    let b = Surf::Cone {
        o: apex,
        a: axis,
        half,
    };
    let first = Primitive::Cone {
        frame: Frame::at([0.0; 3]),
        bottom: 5.0,
        top: 0.0,
        height: 10.0,
    };
    let second = Primitive::Cone {
        frame: Frame::along(add(apex, mul(axis, 10.0)), mul(axis, -1.0)),
        bottom: 5.0,
        top: 0.0,
        height: 10.0,
    };
    let (sh, ch) = half.psin_cos();
    let exit = |u: Vec3| {
        a.crossings(apex, u, 20.0)
            .first()
            .copied()
            .expect("a ray from the apex leaves the first cone")
    };
    let shared = swept::integrate2(
        |psi, theta| {
            let (sp, cp) = psi.psin_cos();
            let (st, ct) = theta.psin_cos();
            let u = add(
                mul(axis, ct),
                mul(add(mul(e1, cp), mul([0.0, 1.0, 0.0], sp)), st),
            );
            exit(u).powi(3) / 3.0 * st
        },
        [0.0, TAU],
        [0.0, half],
    );
    let cone = PI * 25.0 * 10.0 / 3.0;
    let (base, base_volume) = if union {
        (
            Shape::bool(Op::Union, first.clone(), second.clone()),
            2.0 * cone - shared,
        )
    } else {
        (
            Shape::bool(Op::Difference, first.clone(), second.clone()),
            cone - shared,
        )
    };
    let g = add(mul(axis, ch), mul(e1, sh));
    let reach = exit(g);
    let pair = Pair {
        a,
        b,
        join: if union { Join::Union } else { Join::Difference },
        o: apex,
        e1,
        e2: [0.0, 1.0, 0.0],
        e3: axis,
        start: [reach * sh, reach * ch],
        mirror: true,
    };
    let face = [-2.5, 0.0, 5.0];
    let mut drawn = case(
        &pair,
        base,
        base_volume,
        blend,
        t,
        face,
        off_axis_test(blend),
    );
    let placed = super::matrix::Placed {
        pair,
        body: first,
        tool: second,
        reach: super::matrix::Reach::Spike {
            tan: 0.5,
            apex: 0.0,
            to: 10.0,
        },
        face,
        least: 0.0,
        kinds: ("cone", "cone"),
    };
    drawn.2.result_area = Some(super::matrix::result_area(&placed, blend));
    drawn
}

/// `c[0] + c[1] t + …` at `t`.
fn poly(c: &[f64], t: f64) -> f64 {
    c.iter().rev().fold(0.0, |acc, &k| acc * t + k)
}

/// The real roots of the polynomial with coefficients `c` (lowest first) in (lo, hi], in order:
/// between the roots of its derivative it is monotone, so each piece holds at most one, found by
/// Brent's method.
pub(super) fn poly_roots(c: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    if c.len() < 2 {
        return vec![];
    }
    if c.len() == 2 {
        let t = -c[0] / c[1];
        return if c[1] != 0.0 && t > lo && t <= hi {
            vec![t]
        } else {
            vec![]
        };
    }
    let deriv: Vec<f64> = c[1..]
        .iter()
        .enumerate()
        .map(|(i, &k)| k * (i + 1) as f64)
        .collect();
    let mut ends = vec![lo];
    ends.extend(poly_roots(&deriv, lo, hi));
    ends.push(hi);
    let mut out = Vec::new();
    for w in ends.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b <= a {
            continue;
        }
        if let Some(t) = swept::brent(|t| poly(c, t), a, b, 1e-15)
            && t > lo
            && out.last().is_none_or(|&x: &f64| t > x)
        {
            out.push(t);
        }
    }
    out
}

/// ∫ g over [a, b] to `density` times its width, for an integrand smooth on the range: eight-point
/// Gauss–Legendre on 2, 4, 8, … equal panels until two answers agree, each doubling costing
/// what all before it did; past 16 panels, by [`adaptive`], which closes in on a kink the
/// callers' splits missed.
pub(super) fn doubling(g: &impl Fn(f64) -> f64, a: f64, b: f64, density: f64) -> f64 {
    let mut n = 2;
    let mut last = swept::gauss(g, a, b, n);
    while n < 16 {
        n *= 2;
        let next = swept::gauss(g, a, b, n);
        if (next - last).abs() <= density * (b - a) {
            return next;
        }
        last = next;
    }
    adaptive(g, a, b, (b - a) / 8.0, density)
}

/// ∫ g over [a, b] to `density` times its width, by eight-point Gauss–Legendre on panels no
/// wider than `widest`, halved again wherever a panel and its two halves disagree: a kink the
/// section's split missed costs a few panels about it, not a finer grid everywhere.
pub(super) fn adaptive(g: &impl Fn(f64) -> f64, a: f64, b: f64, widest: f64, density: f64) -> f64 {
    fn step(g: &impl Fn(f64) -> f64, a: f64, b: f64, whole: f64, w: [f64; 2], depth: u32) -> f64 {
        let [widest, density] = w;
        let m = 0.5 * (a + b);
        let (l, r) = (swept::gauss(g, a, m, 1), swept::gauss(g, m, b, 1));
        // A panel a ten-billionth wide about a square-root edge is done: what it can still be
        // off by is its width times the integrand.
        let tiny = b - a <= 1e-10 * (1.0 + a.abs().max(b.abs()));
        if ((l + r - whole).abs() <= density * (b - a) || tiny) && b - a <= widest {
            return l + r;
        }
        assert!(
            depth > 0,
            "the tube formula did not converge over [{a}, {b}]"
        );
        step(g, a, m, l, w, depth - 1) + step(g, m, b, r, w, depth - 1)
    }
    step(g, a, b, swept::gauss(g, a, b, 1), [widest, density], 48)
}

/// Two rings, by the draft's placement: one (major 10, minor 3) in the xy plane about the origin,
/// the other the same in the xz plane about (16, 0, 0), whose centre circle passes (6, 0, 0), 4
/// from the first's, so the tubes cross there in one loop. United (concave) or the second cut from
/// the first (convex); rounded 1, chamfered 1 or chamfered 1 along the first and 0.5 along the
/// second. The tubes' shared volume is the suite's own integral, along lines parallel to x through
/// the loop's shadow on the yz plane; the blend's by the tube formula round the line through
/// (8, 0, 0) along x, which meets each half-plane about it once. The area: each ring's face, the
/// patch within the blend's contact on it by [`Pair::ring_patch`], and the blend's face. The union
/// and the cut are taken in turn, and a chamfer's one distance and two.
pub(super) fn analytic_pairs_ring_ring(
    r: &mut crate::generate::Rng,
    fillet: bool,
) -> crate::generate::Drawn {
    use crate::generate::{Op, Primitive};
    use crate::model::Frame;
    let [joined, cut] = r.turns([2, 2]);
    let union = joined == 0;
    let blend = match (fillet, cut) {
        (true, _) => Blend::Round(1.0),
        (false, 0) => Blend::Chamfer(1.0, 1.0),
        _ => Blend::Chamfer(1.0, 0.5),
    };
    let t = r.range(0.0, TAU);
    let (major, minor) = (10.0, 3.0);
    let first = Primitive::Torus {
        frame: Frame::at([0.0; 3]),
        major,
        minor,
    };
    let second = Primitive::Torus {
        frame: Frame {
            origin: [16.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 0.0, -1.0],
            z: [0.0, 1.0, 0.0],
        },
        major,
        minor,
    };
    let pair = ring_pair(union);
    let shared = rings_shared(pair.a, pair.b);
    let ring = 2.0 * PI * PI * major * minor * minor;
    let (base, base_volume) = if union {
        (Shape::bool(Op::Union, first, second), 2.0 * ring - shared)
    } else {
        (Shape::bool(Op::Difference, first, second), ring - shared)
    };
    let mut drawn = case(
        &pair,
        base,
        base_volume,
        blend,
        t,
        [-13.0, 0.0, 0.0],
        off_axis_test(blend),
    );
    // Each ring's face less the patch its contact encloses, the second's patch alone where the
    // second ring is cut away, and the blend's face.
    let face = 4.0 * PI * PI * major * minor;
    let (a, b) = (pair.ring_patch(0, blend), pair.ring_patch(1, blend));
    let area = if union {
        2.0 * face - a - b
    } else {
        face - a + b
    };
    drawn.2.result_area = Some(area + pair.blend_area(blend));
    drawn
}

/// The rings of `analytic-pairs-ring-ring`: the first of major radius 10 and minor 3 about z at
/// the origin, the second the same about y at (16, 0, 0), linked, their tubes crossing about
/// the x axis near x = 8.
fn ring_pair(union: bool) -> Pair {
    let (major, minor) = (10.0, 3.0);
    Pair {
        a: Surf::Torus {
            o: [0.0; 3],
            a: [0.0, 0.0, 1.0],
            major,
            minor,
        },
        b: Surf::Torus {
            o: [16.0, 0.0, 0.0],
            a: [0.0, 1.0, 0.0],
            major,
            minor,
        },
        join: if union { Join::Union } else { Join::Difference },
        o: [8.0, 0.0, 0.0],
        e1: [0.0, 1.0, 0.0],
        e2: [0.0, 0.0, 1.0],
        e3: [1.0, 0.0, 0.0],
        // Near the edge at angle 0, as if the tubes were straight there: Newton's method finds it.
        start: [8f64.sqrt(), -1.0],
        mirror: true,
    }
}

/// The volume two solids bounded by `a` and `b` share near the origin side of x = 16: over the
/// loop's shadow on the yz plane, within |y|, |z| ≤ 3, the length of each line parallel to x,
/// from x = 0 to 16, that both hold. Nested quadrature, each level over the span where its
/// integrand is not zero, found by bisection; there the integrand rises from its ends as a square
/// root, which t = 3s² − 2s³ smooths.
fn rings_shared(a: Surf, b: Surf) -> f64 {
    let inside = |s: Surf, p: Vec3| s.dist(p) <= 0.0;
    let length = |y: f64, z: f64| {
        let p = [0.0, y, z];
        let u = [1.0, 0.0, 0.0];
        let mut cuts = vec![0.0];
        cuts.extend(a.crossings(p, u, 16.0));
        cuts.extend(b.crossings(p, u, 16.0));
        cuts.push(16.0);
        cuts.sort_by(f64::total_cmp);
        cuts.windows(2)
            .filter(|w| {
                let m = add(p, mul(u, 0.5 * (w[0] + w[1])));
                inside(a, m) && inside(b, m)
            })
            .map(|w| w[1] - w[0])
            .sum::<f64>()
    };
    let inner = |z: f64| smoothed_over_support(&|y| length(y, z), 3.0, 1e-9);
    smoothed_over_support(&inner, 3.0, 1e-8)
}

/// ∫ f over [−half, half], where f is zero outside one span and rises from its ends as a square
/// root: the span's ends by bisection from a coarse scan, then t = y0 + (y1 − y0)(3s² − 2s³).
fn smoothed_over_support(f: &impl Fn(f64) -> f64, half: f64, density: f64) -> f64 {
    let n = 16;
    let at = |i: usize| -half + 2.0 * half * i as f64 / n as f64;
    let inside: Vec<usize> = (0..=n).filter(|&i| f(at(i)) > 0.0).collect();
    let (Some(&first), Some(&last)) = (inside.first(), inside.last()) else {
        return 0.0;
    };
    let edge = |out: f64, inn: f64| {
        let (mut o, mut i) = (out, inn);
        for _ in 0..32 {
            let m = 0.5 * (o + i);
            if f(m) > 0.0 {
                i = m;
            } else {
                o = m;
            }
        }
        0.5 * (o + i)
    };
    let y0 = if first == 0 {
        -half
    } else {
        edge(at(first - 1), at(first))
    };
    let y1 = if last == n {
        half
    } else {
        edge(at(last + 1), at(last))
    };
    let h = y1 - y0;
    adaptive(
        &|s: f64| f(y0 + h * s * s * (3.0 - 2.0 * s)) * h * 6.0 * s * (1.0 - s),
        0.0,
        1.0,
        0.25,
        density,
    )
}
