//! A ball rolled along a curve of centres that no constant section sweeps: the centre held at the
//! ball's radius from two analytic surfaces, its path found point by point by Newton's method, and
//! the region the ball leaves between itself and the edge worked section by section.
//!
//! In the plane square to the path at each centre, the region is the part of the wedge between the
//! directions to the two contacts that lies past the ball and short of the solid's boundary along
//! each ray from the centre: polar integrals give its area and first moment, and the tube formula
//! turns them into a volume (A. Gray, E. Abbena and S. Salamon, *Modern Differential Geometry of
//! Curves and Surfaces with Mathematica*, 3rd ed., 2006, ch. 7). The ball's own surface between
//! the contacts is a canal surface, whose area element is that of
//! [`crate::swept::round_area`]. Every integral is adaptive Gauss–Kronrod (G7–K15: R. Piessens
//! and others, *QUADPACK*, Springer, 1983), split where a ray passes from one face to another.
//!
//! The draws read tables of what this computes, and the tests compute them again: outside the
//! tests most of it is unused, and not every family uses every surface.
#![allow(dead_code)]

use crate::model::Vec3;
use crate::portable::Portable;

pub(super) fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(super) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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

type M3 = [[f64; 3]; 3];

fn mat_vec(m: &M3, v: Vec3) -> Vec3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

/// `x` solving `m·x = b`, by Cramer's rule; `None` where `m` is singular.
fn solve3(m: &M3, b: Vec3) -> Option<Vec3> {
    let det = dot(m[0], cross(m[1], m[2]));
    if det.abs() < 1e-300 {
        return None;
    }
    let cols = |k: usize| [m[0][k], m[1][k], m[2][k]];
    let (c0, c1, c2) = (cols(0), cols(1), cols(2));
    Some([
        dot(b, cross(c1, c2)) / det,
        dot(c0, cross(b, c2)) / det,
        dot(c0, cross(c1, b)) / det,
    ])
}

/// An analytic surface, by its signed distance: negative inside the solid it bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Surf {
    /// The plane through `o` with outward unit normal `n`.
    Plane { o: Vec3, n: Vec3 },
    /// The cylinder of radius `r` about the line through `o` along unit `a`; a radius of zero is
    /// the line itself, and the distance from it.
    Cyl { o: Vec3, a: Vec3, r: f64 },
    /// The sphere of radius `r` about `o`.
    Ball { o: Vec3, r: f64 },
    /// The ring whose tube of radius `r` runs round the circle of radius `big` about the line
    /// through `o` along unit `a`, in the plane through `o` square to it.
    Ring { o: Vec3, a: Vec3, big: f64, r: f64 },
}

impl Surf {
    fn off(&self, p: Vec3) -> Vec3 {
        match *self {
            Surf::Plane { .. } => [0.0; 3],
            Surf::Cyl { o, a, .. } => {
                let q = sub(p, o);
                sub(q, mul(a, dot(q, a)))
            }
            Surf::Ball { o, .. } => sub(p, o),
            Surf::Ring { o, a, big, .. } => {
                let q = sub(p, o);
                let h = dot(q, a);
                let radial = sub(q, mul(a, h));
                let rho = norm(radial);
                add(mul(radial, (rho - big) / rho), mul(a, h))
            }
        }
    }

    /// The signed distance from `p`.
    pub(super) fn f(&self, p: Vec3) -> f64 {
        match *self {
            Surf::Plane { o, n } => dot(sub(p, o), n),
            Surf::Cyl { r, .. } | Surf::Ball { r, .. } | Surf::Ring { r, .. } => {
                norm(self.off(p)) - r
            }
        }
    }

    /// Its gradient, a unit vector.
    pub(super) fn grad(&self, p: Vec3) -> Vec3 {
        match *self {
            Surf::Plane { n, .. } => n,
            _ => unit(self.off(p)),
        }
    }

    /// Its Hessian.
    fn hess(&self, p: Vec3) -> M3 {
        match *self {
            Surf::Plane { .. } => [[0.0; 3]; 3],
            Surf::Ring { o, a, big, .. } => {
                // The distance d = √((ρ − R)² + h²) from the circle, in the frame of ρ's
                // direction e, the axis a and the turn about it.
                let q = sub(p, o);
                let h = dot(q, a);
                let radial = sub(q, mul(a, h));
                let rho = norm(radial);
                let e = mul(radial, 1.0 / rho);
                let u = rho - big;
                let d = (u * u + h * h).sqrt();
                let d3 = d * d * d;
                let mut m = [[0.0; 3]; 3];
                for (i, row) in m.iter_mut().enumerate() {
                    for (j, v) in row.iter_mut().enumerate() {
                        let id = if i == j { 1.0 } else { 0.0 };
                        let turn = id - e[i] * e[j] - a[i] * a[j];
                        *v = h * h / d3 * e[i] * e[j] + u * u / d3 * a[i] * a[j]
                            - u * h / d3 * (e[i] * a[j] + a[i] * e[j])
                            + u / (d * rho) * turn;
                    }
                }
                m
            }
            Surf::Cyl { a, .. } | Surf::Ball { o: a, .. } => {
                let q = self.off(p);
                let l = norm(q);
                let g = mul(q, 1.0 / l);
                let along = matches!(self, Surf::Cyl { .. });
                let mut h = [[0.0; 3]; 3];
                for (i, row) in h.iter_mut().enumerate() {
                    for (j, v) in row.iter_mut().enumerate() {
                        let id = if i == j { 1.0 } else { 0.0 };
                        let aa = if along { a[i] * a[j] } else { 0.0 };
                        *v = (id - aa - g[i] * g[j]) / l;
                    }
                }
                h
            }
        }
    }

    /// The parameters `λ` where the ray `o + λu` (unit `u`) crosses the surface, least first.
    pub(super) fn hits(&self, from: Vec3, u: Vec3) -> Vec<f64> {
        match *self {
            Surf::Plane { o, n } => {
                let d = dot(u, n);
                if d == 0.0 {
                    vec![]
                } else {
                    vec![dot(sub(o, from), n) / d]
                }
            }
            Surf::Cyl { o, a, r } => {
                let q = sub(from, o);
                let qp = sub(q, mul(a, dot(q, a)));
                let up = sub(u, mul(a, dot(u, a)));
                quadratic(dot(up, up), 2.0 * dot(qp, up), dot(qp, qp) - r * r)
            }
            Surf::Ball { o, r } => {
                let q = sub(from, o);
                quadratic(1.0, 2.0 * dot(q, u), dot(q, q) - r * r)
            }
            Surf::Ring { o, big, r, .. } => {
                // The quartic's roots by marching: the distance from the tube's surface bounds
                // the step, so no crossing is passed over, and each change of sign is halved
                // down. A ray that only grazes the tube is not seen.
                let far = norm(sub(from, o)) + big + r;
                let g = |l: f64| self.f(add(from, mul(u, l)));
                let mut out = Vec::new();
                let (mut l, mut v) = (0.0, g(0.0));
                while l < far {
                    let step = v.abs().max(1e-4);
                    let w = g(l + step);
                    if (w > 0.0) != (v > 0.0) {
                        let (mut lo, mut hi) = (l, l + step);
                        for _ in 0..100 {
                            let mid = 0.5 * (lo + hi);
                            if (g(mid) > 0.0) == (v > 0.0) {
                                lo = mid;
                            } else {
                                hi = mid;
                            }
                        }
                        out.push(0.5 * (lo + hi));
                    }
                    l += step;
                    v = w;
                }
                out
            }
        }
    }
}

/// The real roots of `a x² + b x + c`, least first, computed without cancellation.
pub(super) fn quadratic(a: f64, b: f64, c: f64) -> Vec<f64> {
    if a == 0.0 {
        return if b == 0.0 { vec![] } else { vec![-c / b] };
    }
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return vec![];
    }
    let q = -0.5 * (b + b.signum() * disc.sqrt());
    let (x1, x2) = if q == 0.0 { (0.0, 0.0) } else { (q / a, c / q) };
    if x1 <= x2 { vec![x1, x2] } else { vec![x2, x1] }
}

/// How a piece of path is parametrized: by `e·c`, or by the angle of `c` about the line through
/// `o` along unit `a`, from unit `x` (square to `a`) toward `a × x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Param {
    Along(Vec3),
    Turn { o: Vec3, a: Vec3, x: Vec3 },
}

impl Param {
    fn value(&self, c: Vec3) -> f64 {
        match *self {
            Param::Along(e) => dot(c, e),
            Param::Turn { o, a, x } => {
                let q = sub(c, o);
                dot(q, cross(a, x)).patan2(dot(q, x))
            }
        }
    }

    fn grad(&self, c: Vec3) -> Vec3 {
        match *self {
            Param::Along(e) => e,
            Param::Turn { o, a, x } => {
                let y = cross(a, x);
                let q = sub(c, o);
                let (px, py) = (dot(q, x), dot(q, y));
                mul(sub(mul(y, px), mul(x, py)), 1.0 / (px * px + py * py))
            }
        }
    }

    fn hess(&self, c: Vec3) -> M3 {
        match *self {
            Param::Along(_) => [[0.0; 3]; 3],
            Param::Turn { o, a, x } => {
                let y = cross(a, x);
                let q = sub(c, o);
                let (px, py) = (dot(q, x), dot(q, y));
                let s = px * px + py * py;
                let num = sub(mul(y, px), mul(x, py));
                let ds = add(mul(x, 2.0 * px), mul(y, 2.0 * py));
                let mut h = [[0.0; 3]; 3];
                for (i, row) in h.iter_mut().enumerate() {
                    for (j, v) in row.iter_mut().enumerate() {
                        *v = (y[i] * x[j] - x[i] * y[j]) / s - num[i] * ds[j] / (s * s);
                    }
                }
                h
            }
        }
    }
}

/// A piece of the path of centres: the points `sa` from surface `a` and `sb` from surface `b`
/// (each a signed distance: positive where the ball lies outside that surface's solid), for the
/// parameter from `t0` to `t1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Piece {
    pub a: Surf,
    pub sa: f64,
    pub b: Surf,
    pub sb: f64,
    pub param: Param,
    pub t0: f64,
    pub t1: f64,
}

/// A centre on a piece: the point, its first and second derivatives in the parameter, and the
/// unit directions from it to the ball's contacts with the piece's two surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Centre {
    pub c: Vec3,
    pub d1: Vec3,
    pub d2: Vec3,
    pub dc: Vec3,
    pub ddc: Vec3,
}

impl Piece {
    fn residual(&self, c: Vec3, t: f64) -> Vec3 {
        let mut dt = self.param.value(c) - t;
        if matches!(self.param, Param::Turn { .. }) {
            dt = (dt + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
        }
        [self.a.f(c) - self.sa, self.b.f(c) - self.sb, dt]
    }

    /// The centre at `t`, by Newton's method from `guess`.
    pub(super) fn centre(&self, t: f64, guess: Vec3) -> Option<Centre> {
        let mut c = guess;
        let scale = norm(guess).max(1.0);
        for k in 0..60 {
            let f = self.residual(c, t);
            let j = [self.a.grad(c), self.b.grad(c), self.param.grad(c)];
            let step = solve3(&j, f)?;
            c = sub(c, step);
            if norm(step) <= 1e-15 * scale || (k > 40 && norm(step) <= 1e-13 * scale) {
                break;
            }
        }
        let f = self.residual(c, t);
        if norm(f) > 1e-9 * scale {
            return None;
        }
        let (ga, gb) = (self.a.grad(c), self.b.grad(c));
        let tan = cross(ga, gb);
        let gl = self.param.grad(c);
        let den = dot(gl, tan);
        let dc = mul(tan, 1.0 / den);
        let (ha, hb, hl) = (self.a.hess(c), self.b.hess(c), self.param.hess(c));
        let dtan = add(cross(mat_vec(&ha, dc), gb), cross(ga, mat_vec(&hb, dc)));
        let dden = dot(mat_vec(&hl, dc), tan) + dot(gl, dtan);
        let ddc = sub(mul(dtan, 1.0 / den), mul(tan, dden / (den * den)));
        let side = |s: f64, g: Vec3| if s >= 0.0 { mul(g, -1.0) } else { g };
        Some(Centre {
            c,
            d1: side(self.sa, ga),
            d2: side(self.sb, gb),
            dc,
            ddc,
        })
    }
}

/// A path of centres: pieces end to end, each with samples of its centres found by continuation,
/// from which any centre on it is found again by Newton's method.
#[derive(Clone, Debug)]
pub(super) struct Path {
    pub pieces: Vec<Piece>,
    samples: Vec<Vec<Vec3>>,
}

/// How many samples a piece keeps for its Newton starts.
const SAMPLES: usize = 64;

impl Path {
    /// The path through `pieces`, its first centre found from `start`, each piece's from the end
    /// of the last.
    pub(super) fn new(pieces: Vec<Piece>, start: Vec3) -> Path {
        let mut samples = Vec::new();
        let mut guess = start;
        for p in &pieces {
            let mut row = Vec::new();
            for i in 0..=SAMPLES {
                let t = p.t0 + (p.t1 - p.t0) * i as f64 / SAMPLES as f64;
                let t = t.clamp(p.t0 + 1e-9 * (p.t1 - p.t0), p.t1 - 1e-9 * (p.t1 - p.t0));
                let c = p
                    .centre(t, guess)
                    .unwrap_or_else(|| panic!("no centre at {t} on {p:?} from {guess:?}"));
                guess = c.c;
                row.push(c.c);
            }
            samples.push(row);
        }
        Path { pieces, samples }
    }

    /// The centre at `t` on piece `k`.
    pub(super) fn at(&self, k: usize, t: f64) -> Centre {
        let p = &self.pieces[k];
        let u = ((t - p.t0) / (p.t1 - p.t0) * SAMPLES as f64).clamp(0.0, SAMPLES as f64);
        let i = (u.floor() as usize).min(SAMPLES - 1);
        let f = u - i as f64;
        let row = &self.samples[k];
        let guess = add(mul(row[i], 1.0 - f), mul(row[i + 1], f));
        let t = t.clamp(p.t0 + 1e-9 * (p.t1 - p.t0), p.t1 - 1e-9 * (p.t1 - p.t0));
        p.centre(t, guess)
            .unwrap_or_else(|| panic!("no centre at {t} on piece {k}"))
    }

    /// The centre at `t`, on the piece that holds it, or at the nearer end of the path.
    pub(super) fn locate(&self, t: f64) -> Centre {
        let first = &self.pieces[0];
        let last = &self.pieces[self.pieces.len() - 1];
        let (lo, hi) = (first.t0.min(last.t1), first.t0.max(last.t1));
        let t = t.clamp(lo, hi);
        let k = self
            .pieces
            .iter()
            .position(|p| t >= p.t0.min(p.t1) && t <= p.t0.max(p.t1))
            .unwrap_or(self.pieces.len() - 1);
        self.at(k, t)
    }

    /// The centre nearest `p`, found by Newton's method on `(p − c(t))·c′(t) = 0` from `t`.
    pub(super) fn foot(&self, p: Vec3, t: f64) -> (f64, Centre) {
        let mut t = t;
        let mut c = self.locate(t);
        for _ in 0..30 {
            let q = sub(p, c.c);
            let g = dot(q, c.dc);
            let dg = -dot(c.dc, c.dc) + dot(q, c.ddc);
            let step = g / dg;
            t -= step;
            c = self.locate(t);
            if step.abs() < 1e-14 * (1.0 + t.abs()) {
                break;
            }
        }
        (t, c)
    }

    /// The centre at `t` on whichever piece holds it, `t` taken a turn on or back where the
    /// pieces run round a closed loop.
    #[cfg(test)]
    pub(super) fn at_any(&self, t: f64) -> Centre {
        for shift in [0.0, std::f64::consts::TAU, -std::f64::consts::TAU] {
            let u = t + shift;
            if let Some(k) = self.pieces.iter().position(|p| u >= p.t0 && u <= p.t1) {
                return self.at(k, u);
            }
        }
        panic!("no piece holds {t}")
    }

    /// `Σ ∫ f(k, t) dt` over every piece.
    pub(super) fn over(&self, f: impl Fn(usize, f64) -> f64, tol: f64) -> f64 {
        self.over_cut(f, &[], tol)
    }

    /// As `over`, the integral along each piece cut at `knots`, where `f` may jump.
    pub(super) fn over_cut(&self, f: impl Fn(usize, f64) -> f64, knots: &[f64], tol: f64) -> f64 {
        let mut sum = 0.0;
        for (k, p) in self.pieces.iter().enumerate() {
            let mut at = vec![p.t0, p.t1];
            at.extend(knots.iter().filter(|&&t| (t - p.t0) * (t - p.t1) < 0.0));
            at.sort_by(f64::total_cmp);
            if p.t1 < p.t0 {
                at.reverse();
            }
            for w in fine(&at).windows(2) {
                sum += adaptive(&|t| f(k, t), w[0], w[1], tol);
            }
        }
        sum
    }

    /// The spine the suite's membership test sweeps: `per` samples a piece, each with the
    /// directions to its contacts, its tangent the path's direction scaled by the mean of the
    /// chords on either side, so that the cubic Hermite interpolant runs on across a change of
    /// parameter between pieces.
    /// The spine of a one-piece open path, `per` samples evenly in its parameter, each tangent
    /// the centre's own derivative per sample: the cubic then keeps to the path to the fourth
    /// power of the step, at its ends as well as between.
    pub(super) fn spine_in_t(&self, per: usize) -> crate::swept::Spine {
        assert_eq!(self.pieces.len(), 1);
        let p = self.pieces[0];
        let dt = (p.t1 - p.t0) / per as f64;
        let pts: Vec<Centre> = (0..=per)
            .map(|i| self.at(0, p.t0 + dt * i as f64))
            .collect();
        crate::swept::Spine {
            points: pts.iter().map(|c| c.c).collect(),
            tangents: pts.iter().map(|c| mul(c.dc, dt)).collect(),
            sides: pts.iter().map(|c| [c.d1, c.d2]).collect(),
            closed: false,
        }
    }

    pub(super) fn spine(&self, per: usize, closed: bool) -> crate::swept::Spine {
        let mut pts: Vec<Centre> = Vec::new();
        for (k, p) in self.pieces.iter().enumerate() {
            for i in 0..=per {
                if i == 0 && k > 0 {
                    continue;
                }
                let t = p.t0 + (p.t1 - p.t0) * i as f64 / per as f64;
                pts.push(self.at(k, t));
            }
        }
        if closed {
            pts.pop();
        }
        let n = pts.len();
        let chord = |i: usize, j: usize| norm(sub(pts[j].c, pts[i].c));
        let tangents = (0..n)
            .map(|i| {
                let (prev, next) = match (i, closed) {
                    (0, false) => (chord(0, 1), chord(0, 1)),
                    (_, false) if i == n - 1 => (chord(i - 1, i), chord(i - 1, i)),
                    _ => (chord((i + n - 1) % n, i), chord(i, (i + 1) % n)),
                };
                mul(unit(pts[i].dc), 0.5 * (prev + next))
            })
            .collect();
        crate::swept::Spine {
            points: pts.iter().map(|c| c.c).collect(),
            tangents,
            sides: pts.iter().map(|c| [c.d1, c.d2]).collect(),
            closed,
        }
    }
}

/// A smooth face made of analytic pieces meeting tangentially, or a face and the sharp edge the
/// ball rolls round between two faces: each part holds where its half-space, a point and a normal,
/// holds the centre, the first that does; the last part holds wherever none does.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Side {
    pub parts: Vec<(Surf, Option<(Vec3, Vec3)>)>,
}

impl Side {
    pub(super) fn one(s: Surf) -> Side {
        Side {
            parts: vec![(s, None)],
        }
    }

    /// The part that holds `c`.
    pub(super) fn pick(&self, c: Vec3) -> usize {
        self.parts
            .iter()
            .position(|(_, h)| h.is_none_or(|(o, n)| dot(sub(c, o), n) >= 0.0))
            .unwrap_or(self.parts.len() - 1)
    }

    /// The signed distance from the part that holds `p`.
    pub(super) fn f(&self, p: Vec3) -> f64 {
        self.parts[self.pick(p)].0.f(p)
    }

    /// How far `c` lies inside part `i`'s half-space, or out of part `j`'s.
    fn across(&self, i: usize, j: usize, c: Vec3) -> f64 {
        match (self.parts[i].1, self.parts[j].1) {
            (Some((o, n)), _) => dot(sub(c, o), n),
            (None, Some((o, n))) => -dot(sub(c, o), n),
            (None, None) => 0.0,
        }
    }
}

/// A run of the path along which the ball touches two sides, by one parameter.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Segment {
    pub a: Side,
    pub sa: f64,
    pub b: Side,
    pub sb: f64,
    pub param: Param,
    pub t0: f64,
    pub t1: f64,
}

impl Segment {
    fn piece(&self, ia: usize, ib: usize) -> Piece {
        Piece {
            a: self.a.parts[ia].0,
            sa: self.sa,
            b: self.b.parts[ib].0,
            sb: self.sb,
            param: self.param,
            t0: self.t0,
            t1: self.t1,
        }
    }

    /// The centre at `t` and the parts it touches, each part the one that holds the centre.
    fn settle(&self, t: f64, guess: Vec3, mut ia: usize, mut ib: usize) -> (Centre, usize, usize) {
        for _ in 0..6 {
            let c = self
                .piece(ia, ib)
                .centre(t, guess)
                .unwrap_or_else(|| panic!("no centre at {t} on {self:?}"));
            let (ja, jb) = (self.a.pick(c.c), self.b.pick(c.c));
            if (ja, jb) == (ia, ib) {
                return (c, ia, ib);
            }
            (ia, ib) = (ja, jb);
        }
        panic!("the parts at {t} do not settle on {self:?}");
    }
}

impl Path {
    /// The path through `segments` end to end, each cut into pieces where the parts the ball
    /// touches change: there both parts give one centre, the faces meeting tangentially, and the
    /// place is found by Brent's method on the half-space the centre crosses.
    pub(super) fn build(segments: &[Segment], start: Vec3) -> Path {
        let mut pieces = Vec::new();
        let mut guess = start;
        let (mut ia, mut ib) = (0, 0);
        for seg in segments {
            let n = 256;
            let mut marks = Vec::new();
            for i in 0..=n {
                let t = seg.t0 + (seg.t1 - seg.t0) * i as f64 / n as f64;
                let t = t.clamp(
                    seg.t0 + 1e-9 * (seg.t1 - seg.t0),
                    seg.t1 - 1e-9 * (seg.t1 - seg.t0),
                );
                let (c, a, b) = seg.settle(t, guess, ia, ib);
                guess = c.c;
                (ia, ib) = (a, b);
                marks.push((t, c.c, a, b));
            }
            let mut cuts = vec![(seg.t0, marks[0].2, marks[0].3)];
            for w in marks.windows(2) {
                let ((t0, c0, a0, b0), (t1, _, a1, b1)) = (w[0], w[1]);
                let mut found = Vec::new();
                if a0 != a1 {
                    let g = |t: f64| {
                        let c = seg.piece(a0, b0).centre(t, c0).expect("a centre").c;
                        seg.a.across(a0, a1, c)
                    };
                    found.push(crate::swept::brent(g, t0, t1, 1e-15).expect("a change"));
                }
                if b0 != b1 {
                    let g = |t: f64| {
                        let c = seg.piece(a0, b0).centre(t, c0).expect("a centre").c;
                        seg.b.across(b0, b1, c)
                    };
                    found.push(crate::swept::brent(g, t0, t1, 1e-15).expect("a change"));
                }
                found.sort_by(f64::total_cmp);
                for t in found {
                    cuts.push((t, 0, 0));
                }
            }
            cuts.push((seg.t1, 0, 0));
            for w in cuts.windows(2) {
                if w[1].0 - w[0].0 <= 1e-12 * (seg.t1 - seg.t0).abs() {
                    continue;
                }
                let mid = 0.5 * (w[0].0 + w[1].0);
                let k = marks
                    .iter()
                    .min_by(|p, q| (p.0 - mid).abs().total_cmp(&(q.0 - mid).abs()))
                    .unwrap();
                let (_, a, b) = seg.settle(mid, k.1, k.2, k.3);
                let mut p = seg.piece(a, b);
                p.t0 = w[0].0;
                p.t1 = w[1].0;
                pieces.push(p);
            }
        }
        Path::new(pieces, start)
    }
}

/// Where the ray `o + λu` leaves the region `inside` holds, past `min`: of the places it crosses
/// `surfs`, the first after which it is outside. The distance and the surface's index.
pub(super) fn first_exit(
    o: Vec3,
    u: Vec3,
    min: f64,
    surfs: &[Surf],
    inside: &dyn Fn(Vec3) -> bool,
) -> (f64, u32) {
    let mut hits: Vec<(f64, u32)> = surfs
        .iter()
        .enumerate()
        .flat_map(|(i, s)| s.hits(o, u).into_iter().map(move |l| (l, i as u32)))
        .filter(|&(l, _)| l >= min)
        .collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (k, &(l, id)) in hits.iter().enumerate() {
        let next = hits.get(k + 1).map_or(l + 1.0, |h| h.0);
        let probe = if next > l { 0.5 * (l + next) } else { l + 1e-9 };
        if !inside(add(o, mul(u, probe))) {
            return (l, id);
        }
    }
    (f64::INFINITY, u32::MAX)
}

/// The unit direction square to `d1` toward `d2`, and the angle between them.
pub(super) fn frame(d1: Vec3, d2: Vec3) -> (Vec3, f64) {
    let k = dot(d1, d2);
    let off = sub(d2, mul(d1, k));
    let l = norm(off);
    (mul(off, 1.0 / l), l.patan2(k))
}

/// The region a centre's ball leaves in the plane square to the path, between the directions to
/// its contacts: its area and its first moment about the centre. `cast(o, u)` gives the distance
/// along the unit ray `o + λu` to where it leaves the region, past the ball, and which face it
/// leaves through; the integral is split where that face changes.
pub(super) fn section(
    r: f64,
    c: &Centre,
    cast: &dyn Fn(Vec3, Vec3) -> (f64, u32),
    tol: f64,
) -> (f64, Vec3) {
    let (e2, th) = frame(c.d1, c.d2);
    let dir = |t: f64| {
        let (s, co) = t.psin_cos();
        add(mul(c.d1, co), mul(e2, s))
    };
    let cuts = breaks(&|t: f64| cast(c.c, dir(t)).1, 0.0, th);
    let f = |t: f64| {
        let u = dir(t);
        let len = cast(c.c, u).0.max(r);
        let a = (len * len - r * r) / 2.0;
        let m = (len * len * len - r * r * r) / 3.0;
        [a, m * u[0], m * u[1], m * u[2]]
    };
    let mut out = [0.0; 4];
    for w in cuts.windows(2) {
        let v = adaptive_n(&f, w[0], w[1], tol);
        for k in 0..4 {
            out[k] += v[k];
        }
    }
    (out[0], [out[1], out[2], out[3]])
}

/// What a ray from a centre keeps of the region: from `lo` to `hi` past the centre (nothing where
/// `hi` ≤ `lo`), a number that changes where either end passes to another face or bound, and how
/// fast each end moves as the bounds that can move are pushed out: `(lo, hi, kind, dlo, dhi)`.
pub(super) type Span = (f64, f64, u32, f64, f64);

/// The section square to the path where each ray keeps one span: its area and first moment about
/// the centre, and how fast both grow as the movable bounds are pushed out.
pub(super) fn section_span(
    c: &Centre,
    cast: &dyn Fn(Vec3, Vec3) -> Span,
    events: &dyn Fn(&Centre, Vec3) -> Vec<f64>,
    tol: f64,
) -> [f64; 8] {
    let (e2, th) = frame(c.d1, c.d2);
    let dir = |t: f64| {
        let (s, co) = t.psin_cos();
        add(mul(c.d1, co), mul(e2, s))
    };
    let mut cuts = breaks(&|t: f64| cast(c.c, dir(t)).2, 0.0, th);
    for e in events(c, e2) {
        let e = e.rem_euclid(std::f64::consts::TAU);
        if e > 0.0 && e < th {
            cuts.push(e);
        }
    }
    cuts.sort_by(f64::total_cmp);
    let f = |t: f64| {
        let u = dir(t);
        let (lo, hi, _, dlo, dhi) = cast(c.c, u);
        if hi <= lo {
            return [0.0; 8];
        }
        let a = (hi * hi - lo * lo) / 2.0;
        let m = (hi * hi * hi - lo * lo * lo) / 3.0;
        let da = hi * dhi - lo * dlo;
        let dm = hi * hi * dhi - lo * lo * dlo;
        [
            a,
            m * u[0],
            m * u[1],
            m * u[2],
            da,
            dm * u[0],
            dm * u[1],
            dm * u[2],
        ]
    };
    let mut out = [0.0; 8];
    for w in cuts.windows(2) {
        let v = adaptive_n(&f, w[0], w[1], tol);
        for (o, x) in out.iter_mut().zip(v) {
            *o += x;
        }
    }
    out
}

/// The volume the spans sweep along every piece of `path`, by the tube formula, and how fast it
/// grows as the movable bounds are pushed out: that rate is the area of the faces the bounds cut.
///
/// `events` gives angles in the section, from the first contact toward the second, where a
/// stretch may begin or end too briefly for a grid to see: they are cut there as well. `knots`
/// are the parameters along the path where the section may jump, as where a bound square to the
/// path passes its centre: the integral along the path is cut there.
pub(super) fn volume_span(
    path: &Path,
    cast: &dyn Fn(Vec3, Vec3) -> Span,
    events: &dyn Fn(&Centre, Vec3) -> Vec<f64>,
    knots: &[f64],
    tol: f64,
) -> [f64; 2] {
    let mut out = [0.0; 2];
    for k in 0..path.pieces.len() {
        let (t0, t1) = (path.pieces[k].t0, path.pieces[k].t1);
        let mut at = vec![t0, t1];
        at.extend(
            knots
                .iter()
                .filter(|&&t| (t - t0) * (t - t1) < 0.0)
                .copied(),
        );
        at.sort_by(f64::total_cmp);
        if t1 < t0 {
            at.reverse();
        }
        for w in fine(&at).windows(2) {
            let v = adaptive_n(
                &|t| {
                    let c = path.at(k, t);
                    let s = section_span(&c, cast, events, tol * 1e-2);
                    let speed = norm(c.dc);
                    let tube = |a: f64, m: [f64; 3]| a * speed - dot(m, c.ddc) / speed;
                    [
                        tube(s[0], [s[1], s[2], s[3]]),
                        tube(s[4], [s[5], s[6], s[7]]),
                    ]
                },
                w[0],
                w[1],
                tol,
            );
            out[0] += v[0];
            out[1] += v[1];
        }
    }
    out
}

/// The knots `at`, in order, with each stretch between them split evenly into pieces no longer
/// than a quarter: a feature narrower than the space between a long panel's nodes, as where a
/// bound begins to cut, is then seen by some node and refined.
fn fine(at: &[f64]) -> Vec<f64> {
    let mut out = vec![at[0]];
    for w in at.windows(2) {
        let n = ((w[1] - w[0]).abs() / 0.25).ceil().max(1.0);
        for i in 1..=n as usize {
            out.push(w[0] + (w[1] - w[0]) * i as f64 / n);
        }
    }
    out
}

/// What a ray from a centre keeps of a region that other solids cut into: stretches past the
/// centre, and a number that changes where any of their ends passes to another face or bound.
pub(super) type Spans = (Vec<[f64; 2]>, u32);

/// The volume the kept stretches sweep along every piece of `path`, by the tube formula.
pub(super) fn volume_sets(path: &Path, cast: &dyn Fn(Vec3, Vec3) -> Spans, tol: f64) -> f64 {
    let mut out = 0.0;
    for k in 0..path.pieces.len() {
        out += adaptive(
            &|t| {
                let c = path.at(k, t);
                let (e2, th) = frame(c.d1, c.d2);
                let dir = |a: f64| {
                    let (s, co) = a.psin_cos();
                    add(mul(c.d1, co), mul(e2, s))
                };
                let cuts = breaks(&|a: f64| cast(c.c, dir(a)).1, 0.0, th);
                let f = |a: f64| {
                    let u = dir(a);
                    let (spans, _) = cast(c.c, u);
                    let (mut area, mut m) = (0.0, 0.0);
                    for [lo, hi] in spans {
                        if hi > lo {
                            area += (hi * hi - lo * lo) / 2.0;
                            m += (hi * hi * hi - lo * lo * lo) / 3.0;
                        }
                    }
                    [area, m * u[0], m * u[1], m * u[2]]
                };
                let mut s = [0.0; 4];
                for w in cuts.windows(2) {
                    let v = adaptive_n(&f, w[0], w[1], tol * 1e-2);
                    for (o, x) in s.iter_mut().zip(v) {
                        *o += x;
                    }
                }
                let speed = norm(c.dc);
                s[0] * speed - dot([s[1], s[2], s[3]], c.ddc) / speed
            },
            path.pieces[k].t0,
            path.pieces[k].t1,
            tol,
        );
    }
    out
}

/// `[lo, hi]` less each of `cuts`, as stretches.
pub(super) fn less(lo: f64, hi: f64, cuts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = vec![[lo, hi]];
    for &[a, b] in cuts {
        if b <= a {
            continue;
        }
        out = out
            .into_iter()
            .flat_map(|[x, y]| {
                let mut v = Vec::new();
                if a > x {
                    v.push([x, a.min(y)]);
                }
                if b < y {
                    v.push([b.max(x), y]);
                }
                v.into_iter().filter(|w| w[1] > w[0])
            })
            .collect();
    }
    out
}

/// The area of the ball's surface between its contacts along `path`, kept only where `keep`
/// holds: each arc's kept stretches found by halving, then the element integrated over them in
/// closed form.
pub(super) fn round_area_kept(
    path: &Path,
    r: f64,
    keep: &dyn Fn(Vec3) -> bool,
    events: &dyn Fn(&Centre, Vec3) -> Vec<f64>,
    knots: &[f64],
    tol: f64,
) -> f64 {
    path.over_cut(
        |k, t| {
            let c = path.at(k, t);
            let (e2, th) = frame(c.d1, c.d2);
            let at = |a: f64| {
                let (s, co) = a.psin_cos();
                add(c.c, mul(add(mul(c.d1, co), mul(e2, s)), r))
            };
            let mut cuts = breaks(&|a: f64| u32::from(keep(at(a))), 0.0, th);
            for e in events(&c, e2) {
                let e = e.rem_euclid(std::f64::consts::TAU);
                if e > 0.0 && e < th {
                    cuts.push(e);
                }
            }
            cuts.sort_by(f64::total_cmp);
            let speed = norm(c.dc);
            // ∫ r(|c′| − r u(a)·c″/|c′|) da, with ∫ u = sin a d1 − cos a e2.
            let prim = |a: f64| {
                let (s, co) = a.psin_cos();
                let w = sub(mul(c.d1, s), mul(e2, co));
                r * (a * speed - r * dot(w, c.ddc) / speed)
            };
            cuts.windows(2)
                .filter(|w| keep(at(0.5 * (w[0] + w[1]))))
                .map(|w| prim(w[1]) - prim(w[0]))
                .sum()
        },
        knots,
        tol,
    )
}

/// The integral of `weight` over the part of a plane, or of a surface unrolled flat, that
/// `inside` holds, over the rectangle `[s0, s1] × [t0, t1]` of the coordinates `at` maps to
/// points: for each `t`, the stretches of `s` that it holds, found by halving, each integrated,
/// then the result integrated over `t`.
pub(super) fn held_integral(
    at: &dyn Fn(f64, f64) -> Vec3,
    inside: &dyn Fn(Vec3) -> bool,
    weight: &dyn Fn(Vec3) -> f64,
    s: [f64; 2],
    t: [f64; 2],
    tol: f64,
) -> f64 {
    let run = |v: f64| {
        let held = |u: f64| inside(at(u, v));
        let cuts = breaks(&|u: f64| u32::from(held(u)), s[0], s[1]);
        cuts.windows(2)
            .filter(|w| held(0.5 * (w[0] + w[1])))
            .map(|w| adaptive(&|u| weight(at(u, v)), w[0], w[1], tol * 1e-2))
            .sum::<f64>()
    };
    adaptive(&run, t[0], t[1], tol)
}

/// The points in [a, b] where `kind` changes, found from a grid by halving, with `a` and `b`.
pub(super) fn breaks(kind: &dyn Fn(f64) -> u32, a: f64, b: f64) -> Vec<f64> {
    let n = 48;
    let mut out = vec![a];
    let mut last = (a, kind(a + (b - a) * 1e-9));
    for i in 1..=n {
        let t = if i == n {
            b - (b - a) * 1e-9
        } else {
            a + (b - a) * i as f64 / n as f64
        };
        let k = kind(t);
        if k != last.1 {
            let (mut lo, mut hi) = (last.0, t);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if kind(mid) == last.1 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            out.push(0.5 * (lo + hi));
        }
        last = (t, k);
    }
    out.push(b);
    out
}

/// The volume the sections sweep along every piece of `path`: the tube formula.
pub(super) fn volume(
    path: &Path,
    r: f64,
    cast: &dyn Fn(Vec3, Vec3) -> (f64, u32),
    tol: f64,
) -> f64 {
    path.over(
        |k, t| {
            let c = path.at(k, t);
            let (a, m) = section(r, &c, cast, tol * 1e-2);
            let speed = norm(c.dc);
            a * speed - dot(m, c.ddc) / speed
        },
        tol,
    )
}

/// The area of the ball's surface between its contacts along every piece of `path`.
pub(super) fn round_area(path: &Path, r: f64, tol: f64) -> f64 {
    path.over(
        |k, t| {
            let c = path.at(k, t);
            round_element(r, &c)
        },
        tol,
    )
}

/// The canal surface's area per unit parameter between the two contacts.
pub(super) fn round_element(r: f64, c: &Centre) -> f64 {
    let (e2, th) = frame(c.d1, c.d2);
    let (s, co) = th.psin_cos();
    let n = add(mul(c.d1, s), mul(e2, 1.0 - co));
    let speed = norm(c.dc);
    r * (th * speed - r * dot(n, c.ddc) / speed)
}

/// Gauss–Kronrod 7–15 nodes on [−1, 1], the positive half and the middle, with the Kronrod and
/// Gauss weights.
const XK: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_5,
    0.0,
];
const WK: [f64; 8] = [
    0.022_935_322_010_529_22,
    0.063_092_092_629_978_55,
    0.104_790_010_322_250_2,
    0.140_653_259_715_525_9,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_8,
];
const WG: [f64; 4] = [
    0.129_484_966_168_869_7,
    0.279_705_391_489_276_7,
    0.381_830_050_505_118_9,
    0.417_959_183_673_469_4,
];

fn kronrod<const N: usize>(f: &dyn Fn(f64) -> [f64; N], a: f64, b: f64) -> ([f64; N], f64) {
    let (m, h) = (0.5 * (a + b), 0.5 * (b - a));
    let mut k = [0.0; N];
    let mut g = [0.0; N];
    for i in 0..8 {
        let pts: &[f64] = if i == 7 {
            &[m]
        } else {
            &[m - h * XK[i], m + h * XK[i]]
        };
        for &x in pts {
            let v = f(x);
            for j in 0..N {
                k[j] += WK[i] * v[j];
                if i % 2 == 1 {
                    g[j] += WG[i / 2] * v[j];
                }
            }
        }
    }
    let err = (0..N).map(|j| (k[j] - g[j]).abs() * h).fold(0.0, f64::max);
    (k.map(|x| x * h), err)
}

/// `∫ f` over [a, b] for a vector integrand: the panel whose Kronrod and Gauss sums differ most
/// is halved until the differences sum to under `tol` (the global strategy of QUADPACK's QAG).
pub(super) fn adaptive_n<const N: usize>(
    f: &dyn Fn(f64) -> [f64; N],
    a: f64,
    b: f64,
    tol: f64,
) -> [f64; N] {
    if a == b {
        return [0.0; N];
    }
    let (v, e) = kronrod(f, a, b);
    let mut panels = vec![(a, b, v, e)];
    let mut total = e;
    while total > tol && panels.len() < 4000 {
        let k = (0..panels.len())
            .max_by(|&i, &j| panels[i].3.total_cmp(&panels[j].3))
            .unwrap();
        let (lo, hi, _, err) = panels.swap_remove(k);
        let m = 0.5 * (lo + hi);
        if m <= lo || m >= hi {
            panels.push((lo, hi, [0.0; N], 0.0));
            continue;
        }
        let (vl, el) = kronrod(f, lo, m);
        let (vr, er) = kronrod(f, m, hi);
        total += el + er - err;
        panels.push((lo, m, vl, el));
        panels.push((m, hi, vr, er));
    }
    let mut out = [0.0; N];
    for p in &panels {
        for (o, v) in out.iter_mut().zip(p.2) {
            *o += v;
        }
    }
    out
}

/// The least of `f` on [a, b], where it has one, and where: golden-section search (Kiefer,
/// "Sequential minimax search for a maximum", 1953) to the bracket's last bit.
#[cfg(test)]
pub(super) fn minimum(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64) {
    let g = 0.5 * (5f64.sqrt() - 1.0);
    let (mut a, mut b) = (a, b);
    let mut x1 = b - g * (b - a);
    let mut x2 = a + g * (b - a);
    let (mut f1, mut f2) = (f(x1), f(x2));
    for _ in 0..200 {
        if f1 <= f2 {
            b = x2;
            x2 = x1;
            f2 = f1;
            x1 = b - g * (b - a);
            f1 = f(x1);
        } else {
            a = x1;
            x1 = x2;
            f1 = f2;
            x2 = a + g * (b - a);
            f2 = f(x2);
        }
        if b - a <= 1e-15 * (1.0 + a.abs()) {
            break;
        }
    }
    if f1 <= f2 { (f1, x1) } else { (f2, x2) }
}

/// `∫ f` over [a, b], adaptively to `tol`.
pub(super) fn adaptive(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tol: f64) -> f64 {
    adaptive_n(&|x| [f(x)], a, b, tol)[0]
}

/// The area of the result's face on the patch `at(u, v)`, u in [0, w], v in [0, h], with the
/// element `element(v)` per unit of u and v and the outward normal `n(u, v)`: where the suite's
/// membership holds a hair inside and not a hair outside. By rows, each sampled and bisected
/// where that changes; across rows by the trapezoid rule, halved where a row's length changes
/// much, so that a jump, where an edge runs along the rows, is found to a hair.
#[cfg(test)]
pub(super) fn face_patch(
    t: &crate::swept::Truth,
    at: &dyn Fn(f64, f64) -> Vec3,
    n: &dyn Fn(f64, f64) -> Vec3,
    element: &dyn Fn(f64) -> f64,
    [w, h]: [f64; 2],
) -> f64 {
    let on = |u: f64, v: f64| {
        let (p, d) = (at(u, v), mul(n(u, v), 1e-9));
        t.contains(sub(p, d)) && !t.contains(add(p, d))
    };
    region(&on, &|_, v| element(v), [w, h])
}

/// The measure of where `on(u, v)` holds, u in [0, w], v in [0, h], with the element
/// `element(u, v)`, smooth along each row: by rows, as `face_patch`, each run of a row held
/// integrated in u by one Gauss–Kronrod rule.
#[cfg(test)]
pub(super) fn region(
    on: &dyn Fn(f64, f64) -> bool,
    element: &dyn Fn(f64, f64) -> f64,
    [w, h]: [f64; 2],
) -> f64 {
    let cols = 200;
    let row = |v: f64| {
        let mut length = 0.0;
        let mut last = on(0.0, v);
        let mut from = last.then_some(0.0);
        for i in 1..=cols {
            let (mut lo, mut hi) = ((i - 1) as f64 / cols as f64 * w, i as f64 / cols as f64 * w);
            let now = on(hi, v);
            if now != last {
                for _ in 0..50 {
                    let mid = 0.5 * (lo + hi);
                    if on(mid, v) == last {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let cut = 0.5 * (lo + hi);
                if now {
                    from = Some(cut);
                } else if let Some(f) = from.take() {
                    length += kronrod(&|u| [element(u, v)], f, cut).0[0];
                }
                last = now;
            }
        }
        if let Some(f) = from {
            length += kronrod(&|u| [element(u, v)], f, w).0[0];
        }
        length
    };
    fn across(row: &dyn Fn(f64) -> f64, a: f64, b: f64, la: f64, lb: f64, depth: u32) -> f64 {
        let m = 0.5 * (a + b);
        let lm = row(m);
        // Where the middle row lies on the line between the ends the rows are smooth here.
        if depth == 0 || (lm - (la + lb) / 2.0).abs() * (b - a) < 1e-7 {
            return (b - a) * (la + 2.0 * lm + lb) / 4.0;
        }
        across(row, a, m, la, lm, depth - 1) + across(row, m, b, lm, lb, depth - 1)
    }
    let rows = 200;
    let mut area = 0.0;
    let mut last = row(0.0);
    for j in 1..=rows {
        let (a, b) = ((j - 1) as f64 / rows as f64 * h, j as f64 / rows as f64 * h);
        let next = row(b);
        area += across(&row, a, b, last, next, 40);
        last = next;
    }
    area
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

    #[test]
    fn adaptive_quadrature_reaches_rounding_on_a_square_root() {
        let v = adaptive(&|x: f64| x.sqrt(), 0.0, 1.0, 1e-13);
        assert!((v - 2.0 / 3.0).abs() < 1e-12, "{v}");
    }

    /// A ball of radius r between a plane z = 0 and a plane x = 0, the path along y: the section
    /// is the square corner less the quarter disc, r²(1 − π/4), and the round's area per unit
    /// length πr/2.
    #[test]
    fn a_square_corner_s_section_is_its_spandrel() {
        let r = 1.5;
        let piece = Piece {
            a: Surf::Plane {
                o: [0.0; 3],
                n: [0.0, 0.0, 1.0],
            },
            sa: r,
            b: Surf::Plane {
                o: [0.0; 3],
                n: [1.0, 0.0, 0.0],
            },
            sb: r,
            param: Param::Along([0.0, 1.0, 0.0]),
            t0: 0.0,
            t1: 2.0,
        };
        let path = Path::new(vec![piece], [r, 0.0, r]);
        // Concave: the region is the air between the ball and the corner, up to the planes.
        let cast = |o: Vec3, u: Vec3| {
            let lx = if u[0] < 0.0 {
                -o[0] / u[0]
            } else {
                f64::INFINITY
            };
            let lz = if u[2] < 0.0 {
                -o[2] / u[2]
            } else {
                f64::INFINITY
            };
            if lx < lz { (lx, 0) } else { (lz, 1) }
        };
        let v = volume(&path, r, &cast, 1e-12);
        assert!((v - 2.0 * r * r * (1.0 - FRAC_PI_4)).abs() < 1e-11, "{v}");
        let a = round_area(&path, r, 1e-12);
        assert!((a - 2.0 * r * FRAC_PI_2).abs() < 1e-11, "{a}");
    }

    /// A ball of radius r rolled round a cylinder of radius R standing on a plane, about its foot,
    /// the path parametrized by angle: Pappus, with the spandrel's centroid r(10 − 3π)/(12 − 3π)
    /// from the corner.
    #[test]
    fn a_turned_foot_matches_pappus() {
        let (r, big) = (0.7, 3.0);
        let piece = Piece {
            a: Surf::Plane {
                o: [0.0; 3],
                n: [0.0, 0.0, 1.0],
            },
            sa: r,
            b: Surf::Cyl {
                o: [0.0; 3],
                a: [0.0, 0.0, 1.0],
                r: big,
            },
            sb: r,
            param: Param::Turn {
                o: [0.0; 3],
                a: [0.0, 0.0, 1.0],
                x: [1.0, 0.0, 0.0],
            },
            t0: 0.0,
            t1: PI,
        };
        let path = Path::new(vec![piece], [big + r, 0.0, r]);
        let cast = |o: Vec3, u: Vec3| {
            let lz = if u[2] < 0.0 {
                -o[2] / u[2]
            } else {
                f64::INFINITY
            };
            let hit = Surf::Cyl {
                o: [0.0; 3],
                a: [0.0, 0.0, 1.0],
                r: big,
            }
            .hits(o, u)
            .into_iter()
            .find(|&l| l > 0.0)
            .unwrap_or(f64::INFINITY);
            if hit < lz { (hit, 0) } else { (lz, 1) }
        };
        let v = volume(&path, r, &cast, 1e-12);
        let a = r * r * (1.0 - FRAC_PI_4);
        let xbar = r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
        let want = PI * (big + xbar) * a;
        assert!((v - want).abs() < 1e-11, "{v} {want}");
    }

    /// The ring's gradient and Hessian against central differences of its distance, and its
    /// hits against the distance's sign along the ray.
    #[test]
    fn the_ring_s_derivatives_and_hits_are_its_distance_s() {
        let ring = Surf::Ring {
            o: [1.0, -0.5, 2.0],
            a: unit([0.3, -0.2, 1.0]),
            big: 2.2,
            r: 0.8,
        };
        let h = 1e-5;
        for p in [
            [3.0, 0.4, 2.5],
            [-0.2, 1.7, 1.1],
            [1.5, -2.6, 2.9],
            [2.9, 0.9, 1.2],
        ] {
            let at = |k: usize, s: f64| {
                let mut q = p;
                q[k] += s;
                q
            };
            let (g, m) = (ring.grad(p), ring.hess(p));
            for k in 0..3 {
                let fd = (ring.f(at(k, h)) - ring.f(at(k, -h))) / (2.0 * h);
                assert!((fd - g[k]).abs() < 1e-8, "{p:?} {k}: {fd} against {}", g[k]);
                let gp = ring.grad(at(k, h));
                let gm = ring.grad(at(k, -h));
                for j in 0..3 {
                    let fd = (gp[j] - gm[j]) / (2.0 * h);
                    assert!(
                        (fd - m[j][k]).abs() < 1e-7,
                        "{p:?} {j}{k}: {fd} against {}",
                        m[j][k]
                    );
                }
            }
            let u = unit([0.4, 0.7, -0.3]);
            let o = sub(p, mul(u, 3.0));
            let hits = ring.hits(o, u);
            let mut want = Vec::new();
            let n = 60000;
            for i in 0..n {
                let (a, b) = (8.0 * i as f64 / n as f64, 8.0 * (i + 1) as f64 / n as f64);
                let (fa, fb) = (ring.f(add(o, mul(u, a))), ring.f(add(o, mul(u, b))));
                if (fa > 0.0) != (fb > 0.0) {
                    want.push(
                        crate::swept::brent(|l| ring.f(add(o, mul(u, l))), a, b, 1e-15).unwrap(),
                    );
                }
            }
            let got: Vec<f64> = hits.into_iter().filter(|&l| l <= 8.0).collect();
            assert_eq!(got.len(), want.len(), "{p:?}: {got:?} against {want:?}");
            for (g, w) in got.iter().zip(&want) {
                assert!((g - w).abs() < 1e-9, "{p:?}: {got:?} against {want:?}");
            }
        }
    }
}
