//! Faces swept from a planar loop of lines, arcs, conics, Gⁿ blend sections and uniform
//! B-splines: the loop extruded (a general cylinder) or turned about an axis (a surface of
//! revolution). Each piece of the loop is a rational polynomial curve over [0, 1], exactly: a
//! line, a uniform B-spline's knot span (its power form), a conic's rational quadratic
//! Bézier, an arc as conics of a quarter turn or less (L. Piegl and W. Tiller, *The NURBS Book*,
//! 2nd ed., 1997, §7.3), and a Gⁿ section's own rational form. A point's distance from the face is
//! its distance in the plane from the loop (in the plane of its meridian, for a surface of
//! revolution); the foot on each piece by Newton's method on `(c − q)·c′ = 0`, safeguarded by
//! bisection in the bracket where that changes sign (W. H. Press et al., *Numerical Recipes*, 3rd
//! ed., 2007, §9.4), the pieces whose control points' box lies farther than the best foot so far
//! passed, since each piece lies in its control points' hull. Where a ray crosses the face is where
//! a polynomial in the piece's parameter vanishes, its roots by [`poly_roots`].

use crate::model::Vec3;
use crate::portable::Portable;
use brep_protocol::profile::{Profile, Seg};

/// The most coefficients a piece's polynomials have: degree 7, enough for a section of order 4.
const COEFFS: usize = 8;
/// The most pieces a loop has.
const PIECES: usize = 16;

/// A planar rational curve over [0, 1]: `(X(t), Y(t)) / W(t)`, coefficients lowest first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    x: [f64; COEFFS],
    y: [f64; COEFFS],
    w: [f64; COEFFS],
    /// The box of the control points, whose hull holds the piece: `[x0, y0, x1, y1]`.
    hull: [f64; 4],
    /// How many steps the foot's search takes along the piece.
    steps: usize,
    /// `X²`, `W²`, `Y²` and `W Y`, for the crossings of a surface of revolution.
    sq: [[f64; SQ]; 4],
}

/// The most coefficients of a product of two of a piece's polynomials.
const SQ: usize = 2 * COEFFS - 1;

/// The product of two polynomials of a piece.
fn square(a: &[f64; COEFFS], b: &[f64; COEFFS]) -> [f64; SQ] {
    let mut out = [0.0; SQ];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

/// The polynomial `c` and its first two derivatives at `t`, by Horner's rule.
fn horner(c: &[f64], t: f64) -> [f64; 3] {
    let (mut p, mut d, mut dd) = (0.0, 0.0, 0.0);
    for &k in c.iter().rev() {
        dd = dd * t + 2.0 * d;
        d = d * t + p;
        p = p * t + k;
    }
    [p, d, dd]
}

fn pmul(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

fn padd(a: &[f64], b: &[f64]) -> Vec<f64> {
    (0..a.len().max(b.len()))
        .map(|i| a.get(i).unwrap_or(&0.0) + b.get(i).unwrap_or(&0.0))
        .collect()
}

fn pscale(a: &[f64], s: f64) -> Vec<f64> {
    a.iter().map(|x| x * s).collect()
}

/// `(1 − t)ⁿ`, coefficients lowest first.
fn falling(n: u32) -> Vec<f64> {
    (0..n).fold(vec![1.0], |acc, _| pmul(&acc, &[1.0, -1.0]))
}

fn fixed(c: &[f64]) -> [f64; COEFFS] {
    assert!(c.len() <= COEFFS, "a piece of degree {}", c.len() - 1);
    let mut out = [0.0; COEFFS];
    out[..c.len()].copy_from_slice(c);
    out
}

impl Piece {
    fn new(x: &[f64], y: &[f64], w: &[f64], hull: &[[f64; 2]]) -> Piece {
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in hull {
            b = [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ];
        }
        let (x, y, w) = (fixed(x), fixed(y), fixed(w));
        Piece {
            x,
            y,
            w,
            hull: b,
            steps: 16,
            sq: [
                square(&x, &x),
                square(&w, &w),
                square(&y, &y),
                square(&w, &y),
            ],
        }
    }

    fn line(a: [f64; 2], b: [f64; 2]) -> Piece {
        Piece::new(&[a[0], b[0] - a[0]], &[a[1], b[1] - a[1]], &[1.0], &[a, b])
    }

    /// The rational quadratic Bézier on `a`, `apex`, `b` with weights 1, `w`, 1.
    fn conic(a: [f64; 2], apex: [f64; 2], b: [f64; 2], w: f64) -> Piece {
        let k = |i: usize| {
            [
                a[i],
                -2.0 * a[i] + 2.0 * w * apex[i],
                a[i] - 2.0 * w * apex[i] + b[i],
            ]
        };
        Piece::new(
            &k(0),
            &k(1),
            &[1.0, 2.0 * w - 2.0, 2.0 - 2.0 * w],
            &[a, apex, b],
        )
    }

    /// A uniform B-spline's knot span on its `p.len()` control points, of degree one less, in
    /// power form: the basis functions over the span by the Cox–de Boor recursion (C. de Boor, *A
    /// Practical Guide to Splines*, 1978, ch. IX), each a polynomial in the span's own parameter.
    fn span(p: &[[f64; 2]]) -> Piece {
        let degree = p.len() - 1;
        // Knots at the integers, the span [degree, degree + 1], x = degree + u. Level q holds
        // N_{i,q} for i = 0 ..= degree, as polynomials in u.
        let mut level: Vec<Vec<f64>> = (0..=degree)
            .map(|i| if i == degree { vec![1.0] } else { vec![0.0] })
            .collect();
        for q in 1..=degree {
            let k = q as f64;
            level = (0..=degree)
                .map(|i| {
                    let i0 = i as f64;
                    // (x − i)/q · N_{i,q−1} + (i + q + 1 − x)/q · N_{i+1,q−1}, x = degree + u.
                    let rise = [(degree as f64 - i0) / k, 1.0 / k];
                    let fall = [(i0 + k + 1.0 - degree as f64) / k, -1.0 / k];
                    let next = level.get(i + 1).cloned().unwrap_or_else(|| vec![0.0]);
                    padd(&pmul(&rise, &level[i]), &pmul(&fall, &next))
                })
                .collect();
        }
        let k = |c: usize| {
            level
                .iter()
                .zip(p)
                .fold(vec![0.0], |acc, (n, pt)| padd(&acc, &pscale(n, pt[c])))
        };
        let (x, y) = (trimmed(&k(0)).to_vec(), trimmed(&k(1)).to_vec());
        // The span's Bézier points, whose hull is tighter than the B-spline's.
        let (bx, by) = (bernstein(&x, degree), bernstein(&y, degree));
        let hull: Vec<[f64; 2]> = bx.iter().zip(&by).map(|(&a, &b)| [a, b]).collect();
        let mut piece = Piece::new(&x, &y, &[1.0], &hull);
        piece.steps = 6;
        piece
    }

    /// A Gⁿ section: `apex + α L_a + β L_b` with `α = A(1 − w)(1 − t) d₂ / D` and
    /// `β = B t (1 − w) d₁ / D`, `A = (1 − t)ᵐ`, `B = tᵐ`, `m = n + 1`, `d₁ = 1 − w + wt`,
    /// `d₂ = 1 − wt` and `D = (A + B) d₁ d₂`: the profile's weights over one denominator. The
    /// weights are positive and sum to at most 1 for `w` < 1, so the section lies in the triangle.
    fn gn(a: [f64; 2], apex: [f64; 2], b: [f64; 2], order: u32, w: f64) -> Piece {
        let m = order + 1;
        let big_a = falling(m);
        let mut big_b = vec![0.0; m as usize + 1];
        big_b[m as usize] = 1.0;
        let (d1, d2) = ([1.0 - w, w], [1.0, -w]);
        let den = pmul(&pmul(&padd(&big_a, &big_b), &d1), &d2);
        let wa = pmul(&pmul(&big_a, &[1.0 - w, w - 1.0]), &d2);
        let wb = pmul(&pmul(&big_b, &[0.0, 1.0 - w]), &d1);
        let k = |i: usize| {
            padd(
                &pscale(&den, apex[i]),
                &padd(&pscale(&wa, a[i] - apex[i]), &pscale(&wb, b[i] - apex[i])),
            )
        };
        Piece::new(&k(0), &k(1), &den, &[a, apex, b])
    }

    /// The point and its first and second derivatives at `t`.
    pub fn eval(&self, t: f64) -> [[f64; 2]; 3] {
        let [w, w1, w2] = horner(&self.w, t);
        let one = |c: &[f64]| {
            let [n, n1, n2] = horner(c, t);
            let p = n / w;
            let d = (n1 - p * w1) / w;
            let dd = (n2 - 2.0 * d * w1 - p * w2) / w;
            [p, d, dd]
        };
        let (x, y) = (one(&self.x), one(&self.y));
        [[x[0], y[0]], [x[1], y[1]], [x[2], y[2]]]
    }

    /// The square of the distance from `q` to the box of the control points.
    fn hull_gap(&self, q: [f64; 2]) -> f64 {
        let h = self.hull;
        let dx = (h[0] - q[0]).max(q[0] - h[2]).max(0.0);
        let dy = (h[1] - q[1]).max(q[1] - h[3]).max(0.0);
        dx * dx + dy * dy
    }

    /// The parameter of the point nearest `q`, and the square of its distance: the distance
    /// sampled at the ends of each of the piece's steps (sixteen, or six along a spline's span),
    /// and from the nearest sample the root of `(c − q)·c′` by Newton's method, kept in the
    /// bracket of the samples either side where it changes sign; at an end where it does not.
    fn foot(&self, q: [f64; 2]) -> (f64, f64) {
        let g = |t: f64| {
            let [c, d1, d2] = self.eval(t);
            let r = [c[0] - q[0], c[1] - q[1]];
            (
                r[0] * d1[0] + r[1] * d1[1],
                d1[0] * d1[0] + d1[1] * d1[1] + r[0] * d2[0] + r[1] * d2[1],
            )
        };
        let gap = |t: f64| {
            let w = horner(&self.w, t)[0];
            let x = horner(&self.x, t)[0] / w - q[0];
            let y = horner(&self.y, t)[0] / w - q[1];
            x * x + y * y
        };
        let n = self.steps;
        let at = |i: usize| i as f64 / n as f64;
        let (mut near, mut best) = (0, f64::INFINITY);
        for i in 0..=n {
            let d = gap(at(i));
            if d < best {
                (near, best) = (i, d);
            }
        }
        let (mut lo, mut up) = (at(near.saturating_sub(1)), at((near + 1).min(n)));
        let (glo, gup) = (g(lo).0, g(up).0);
        if glo >= 0.0 || gup <= 0.0 {
            // The distance falls on to an end of the piece.
            return (at(near), best);
        }
        let mut t = at(near);
        for _ in 0..100 {
            let (v, dv) = g(t);
            if v < 0.0 {
                lo = t;
            } else {
                up = t;
            }
            let newton = t - v / dv;
            let step = if dv > 0.0 && newton > lo && newton < up {
                newton
            } else {
                0.5 * (lo + up)
            };
            let done = (step - t).abs() <= 4.0 * f64::EPSILON || up - lo <= 1e-15;
            t = step;
            if done {
                break;
            }
        }
        let d = gap(t);
        if d < best { (t, d) } else { (at(near), best) }
    }
}

/// A closed loop of pieces, counter-clockwise round the region it bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pieces: [Piece; PIECES],
    count: usize,
}

/// The nearest point of a loop: the signed distance (negative inside), the point, and the outward
/// unit normal of the loop there.
#[derive(Clone, Copy, Debug)]
pub struct Foot {
    pub dist: f64,
    pub normal: [f64; 2],
    /// The piece the nearest point lies on, and its parameter there.
    pub at: (usize, f64),
    /// The curvature there, positive where the loop bends toward its inside.
    #[cfg_attr(not(test), allow(dead_code))]
    pub curvature: f64,
}

impl Loop {
    /// The outer loop of `profile`, its pieces exactly. Splines must be cubic on uniform knots.
    pub fn of(profile: &Profile) -> Loop {
        let mut out = Vec::new();
        for seg in &profile.loops[0] {
            match seg {
                Seg::Line { a, b } => out.push(Piece::line(*a, *b)),
                Seg::Arc {
                    center,
                    radius,
                    start,
                    sweep,
                } => {
                    let k = (sweep.abs() / (0.5 * std::f64::consts::PI) - 1e-9)
                        .ceil()
                        .max(1.0);
                    let step = sweep / k;
                    let at = |phi: f64, r: f64| {
                        let (s, c) = phi.psin_cos();
                        [center[0] + r * c, center[1] + r * s]
                    };
                    let w = (0.5 * step).pcos();
                    for i in 0..k as usize {
                        let phi = start + step * i as f64;
                        out.push(Piece::conic(
                            at(phi, *radius),
                            at(phi + 0.5 * step, radius / w),
                            at(phi + step, *radius),
                            w,
                        ));
                    }
                }
                Seg::Conic { a, apex, b, w } => out.push(Piece::conic(*a, *apex, *b, *w)),
                Seg::Gn {
                    a,
                    apex,
                    b,
                    order,
                    w,
                } => out.push(Piece::gn(*a, *apex, *b, *order, *w)),
                Seg::Spline(sp) => {
                    assert!(sp.degree < COEFFS, "a spline of degree {}", sp.degree);
                    let step = sp.knots[1] - sp.knots[0];
                    assert!(
                        sp.knots
                            .windows(2)
                            .all(|k| (k[1] - k[0] - step).abs() <= 1e-12 * step),
                        "a spline on uniform knots"
                    );
                    for i in 0..sp.ctrl.len() - sp.degree {
                        out.push(Piece::span(&sp.ctrl[i..=i + sp.degree]));
                    }
                }
                _ => panic!("a segment the loop does not take"),
            }
        }
        assert!(out.len() <= PIECES, "a loop of {} pieces", out.len());
        let mut pieces = [out[0]; PIECES];
        pieces[..out.len()].copy_from_slice(&out);
        Loop {
            pieces,
            count: out.len(),
        }
    }

    fn pieces(&self) -> &[Piece] {
        &self.pieces[..self.count]
    }

    /// The piece `i`'s point, first and second derivatives at `t`.
    pub fn eval(&self, i: usize, t: f64) -> [[f64; 2]; 3] {
        self.pieces[i].eval(t)
    }

    pub fn len(&self) -> usize {
        self.count
    }

    /// The nearest point to `q`, over the pieces whose hull is not farther than the best so far.
    pub fn foot(&self, q: [f64; 2]) -> Foot {
        let mut order: Vec<(f64, usize)> = self
            .pieces()
            .iter()
            .enumerate()
            .map(|(i, p)| (p.hull_gap(q), i))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best = (f64::INFINITY, 0, 0.0);
        for (gap, i) in order {
            if gap > best.0 {
                break;
            }
            let (t, d) = self.pieces[i].foot(q);
            if d < best.0 {
                best = (d, i, t);
            }
        }
        let [c, d1, d2] = self.pieces[best.1].eval(best.2);
        let speed = d1[0].hypot(d1[1]);
        let normal = normal(d1);
        let r = [q[0] - c[0], q[1] - c[1]];
        let out = r[0] * normal[0] + r[1] * normal[1];
        let dist = best.0.sqrt();
        Foot {
            dist: if out >= 0.0 { dist } else { -dist },
            normal,
            at: (best.1, best.2),
            curvature: (d1[0] * d2[1] - d1[1] * d2[0]) / speed.powi(3),
        }
    }

    /// For a ray from a point on the loop (to 10⁻⁹), the piece and parameter of that point: its
    /// crossing there is the start, divided out of the piece's polynomial, so that a ray nearly
    /// along the loop still finds its other crossing close by.
    pub fn start_on(&self, q: [f64; 2]) -> Option<(usize, f64)> {
        // Most rays start well off the loop: a point outside every piece's box is not on it.
        if self.pieces().iter().all(|p| p.hull_gap(q) > 1e-16) {
            return None;
        }
        let f = self.foot(q);
        (f.dist.abs() < 1e-9).then_some(f.at)
    }

    /// Where the line `q + s d` crosses the loop, for `s` in (0, `far`], with the loop's outward
    /// unit normal there and the piece it crosses.
    pub fn line(&self, q: [f64; 2], d: [f64; 2], far: f64, start: On) -> Vec<Hit> {
        let e = [q[0] + far * d[0], q[1] + far * d[1]];
        let lo = [q[0].min(e[0]), q[1].min(e[1])];
        let hi = [q[0].max(e[0]), q[1].max(e[1])];
        let dd = d[0] * d[0] + d[1] * d[1];
        let mut out = Vec::new();
        for (i, p) in self.pieces().iter().enumerate() {
            let h = p.hull;
            if h[0] > hi[0] || h[2] < lo[0] || h[1] > hi[1] || h[3] < lo[1] {
                continue;
            }
            let mut f = [0.0; COEFFS];
            for (k, f) in f.iter_mut().enumerate() {
                *f = d[0] * (p.y[k] - q[1] * p.w[k]) - d[1] * (p.x[k] - q[0] * p.w[k]);
            }
            for mut t in poly_roots(deflated(&mut f, start, i), -END, 1.0 + END) {
                // The power form's root polished by Newton's method on the crossing itself,
                // cross(d, c(t) − q) = 0, from the exact point and derivative.
                for _ in 0..2 {
                    let [c, d1, _] = p.eval(t);
                    let f = d[0] * (c[1] - q[1]) - d[1] * (c[0] - q[0]);
                    let df = d[0] * d1[1] - d[1] * d1[0];
                    if df == 0.0 || (f / df).abs() > 1e-6 {
                        break;
                    }
                    t -= f / df;
                }
                let [c, d1, _] = p.eval(t);
                let s = ((c[0] - q[0]) * d[0] + (c[1] - q[1]) * d[1]) / dd;
                out.push((s, normal(d1), i));
            }
        }
        settled(out, far)
    }

    /// Where the ray `p + s u` crosses the surface the loop sweeps turning about the line through
    /// the origin along unit `z`, the loop drawn with x the distance from the line and y the
    /// height along it, for `s` in (0, `far`]. With `ρ(s)² = a s² + b s + c` and the height
    /// `p_z + u_z s`, a crossing is where `x(t)² = ρ(s)²` at `s = (y(t) − p_z)/u_z`: times
    /// `u_z² W²`, a polynomial in t. A ray almost square to the line is found from where the
    /// loop's height is the ray's; each root is then polished by Newton's method on both
    /// equations in `(s, t)`.
    pub fn turned(&self, p: Vec3, u: Vec3, z: Vec3, far: f64, start: On) -> Vec<Hit> {
        let dot = |a: Vec3, b: Vec3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (pz, uz) = (dot(p, z), dot(u, z));
        let pp = [0, 1, 2].map(|i| p[i] - pz * z[i]);
        let up = [0, 1, 2].map(|i| u[i] - uz * z[i]);
        let (a, b, c) = (dot(up, up), 2.0 * dot(pp, up), dot(pp, pp));
        let rho2 = |s: f64| (a * s * s + b * s + c).max(0.0);
        let mut r2 = vec![rho2(0.0), rho2(far)];
        if a > 0.0 && (0.0..far).contains(&(-b / (2.0 * a))) {
            r2.push(rho2(-b / (2.0 * a)));
        }
        let (r0, r1) = (
            r2.iter().copied().fold(f64::INFINITY, f64::min).sqrt(),
            r2.iter().copied().fold(0.0, f64::max).sqrt(),
        );
        let (h0, h1) = (pz.min(pz + far * uz), pz.max(pz + far * uz));
        let size = dot(u, u).sqrt();
        let mut out = Vec::new();
        for (i, piece) in self.pieces().iter().enumerate() {
            let h = piece.hull;
            if h[0] > r1 || h[2] < r0 || h[1] > h1 || h[3] < h0 {
                continue;
            }
            let mut hp = [0.0; COEFFS];
            for (k, h) in hp.iter_mut().enumerate() {
                *h = piece.y[k] - pz * piece.w[k];
            }
            let mut starts: Vec<(f64, f64)> = Vec::new();
            // How far the polish may move a root: from the roots of G, rounding; from the
            // heights, as far as the ray's rise over the crossing moves it.
            let flat = uz.abs() < 1e-6 * size;
            let reach = if flat { 1e-4 } else { 1e-6 };
            if !flat {
                // ρ(s)² = x² and h(s) = y with s = (y − p_z)/u_z: u_z² X² = (c u_z² W² +
                // b u_z W (Y − p_z W) + a (Y − p_z W)²), H = Y − p_z W.
                let [xx, ww, yy, wy] = &piece.sq;
                let mut g = [0.0; SQ];
                for (k, g) in g.iter_mut().enumerate() {
                    let wh = wy[k] - pz * ww[k];
                    let hh = yy[k] - 2.0 * pz * wy[k] + pz * pz * ww[k];
                    *g = uz * uz * xx[k] - (c * uz * uz * ww[k] + b * uz * wh + a * hh);
                }
                for t in poly_roots(deflated(&mut g, start, i), -END, 1.0 + END) {
                    let y = piece.eval(t)[0][1];
                    starts.push(((y - pz) / uz, t));
                }
            } else {
                for t in poly_roots(trimmed(&hp), -END, 1.0 + END) {
                    let x = piece.eval(t)[0][0];
                    // a s² + b s + c − x² = 0.
                    let (qa, qb, qc) = (a, b, c - x * x);
                    let disc = qb * qb - 4.0 * qa * qc;
                    if disc < 0.0 || qa == 0.0 {
                        continue;
                    }
                    let q = -0.5 * (qb + disc.sqrt().copysign(qb));
                    starts.push((q / qa, t));
                    if q != 0.0 {
                        starts.push((qc / q, t));
                    }
                }
            }
            for (mut s, mut t) in starts {
                for _ in 0..4 {
                    let [cv, d1, _] = piece.eval(t);
                    let f1 = cv[1] - pz - uz * s;
                    let f2 = cv[0] * cv[0] - (a * s * s + b * s + c);
                    // [[−u_z, y′], [−(2as + b), 2xx′]] (ds, dt) = −(f1, f2).
                    let (j11, j12, j21, j22) =
                        (-uz, d1[1], -(2.0 * a * s + b), 2.0 * cv[0] * d1[0]);
                    let det = j11 * j22 - j12 * j21;
                    if det.abs() <= 1e-12 * (j11.abs() + j12.abs()) * (j21.abs() + j22.abs()) {
                        break;
                    }
                    let ds = (-f1 * j22 + f2 * j12) / det;
                    let dt = (-f2 * j11 + f1 * j21) / det;
                    // A polish, not a search: a long step heads for another root nearby.
                    if dt.abs() > reach {
                        break;
                    }
                    s += ds;
                    t += dt;
                    // Newton's error is about the square of its step: done.
                    if dt.abs() < 1e-9 {
                        break;
                    }
                }
                out.push((s, normal(piece.eval(t)[1]), i));
            }
        }
        settled(out, far)
    }
}

/// How far past its ends a piece's roots are sought: a crossing where two pieces meet is found
/// on both, and is then one.
const END: f64 = 1e-9;

/// The piece and parameter a ray starts on, if it starts on the loop: that root is dropped.
pub type On = Option<(usize, f64)>;

/// A crossing: where along the ray, the loop's outward unit normal there, and the piece it is on.
type Hit = (f64, [f64; 2], usize);

/// The crossings in (0, `far`], in order, those found twice where two pieces meet taken once.
fn settled(mut s: Vec<Hit>, far: f64) -> Vec<Hit> {
    s.retain(|x| x.0 > 0.0 && x.0 <= far);
    s.sort_by(|a, b| a.0.total_cmp(&b.0));
    s.dedup_by(|b, a| b.0 - a.0 <= 1e-9 * far);
    s
}

/// The outward unit normal of a counter-clockwise loop running along `d`.
fn normal(d: [f64; 2]) -> [f64; 2] {
    let speed = d[0].hypot(d[1]);
    [d[1] / speed, -d[0] / speed]
}

/// The coefficients in the Bernstein basis of degree `d` over [0, 1] of the polynomial `a`
/// (power form, at most `d + 1` coefficients): `b_i = Σ_{j ≤ i} C(i, j) / C(d, j) a_j`, along the
/// rows of Pascal's triangle.
fn bernstein(a: &[f64], d: usize) -> Vec<f64> {
    let row = |n: usize| {
        let mut r = vec![0.0; n + 1];
        r[0] = 1.0;
        for m in 1..=n {
            for k in (1..=m).rev() {
                r[k] += r[k - 1];
            }
        }
        r
    };
    let last = row(d);
    (0..=d)
        .map(|i| {
            let r = row(i);
            (0..=i)
                .map(|j| r[j] / last[j] * a.get(j).copied().unwrap_or(0.0))
                .sum()
        })
        .collect()
}

/// The real roots in (`lo`, `hi`] of the polynomial with coefficients `c`, lowest first, in order:
/// in the Bernstein basis over the interval, where the coefficients change sign no more often than
/// the polynomial has roots there, and as often but for an even number (Descartes's rule of signs
/// in that basis); halved by de Casteljau's algorithm until each piece changes sign once, and
/// that piece's root then found by Brent's method (J. M. Lane and R. F. Riesenfeld, "Bounds on a
/// polynomial", BIT 21, 1981, pp. 112–117). A piece that never comes to one change within 2⁻⁴⁰ of
/// the interval holds a double root, a graze: two crossings at one point, taken as none.
fn poly_roots(c: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    const N: usize = 16;
    let d = c.len() - 1;
    assert!(d < N, "a polynomial of degree {d}");
    let mut out = Vec::new();
    if d == 0 {
        return out;
    }
    // p(lo + (hi − lo)τ) in powers of τ: a Taylor shift, then a scale.
    let mut a = [0.0; N];
    a[..=d].copy_from_slice(c);
    for i in 0..d {
        for j in (i..d).rev() {
            a[j] += lo * a[j + 1];
        }
    }
    let mut scale = 1.0;
    for k in a[..=d].iter_mut() {
        *k *= scale;
        scale *= hi - lo;
    }
    // To Bernstein: b_i = Σ_{j ≤ i} C(i, j) / C(d, j) a_j, along the rows of Pascal's triangle.
    let row = |n: usize| {
        let mut r = [0.0; N];
        r[0] = 1.0;
        for m in 1..=n {
            for k in (1..=m).rev() {
                r[k] += r[k - 1];
            }
        }
        r
    };
    let last = row(d);
    let mut b = [0.0; N];
    let mut r = [0.0; N];
    r[0] = 1.0;
    for (i, bi) in b.iter_mut().enumerate().take(d + 1) {
        if i > 0 {
            for k in (1..=i).rev() {
                r[k] += r[k - 1];
            }
        }
        *bi = (0..=i).map(|j| r[j] / last[j] * a[j]).sum();
    }
    // A polynomial that vanishes everywhere, as along a ray that lies in the face, has no
    // crossings to count.
    if b[..=d].iter().all(|&k| k == 0.0) {
        return out;
    }
    let mut stack = vec![(b, 0.0f64, 1.0f64, 0u32)];
    while let Some((b, t0, t1, depth)) = stack.pop() {
        let changes = b[..=d]
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0) || w[1] == 0.0)
            .count();
        if changes == 0 {
            continue;
        }
        let (x0, x1) = (lo + (hi - lo) * t0, lo + (hi - lo) * t1);
        if changes == 1 && (b[0] < 0.0) != (b[d] < 0.0) {
            // Near enough for the polish that follows, which takes it to rounding.
            let value = |t: f64| c.iter().rev().fold(0.0, |p, &k| p * t + k);
            if let Some(t) = crate::swept::brent(value, x0, x1, 1e-15) {
                out.push(t);
            }
            continue;
        }
        if depth >= 40 {
            continue;
        }
        // de Casteljau at the middle.
        let (mut left, mut right) = ([0.0; N], [0.0; N]);
        let mut w = b;
        for k in 0..=d {
            left[k] = w[0];
            right[d - k] = w[d - k];
            for i in 0..d - k {
                w[i] = 0.5 * (w[i] + w[i + 1]);
            }
        }
        let mid = 0.5 * (t0 + t1);
        // Right first, so the left comes off the stack first.
        stack.push((right, mid, t1, depth + 1));
        stack.push((left, t0, mid, depth + 1));
    }
    out.retain(|&t| t > lo);
    out
}

/// The polynomial `c` of piece `i`, its zero coefficients at the top dropped, with the root at
/// the ray's start divided out where the ray starts on that piece (synthetic division by
/// `t − t₀`, its remainder, rounding, dropped), in place.
fn deflated(c: &mut [f64], start: On, i: usize) -> &[f64] {
    let n = trimmed(c).len();
    match start {
        Some((piece, t0)) if piece == i && n >= 2 => {
            let mut carry = 0.0;
            let mut top = c[n - 1];
            for k in (1..n).rev() {
                let below = c[k - 1];
                carry = top + t0 * carry;
                c[k - 1] = carry;
                top = below;
            }
            trimmed(&c[..n - 1])
        }
        _ => &c[..n],
    }
}

/// The coefficients without the zero ones at the top.
fn trimmed(c: &[f64]) -> &[f64] {
    let n = c.iter().rposition(|&k| k != 0.0).map_or(1, |i| i + 1);
    &c[..n]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Spline;

    fn segs() -> Vec<Seg> {
        let ctrl: Vec<[f64; 2]> = (0..11)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / 8.0;
                let r = 10.0 + (i % 3) as f64;
                [r * t.pcos(), r * t.psin()]
            })
            .collect();
        vec![
            Seg::Line {
                a: [0.0, 0.0],
                b: [3.0, 1.0],
            },
            Seg::Arc {
                center: [1.0, 2.0],
                radius: 3.0,
                start: 0.3,
                sweep: 4.0,
            },
            Seg::Conic {
                a: [0.0, 0.0],
                apex: [2.0, 5.0],
                b: [6.0, 1.0],
                w: 0.6,
            },
            Seg::Conic {
                a: [0.0, 0.0],
                apex: [2.0, 5.0],
                b: [6.0, 1.0],
                w: 1.7,
            },
            Seg::Gn {
                a: [0.0, 0.0],
                apex: [2.0, 5.0],
                b: [6.0, 1.0],
                order: 2,
                w: 0.3,
            },
            Seg::Gn {
                a: [0.0, 0.0],
                apex: [2.0, 5.0],
                b: [6.0, 1.0],
                order: 3,
                w: -0.4,
            },
            Seg::Spline(Spline::new(
                3,
                (0..15).map(|k| k as f64).collect(),
                ctrl.clone(),
            )),
            Seg::Spline(Spline::new(
                5,
                (0..19).map(|k| 0.5 * k as f64).collect(),
                [&ctrl[..8], &ctrl[..5]].concat(),
            )),
        ]
    }

    /// Each piece traces its segment: every point of the profile's own evaluation lies on the
    /// loop, and a segment of one piece is traced at the same parameters.
    #[test]
    fn the_pieces_trace_their_segments() {
        for seg in segs() {
            let lp = Loop::of(&Profile {
                loops: vec![vec![seg.clone()]],
            });
            let n = lp.len();
            for k in 0..=40 {
                let s = k as f64 / 40.0;
                let want = seg.eval(s).0;
                // A point on the segment is on its loop.
                let f = lp.foot(want);
                assert!(f.dist.abs() < 1e-12, "{seg:?} at {s}: {}", f.dist);
                if n == 1 {
                    let got = lp.eval(0, s)[0];
                    assert!(
                        (got[0] - want[0]).hypot(got[1] - want[1]) < 1e-12,
                        "{seg:?} at {s}"
                    );
                }
            }
        }
    }

    /// The derivatives against central differences of the points.
    #[test]
    fn the_derivatives_meet_differences() {
        for seg in segs() {
            let lp = Loop::of(&Profile {
                loops: vec![vec![seg]],
            });
            for i in 0..lp.len() {
                for t in [0.1, 0.45, 0.9] {
                    let h = 1e-5;
                    let [_, d1, d2] = lp.eval(i, t);
                    let (m, p) = (lp.eval(i, t - h), lp.eval(i, t + h));
                    for k in 0..2 {
                        let fd = (p[0][k] - m[0][k]) / (2.0 * h);
                        assert!((fd - d1[k]).abs() < 1e-6 * (1.0 + d1[k].abs()));
                        let fd2 = (p[1][k] - m[1][k]) / (2.0 * h);
                        assert!((fd2 - d2[k]).abs() < 1e-5 * (1.0 + d2[k].abs()));
                    }
                }
            }
        }
    }

    /// A circle of radius 5 by four arcs: distances, crossings of a line, and of a ray against
    /// the torus the circle turns about an axis 12 away (closed forms).
    #[test]
    fn a_circle_meets_closed_forms() {
        let lp = Loop::of(&Profile {
            loops: vec![vec![Seg::Arc {
                center: [12.0, 0.0],
                radius: 5.0,
                start: 0.0,
                sweep: std::f64::consts::TAU,
            }]],
        });
        for q in [[12.0, 1.0], [20.0, 3.0], [9.0, -2.5], [12.0, 7.0]] {
            let f = lp.foot(q);
            let want = (q[0] - 12.0).hypot(q[1]) - 5.0;
            assert!((f.dist - want).abs() < 1e-13, "{q:?}: {} {want}", f.dist);
            assert!((f.curvature - 0.2).abs() < 1e-12);
        }
        // The line y = 3 from x = 0 crosses at 12 ± 4.
        let s: Vec<f64> = lp
            .line([0.0, 3.0], [1.0, 0.0], 30.0, lp.start_on([0.0, 3.0]))
            .iter()
            .map(|h| h.0)
            .collect();
        assert_eq!(s.len(), 2);
        assert!(
            (s[0] - 8.0).abs() < 1e-12 && (s[1] - 16.0).abs() < 1e-12,
            "{s:?}"
        );
        // A ray down the z axis 12 from it, through the ring's tube: crosses at z = ±5 from 6 up.
        let z = [0.0, 0.0, 1.0];
        let s: Vec<f64> = lp
            .turned([12.0, 0.0, 6.0], [0.0, 0.0, -1.0], z, 20.0, None)
            .iter()
            .map(|h| h.0)
            .collect();
        assert_eq!(s.len(), 2, "{s:?}");
        assert!(
            (s[0] - 1.0).abs() < 1e-12 && (s[1] - 11.0).abs() < 1e-12,
            "{s:?}"
        );
        // A ray square to the axis in the ring's plane, and one slightly off it.
        let s: Vec<f64> = lp
            .turned([0.0, 30.0, 0.0], [0.0, -1.0, 0.0], z, 60.0, None)
            .iter()
            .map(|h| h.0)
            .collect();
        let want = [13.0, 23.0, 37.0, 47.0];
        assert_eq!(s.len(), 4, "{s:?}");
        for (g, w) in s.iter().zip(want) {
            assert!((g - w).abs() < 1e-11, "{s:?}");
        }
        let u = [0.0, -1.0, 1e-7];
        let n = (1.0f64 + 1e-14).sqrt();
        let s: Vec<f64> = lp
            .turned([0.0, 30.0, 0.0], u.map(|x| x / n), z, 60.0, None)
            .iter()
            .map(|h| h.0)
            .collect();
        assert_eq!(s.len(), 4, "{s:?}");
        for (g, w) in s.iter().zip(want) {
            assert!((g - w).abs() < 1e-9, "{s:?}");
        }
    }
}
