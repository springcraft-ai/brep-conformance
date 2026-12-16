//! What a blend holds where no boolean of primitives makes it: the region a section sweeps along a
//! curve, with the suite's own membership for it, and the closed forms such a region has, found by
//! quadrature and root-finding to rounding.
//!
//! A fillet's rolling ball has its centre on a curve, the spine, and in each plane square to the
//! spine it takes off (or, in a concave edge, fills in) the region between the ball and the edge:
//! the wedge between the two directions from the centre to the ball's contacts, past the ball. A
//! ruled chamfer's spine is the edge itself, and in each plane square to it the chamfer takes off
//! the triangle between the edge and its two contacts. Either way the blended solid is the base
//! with those regions taken off or filled in, so a point's membership needs only the base's and
//! the plane square to the spine through it.
//!
//! The volume such a region sweeps is the tube formula: in the plane square to the spine at arc
//! length `s`, an element of area `dA` at `d` from the spine sweeps `(1 − κ N·d) dA ds`, where `κ`
//! and `N` are the spine's curvature and principal normal (A. Gray, E. Abbena and S. Salamon,
//! *Modern Differential Geometry of Curves and Surfaces with Mathematica*, 3rd ed., 2006, ch. 7,
//! tubes about a curve). It holds while no two sections meet, which `κ N·d < 1` everywhere ensures.

use crate::model::{Shape, Vec3};
use crate::oracle::{self, Bounds};

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// Eight-point Gauss–Legendre nodes on [0, 1] about the middle, and their weights; the other four
/// are their mirror images.
const G8: [(f64, f64); 4] = [
    (0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_5),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_3),
];

/// ∫ f over [a, b] by eight-point Gauss–Legendre on `n` equal panels.
pub fn gauss(f: &impl Fn(f64) -> f64, a: f64, b: f64, n: usize) -> f64 {
    let h = (b - a) / n as f64;
    (0..n)
        .map(|i| {
            let m = a + h * (i as f64 + 0.5);
            G8.iter()
                .map(|&(x, w)| w * (f(m - 0.5 * h * x) + f(m + 0.5 * h * x)))
                .sum::<f64>()
                * 0.5
                * h
        })
        .sum()
}

/// ∫ f over [a, b] to rounding, for a smooth integrand: the panels double until two answers agree
/// to a part in 10¹³, or to 10⁻¹³ absolute for an integral near zero. Panics if they never do,
/// since an expected value that has not converged is no expected value; split the range at a
/// kink or a singularity and integrate each piece.
pub fn integrate(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    let mut n = 8;
    let mut last = gauss(&f, a, b, n);
    while n < 1 << 16 {
        n *= 2;
        let next = gauss(&f, a, b, n);
        if (next - last).abs() <= 1e-13 * next.abs().max(1.0) {
            return next;
        }
        last = next;
    }
    panic!("the integral over [{a}, {b}] did not converge: {last}");
}

/// ∫∫ f over [a0, a1] × [b0, b1] to rounding, as [`integrate`] of the inner integral.
pub fn integrate2(f: impl Fn(f64, f64) -> f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    integrate(|u| integrate(|v| f(u, v), b[0], b[1]), a[0], a[1])
}

/// The root of `f` in [a, b], where `f(a)` and `f(b)` differ in sign, to within `tol`: Brent's
/// method (R. P. Brent, *Algorithms for Minimization without Derivatives*, 1973, ch. 4). `None`
/// where the signs do not differ.
pub fn brent(f: impl Fn(f64) -> f64, a: f64, b: f64, tol: f64) -> Option<f64> {
    let (mut a, mut b) = (a, b);
    let (mut fa, mut fb) = (f(a), f(b));
    if fa == 0.0 {
        return Some(a);
    }
    if fb == 0.0 {
        return Some(b);
    }
    if (fa > 0.0) == (fb > 0.0) {
        return None;
    }
    let (mut c, mut fc) = (a, fa);
    let (mut d, mut e) = (b - a, b - a);
    for _ in 0..200 {
        if (fb > 0.0) == (fc > 0.0) {
            (c, fc) = (a, fa);
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            (a, fa) = (b, fb);
            (b, fb) = (c, fc);
            (c, fc) = (a, fa);
        }
        let t = 2.0 * f64::EPSILON * b.abs() + 0.5 * tol;
        let m = 0.5 * (c - b);
        if m.abs() <= t || fb == 0.0 {
            return Some(b);
        }
        if e.abs() >= t && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q);
            if a == c {
                p = 2.0 * m * s;
                q = 1.0 - s;
            } else {
                let qa = fa / fc;
                let r = fb / fc;
                p = s * (2.0 * m * qa * (qa - r) - (b - a) * (r - 1.0));
                q = (qa - 1.0) * (r - 1.0) * (s - 1.0);
            }
            if p > 0.0 {
                q = -q;
            } else {
                p = -p;
            }
            if 2.0 * p < (3.0 * m * q - (t * q).abs()).min((e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = m;
                e = m;
            }
        } else {
            d = m;
            e = m;
        }
        (a, fa) = (b, fb);
        b += if d.abs() > t { d } else { t.copysign(m) };
        fb = f(b);
    }
    Some(b)
}

/// A zero of `f: ℝⁿ → ℝⁿ` near `x`, by Newton's method with a central-difference Jacobian and
/// halved steps where a full one does not lessen `|f|`: to `|f| ≤ tol`, or `None` where it stalls.
/// Start it close; a ball's centre found this way is checked by the caller against what it must
/// touch.
pub fn newton<const N: usize>(
    f: impl Fn([f64; N]) -> [f64; N],
    x: [f64; N],
    tol: f64,
) -> Option<[f64; N]> {
    let size = |v: &[f64; N]| v.iter().map(|a| a * a).sum::<f64>().sqrt();
    let mut x = x;
    let mut fx = f(x);
    for _ in 0..100 {
        if size(&fx) <= tol {
            return Some(x);
        }
        let scale_x = x.iter().fold(1.0f64, |m, a| m.max(a.abs()));
        let h = 1e-6 * scale_x;
        let mut jac = [[0.0; N]; N];
        for j in 0..N {
            let (mut up, mut down) = (x, x);
            up[j] += h;
            down[j] -= h;
            let (fu, fd) = (f(up), f(down));
            for i in 0..N {
                jac[i][j] = (fu[i] - fd[i]) / (2.0 * h);
            }
        }
        let step = solve(jac, fx.map(|a| -a))?;
        let mut t = 1.0;
        loop {
            let mut next = x;
            for i in 0..N {
                next[i] += t * step[i];
            }
            let fn_ = f(next);
            if size(&fn_) < size(&fx) || t < 1e-6 {
                x = next;
                fx = fn_;
                break;
            }
            t *= 0.5;
        }
    }
    (size(&fx) <= tol).then_some(x)
}

/// `A x = b` by Gaussian elimination with partial pivoting; `None` where `A` is singular.
fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for k in 0..N {
        let p = (k..N).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if a[p][k] == 0.0 {
            return None;
        }
        a.swap(k, p);
        b.swap(k, p);
        let (pivot, bk) = (a[k], b[k]);
        for (row, bi) in a.iter_mut().zip(b.iter_mut()).skip(k + 1) {
            let m = row[k] / pivot[k];
            for (x, y) in row.iter_mut().zip(pivot).skip(k) {
                *x -= m * y;
            }
            *bi -= m * bk;
        }
    }
    let mut x = [0.0; N];
    for k in (0..N).rev() {
        let s: f64 = (k + 1..N).map(|j| a[k][j] * x[j]).sum();
        x[k] = (b[k] - s) / a[k][k];
    }
    Some(x)
}

/// The volume a section sweeps along a spine `S(t)`, `t` over [a, b], each section in the plane
/// square to the spine: `∫ (A |S′| − M·S″ / |S′|) dt`, where `f(t)` gives `S′(t)`, `S″(t)`, the
/// section's area `A` and its first moment `M = ∫ d dA` about `S(t)`. The tube formula in the
/// spine's own parameter: `κ N |S′|² = S″ − (S″·T) T`, and `M` is square to `T`.
pub fn tube_volume(f: impl Fn(f64) -> (Vec3, Vec3, f64, Vec3), a: f64, b: f64) -> f64 {
    integrate(
        |t| {
            let (d1, d2, area, moment) = f(t);
            let speed = norm(d1);
            area * speed - dot(moment, d2) / speed
        },
        a,
        b,
    )
}

/// The area a ball of radius `r` sweeps between its two contacts along a spine `S(t)`, `t` over
/// [a, b]: `f(t)` gives `S′(t)`, `S″(t)` and the unit directions `d1`, `d2` from the centre to the
/// contacts, both square to `S′`. The sweep is a canal surface `S + r·n`, `n` square to `S′`, whose
/// element is `r(|S′| − r n·S″/|S′|)` per unit angle and unit `t`, since differentiating
/// `n·S′ = 0` gives `n′·S′ = −n·S″` (M. P. do Carmo, *Differential Geometry of Curves and
/// Surfaces*, 1976, §2-8 on area). Across the arc from `d1` through `θ` toward `d2` the angle
/// integral of `n` is `sin θ d1 + (1 − cos θ) e2`.
pub fn round_area(r: f64, f: impl Fn(f64) -> (Vec3, Vec3, Vec3, Vec3), a: f64, b: f64) -> f64 {
    use crate::portable::Portable;
    integrate(
        |t| {
            let (s1, s2, d1, d2) = f(t);
            let k = dot(d1, d2).clamp(-1.0, 1.0);
            let theta = k.pacos();
            let speed = norm(s1);
            let off = [d2[0] - k * d1[0], d2[1] - k * d1[1], d2[2] - k * d1[2]];
            let len = norm(off);
            if len == 0.0 {
                return r * theta * speed;
            }
            let e2 = off.map(|x| x / len);
            let (s, c) = theta.psin_cos();
            let n = [0, 1, 2].map(|i| s * d1[i] + (1.0 - c) * e2[i]);
            r * (theta * speed - r * dot(n, s2) / speed)
        },
        a,
        b,
    )
}

/// The flux of the field `(0, 0, z)` through the arc of a ball of radius `r` between its two
/// contacts, per unit `t` along its centre's path `S(t)`: `f(t)` gives `S(t)`, `S′(t)`, `S″(t)`
/// and the unit directions `d1`, `d2` from the centre to the contacts, square to `S′`. With
/// `n = cos θ d1 + sin θ e2` the surface's unit normal away from the centre, `z = S_z + r n_z`
/// and the element `r(|S′| − r n·S″/|S′|)` of [`round_area`], the integrand `z n_z` times the
/// element is a cubic in `cos θ` and `sin θ`, integrated over `θ` in closed form. Since the
/// field's divergence is 1, the flux through every face of a region adds up to its volume (the
/// divergence theorem); through an upright face it is nothing.
pub fn round_flux_z(r: f64, s: Vec3, s1: Vec3, s2: Vec3, d1: Vec3, d2: Vec3) -> f64 {
    let (e2, th) = arc_frame(d1, d2);
    round_flux_z_over(r, s, s1, s2, d1, e2, [0.0, th])
}

/// The unit direction `e2` square to `d1` toward `d2`, and the angle from `d1` to `d2`, taken by
/// its sine and cosine so that it keeps its precision where the two nearly agree.
pub fn arc_frame(d1: Vec3, d2: Vec3) -> (Vec3, f64) {
    use crate::portable::Portable;
    let k = dot(d1, d2);
    let off = sub(d2, scale(d1, k));
    let l = norm(off);
    (scale(off, 1.0 / l), l.patan2(k))
}

/// [`round_flux_z`] over the part of the arc from `θ₀` to `θ₁`, `θ` from `d1` toward the unit
/// `e2` square to it.
pub fn round_flux_z_over(
    r: f64,
    s: Vec3,
    s1: Vec3,
    s2: Vec3,
    d1: Vec3,
    e2: Vec3,
    [t0, t1]: [f64; 2],
) -> f64 {
    use crate::portable::Portable;
    // Antiderivatives of cosⁱθ sinʲθ.
    let anti = |a: usize, b: usize, t: f64| {
        let (sn, co) = t.psin_cos();
        match (a, b) {
            (1, 0) => sn,
            (0, 1) => -co,
            (2, 0) => t / 2.0 + sn * co / 2.0,
            (0, 2) => t / 2.0 - sn * co / 2.0,
            (1, 1) => sn * sn / 2.0,
            (3, 0) => sn - sn * sn * sn / 3.0,
            (0, 3) => -co + co * co * co / 3.0,
            (2, 1) => -co * co * co / 3.0,
            (1, 2) => sn * sn * sn / 3.0,
            _ => unreachable!(),
        }
    };
    let i = |a: usize, b: usize| anti(a, b, t1) - anti(a, b, t0);
    // n_z = α cos θ + β sin θ and n·S″ = a cos θ + b sin θ.
    let (al, be) = (d1[2], e2[2]);
    let (a, b) = (dot(d1, s2), dot(e2, s2));
    let l = norm(s1);
    let nz = al * i(1, 0) + be * i(0, 1);
    let nz2 = al * al * i(2, 0) + 2.0 * al * be * i(1, 1) + be * be * i(0, 2);
    let nz_ns = al * a * i(2, 0) + (al * b + be * a) * i(1, 1) + be * b * i(0, 2);
    let nz2_ns = al * al * a * i(3, 0)
        + (al * al * b + 2.0 * al * be * a) * i(2, 1)
        + (2.0 * al * be * b + be * be * a) * i(1, 2)
        + be * be * b * i(0, 3);
    r * (s[2] * l * nz + r * l * nz2 - r / l * s[2] * nz_ns - r * r / l * nz2_ns)
}

/// The area element of [`round_area`] over the part of the arc from `θ₀` to `θ₁`, per unit `t`:
/// `r ∫ (|S′| − r n·S″/|S′|) dθ`.
pub fn round_area_over(r: f64, s1: Vec3, s2: Vec3, d1: Vec3, e2: Vec3, [t0, t1]: [f64; 2]) -> f64 {
    use crate::portable::Portable;
    let l = norm(s1);
    let (s0, c0) = t0.psin_cos();
    let (sa, ca) = t1.psin_cos();
    r * (l * (t1 - t0) - r / l * (dot(d1, s2) * (sa - s0) + dot(e2, s2) * (c0 - ca)))
}

/// The area of the surface `x(t, λ)` over `[a, b] × [0, 1]` by a mesh of `n × m` quads, each two
/// flat triangles, at that size and twice as fine, extrapolated (Richardson): the triangles'
/// error falls with the square of the step. A check apart from the surfaces' own elements.
#[cfg(test)]
pub fn mesh_area(x: &impl Fn(f64, f64) -> Vec3, a: f64, b: f64, n: usize, m: usize) -> f64 {
    let mesh = |n: usize, m: usize| {
        let at = |i: usize, j: usize| x(a + (b - a) * i as f64 / n as f64, j as f64 / m as f64);
        let tri = |p: Vec3, q: Vec3, w: Vec3| norm(cross(sub(q, p), sub(w, p))) / 2.0;
        let mut sum = 0.0;
        for i in 0..n {
            for j in 0..m {
                let (p, q, w, z) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                sum += tri(p, q, w) + tri(p, w, z);
            }
        }
        sum
    };
    (4.0 * mesh(2 * n, 2 * m) - mesh(n, m)) / 3.0
}

/// The area of the surface `X(u, v)` over [u0, u1] × [v0, v1], from its partial derivatives:
/// `f(u, v)` gives `(∂X/∂u, ∂X/∂v)`.
pub fn surface_area(f: impl Fn(f64, f64) -> (Vec3, Vec3), u: [f64; 2], v: [f64; 2]) -> f64 {
    integrate2(
        |a, b| {
            let (xu, xv) = f(a, b);
            norm(cross(xu, xv))
        },
        u,
        v,
    )
}

/// A spine sampled finely enough that its cubic Hermite interpolant lies within rounding of the
/// curve, with two directions at each sample that place the section.
#[derive(Clone, Debug, PartialEq)]
pub struct Spine {
    /// The spine's points, and its derivative at each with respect to the sample index.
    pub points: Vec<Vec3>,
    pub tangents: Vec<Vec3>,
    /// Two vectors square to the spine at each sample: for a [`Section::Round`] the unit
    /// directions from the ball's centre to its two contacts; for a [`Section::Ruled`] the two
    /// contacts less the edge's point.
    pub sides: Vec<[Vec3; 2]>,
    /// Whether the spine closes on itself, its last sample running on to its first.
    pub closed: bool,
}

/// The default number of pieces a spine is sampled in: with the cubic Hermite interpolant's error
/// `|S⁗| h⁴ / 384`, under 10⁻¹¹ for the spines the suite draws.
pub const PIECES: usize = 2048;

impl Spine {
    /// The spine `f(t) = (S(t), S′(t), sides)` over [a, b] in `pieces` equal steps of `t`. A
    /// closed spine gives its sample at `b` back as the one at `a`, and keeps one of them.
    pub fn sample(
        f: impl Fn(f64) -> (Vec3, Vec3, [Vec3; 2]),
        a: f64,
        b: f64,
        pieces: usize,
        closed: bool,
    ) -> Spine {
        let h = (b - a) / pieces as f64;
        let n = if closed { pieces } else { pieces + 1 };
        let (mut points, mut tangents, mut sides) = (vec![], vec![], vec![]);
        for i in 0..n {
            let (p, d, s) = f(a + h * i as f64);
            points.push(p);
            tangents.push(scale(d, h));
            sides.push(s);
        }
        Spine {
            points,
            tangents,
            sides,
            closed,
        }
    }

    fn pieces(&self) -> usize {
        if self.closed {
            self.points.len()
        } else {
            self.points.len() - 1
        }
    }

    /// The interpolant's point, derivative and sides at `i + u`, `u` in [0, 1].
    fn at(&self, i: usize, u: f64) -> (Vec3, Vec3, [Vec3; 2]) {
        let j = (i + 1) % self.points.len();
        let (p0, p1, m0, m1) = (
            self.points[i],
            self.points[j],
            self.tangents[i],
            self.tangents[j],
        );
        let (u2, u3) = (u * u, u * u * u);
        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;
        let p = add(
            add(scale(p0, h00), scale(m0, h10)),
            add(scale(p1, h01), scale(m1, h11)),
        );
        let d00 = 6.0 * u2 - 6.0 * u;
        let d10 = 3.0 * u2 - 4.0 * u + 1.0;
        let d01 = -6.0 * u2 + 6.0 * u;
        let d11 = 3.0 * u2 - 2.0 * u;
        let d = add(
            add(scale(p0, d00), scale(m0, d10)),
            add(scale(p1, d01), scale(m1, d11)),
        );
        let s = [0, 1].map(|k| add(scale(self.sides[i][k], 1.0 - u), scale(self.sides[j][k], u)));
        (p, d, s)
    }

    /// Each place along the spine where the plane square to it passes through `p`: the point
    /// there, the spine's direction and the two sides, with the sides made square to it again.
    fn feet(&self, p: Vec3, within: f64) -> Vec<(Vec3, Vec3, [Vec3; 2])> {
        let g = |i: usize, u: f64| {
            let (q, d, _) = self.at(i, u);
            dot(sub(p, q), d)
        };
        let n = self.points.len();
        let mut out = Vec::new();
        for i in 0..self.pieces() {
            // The piece strays from its nearer end by no more than its larger tangent, as in
            // `Sweep::bounds`: farther than `within` past that, it has no foot near enough.
            let j = (i + 1) % n;
            let stray = norm(self.tangents[i]).max(norm(self.tangents[j]));
            let near = norm(sub(p, self.points[i])).min(norm(sub(p, self.points[j])));
            if near > within + stray {
                continue;
            }
            let (a, b) = (g(i, 0.0), g(i, 1.0));
            // A foot at a sample is found once, in the piece that starts there.
            if (a == 0.0 || ((a > 0.0) != (b > 0.0) && b != 0.0))
                && let Some(u) = brent(|u| g(i, u), 0.0, 1.0, 1e-14)
            {
                let (q, d, s) = self.at(i, u);
                let t = scale(d, 1.0 / norm(d));
                let s = s.map(|v| sub(v, scale(t, dot(v, t))));
                out.push((q, t, s));
            }
        }
        if !self.closed {
            let last = self.pieces();
            if g(last - 1, 1.0) == 0.0 {
                let (q, d, s) = self.at(last - 1, 1.0);
                let t = scale(d, 1.0 / norm(d));
                out.push((q, t, s));
            }
        }
        out
    }
}

/// `d` as `a x + b y` in the plane of `x` and `y`, by least squares: `(a, b)`.
fn coords(d: Vec3, x: Vec3, y: Vec3) -> (f64, f64) {
    let (xx, xy, yy) = (dot(x, x), dot(x, y), dot(y, y));
    let (dx, dy) = (dot(d, x), dot(d, y));
    let det = xx * yy - xy * xy;
    ((dx * yy - dy * xy) / det, (dy * xx - dx * xy) / det)
}

/// Whether `(a, b)`, in the coordinates of a section's two sides, lies in the lens between the
/// chord from `(1, 0)` to `(0, 1)` and the conic arc between them with its corner at `apex` and
/// weight `w`: see [`Section::Conic`].
fn in_lens(a: f64, b: f64, apex: [f64; 2], w: f64) -> bool {
    let l1 = (1.0 - a - b) / (1.0 - apex[0] - apex[1]);
    let (l0, l2) = (a - l1 * apex[0], b - l1 * apex[1]);
    l0 >= 0.0 && l2 >= 0.0 && l1 >= 0.0 && l1 * l1 <= 4.0 * w * w * l0 * l2
}

/// What a blend takes off or fills in, in each plane square to its spine.
#[derive(Clone, Debug, PartialEq)]
pub enum Section {
    /// A rolling ball's: the wedge from the ball's centre between the directions to its two
    /// contacts, past the ball's radius and no farther than `reach` from the centre, which is at
    /// least the distance to the edge the ball rounds.
    Round { radius: f64, reach: f64 },
    /// A ruled chamfer's: the triangle between the edge and its two contacts.
    Ruled,
    /// A ruled chamfer's between faces curved in the section: everything on the edge's side of the
    /// chord between the two contacts, no farther than `reach` from the edge, which is at least
    /// the contacts' distance. The base's own faces bound it, so where they bulge past the
    /// triangle the slivers between them and the chord are taken (or filled) too.
    Chord { reach: f64 },
    /// A conic blend's: as [`Section::Chord`], less the lens between the chord and the conic arc
    /// from one contact to the other whose corner, where its end tangents cross, lies at `apex`
    /// in the sides' coordinates (`apex[0]` of the first side and `apex[1]` of the second, on the
    /// edge's side of the chord), its weight `weight`. In barycentric coordinates `λ` on the
    /// first contact, the corner and the second contact, the arc is `λ₁² = 4w²λ₀λ₂` (the
    /// implicit form of the rational quadratic: L. Piegl and W. Tiller, *The NURBS Book*, 2nd
    /// ed., Springer, 1997, §7.2), and the lens holds `λ₁² ≤ 4w²λ₀λ₂` with every `λ` at least 0.
    Conic {
        apex: [f64; 2],
        weight: f64,
        reach: f64,
    },
    /// Not a section: the fill at a post's corner on a ball, whose membership is its own (see
    /// [`PostCorner`]); the spine is unused.
    Corner(Box<PostCorner>),
    /// Not a section: what two blends run on past their edges' ends both sweep, where they are
    /// trimmed against each other at a mitered corner (each sweep's own `fill` is unused); the
    /// spine is unused.
    Both(Box<[Sweep; 2]>),
    /// Not a section: what a blend sweeps within a shape, for a blend run on past its edge's
    /// end at a mitered corner, where it holds only up to the corner (its own `fill` is unused);
    /// the spine is unused.
    Clip(Box<Sweep>, Box<Shape>),
}

/// Where a ball of radius `r` rolls round the upright corner edge of a square post standing on a
/// ball of radius `big` about the origin, touching that edge and the ball, between the rounds of
/// the post's two walls there: `fillet`'s corner for two named edges of one convexity and the sharp
/// third of the other. In the corner's frame the post is `X ≥ x0`, `Y ≤ y1`, and the corner's
/// fill is what the balls outside the solid leave: the air within the box `lo`–`hi` that no ball
/// of radius `r` lying in the air holds. Such a ball's centre lies in the set `F` of points at
/// least `big + r` from the origin and `r` from the post, and a point is held by one where `F`
/// comes within `r` of it. The nearest point of `F` is the foot of a perpendicular on one of its
/// smooth faces (the sphere of `big + r`, the walls' planes moved out by `r`, the cylinder of `r`
/// about the corner edge) or on one of the curves where they meet (the centre circles of the two
/// walls' rounds and the centre curve of the ride round the corner edge), so the suite tries each.
/// `axes` are the frame's unit axes where the corner lies.
#[derive(Clone, Debug, PartialEq)]
pub struct PostCorner {
    pub big: f64,
    pub x0: f64,
    pub y1: f64,
    pub r: f64,
    pub axes: [Vec3; 3],
    pub lo: Vec3,
    pub hi: Vec3,
}

impl PostCorner {
    fn local(&self, p: Vec3) -> Vec3 {
        self.axes.map(|a| dot(p, a))
    }

    /// The ride's centre at `f`, from wall A's round (0) to wall B's (π/2).
    pub fn ride(&self, f: f64) -> Vec3 {
        use crate::portable::Portable;
        let q = self.big + self.r;
        let (s, c) = f.psin_cos();
        let (x, y) = (self.x0 - self.r * c, self.y1 + self.r * s);
        [x, y, (q * q - x * x - y * y).max(0.0).sqrt()]
    }

    /// Whether a ball of radius `r` lying in the air holds `p`, in the corner's frame.
    pub fn held(&self, p: Vec3) -> bool {
        self.nearest(p, self.r).0 < self.r
    }

    /// The nearest centre of `F` to `p`, in the corner's frame, and its distance; the search
    /// stops at the first nearer than `enough`.
    pub fn nearest(&self, p: Vec3, enough: f64) -> (f64, Vec3) {
        use crate::portable::Portable;
        let (big, x0, y1, r) = (self.big, self.x0, self.y1, self.r);
        let q = big + r;
        // A centre is in F where it is q from the origin and r from the post.
        let from_post = |c: Vec3| {
            let dx = (x0 - c[0]).max(0.0);
            let dy = (c[1] - y1).max(0.0);
            dx.phypot(dy)
        };
        // Centres put on F's faces may land a rounding inside them.
        let free = |c: Vec3| norm(c) >= q * (1.0 - 1e-12) && from_post(c) >= r * (1.0 - 1e-12);
        let mut best = (f64::INFINITY, p);
        let take = |c: Vec3, best: &mut (f64, Vec3)| {
            let d = norm(sub(p, c));
            if d < best.0 {
                *best = (d, c);
            }
            best.0 < enough
        };
        // A point in F is its own nearest.
        if free(p) && take(p, &mut best) {
            return best;
        }
        // The feet on the faces: the sphere of q, the walls' planes moved out by r, and the
        // cylinder of r about the corner edge, where they lie in F.
        let len = norm(p);
        let mut feet = Vec::new();
        if len > 0.0 {
            feet.push(scale(p, q / len));
        }
        if p[1] <= y1 {
            feet.push([x0 - r, p[1], p[2]]);
        }
        if p[0] >= x0 {
            feet.push([p[0], y1 + r, p[2]]);
        }
        let h = [p[0] - x0, p[1] - y1];
        let d = h[0].phypot(h[1]);
        if d > 0.0 && h[0] <= 0.0 && h[1] >= 0.0 {
            feet.push([x0 + r * h[0] / d, y1 + r * h[1] / d, p[2]]);
        }
        for c in feet {
            if free(c) && take(c, &mut best) {
                return best;
            }
        }
        // The curves where they meet: wall A's centre circle, wall B's, and the ride between.
        let sa = (q * q - (x0 - r) * (x0 - r)).sqrt();
        let sb = (q * q - (y1 + r) * (y1 + r)).sqrt();
        let ta = (y1 / sa).clamp(-1.0, 1.0).pacos();
        let pb = (x0 / sb).clamp(-1.0, 1.0).pacos();
        let t = p[2].patan2(p[1]).clamp(ta, std::f64::consts::PI);
        let (st, ct) = t.psin_cos();
        if take([x0 - r, sa * ct, sa * st], &mut best) {
            return best;
        }
        let u = p[2].patan2(p[0]).clamp(0.0, pb);
        let (su, cu) = u.psin_cos();
        if take([sb * cu, y1 + r, sb * su], &mut best) {
            return best;
        }
        // The ride's nearest point: the best of a grid, then golden sections about it.
        let dist = |f: f64| norm(sub(p, self.ride(f)));
        let n = 64;
        let step = std::f64::consts::FRAC_PI_2 / n as f64;
        let k = (0..=n)
            .min_by(|&i, &j| dist(i as f64 * step).total_cmp(&dist(j as f64 * step)))
            .unwrap_or(0);
        let (mut a, mut b) = ((k.max(1) - 1) as f64 * step, (k + 1).min(n) as f64 * step);
        let g = (5f64.sqrt() - 1.0) / 2.0;
        for _ in 0..80 {
            let (x1, x2) = (b - g * (b - a), a + g * (b - a));
            if dist(x1) < dist(x2) {
                b = x2;
            } else {
                a = x1;
            }
        }
        take(self.ride(k as f64 * step), &mut best);
        take(self.ride((a + b) / 2.0), &mut best);
        best
    }

    /// Whether the corner's fill holds `p`: in the box, in the air, and held by no ball.
    pub fn fills(&self, p: Vec3) -> bool {
        let l = self.local(p);
        let inside = (0..3).all(|k| l[k] >= self.lo[k] && l[k] <= self.hi[k]);
        let air = norm(l) > self.big && !(l[0] >= self.x0 && l[1] <= self.y1);
        inside && air && !self.held(l)
    }

    /// A box round the corner's box, where it lies.
    pub fn bounds(&self) -> Bounds {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for i in 0..8 {
            let l = [0, 1, 2].map(|k| {
                if i >> k & 1 == 1 {
                    self.hi[k]
                } else {
                    self.lo[k]
                }
            });
            let w = [0, 1, 2]
                .map(|k| self.axes[0][k] * l[0] + self.axes[1][k] * l[1] + self.axes[2][k] * l[2]);
            for k in 0..3 {
                lo[k] = lo[k].min(w[k]);
                hi[k] = hi[k].max(w[k]);
            }
        }
        (lo, hi)
    }
}

/// One blend along one spine: the region it sweeps, taken off the base where `fill` is false (a
/// convex edge) or filled in where it is true (a concave one).
#[derive(Clone, Debug, PartialEq)]
pub struct Sweep {
    pub spine: Spine,
    pub section: Section,
    pub fill: bool,
}

impl Sweep {
    /// Whether the region this blend sweeps holds `p`.
    pub fn holds(&self, p: Vec3) -> bool {
        if let Section::Corner(c) = &self.section {
            return c.fills(p);
        }
        if let Section::Both(w) = &self.section {
            return w[0].holds(p) && w[1].holds(p);
        }
        if let Section::Clip(w, s) = &self.section {
            return w.holds(p) && oracle::contains(s, p);
        }
        self.spine
            .feet(p, self.reach())
            .into_iter()
            .any(|(q, _, [x, y])| {
                let d = sub(p, q);
                match self.section {
                    Section::Corner(_) | Section::Both(_) | Section::Clip(..) => false,
                    Section::Round { radius, reach } => {
                        let r = norm(d);
                        let (a, b) = coords(d, x, y);
                        r > radius && r <= reach && a >= 0.0 && b >= 0.0
                    }
                    Section::Ruled => {
                        let (a, b) = coords(d, x, y);
                        a >= 0.0 && b >= 0.0 && a + b <= 1.0
                    }
                    Section::Chord { reach } => {
                        let (a, b) = coords(d, x, y);
                        a + b <= 1.0 && norm(d) <= reach
                    }
                    Section::Conic {
                        apex,
                        weight,
                        reach,
                    } => {
                        let (a, b) = coords(d, x, y);
                        a + b <= 1.0 && norm(d) <= reach && !in_lens(a, b, apex, weight)
                    }
                }
            })
    }

    /// The farthest the region reaches from its spine.
    fn reach(&self) -> f64 {
        match self.section {
            Section::Corner(_) | Section::Both(_) | Section::Clip(..) => 0.0,
            Section::Round { reach, .. }
            | Section::Chord { reach }
            | Section::Conic { reach, .. } => reach,
            Section::Ruled => self
                .spine
                .sides
                .iter()
                .flatten()
                .map(|&v| norm(v))
                .fold(0.0, f64::max),
        }
    }

    /// A box round the region: the spine's samples, grown by the section's farthest reach and by
    /// what the interpolant may stray between them.
    fn bounds(&self) -> Bounds {
        if let Section::Corner(c) = &self.section {
            return c.bounds();
        }
        if let Section::Clip(w, _) = &self.section {
            return w.bounds();
        }
        if let Section::Both(w) = &self.section {
            let ((lo0, hi0), (lo1, hi1)) = (w[0].bounds(), w[1].bounds());
            return (
                [0, 1, 2].map(|k| lo0[k].max(lo1[k])),
                [0, 1, 2].map(|k| hi0[k].min(hi1[k])),
            );
        }
        let reach = self.reach();
        let stray = self
            .spine
            .tangents
            .iter()
            .map(|&v| norm(v))
            .fold(0.0, f64::max);
        let grow = reach + stray;
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.spine.points {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k] - grow);
                hi[k] = hi[k].max(p[k] + grow);
            }
        }
        (lo, hi)
    }
}

/// The solid a blend makes where no boolean of primitives does: `base` with each sweep's region
/// taken off or filled in, then `cut` taken away and `join` added, for what closes the blend at
/// its ends or corners where a primitive does (a ball at a corner, a face at a fillet's end).
/// The sweeps must not overlap one another.
#[derive(Clone, Debug, PartialEq)]
pub struct Truth {
    pub base: Shape,
    pub sweeps: Vec<Sweep>,
    pub cut: Vec<Shape>,
    pub join: Vec<Shape>,
}

impl Truth {
    /// Whether the blended solid holds `p`.
    pub fn contains(&self, p: Vec3) -> bool {
        if self.join.iter().any(|s| oracle::contains(s, p)) {
            return true;
        }
        if self.cut.iter().any(|s| oracle::contains(s, p)) {
            return false;
        }
        let inside = oracle::contains(&self.base, p);
        let changed = self.sweeps.iter().any(|w| w.fill != inside && w.holds(p));
        inside != changed
    }

    /// A box round the blended solid.
    pub fn bounds(&self) -> Option<Bounds> {
        let mut boxes: Vec<Bounds> = oracle::bounds(&self.base).into_iter().collect();
        boxes.extend(self.sweeps.iter().filter(|w| w.fill).map(Sweep::bounds));
        boxes.extend(self.join.iter().filter_map(oracle::bounds));
        let first = *boxes.first()?;
        Some(boxes.iter().fold(first, |(lo, hi), (a, b)| {
            (
                [0, 1, 2].map(|k| lo[k].min(a[k])),
                [0, 1, 2].map(|k| hi[k].max(b[k])),
            )
        }))
    }
}

/// The signed distances from `p` to the analytic surfaces a blend runs between: negative inside
/// the solid each bounds. Each is exact, so a ball's centre found from them lies to rounding at
/// its radius from both surfaces.
pub mod distance {
    use super::{Vec3, dot, norm, sub};

    /// The half-space below the plane through `o` with outward unit normal `n`.
    pub fn plane(p: Vec3, o: Vec3, n: Vec3) -> f64 {
        dot(sub(p, o), n)
    }

    /// The infinite solid cylinder of radius `r` about the line through `o` along unit `a`.
    pub fn cylinder(p: Vec3, o: Vec3, a: Vec3, r: f64) -> f64 {
        let d = sub(p, o);
        let along = dot(d, a);
        let off = [
            d[0] - along * a[0],
            d[1] - along * a[1],
            d[2] - along * a[2],
        ];
        norm(off) - r
    }

    /// The ball of radius `r` about `o`.
    pub fn sphere(p: Vec3, o: Vec3, r: f64) -> f64 {
        norm(sub(p, o)) - r
    }

    /// The solid ring about the line through `o` along unit `a`, its tube's centre circle `major`
    /// from the axis and the tube `minor` thick.
    pub fn torus(p: Vec3, o: Vec3, a: Vec3, major: f64, minor: f64) -> f64 {
        let d = sub(p, o);
        let along = dot(d, a);
        let off = [
            d[0] - along * a[0],
            d[1] - along * a[1],
            d[2] - along * a[2],
        ];
        (norm(off) - major).hypot(along) - minor
    }

    /// The infinite solid double cone with apex `o`, unit axis `a` and half-angle `half`, the
    /// nappe along `a`: exact for points whose nearest point of the cone is on that nappe.
    pub fn cone(p: Vec3, o: Vec3, a: Vec3, half: f64) -> f64 {
        use crate::portable::Portable;
        let d = sub(p, o);
        let along = dot(d, a);
        let off = norm([
            d[0] - along * a[0],
            d[1] - along * a[1],
            d[2] - along * a[2],
        ]);
        off * half.pcos() - along * half.psin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Frame, Primitive};
    use crate::portable::Portable;
    use std::f64::consts::PI;

    #[test]
    fn integrate_and_brent_reach_rounding() {
        let v = integrate(|x| x.psin(), 0.0, PI);
        assert!((v - 2.0).abs() < 1e-14, "{v}");
        let r = brent(|x| x * x - 2.0, 0.0, 2.0, 1e-15).unwrap();
        assert!((r - 2f64.sqrt()).abs() < 1e-15, "{r}");
        let x = newton(|[a, b]| [a * a + b * b - 4.0, a - b], [1.0, 1.2], 1e-14).unwrap();
        assert!((x[0] - 2f64.sqrt()).abs() < 1e-13, "{x:?}");
    }

    /// A ring's outer rim, the circle where a disc's top meets its side, rounded by a ball of
    /// radius `r`: the ball's centre runs round a circle of radius `R − r`, and the volume it takes
    /// off is Pappus's theorem on the quarter-square-less-quarter-disc section.
    #[test]
    fn a_round_rim_takes_off_what_pappus_says() {
        let (big, r, h) = (10.0, 2.0, 5.0);
        let c = big - r;
        let spine = Spine::sample(
            |t| {
                let (s, co) = t.psin_cos();
                (
                    [c * co, c * s, h - r],
                    [-c * s, c * co, 0.0],
                    [[co, s, 0.0], [0.0, 0.0, 1.0]],
                )
            },
            0.0,
            2.0 * PI,
            PIECES,
            true,
        );
        let sweep = Sweep {
            spine,
            section: Section::Round {
                radius: r,
                reach: r * 2f64.sqrt() * 1.000_001,
            },
            fill: false,
        };
        let base = Shape::Prim(Primitive::Cylinder {
            frame: Frame::at([0.0; 3]),
            radius: big,
            height: h,
        });
        let truth = Truth {
            base,
            sweeps: vec![sweep],
            cut: vec![],
            join: vec![],
        };
        // The section's area and its centroid, (4 − π) r² / 4 at r (10 − 3π) / (12 − 3π) out
        // from the centre toward the corner along each axis.
        let area = r * r * (1.0 - PI / 4.0);
        let off = r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
        let pappus = 2.0 * PI * (c + off) * area;
        let swept = tube_volume(
            |t| {
                let (s, co) = t.psin_cos();
                let d1 = [-c * s, c * co, 0.0];
                let d2 = [-c * co, -c * s, 0.0];
                let m = scale(add([co, s, 0.0], [0.0, 0.0, 1.0]), off * area);
                (d1, d2, area, m)
            },
            0.0,
            2.0 * PI,
        );
        assert!((swept - pappus).abs() < 1e-11, "{swept} {pappus}");
        // Points either side of the round, along the section's diagonal.
        let corner = [big, 0.0, h];
        let centre = [c, 0.0, h - r];
        let diag = scale(sub(corner, centre), 1.0 / norm(sub(corner, centre)));
        let at = |d: f64| add(centre, scale(diag, d));
        assert!(truth.contains(at(r - 1e-9)));
        assert!(!truth.contains(at(r + 1e-9)));
        assert!(!truth.contains(at(r * 1.4)));
        assert!(truth.contains([0.0, 0.0, 1.0]));
        assert!(truth.contains([c, 3.0, h - r - 0.1]));
        // Membership agrees with the closed form at points spread round the rim.
        let bx = truth.bounds().unwrap();
        for p in oracle::samples(bx, 4000) {
            let (rho, z) = (p[0].hypot(p[1]), p[2]);
            let in_disc = rho <= big && (0.0..=h).contains(&z);
            let in_corner = rho > c && z > h - r && (rho - c).hypot(z - (h - r)) > r;
            assert_eq!(truth.contains(p), in_disc && !in_corner, "{p:?}");
        }
    }

    /// A disc's rim chamfered `d` straight back on its top and its side: points either side of the
    /// cone through the two contact circles, and the same as the triangle where both faces are
    /// straight in the section.
    #[test]
    fn a_chord_cuts_a_rim_as_its_cone() {
        let (big, d, h) = (6.0, 1.0, 4.0);
        let spine = Spine::sample(
            |t| {
                let (s, co) = t.psin_cos();
                (
                    [big * co, big * s, h],
                    [-big * s, big * co, 0.0],
                    [[-d * co, -d * s, 0.0], [0.0, 0.0, -d]],
                )
            },
            0.0,
            2.0 * PI,
            PIECES,
            true,
        );
        let base = Shape::Prim(Primitive::Cylinder {
            frame: Frame::at([0.0; 3]),
            radius: big,
            height: h,
        });
        let cut = |section: Section| Truth {
            base: base.clone(),
            sweeps: vec![Sweep {
                spine: spine.clone(),
                section,
                fill: false,
            }],
            cut: vec![],
            join: vec![],
        };
        let chord = cut(Section::Chord { reach: d * 1.001 });
        // The cone through the circles of radius big − d at the top and big at h − d.
        let kept = |p: Vec3| {
            let rho = p[0].hypot(p[1]);
            rho <= big && (0.0..=h).contains(&p[2]) && (rho - (big - d)) + (p[2] - (h - d)) <= d
        };
        for p in oracle::samples(chord.bounds().unwrap(), 4000) {
            assert_eq!(chord.contains(p), kept(p), "{p:?}");
        }
        // Both faces are straight in the section here, so the triangle is the whole cut.
        let ruled = cut(Section::Ruled);
        for p in oracle::samples(chord.bounds().unwrap(), 2000) {
            assert_eq!(ruled.contains(p), chord.contains(p), "{p:?}");
        }
    }

    /// A box's top edge chamfered `d` back on both faces: the triangle's area `d²/2` along its
    /// length, and the cut's points as the plane through the contacts gives them.
    #[test]
    fn a_straight_chamfer_cuts_the_triangle() {
        let (len, d) = (8.0, 1.5);
        let spine = Spine::sample(
            |t| {
                (
                    [t, 4.0, 3.0],
                    [1.0, 0.0, 0.0],
                    [[0.0, -d, 0.0], [0.0, 0.0, -d]],
                )
            },
            0.0,
            len,
            8,
            false,
        );
        let truth = Truth {
            base: Shape::Prim(Primitive::Box {
                frame: Frame::at([0.0; 3]),
                size: [len, 4.0, 3.0],
            }),
            sweeps: vec![Sweep {
                spine,
                section: Section::Ruled,
                fill: false,
            }],
            cut: vec![],
            join: vec![],
        };
        let v = tube_volume(
            |_| {
                (
                    [1.0, 0.0, 0.0],
                    [0.0; 3],
                    d * d / 2.0,
                    [0.0, -d * d * d / 6.0, -d * d * d / 6.0],
                )
            },
            0.0,
            len,
        );
        assert!((v - len * d * d / 2.0).abs() < 1e-12);
        for p in oracle::samples(truth.bounds().unwrap(), 4000) {
            let in_box = (0.0..=len).contains(&p[0])
                && (0.0..=4.0).contains(&p[1])
                && (0.0..=3.0).contains(&p[2]);
            let cut = (4.0 - p[1]) + (3.0 - p[2]) < d;
            assert_eq!(truth.contains(p), in_box && !cut, "{p:?}");
        }
    }

    /// A box's top edge blended by the conic whose corner is the edge and whose weight is
    /// `cos 45°`: the quarter circle of radius `d` tangent to both faces, so the cut is what a
    /// round of `d` takes off.
    #[test]
    fn a_conic_at_a_square_edge_with_the_circles_weight_cuts_the_round() {
        let (len, d) = (8.0, 1.5);
        let spine = Spine::sample(
            |t| {
                (
                    [t, 4.0, 3.0],
                    [1.0, 0.0, 0.0],
                    [[0.0, -d, 0.0], [0.0, 0.0, -d]],
                )
            },
            0.0,
            len,
            8,
            false,
        );
        let truth = Truth {
            base: Shape::Prim(Primitive::Box {
                frame: Frame::at([0.0; 3]),
                size: [len, 4.0, 3.0],
            }),
            sweeps: vec![Sweep {
                spine,
                section: Section::Conic {
                    apex: [0.0, 0.0],
                    weight: (PI / 4.0).pcos(),
                    reach: d * 1.5,
                },
                fill: false,
            }],
            cut: vec![],
            join: vec![],
        };
        for p in oracle::samples(truth.bounds().unwrap(), 4000) {
            let in_box = (0.0..=len).contains(&p[0])
                && (0.0..=4.0).contains(&p[1])
                && (0.0..=3.0).contains(&p[2]);
            let (u, v) = (p[1] - (4.0 - d), p[2] - (3.0 - d));
            let cut = u > 0.0 && v > 0.0 && u.hypot(v) > d;
            assert_eq!(truth.contains(p), in_box && !cut, "{p:?}");
        }
    }
}
