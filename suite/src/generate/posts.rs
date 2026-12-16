//! Square posts on a ball and square holes in it: the unblended post, ball ∪ post, whose measures
//! the suite works by its own quadrature over the post's square; and their feet and rims blended,
//! each wall's blend turned about the axis square to the wall.

use super::*;
use crate::portable::Portable;
use crate::profile::{gn_center_radius, gn_equal_area_w};
use crate::swept::{integrate, integrate2};

mod corner;

/// `fillets/posts-on-a-ball`, the unblended post first: a ball of radius R about the origin and a
/// square post standing on it, from a floor inside the ball to above its top: centred on the
/// pole, off centre, along the seam's half plane (y = 0, x > 0), or with a wall 10⁻² to 0 from
/// the pole. The post's floor lies inside the ball everywhere, so the shared solid is the column
/// over the square from the floor up to the sphere: its volume is `∬ (w − z₀) dA` with
/// `w = √(R² − x² − y²)`, and its area the floor, the cap `∬ R/w dA` and each wall's
/// `∫ (w − z₀) ds`: the cap by an elementary antiderivative, the rest by the suite's own
/// quadrature.
pub(super) fn post_on_a_ball(r: &mut Rng) -> (Primitive, Primitive, Exact) {
    let big = r.range(5.0, 10.0);
    let floor = 0.3 * big;
    let side = big * r.range(0.2, 0.5);
    let half = side / 2.0;
    let (x0, y0) = match r.turn(4) {
        0 => (-half, -half),
        1 => {
            // Off centre, its far corner well inside the circle where the floor meets the ball.
            let reach = 0.9 * (big * big - floor * floor).sqrt() - side * std::f64::consts::SQRT_2;
            let (sn, co) = r.range(0.0, TAU).psin_cos();
            let d = r.range(0.2, 1.0) * reach;
            (d * co - half, d * sn - half)
        }
        2 => (big * r.range(0.1, 0.3), -half),
        _ => (
            [1e-2, 1e-3, 1e-4, 1e-6, 0.0][(r.next_u64() % 5) as usize],
            -half,
        ),
    };
    let (x1, y1) = (x0 + side, y0 + side);
    let top = big + r.range(1.0, 5.0);
    let w = |x: f64, y: f64| (big * big - x * x - y * y).sqrt();
    let volume = integrate2(|x, y| w(x, y) - floor, [x0, x1], [y0, y1]);
    let cap = big * over_square(big, [x0, x1], [y0, y1]);
    let walls = integrate(|y| w(x0, y) - floor, y0, y1)
        + integrate(|y| w(x1, y) - floor, y0, y1)
        + integrate(|x| w(x, y0) - floor, x0, x1)
        + integrate(|x| w(x, y1) - floor, x0, x1);
    let ball = Primitive::Sphere {
        frame: Frame::at([0.0; 3]),
        radius: big,
    };
    let post = axis_box([x0, y0, floor], [x1, y1, top]);
    let exact = Exact {
        intersection_volume: Some(volume),
        intersection_area: Some(side * side + cap + walls),
        distance: None,
        betti_union: Some([1, 0, 0]),
        betti_difference: Some([1, 0, 0]),
        variant: Some("fillets/posts-on-a-ball"),
        ..Default::default()
    };
    (ball, post, exact)
}

/// A curve in the plane through the turning axis over [0, 1]: its point and derivative at `t`.
type Curve<'a> = &'a dyn Fn(f64) -> ([f64; 2], [f64; 2]);

/// The cap of the sphere of radius `big` over the rectangle `xs` × `ys` and the four walls of the
/// column over it from `floor` up to the sphere, as [`post_on_a_ball`] works them.
fn cap_and_walls(big: f64, floor: f64, xs: [f64; 2], ys: [f64; 2]) -> (f64, f64) {
    let w = |x: f64, y: f64| (big * big - x * x - y * y).sqrt() - floor;
    let walls = integrate(|y| w(xs[0], y) + w(xs[1], y), ys[0], ys[1])
        + integrate(|x| w(x, ys[0]) + w(x, ys[1]), xs[0], xs[1]);
    (big * over_square(big, xs, ys), walls)
}

/// `∬ dA/√(R² − x² − y²)` over a rectangle inside the circle of radius R, by the elementary
/// antiderivative `x·asin(y/√(R² − x²)) + y·asin(x/√(R² − y²)) − R·atan(xy/(R·√(R² − x² − y²)))`,
/// whose mixed second derivative is the integrand.
fn over_square(big: f64, xs: [f64; 2], ys: [f64; 2]) -> f64 {
    let f = |x: f64, y: f64| {
        let w = (big * big - x * x - y * y).sqrt();
        x * (y / (big * big - x * x).sqrt()).pasin() + y * (x / (big * big - y * y).sqrt()).pasin()
            - big * (x * y / (big * w)).patan()
    };
    f(xs[1], ys[1]) - f(xs[0], ys[1]) - f(xs[1], ys[0]) + f(xs[0], ys[0])
}

/// A wall of a square post standing on the ball, or of a square hole cut into it. Each is worked
/// in its own frame, where the wall is the plane `X = X0`, the post or the hole lies on the side
/// `X > X0`, and the side faces are the planes `Y = Y0` and `Y = Y1`: the ball and the wall are
/// then both turned into themselves about the X axis, and the blend along the wall's edge with the
/// ball is the blend of one plane section, turned.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wall {
    XLow,
    XHigh,
    YLow,
    YHigh,
}

impl Wall {
    /// The point or direction `v` of the wall's frame where it lies: a quarter turn, a half turn
    /// or none about the z axis.
    fn place(self, v: Vec3) -> Vec3 {
        let [x, y, z] = v;
        match self {
            Wall::XLow => [x, y, z],
            Wall::XHigh => [-x, -y, z],
            Wall::YLow => [-y, x, z],
            Wall::YHigh => [y, -x, z],
        }
    }

    /// `X0` and the side faces' `[Y0, Y1]` in the wall's frame, for the square from `lo` to `hi`.
    fn frame(self, lo: [f64; 2], hi: [f64; 2]) -> (f64, [f64; 2]) {
        match self {
            Wall::XLow => (lo[0], [lo[1], hi[1]]),
            Wall::XHigh => (-hi[0], [-hi[1], -lo[1]]),
            Wall::YLow => (lo[1], [-hi[0], -lo[0]]),
            Wall::YHigh => (-hi[1], [lo[0], hi[0]]),
        }
    }

    /// The box from `lo` to `hi` in the wall's frame, where it lies.
    fn place_box(self, lo: Vec3, hi: Vec3) -> Primitive {
        let (a, b) = (self.place(lo), self.place(hi));
        axis_box(
            [0, 1, 2].map(|k| a[k].min(b[k])),
            [0, 1, 2].map(|k| a[k].max(b[k])),
        )
    }
}

/// One wall's edge with the ball of radius `big` about the origin, in the wall's frame, blended
/// by a size `r`: the foot of a post, where the blend fills, or the rim of a hole, where it takes
/// off. In each plane through the X axis, `s` the distance from it, the edge is the point
/// `(X0, s_e)`, `s_e = √(R² − X0²)`, and a ball of radius `r` touching the wall on the side away
/// from the post or the hole has its centre at `(X0 − r, s_c)`, `s_c = √((R ± r)² − (X0 − r)²)`:
/// `R + r` out from the ball's centre at a post's foot, `R − r` inside it at a hole's rim.
/// At each end, by `ys[0]` and by `ys[1]`, the blend either runs on and is cut by the side face's
/// plane (`None` in `stops`) or, where the side wall is rounded too in the same call, stops at the
/// plane through the X axis at the angle given (about the X axis from Y toward Z), past which the
/// corner's piece of [`corner::Corner`] takes over.
#[derive(Clone, Copy, Debug)]
struct Foot {
    big: f64,
    x0: f64,
    ys: [f64; 2],
    r: f64,
    hole: bool,
    wall: Wall,
    stops: [Option<f64>; 2],
}

impl Foot {
    /// 1 at a post's foot, −1 at a hole's rim.
    fn k(&self) -> f64 {
        if self.hole { -1.0 } else { 1.0 }
    }

    fn edge(&self) -> f64 {
        (self.big * self.big - self.x0 * self.x0).sqrt()
    }

    fn centre(&self) -> f64 {
        ((self.big + self.k() * self.r).ppowi(2) - (self.x0 - self.r).ppowi(2)).sqrt()
    }

    /// The ball's contact with the sphere, on the line from the ball's centre to the origin.
    fn sphere_contact(&self) -> [f64; 2] {
        let f = self.big / (self.big + self.k() * self.r);
        [(self.x0 - self.r) * f, self.centre() * f]
    }

    /// The angles about the X axis a point at `s` from it turns between: from the end by `Y1`
    /// to the end by `Y0`, at each the side face's plane, `acos(Y/s)`, or the stop.
    fn span(&self, s: f64) -> [f64; 2] {
        let at =
            |i: usize| self.stops[i].unwrap_or_else(|| (self.ys[i] / s).clamp(-1.0, 1.0).pacos());
        [at(1), at(0)]
    }

    /// `g(s) = s·(acos(Y0/s) − acos(Y1/s))`, or with a stop's angle for an end's: summed over a
    /// region of the plane through the X axis, the volume the region makes turned between the
    /// ends, above `z = 0`.
    fn turned(&self, s: f64) -> f64 {
        let [lo, hi] = self.span(s);
        s * (hi - lo)
    }

    /// What the round fills (or takes off) between the side faces. In the plane at angle θ about
    /// the X axis the section lies between the sphere `s = √(R² − x²)` and the ball's arc, from
    /// the sphere's contact to the wall; each point of it at `s` runs round from `θ = acos(Y1/s)`
    /// to `acos(Y0/s)`, so the volume is `∬ g(s) ds dx`, with x along the ball's arc as
    /// `X0 − r + r·sin φ`, so the integrand stays smooth, by the suite's quadrature.
    fn fill(&self) -> f64 {
        self.fill_by(|s| self.turned(s))
    }

    /// [`Foot::fill`] with the weight `f(s)` in place of `g(s)`.
    fn fill_by(&self, f: impl Fn(f64) -> f64) -> f64 {
        let (big, x0, r, k) = (self.big, self.x0, self.r, self.k());
        let sc = self.centre();
        let xc = x0 - r;
        let phi0 = ((self.sphere_contact()[0] - xc) / r).pasin();
        integrate(
            |phi| {
                let (sn, co) = phi.psin_cos();
                let x = xc + r * sn;
                let (sphere, arc) = ((big * big - x * x).sqrt(), sc - k * r * co);
                let (lo, hi) = if self.hole {
                    (arc, sphere)
                } else {
                    (sphere, arc)
                };
                r * co * integrate(&f, lo, hi.max(lo))
            },
            phi0,
            FRAC_PI_2,
        )
    }

    /// The circle of radius `rad` in the plane `X = at` as a spine, run `margin` past both side
    /// faces, each sample's sides given by `sides(cos t, sin t)`, all placed where the wall lies.
    fn spine(
        &self,
        at: f64,
        rad: f64,
        margin: f64,
        sides: impl Fn(f64, f64) -> [Vec3; 2],
    ) -> crate::swept::Spine {
        let [y0, y1] = self.ys;
        let t0 = self.stops[1].unwrap_or(((y1 + margin) / rad).clamp(-1.0, 1.0).pacos());
        let t1 = self.stops[0].unwrap_or(((y0 - margin) / rad).clamp(-1.0, 1.0).pacos());
        let w = self.wall;
        crate::swept::Spine::sample(
            |t| {
                let (sn, co) = t.psin_cos();
                (
                    w.place([at, rad * co, rad * sn]),
                    w.place([0.0, -rad * sn, rad * co]),
                    sides(co, sn).map(|v| w.place(v)),
                )
            },
            t0,
            t1,
            512,
            false,
        )
    }

    /// The round as a sweep: the ball's centre on the circle of radius `s_c` in the plane
    /// `X = X0 − r`, its sides toward the wall and toward the sphere.
    fn round_sweep(&self) -> crate::swept::Sweep {
        let (big, r, k) = (self.big, self.r, self.k());
        let sc = self.centre();
        let q = big + k * r;
        let xc = self.x0 - r;
        crate::swept::Sweep {
            spine: self.spine(xc, sc, 2.0 * r, |co, sn| {
                [
                    [1.0, 0.0, 0.0],
                    [-k * xc / q, -k * sc * co / q, -k * sc * sn / q],
                ]
            }),
            section: crate::swept::Section::Round {
                radius: r,
                reach: r.phypot(sc - self.edge()) * 1.01,
            },
            fill: !self.hole,
        }
    }

    /// A cut along the edge's circle whose contacts are `a` and `q` in each plane through the X
    /// axis, with the section given.
    fn edge_sweep(
        &self,
        a: [f64; 2],
        q: [f64; 2],
        section: crate::swept::Section,
    ) -> crate::swept::Sweep {
        let e = [self.x0, self.edge()];
        let margin = 2.0 * (a[1] - e[1]).abs().max((q[0] - e[0]).phypot(q[1] - e[1]));
        crate::swept::Sweep {
            spine: self.spine(e[0], e[1], margin, |co, sn| {
                let side = |p: [f64; 2]| [p[0] - e[0], (p[1] - e[1]) * co, (p[1] - e[1]) * sn];
                [side(a), side(q)]
            }),
            section,
            fill: !self.hole,
        }
    }

    /// What closes the blend past each side face, `m` its size: at a post's foot, the air past
    /// the face is cut away; at a hole's rim, the ball past the face is joined back, on both
    /// sides of the wall's plane, since a cut's section reaches past that plane over the hole
    /// and past the side face the ball is solid there too. The cut or the joined part, as
    /// `(cut, join)`.
    fn ends(&self, m: f64) -> (Vec<Shape>, Vec<Shape>) {
        let (big, x0) = (self.big, self.x0);
        let [y0, y1] = self.ys;
        let ball: Shape = Primitive::Sphere {
            frame: Frame::at([0.0; 3]),
            radius: big,
        }
        .into();
        // Past the side faces the closing reaches over the wall's plane on both sides: a post's
        // round runs on past the side face, so its cut reaches into the air beyond; at a hole's
        // rim a cut's section reaches over the hole, and the ball is solid there too.
        let over = 3.0 * m;
        let past = |lo: f64, hi: f64| {
            let b = self
                .wall
                .place_box([x0 - 3.0 * m, lo, 0.0], [x0 + over, hi, big + 2.0 * m]);
            if self.hole {
                Shape::bool(Op::Intersection, b, ball.clone())
            } else {
                Shape::bool(Op::Difference, b, ball.clone())
            }
        };
        let mut parts = vec![];
        if self.stops[1].is_none() {
            parts.push(past(y1, y1 + 4.0 * m));
        }
        if self.stops[0].is_none() {
            parts.push(past(y0 - 4.0 * m, y0));
        }
        if self.hole {
            (vec![], parts)
        } else {
            (parts, vec![])
        }
    }

    /// The edge's point, a cut's contact `d` straight from it on the wall, up the post or down
    /// the hole, and the chord `d` from it on the sphere, `2·asin(d/2R)` round the circle, away
    /// from the post or the hole, in the plane through the X axis.
    fn chamfer_points(&self, d: f64) -> ([f64; 2], [f64; 2], [f64; 2]) {
        let (big, x0) = (self.big, self.x0);
        let se = self.edge();
        let turn = 2.0 * (d / (2.0 * big)).pasin();
        let (sn, co) = (se.patan2(x0) + turn).psin_cos();
        ([x0, se], [x0, se + self.k() * d], [big * co, big * sn])
    }

    /// The region between the edge `e` and the curve `b(t)`, `t` in [0, 1], whose ends are the
    /// contacts on the wall and on the sphere, as straight segments from `e`, turned between the
    /// side faces: by the collapsed square `e + u·(b(t) − e)`, whose Jacobian is `u` times the
    /// cross product of `b − e` with `b′` (M. G. Duffy, SIAM J. Numer. Anal. 19, 1982,
    /// pp. 1260–1262). `b` gives the point and its derivative. The Jacobian keeps its sign: where
    /// the curve turns back as seen from `e`, as a hole's conic does near the sphere, what it
    /// sweeps twice cancels, and the sum is the region the closed loop bounds.
    /// Each point is weighed by `f(s)`, `g(s)` for the volume.
    fn fan_by(
        &self,
        e: [f64; 2],
        b: impl Fn(f64) -> ([f64; 2], [f64; 2]),
        f: impl Fn(f64) -> f64,
    ) -> f64 {
        integrate2(
            |t, u| {
                let (p, dp) = b(t);
                let v = [p[0] - e[0], p[1] - e[1]];
                u * (v[0] * dp[1] - v[1] * dp[0]) * f(e[1] + u * v[1])
            },
            [0.0, 1.0],
            [0.0, 1.0],
        )
        .abs()
    }

    /// The circle's segment between the chord from the edge to the sphere's point `q` and the
    /// arc between them, turned between the side faces: in polar form about the origin, between
    /// the chord `ρ = h/cos(φ − φ_m)` and the circle.
    /// Each point is weighed by `f(s)`, `g(s)` for the volume.
    fn segment_by(&self, q: [f64; 2], f: impl Fn(f64) -> f64) -> f64 {
        let big = self.big;
        let pe = self.edge().patan2(self.x0);
        let turn = q[1].patan2(q[0]) - pe;
        let (h, pm) = (big * (turn / 2.0).pcos(), pe + turn / 2.0);
        integrate(
            |phi| {
                let sn = phi.psin();
                let from = h / (phi - pm).pcos();
                integrate(|rho| rho * f(rho * sn), from, big)
            },
            pe,
            pe + turn,
        )
    }

    /// What a cut from the wall's contact `a` to the sphere's `q` along `b` fills (or takes off)
    /// between the side faces: the fan from the edge, less the segment the sphere bulges into it
    /// at a post's foot, or with the segment it bulges out by at a hole's rim.
    fn cut_fill(&self, q: [f64; 2], b: impl Fn(f64) -> ([f64; 2], [f64; 2])) -> f64 {
        self.cut_fill_by(q, b, |s| self.turned(s))
    }

    /// [`Foot::cut_fill`] with the weight `f(s)` in place of `g(s)`.
    fn cut_fill_by(
        &self,
        q: [f64; 2],
        b: impl Fn(f64) -> ([f64; 2], [f64; 2]),
        f: impl Fn(f64) -> f64,
    ) -> f64 {
        let e = [self.x0, self.edge()];
        self.fan_by(e, b, &f) - self.k() * self.segment_by(q, &f)
    }

    /// The weight that gives, summed over a section, the area it cuts from the two side faces'
    /// planes: in the plane `y = Y` a point at `s` lies at height `√(s² − Y²)`, whose rate in `s`
    /// is `s/√(s² − Y²)`; a plane farther than `s` from the axis cuts nothing there.
    fn ends_weight(&self, s: f64) -> f64 {
        self.ys
            .iter()
            .zip(self.stops)
            .filter(|(y, stop)| stop.is_none() && y.abs() < s)
            .map(|(y, _)| s / (s * s - y * y).sqrt())
            .sum()
    }

    /// The change a blend makes to the solid's area: the blend's own face, the curve from the
    /// wall's contact `a` to the sphere's `q` turned between the side faces, `∫ |b′| g(s) dt`
    /// (Pappus's theorem, each piece of the curve turned through `g(s)/s`); less the strips it
    /// takes from the wall, `∫ g(s) ds` between the edge and `a`, and from the sphere, `∫ R g(R
    /// sin φ) dφ` between the edge and `q`; with what its section cuts from the side faces'
    /// planes, where it runs on and is cut (at a hole's rim, what the ball joined back leaves).
    /// `b` gives the curve's point and derivative over [0, 1]; `None` is the round.
    fn area_change(&self, cut: Option<(f64, Curve)>) -> f64 {
        let (big, x0, r, k) = (self.big, self.x0, self.r, self.k());
        let se = self.edge();
        let (a, q, face, ends) = match cut {
            None => {
                let sc = self.centre();
                let xc = x0 - r;
                let q = self.sphere_contact();
                let phi0 = ((q[0] - xc) / r).pasin();
                let face = integrate(
                    |phi| r * self.turned(sc - k * r * phi.pcos()),
                    phi0,
                    FRAC_PI_2,
                );
                ([x0, sc], q, face, self.fill_by(|s| self.ends_weight(s)))
            }
            Some((d, b)) => {
                let (_, a, q) = self.chamfer_points(d);
                let face = integrate(
                    |t| {
                        let (p, dp) = b(t);
                        dp[0].phypot(dp[1]) * self.turned(p[1])
                    },
                    0.0,
                    1.0,
                );
                (a, q, face, self.cut_fill_by(q, b, |s| self.ends_weight(s)))
            }
        };
        let wall = integrate(|s| self.turned(s), se.min(a[1]), se.max(a[1]));
        let (pe, pq) = (se.patan2(x0), q[1].patan2(q[0]));
        let sphere = integrate(
            |p| big * self.turned(big * p.psin()),
            pe.min(pq),
            pe.max(pq),
        );
        face - wall - sphere + ends
    }

    /// A chamfer's fill of `d` between the side faces: the triangle on the edge and the two
    /// contacts, and the segment.
    fn chamfer_fill(&self, d: f64) -> f64 {
        let (_, a, q) = self.chamfer_points(d);
        let dq = [q[0] - a[0], q[1] - a[1]];
        self.cut_fill(q, |t| ([a[0] + t * dq[0], a[1] + t * dq[1]], dq))
    }

    /// A conic blend of setback `d` and shoulder `rho`: its contacts the chamfer's, its corner
    /// where the wall's line meets the sphere's tangent at its contact, `p·q = R²`, and its
    /// weight `rho/(1 − rho)`. The corner and the weight.
    fn conic(&self, d: f64, rho: f64) -> ([f64; 2], f64) {
        let (_, _, q) = self.chamfer_points(d);
        let x0 = self.x0;
        let apex = [x0, (self.big * self.big - x0 * q[0]) / q[1]];
        (apex, rho / (1.0 - rho))
    }

    /// The conic arc of [`Foot::conic`] from the wall's contact to the sphere's, at `t`, with
    /// its derivative: `(t̄²a + 2w·t·t̄·c + t²q) / (t̄² + 2w·t·t̄ + t²)`.
    fn conic_at(&self, d: f64, rho: f64, t: f64) -> ([f64; 2], [f64; 2]) {
        let (_, a, q) = self.chamfer_points(d);
        let (c, w) = self.conic(d, rho);
        let tb = 1.0 - t;
        let den = tb * tb + 2.0 * w * t * tb + t * t;
        let dden = -2.0 * tb + 2.0 * w * (tb - t) + 2.0 * t;
        let num = [0, 1].map(|k| tb * tb * a[k] + 2.0 * w * t * tb * c[k] + t * t * q[k]);
        let dnum = [0, 1].map(|k| -2.0 * tb * a[k] + 2.0 * w * (tb - t) * c[k] + 2.0 * t * q[k]);
        (
            [num[0] / den, num[1] / den],
            [0, 1].map(|k| (dnum[k] * den - num[k] * dden) / (den * den)),
        )
    }

    fn conic_fill(&self, d: f64, rho: f64) -> f64 {
        let (_, _, q) = self.chamfer_points(d);
        self.cut_fill(q, |t| self.conic_at(d, rho, t))
    }

    /// The conic's section: its corner in the coordinates of the sides `a − e` and `q − e`,
    /// where it lies on the wall's line, `(s_T − s_e)/(±d)` of the first.
    fn conic_section(&self, d: f64, rho: f64) -> crate::swept::Section {
        let (c, weight) = self.conic(d, rho);
        crate::swept::Section::Conic {
            apex: [(c[1] - self.edge()) / (self.k() * d), 0.0],
            weight,
            reach: d * 1.01,
        }
    }
}

/// `fillets/posts-on-a-ball`, one wall's foot chamfered: a square post of [`post_on_a_ball`],
/// centred, off centre or with its wall 10⁻² to 0 from the pole, its wall `x = x0` chamfered by
/// `d` where it meets the ball. The sphere and the wall are both turned into themselves about the
/// x axis, so the chamfer is the cut in each plane through that axis, turned, its contacts the
/// straight distance `d` from the edge up the wall and on the sphere: the cone through the two
/// contact circles, by the suite's quadrature over the section. The contact on the wall lies
/// farther from that axis than the edge, so near each end of the edge it runs off the wall before
/// the edge ends: the cut may be refused, or cut as if the wall ran on, and then cut by the side
/// face at its end.
pub(super) fn post_foot_chamfer(r: &mut Rng) -> Drawn {
    let big = r.range(5.0, 10.0);
    let floor = 0.3 * big;
    let side = big * r.range(0.25, 0.45);
    let half = side / 2.0;
    let x0 = match r.turn(3) {
        0 => -half,
        1 => -big * r.range(0.1, 0.3),
        _ => [1e-2, 1e-3, 1e-6, 0.0][(r.next_u64() % 4) as usize],
    };
    let y0 = r.range(-0.2, 0.2) * big - half;
    let ys = [y0, y0 + side];
    let d = side * r.range(0.1, 0.3);
    let foot = Foot {
        big,
        x0,
        ys,
        r: d,
        hole: false,
        wall: Wall::XLow,
        stops: [None, None],
    };
    let top = big + r.range(1.0, 5.0);
    let w = |x: f64, y: f64| (big * big - x * x - y * y).sqrt();
    let shared = integrate2(|x, y| w(x, y) - floor, [x0, x0 + side], ys);
    let ball = Primitive::Sphere {
        frame: Frame::at([0.0; 3]),
        radius: big,
    };
    let post = axis_box([x0, ys[0], floor], [x0 + side, ys[1], top]);
    let base_v = ball.volume() + post.volume() - shared;
    let base = Shape::bool(Op::Union, Shape::from(ball), Shape::from(post));
    let ym = r.range(0.3, 0.7) * side + ys[0];
    let edge = [x0, ym, w(x0, ym)];
    let (_, a, q) = foot.chamfer_points(d);
    let (cut, join) = foot.ends(d);
    // The faces: the sphere less the cap under the post, the post's top and its walls above the
    // sphere; then the chamfer's change.
    let (cap, walls) = cap_and_walls(big, floor, [x0, x0 + side], ys);
    let base_a = 4.0 * PI * big * big - cap + side * side + 4.0 * side * (top - floor) - walls;
    let dq = [q[0] - a[0], q[1] - a[1]];
    let line = |t: f64| ([a[0] + t * dq[0], a[1] + t * dq[1]], dq);
    let exact = Exact {
        result_volume: Some(base_v + foot.chamfer_fill(d)),
        result_area: Some(base_a + foot.area_change(Some((d, &line)))),
        truth: Some(crate::swept::Truth {
            base: base.clone(),
            sweeps: vec![foot.edge_sweep(a, q, crate::swept::Section::Chord { reach: d * 1.01 })],
            cut,
            join,
        }),
        chain: Some(vec![Step::Act(super::rolling::blend(
            Act::Chamfer,
            vec![edge],
            d,
            vec![],
        ))]),
        variant: Some("chamfers/posts-on-a-ball"),
        // The wall's contact runs off the wall near each end: refused, or cut as if it ran on.
        at_limit: Some(AtLimit::Formed),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

impl Foot {
    /// The wall's frame coordinates `(X, Y)` of the point `p` of the plane, where the wall lies.
    fn local(&self, p: [f64; 2]) -> [f64; 2] {
        let (ex, ey) = (
            self.wall.place([1.0, 0.0, 0.0]),
            self.wall.place([0.0, 1.0, 0.0]),
        );
        [p[0] * ex[0] + p[1] * ex[1], p[0] * ey[0] + p[1] * ey[1]]
    }

    /// The top of a post's round, run on, over the point `u = X0 − X` out from the wall and at
    /// `Y` in the wall's frame, between the sphere's contact and the wall: the section's arc
    /// `S = s_c − √(r² − (r − u)²)` turned about the X axis, at the height `√(S² − Y²)`; with its
    /// area over the plan, `S·√(1 + S′²)/Z` for `√(1 + S′²) = r/√(r² − (r − u)²)`. Taken from `u`
    /// itself, `√(u(2r − u))`, so that the root keeps its digits at the wall.
    fn crown(&self, u: f64, y: f64) -> (f64, f64) {
        let r = self.r;
        let d = (u * (2.0 * r - u)).max(0.0).sqrt();
        let s = self.centre() - d;
        let z = (s * s - y * y).sqrt();
        (z, s * r / (d * z))
    }

    /// The area of the round's end face in the side face's plane at the end by `ys[e]`, where it
    /// runs on and is cut: as [`Foot::ends_weight`] weighs it, for that end alone.
    fn end_face(&self, e: usize) -> f64 {
        let y = self.ys[e];
        self.fill_by(|s| {
            if y.abs() < s {
                s / (s * s - y * y).sqrt()
            } else {
                0.0
            }
        })
    }
}

/// What a post's feet rounded on walls `a` and `b`, meeting at the corner by `a.ys[ea]`, add
/// there mitered, over both rounds run on and cut by the side faces: each round
/// runs on past the corner and the result keeps what both fill, so outside the corner, the
/// quadrant beyond both walls, the fill reaches the lower of the two rounds' tops. With `u` out
/// from wall a and `v` out from wall b, over `0 ≤ u ≤ X0 − X_q` and `0 ≤ v` alike (each round
/// from its wall to its sphere's contact), `∬ (min(Z_a, Z_b) − w) du dv` for the volume and, for
/// the area, the lower top's over the plan less the sphere's, `R/w`, it covers. Each square root
/// at a wall is taken out by `u = U t²`, and each line `v` at fixed `u` split where the tops
/// cross, the crease. The two rounds meet the post's corner upright at heights that differ where
/// the walls stand at different distances from the ball's centre (`z_a² − z_b² = 2r(X0_a −
/// X0_b)` at one radius), so where one round's top on its side face's plane, `v = 0` for a's,
/// stands above the other's run on there, the part of its end face between the two stays: the
/// area holds `∫ max(0, Z_a − Z_b) du` along `v = 0` and the like along `u = 0`. The end faces
/// whole, which the rounds run on no longer cut there, are the caller's to take off. As
/// `(volume, area of the tops, area of the end faces' parts that stay)`.
fn post_miter(a: &Foot, ea: usize, b: &Foot) -> (f64, f64, f64) {
    let big = a.big;
    let p = a.wall.place([a.x0, a.ys[ea], 0.0]);
    let (oa, ob) = (
        a.wall.place([-1.0, 0.0, 0.0]),
        b.wall.place([-1.0, 0.0, 0.0]),
    );
    let (ua, ub) = (a.x0 - a.sphere_contact()[0], b.x0 - b.sphere_contact()[0]);
    // The two tops, the sphere and their areas over the plan at (u, v).
    let at = |u: f64, v: f64| {
        let q = [p[0] + u * oa[0] + v * ob[0], p[1] + u * oa[1] + v * ob[1]];
        let (la, lb) = (a.local(q), b.local(q));
        let (za, ga) = a.crown(u, la[1]);
        let (zb, gb) = b.crown(v, lb[1]);
        let w = (big * big - q[0] * q[0] - q[1] * q[1]).sqrt();
        (za, ga, zb, gb, w, big / w)
    };
    let diff = |u: f64, v: f64| {
        let (za, _, zb, _, _, _) = at(u, v);
        za - zb
    };
    // Where a line of fixed t crosses the crease, in τ.
    let crossings = |u: f64| -> Vec<f64> {
        let n = 32;
        let f = |tau: f64| diff(u, ub * tau * tau);
        (0..n)
            .filter_map(|i| {
                let (x, y) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
                ((f(x) > 0.0) != (f(y) > 0.0)).then(|| crate::swept::brent(f, x, y, 1e-15).unwrap())
            })
            .collect()
    };
    let line = |t: f64| {
        let u = ua * t * t;
        let mut cuts = vec![0.0, 1.0];
        cuts.extend(crossings(u));
        cuts.sort_by(f64::total_cmp);
        let mut out = [0.0; 2];
        for c in cuts.windows(2) {
            let f = |tau: f64, k: usize| {
                let v = ub * tau * tau;
                let (za, ga, zb, gb, w, gw) = at(u, v);
                assert!(
                    za.min(zb) >= w - 1e-9 * big,
                    "each round's top over the sphere"
                );
                let jac = 2.0 * ub * tau;
                if k == 0 {
                    (za.min(zb) - w) * jac
                } else {
                    ((if za < zb { ga } else { gb }) - gw) * jac
                }
            };
            out[0] += integrate(|tau| f(tau, 0), c[0], c[1]);
            out[1] += integrate(|tau| f(tau, 1), c[0], c[1]);
        }
        out.map(|x| x * 2.0 * ua * t)
    };
    // Split t where the crease meets the quadrant's sides v = 0 and v = U_b.
    let mut cuts = vec![0.0, 1.0];
    for tau in [0.0, 1.0] {
        let f = |t: f64| diff(ua * t * t, ub * tau * tau);
        let n = 32;
        for i in 0..n {
            let (x, y) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            if (f(x) > 0.0) != (f(y) > 0.0) {
                cuts.push(crate::swept::brent(f, x, y, 1e-15).unwrap());
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    let mut out = [0.0; 2];
    for c in cuts.windows(2) {
        out[0] += integrate(|t| line(t)[0], c[0], c[1]);
        out[1] += integrate(|t| line(t)[1], c[0], c[1]);
    }
    // What stays of each end face: `∫₀^U max(0, h(x)) dx` under `x = U s²`, split where `h`
    // changes sign.
    let stays = |h: &dyn Fn(f64) -> f64, big_u: f64| {
        let g = |s: f64| h(big_u * s * s);
        let n = 64;
        let mut cuts = vec![0.0, 1.0];
        for i in 0..n {
            let (x, y) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            if (g(x) > 0.0) != (g(y) > 0.0) {
                cuts.push(crate::swept::brent(g, x, y, 1e-15).unwrap());
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.windows(2)
            .map(|c| integrate(|s| g(s).max(0.0) * 2.0 * big_u * s, c[0], c[1]))
            .sum::<f64>()
    };
    let steps = stays(&|u| diff(u, 0.0), ua) + stays(&|v| -diff(0.0, v), ub);
    (out[0], out[1], steps)
}

/// How a post's feet are blended.
#[derive(Clone, Copy, Debug, PartialEq)]
enum FootBlend {
    /// `fillet`, every wall named at one radius.
    Round,
    /// `fillet_radii`, each wall at its own radius.
    Radii,
    /// `fillet_setback` at the setback given: no corner has three named edges, so it is `fillet`.
    Setback(f64),
    /// `fillet_g2` at the center radius given, the walls' radius its tangent offset.
    G2(f64),
}

/// What meets a rounded wall at one end of its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PostEnd {
    /// No other rounded wall: the round runs on and is cut by the side face's plane, at a vertex
    /// with one named edge. The ball rides no edge there, not even the post's upright corner edge
    /// that its contact on the wall reaches, since that edge meets the vertex where the chain ends.
    Lone,
    /// A rounded wall at the same radius: the two rounds run on and are mitered, as
    /// [`post_miter`] works it, or swept, the ball rolling round the post's corner edge, as
    /// [`corner::Corner`] works it.
    Same,
    /// A rounded wall at another radius, by `fillet_radii`: the corner is open, between the
    /// corner of both walls rounded at the smaller radius and of both at the larger.
    Other { least: f64, most: f64 },
}

/// A square post from `lo` to `hi`, standing on the ball of radius `big` from `floor` to `top`,
/// the feet of `walls` blended at their radii. Each round is the turned one of [`Foot`], run on
/// and cut by the side face at an end no other rounded wall meets. Where one meets it, the two
/// rounds are mitered by default, as [`post_feet_mitered`] works them; swept, each is stopped
/// where the ball rolls round the post's corner edge, touching it and the ball
/// ([`corner::Corner`]), and the rest of this says how the swept corner is judged. Exact, save in
/// two ways. Where `fillet_radii` meets two walls at
/// unequal radii, the corner is open: within a zone about it (a box a side `m = 3r` out from both
/// walls and one along each, from the floor up, `r` the largest radius of the call) the result
/// lies between the corner of both walls at the smaller radius and of both at the larger; outside
/// the zones it is exact, by volume (Q4), and point for point within them (Q10), the limits there
/// the exact rounds. A [`FootBlend::G2`] blend is open off the planes: it meets the wall and the
/// sphere where the ball does, with their curvature (Q6, Q8), and in each plane square to the
/// edge its section lies between the faces' traces and the chord between those contacts.
fn post_feet(
    big: f64,
    floor: f64,
    (lo, hi): ([f64; 2], [f64; 2]),
    top: f64,
    walls: &[(Wall, f64)],
    how: FootBlend,
    corner: CornerOther,
) -> Drawn {
    let ball = Primitive::Sphere {
        frame: Frame::at([0.0; 3]),
        radius: big,
    };
    let w = |x: f64, y: f64| (big * big - x * x - y * y).sqrt();
    let shared = integrate2(|x, y| w(x, y) - floor, [lo[0], hi[0]], [lo[1], hi[1]]);
    let post = axis_box([lo[0], lo[1], floor], [hi[0], hi[1], top]);
    let base_v = ball.volume() + post.volume() - shared;
    let base = Shape::bool(Op::Union, Shape::from(ball), Shape::from(post));
    let feet: Vec<Foot> = walls
        .iter()
        .map(|&(wall, r)| {
            let (x0, ys) = wall.frame(lo, hi);
            Foot {
                big,
                x0,
                ys,
                r,
                hole: false,
                wall,
                stops: [None, None],
            }
        })
        .collect();
    // The corners two rounded walls share, as (wall, end, wall, end), and what meets each end.
    let end_at = |f: &Foot, e: usize| {
        let p = f.wall.place([f.x0, f.ys[e], 0.0]);
        [p[0], p[1]]
    };
    let mut corners: Vec<Corner> = Vec::new();
    let mut kinds = vec![[PostEnd::Lone; 2]; feet.len()];
    for i in 0..feet.len() {
        for j in i + 1..feet.len() {
            for (ei, ej) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                if end_at(&feet[i], ei) == end_at(&feet[j], ej) {
                    corners.push((i, ei, j, ej));
                    let (a, b) = (feet[i].r, feet[j].r);
                    let kind = if a == b {
                        PostEnd::Same
                    } else {
                        PostEnd::Other {
                            least: a.min(b),
                            most: a.max(b),
                        }
                    };
                    kinds[i][ei] = kind;
                    kinds[j][ej] = kind;
                }
            }
        }
    }
    let g2 = matches!(how, FootBlend::G2(_));
    assert!(!g2 || corners.is_empty(), "fillet_g2 rounds one wall");
    if corner == CornerOther::Miter && !g2 {
        return post_feet_mitered(
            big,
            floor,
            (lo, hi),
            top,
            (&base, base_v),
            &feet,
            (&corners, &kinds),
            how,
        );
    }
    // Each round stopped where a wall at its own radius meets it.
    let stopped: Vec<Foot> = feet
        .iter()
        .zip(&kinds)
        .map(|(f, k)| Foot {
            stops: [0, 1].map(|e| (k[e] == PostEnd::Same).then(|| f.corner_stop(e, f.r))),
            ..*f
        })
        .collect();
    let same: Vec<_> = corners
        .iter()
        .filter(|c| kinds[c.0][c.1] == PostEnd::Same)
        .collect();
    let pieces: Vec<corner::Measures> = same
        .iter()
        .map(|c| feet[c.0].corner(c.1, feet[c.0].r).piece())
        .collect();
    let rads: Vec<f64> = walls.iter().map(|w| w.1).collect();
    let points: Vec<Vec3> = feet
        .iter()
        .map(|f| {
            let ym = (f.ys[0] + f.ys[1]) / 2.0;
            let se = f.edge();
            f.wall.place([f.x0, ym, (se * se - ym * ym).sqrt()])
        })
        .collect();
    let feature = match how {
        FootBlend::Round => super::rolling::blend(Act::Fillet, points, rads[0], vec![]),
        FootBlend::Radii => super::rolling::blend(Act::FilletRadii, points, rads[0], rads),
        FootBlend::Setback(s) => {
            super::rolling::blend(Act::FilletSetback, points, rads[0], vec![s])
        }
        FootBlend::G2(c) => super::rolling::blend(Act::FilletG2, points, rads[0], vec![c]),
    };
    let open = g2
        || kinds
            .iter()
            .flatten()
            .any(|k| matches!(k, PostEnd::Other { .. }));
    let chain = Some(vec![Step::Act(feature)]);
    let variant = Some("fillets/posts-on-a-ball");
    // The lone ends' cuts.
    let lone_cuts = |fs: &[Foot]| -> Vec<Shape> {
        fs.iter()
            .zip(&kinds)
            .flat_map(|(f, k)| {
                let cut = Foot {
                    stops: [0, 1].map(|e| (k[e] != PostEnd::Lone).then_some(0.0)),
                    ..*f
                };
                cut.ends(f.r).0
            })
            .collect()
    };
    if !open {
        let (dx, dy) = (hi[0] - lo[0], hi[1] - lo[1]);
        let (cap, sides) = cap_and_walls(big, floor, [lo[0], hi[0]], [lo[1], hi[1]]);
        let base_a = 4.0 * PI * big * big - cap + dx * dy + 2.0 * (dx + dy) * (top - floor) - sides;
        let volume = base_v
            + stopped.iter().map(Foot::fill).sum::<f64>()
            + pieces.iter().map(|p| p.volume).sum::<f64>();
        let area = base_a
            + stopped.iter().map(|f| f.area_change(None)).sum::<f64>()
            + pieces.iter().map(|p| p.area).sum::<f64>();
        let mut sweeps: Vec<_> = stopped.iter().map(Foot::round_sweep).collect();
        sweeps.extend(
            same.iter()
                .map(|&&(i, e, _, _)| feet[i].corner_sweep(e, feet[i].r, 3.0 * feet[i].r)),
        );
        let exact = Exact {
            result_volume: Some(volume),
            result_area: Some(area),
            truth: Some(crate::swept::Truth {
                base: base.clone(),
                sweeps,
                cut: lone_cuts(&stopped),
                join: vec![],
            }),
            chain,
            variant,
            ..Default::default()
        };
        return (base.clone(), base, exact);
    }
    // Points for the open cases: just past each contact, on the wall and on the sphere, where the
    // blend must meet them tangentially; and inside each ball, short of its surface toward the
    // edge, air.
    let mut contacts = Vec::new();
    let mut away = Vec::new();
    let mut probes = Vec::new();
    for f in &feet {
        let (x0, r, wall) = (f.x0, f.r, f.wall);
        let (sc, se) = (f.centre(), f.edge());
        let qs = f.sphere_contact();
        let ym = (f.ys[0] + f.ys[1]) / 2.0;
        let lift = |p: [f64; 2]| wall.place([p[0], ym, (p[1] * p[1] - ym * ym).sqrt()]);
        contacts.push((lift([x0, sc + 0.5 * r]), wall.place([-1.0, 0.0, 0.0])));
        let past = qs[1].patan2(qs[0]) + 0.5 * r / big;
        let on_sphere = lift([big * past.pcos(), big * past.psin()]);
        contacts.push((on_sphere, on_sphere.map(|v| v / big)));
        if g2 {
            // Just short of each contact, where the blend bends as the face does.
            probes.push(Probe {
                point: lift([x0, sc - 1e-3 * r]),
                want: [0.0, 0.0],
                tol: 0.05 / r,
            });
            let short = qs[1].patan2(qs[0]) - 1e-3 * r / big;
            probes.push(Probe {
                point: lift([big * short.pcos(), big * short.psin()]),
                want: [1.0 / big, 1.0 / big],
                tol: 0.05 / r,
            });
        } else {
            let to = [r, se - sc];
            let l = to[0].phypot(to[1]);
            away.push(lift([
                x0 - r + 0.9 * r * to[0] / l,
                sc + 0.9 * r * to[1] / l,
            ]));
        }
    }
    let sound = if g2 {
        // Between the base and the chord's fan from the edge to the contacts, run on and cut.
        let f = &feet[0];
        let (a, qs) = ([f.x0, f.centre()], f.sphere_contact());
        let se = f.edge();
        let reach = 1.01 * (a[1] - se).max((qs[0] - f.x0).phypot(qs[1] - se));
        let dq = [qs[0] - a[0], qs[1] - a[1]];
        let chords = f.cut_fill(qs, |t| ([a[0] + t * dq[0], a[1] + t * dq[1]], dq));
        Sound {
            zone: None,
            outside: base_v,
            least: base_v,
            most: base_v + chords,
            betti: [1, 0, 0],
            contacts,
            probes,
            away,
            limits: Some(Limits::Swept {
                inner: Box::new(crate::swept::Truth {
                    base: base.clone(),
                    sweeps: vec![],
                    cut: vec![],
                    join: vec![],
                }),
                outer: Box::new(crate::swept::Truth {
                    base: base.clone(),
                    sweeps: vec![f.edge_sweep(a, qs, crate::swept::Section::Chord { reach })],
                    cut: f.ends(f.r).0,
                    join: vec![],
                }),
            }),
            ..Default::default()
        }
    } else {
        radii_open(
            big, floor, base_v, &base, &feet, &kinds, &corners, contacts, away,
        )
    };
    let exact = Exact {
        chain,
        variant,
        sound: Some(sound),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// [`post_feet`] with its corners mitered, as `fillet` and `fillet_radii` make them by default
/// (`corner_other: miter`). Each round runs on and is cut by the side face's plane at every end,
/// as [`Foot::fill`] and [`Foot::area_change`] work it; at each corner the two rounds run on past
/// it and the result keeps what both fill there, which [`post_miter`] works, less the end faces
/// the corner no longer has. Exact where every corner's two walls share a radius, and judged by
/// the truth: each round run on, held up to its corners' planes, and at each corner what both
/// rounds run on hold. Where `fillet_radii` meets two walls at unequal radii the corner is open,
/// as [`radii_open_mitered`] says.
/// A corner where two walls' rounds meet: the first wall, its end there, the second, its end.
type Corner = (usize, usize, usize, usize);

/// An open corner's zone: the boxes it covers, each by its span in x and in y, and their union as
/// a shape, from the floor up.
type Zone = (Vec<([f64; 2], [f64; 2])>, Shape);

#[allow(clippy::too_many_arguments)]
fn post_feet_mitered(
    big: f64,
    floor: f64,
    (lo, hi): ([f64; 2], [f64; 2]),
    top: f64,
    (base, base_v): (&Shape, f64),
    feet: &[Foot],
    (corners, kinds): (&[Corner], &[[PostEnd; 2]]),
    how: FootBlend,
) -> Drawn {
    let rads: Vec<f64> = feet.iter().map(|f| f.r).collect();
    let points: Vec<Vec3> = feet
        .iter()
        .map(|f| {
            let ym = (f.ys[0] + f.ys[1]) / 2.0;
            let se = f.edge();
            f.wall.place([f.x0, ym, (se * se - ym * ym).sqrt()])
        })
        .collect();
    let feature = match how {
        FootBlend::Round => super::rolling::blend(Act::Fillet, points, rads[0], vec![]),
        FootBlend::Radii => super::rolling::blend(Act::FilletRadii, points, rads[0], rads),
        FootBlend::Setback(s) => {
            super::rolling::blend(Act::FilletSetback, points, rads[0], vec![s])
        }
        FootBlend::G2(_) => unreachable!("fillet_g2 is open"),
    };
    let chain = Some(vec![Step::Act(feature)]);
    let variant = Some("fillets/posts-on-a-ball");
    if kinds
        .iter()
        .flatten()
        .any(|k| matches!(k, PostEnd::Other { .. }))
    {
        let sound = radii_open_mitered(big, floor, base_v, base, feet, kinds, corners);
        let exact = Exact {
            chain,
            variant,
            sound: Some(sound),
            ..Default::default()
        };
        return (base.clone(), base.clone(), exact);
    }
    let (dx, dy) = (hi[0] - lo[0], hi[1] - lo[1]);
    let (cap, sides) = cap_and_walls(big, floor, [lo[0], hi[0]], [lo[1], hi[1]]);
    let base_a = 4.0 * PI * big * big - cap + dx * dy + 2.0 * (dx + dy) * (top - floor) - sides;
    let mut volume = base_v + feet.iter().map(Foot::fill).sum::<f64>();
    let mut area = base_a + feet.iter().map(|f| f.area_change(None)).sum::<f64>();
    for &(i, ei, j, ej) in corners {
        let (dv, da, kept) = post_miter(&feet[i], ei, &feet[j]);
        volume += dv;
        area += da + kept - feet[i].end_face(ei) - feet[j].end_face(ej);
    }
    let all = vec![None; corners.len()];
    let (sweeps, cut) = mitered_sweeps(feet, corners, &all);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        truth: Some(crate::swept::Truth {
            base: base.clone(),
            sweeps,
            cut,
            join: vec![],
        }),
        chain,
        variant,
        ..Default::default()
    };
    (base.clone(), base.clone(), exact)
}

/// The sweeps of post feet whose corners are mitered, and the cuts past their lone ends: each
/// round run on, held up to the plane of the other wall at each of its corners, and at each corner
/// what both rounds run on hold. `at[k]` gives corner `k` another radius for both its walls, with
/// the zone it holds in: there each wall's round at that radius is added, held to the zone and up
/// to the corner's plane, and the corner's piece is the two rounds at that radius.
fn mitered_sweeps(
    feet: &[Foot],
    corners: &[Corner],
    at: &[Option<(f64, Shape)>],
) -> (Vec<crate::swept::Sweep>, Vec<Shape>) {
    let clip = |run: crate::swept::Sweep, within: Option<Shape>| match within {
        Some(within) => crate::swept::Sweep {
            spine: run.spine.clone(),
            section: crate::swept::Section::Clip(Box::new(run), Box::new(within)),
            fill: true,
        },
        None => run,
    };
    let and = |a: Option<Shape>, b: Shape| {
        Some(match a {
            Some(a) => Shape::bool(Op::Intersection, a, b),
            None => b,
        })
    };
    // Each foot's ends at a corner, and the half-space up to each corner's other wall.
    let mut mitered = vec![[false; 2]; feet.len()];
    let mut keep: Vec<Option<Shape>> = vec![None; feet.len()];
    let mut extra = Vec::new();
    for (&(i, ei, j, ej), at) in corners.iter().zip(at) {
        mitered[i][ei] = true;
        mitered[j][ej] = true;
        let p = feet[i].wall.place([feet[i].x0, feet[i].ys[ei], 0.0]);
        let mut sides = [None, None];
        for (k, (a, b)) in [(i, j), (j, i)].into_iter().enumerate() {
            let out = feet[b].wall.place([-1.0, 0.0, 0.0]);
            let side: Shape = halfspace(p, out.map(|v| -v), [0.0, 0.0, 1.0]).into();
            keep[a] = and(keep[a].take(), side.clone());
            sides[k] = Some(side);
        }
        let (fi, fj) = match at {
            Some((rho, zone)) => {
                let (fi, fj) = (Foot { r: *rho, ..feet[i] }, Foot { r: *rho, ..feet[j] });
                for (f, side) in [(&fi, &sides[0]), (&fj, &sides[1])] {
                    let within = Shape::bool(Op::Intersection, zone.clone(), side.clone().unwrap());
                    extra.push(clip(f.round_sweep(), Some(within)));
                }
                (fi, fj)
            }
            None => (feet[i], feet[j]),
        };
        extra.push(crate::swept::Sweep {
            spine: crate::swept::Spine {
                points: vec![],
                tangents: vec![],
                sides: vec![],
                closed: false,
            },
            section: crate::swept::Section::Both(Box::new([fi.round_sweep(), fj.round_sweep()])),
            fill: true,
        });
    }
    let mut sweeps = Vec::new();
    let mut cut = Vec::new();
    for (f, (ends, keep)) in feet.iter().zip(mitered.iter().zip(keep)) {
        sweeps.push(clip(f.round_sweep(), keep));
        let lone = Foot {
            stops: [0, 1].map(|e| ends[e].then_some(0.0)),
            ..*f
        };
        cut.extend(lone.ends(f.r).0);
    }
    sweeps.extend(extra);
    (sweeps, cut)
}

/// [`post_feet_mitered`]'s case where `fillet_radii` meets two walls at unequal radii: open within
/// a zone about each such corner, as [`radii_open`] lays it out (a box `m = 3r` out from both
/// walls and one along each, from the floor up, `r` the call's largest radius), and exact
/// outside. Within a zone the result lies between the corner mitered with both walls at the
/// smaller radius and with both at the larger. The inner limit is every round at its own radius
/// held up to its corners' planes, the larger round of an open corner stopped short of its zone,
/// with each round of the zone at the smaller radius and the corner's piece at it; the outer is
/// every round at its own radius run on uncut at an open corner, with the smaller round at the
/// larger radius in the zone. Q5's volumes are the exact ones outside the zones and within each
/// the corner at the smaller radius and at the larger, each wall's round cut by the zone's face
/// and by the side face's plane, and [`post_miter`] at that radius.
fn radii_open_mitered(
    big: f64,
    floor: f64,
    base_v: f64,
    base: &Shape,
    feet: &[Foot],
    kinds: &[[PostEnd; 2]],
    corners: &[Corner],
) -> Sound {
    let m = 3.0 * feet.iter().map(|f| f.r).fold(0.0, f64::max);
    let w = |x: f64, y: f64| (big * big - x * x - y * y).sqrt();
    // The zone about each open corner: the box out from both walls and one along each, outside
    // the post, from the floor to above the ball.
    let zones: Vec<Option<Zone>> = corners
        .iter()
        .map(|&(i, e, _, _)| {
            if !matches!(kinds[i][e], PostEnd::Other { .. }) {
                return None;
            }
            let f = &feet[i];
            let p = f.wall.place([f.x0, f.ys[e], 0.0]);
            let out = f.wall.place([-1.0, 0.0, 0.0]);
            let along = f.wall.place([0.0, if e == 1 { 1.0 } else { -1.0 }, 0.0]);
            let (u, v) = ([out[0], out[1]], [along[0], along[1]]);
            let parts: Vec<([f64; 2], [f64; 2])> = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0)]
                .into_iter()
                .map(|(a, b)| {
                    let c = [
                        p[0] + m * (a * u[0] + b * v[0]),
                        p[1] + m * (a * u[1] + b * v[1]),
                    ];
                    (
                        [p[0].min(c[0]), p[0].max(c[0])],
                        [p[1].min(c[1]), p[1].max(c[1])],
                    )
                })
                .collect();
            let shape = parts
                .iter()
                .map(|(xs, ys)| {
                    Shape::from(axis_box([xs[0], ys[0], floor], [xs[1], ys[1], big + m]))
                })
                .reduce(|a, b| Shape::bool(Op::Union, a, b))
                .unwrap();
            Some((parts, shape))
        })
        .collect();
    let reach = (big * big - floor * floor).sqrt();
    let parts: Vec<_> = zones.iter().flatten().flat_map(|z| z.0.clone()).collect();
    for (xs, ys) in &parts {
        for x in xs {
            for y in ys {
                assert!(x.hypot(*y) < 0.98 * reach, "a zone past the floor's circle");
            }
        }
    }
    let zone = zones
        .iter()
        .flatten()
        .map(|z| z.1.clone())
        .reduce(|a, b| Shape::bool(Op::Union, a, b));
    let in_ball: f64 = parts
        .iter()
        .map(|(xs, ys)| integrate2(|x, y| w(x, y) - floor, *xs, *ys))
        .sum();
    // Outside the zones: each round cut by the side face's plane at its same-radius corners and
    // by the zone's face at its open ones, with the same-radius corners' pieces.
    let outside_fill: f64 = feet
        .iter()
        .zip(kinds)
        .map(|(f, k)| {
            let mut ys = f.ys;
            for e in 0..2 {
                if matches!(k[e], PostEnd::Other { .. }) {
                    ys[e] += if e == 1 { -m } else { m };
                }
            }
            Foot { ys, ..*f }.fill()
        })
        .sum::<f64>()
        + corners
            .iter()
            .zip(&zones)
            .filter(|(_, z)| z.is_none())
            .map(|(&(i, e, j, _), _)| post_miter(&feet[i], e, &feet[j]).0)
            .sum::<f64>();
    // Within an open corner's zone, at `rho`: each wall's round from the zone's face to the
    // side face's plane, and the corner's piece.
    let in_zone = |&(i, ei, j, ej): &Corner, rho: f64| {
        let part = |f: &Foot, e: usize| {
            let ys = if e == 1 {
                [f.ys[1] - m, f.ys[1]]
            } else {
                [f.ys[0], f.ys[0] + m]
            };
            Foot { ys, r: rho, ..*f }.fill()
        };
        let (fi, fj) = (Foot { r: rho, ..feet[i] }, Foot { r: rho, ..feet[j] });
        part(&feet[i], ei) + part(&feet[j], ej) + post_miter(&fi, ei, &fj).0
    };
    let bound = |pick: fn(f64, f64) -> f64| -> f64 {
        corners
            .iter()
            .map(|c| match kinds[c.0][c.1] {
                PostEnd::Other { least, most } => in_zone(c, pick(least, most)),
                _ => 0.0,
            })
            .sum()
    };
    let outside = base_v - in_ball + outside_fill;
    let least = outside + in_ball + bound(f64::min);
    let most = outside + in_ball + bound(f64::max);
    // Points just past each contact, on the wall and on the sphere, where the blend must meet
    // them tangentially; and inside each ball, short of its surface toward the edge, air.
    let mut contacts = Vec::new();
    let mut away = Vec::new();
    for f in feet {
        let (x0, r, wall) = (f.x0, f.r, f.wall);
        let (sc, se) = (f.centre(), f.edge());
        let qs = f.sphere_contact();
        let ym = (f.ys[0] + f.ys[1]) / 2.0;
        let lift = |p: [f64; 2]| wall.place([p[0], ym, (p[1] * p[1] - ym * ym).sqrt()]);
        contacts.push((lift([x0, sc + 0.5 * r]), wall.place([-1.0, 0.0, 0.0])));
        let past = qs[1].patan2(qs[0]) + 0.5 * r / big;
        let on_sphere = lift([big * past.pcos(), big * past.psin()]);
        contacts.push((on_sphere, on_sphere.map(|v| v / big)));
        let to = [r, se - sc];
        let l = to[0].phypot(to[1]);
        away.push(lift([
            x0 - r + 0.9 * r * to[0] / l,
            sc + 0.9 * r * to[1] / l,
        ]));
    }
    // The limits.
    let truth = |inner: bool| {
        let at: Vec<Option<(f64, Shape)>> = corners
            .iter()
            .zip(&zones)
            .map(|(c, z)| match (kinds[c.0][c.1], z) {
                (PostEnd::Other { least, most }, Some((_, zone))) => {
                    Some((if inner { least } else { most }, zone.clone()))
                }
                _ => None,
            })
            .collect();
        let (mut sweeps, cut) = mitered_sweeps(feet, corners, &at);
        // Each wall's own round at an open corner: in the inner limit the larger stopped short
        // of the zone; in the outer every one run on uncut, so it covers the larger radius's
        // corner piece.
        for (k, (f, kind)) in feet.iter().zip(kinds).enumerate() {
            let open = [0, 1].map(|e| matches!(kind[e], PostEnd::Other { .. }));
            if !open.contains(&true) {
                continue;
            }
            let stops = [0, 1].map(|e| match kind[e] {
                PostEnd::Other { least, .. } if inner && f.r != least => Some(f.clear_stop(e, m)),
                _ => None,
            });
            let run = Foot { stops, ..*f }.round_sweep();
            // Held up to the planes of its same-radius corners alone, and in the inner limit
            // up to an open corner's plane too where it is the smaller.
            let mut within: Option<Shape> = None;
            for &(i, ei, j, ej) in corners {
                let (other, e) = if i == k {
                    (j, ei)
                } else if j == k {
                    (i, ej)
                } else {
                    continue;
                };
                let held = match kind[e] {
                    PostEnd::Other { least, .. } => inner && f.r == least,
                    _ => true,
                };
                if held {
                    let p = f.wall.place([f.x0, f.ys[e], 0.0]);
                    let out = feet[other].wall.place([-1.0, 0.0, 0.0]);
                    let side: Shape = halfspace(p, out.map(|v| -v), [0.0, 0.0, 1.0]).into();
                    within = Some(match within {
                        Some(a) => Shape::bool(Op::Intersection, a, side),
                        None => side,
                    });
                }
            }
            sweeps[k] = match within {
                Some(within) => crate::swept::Sweep {
                    spine: run.spine.clone(),
                    section: crate::swept::Section::Clip(Box::new(run), Box::new(within)),
                    fill: true,
                },
                None => run,
            };
        }
        crate::swept::Truth {
            base: base.clone(),
            sweeps,
            cut,
            join: vec![],
        }
    };
    Sound {
        zone,
        outside,
        least,
        most,
        betti: [1, 0, 0],
        contacts,
        away,
        limits: Some(Limits::Swept {
            inner: Box::new(truth(true)),
            outer: Box::new(truth(false)),
        }),
        ..Default::default()
    }
}

/// [`post_feet`]'s case where `fillet_radii` meets two walls at unequal radii: open within a zone
/// about each such corner, a box `m = 3r` out from both walls, `r` the call's largest radius, and
/// one along each, from the floor up; exact outside. Both limits are the exact rounds outside the
/// zones. Within a zone, the inner limit is the corner at the smaller radius, the round at the
/// larger stopped short of the zone; the outer is the corner at the larger, both rounds run on.
/// Q5's volumes are the exact ones outside the zones and within each the corner at the smaller
/// radius and at the larger, each wall's round cut by the zone's face.
#[allow(clippy::too_many_arguments)]
fn radii_open(
    big: f64,
    floor: f64,
    base_v: f64,
    base: &Shape,
    feet: &[Foot],
    kinds: &[[PostEnd; 2]],
    corners: &[Corner],
    contacts: Vec<(Vec3, Vec3)>,
    away: Vec<Vec3>,
) -> Sound {
    let m = 3.0 * feet.iter().map(|f| f.r).fold(0.0, f64::max);
    let w = |x: f64, y: f64| (big * big - x * x - y * y).sqrt();
    let open: Vec<_> = corners
        .iter()
        .filter(|c| matches!(kinds[c.0][c.1], PostEnd::Other { .. }))
        .collect();
    let same: Vec<_> = corners
        .iter()
        .filter(|c| kinds[c.0][c.1] == PostEnd::Same)
        .collect();
    // The zones: about each open corner, the box out from both walls and one along each,
    // outside the post, from the floor to above the ball.
    let mut parts: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for &&(i, e, _, _) in &open {
        let f = &feet[i];
        let p = f.wall.place([f.x0, f.ys[e], 0.0]);
        // Out from the post: the wall's outward normal, and along it, away from the wall's middle.
        let out = f.wall.place([-1.0, 0.0, 0.0]);
        let along = f.wall.place([0.0, if e == 1 { 1.0 } else { -1.0 }, 0.0]);
        let (u, v) = ([out[0], out[1]], [along[0], along[1]]);
        for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0)] {
            let c = [
                p[0] + m * (a * u[0] + b * v[0]),
                p[1] + m * (a * u[1] + b * v[1]),
            ];
            parts.push((
                [p[0].min(c[0]), p[0].max(c[0])],
                [p[1].min(c[1]), p[1].max(c[1])],
            ));
        }
    }
    let reach = (big * big - floor * floor).sqrt();
    for (xs, ys) in &parts {
        for x in xs {
            for y in ys {
                assert!(x.hypot(*y) < 0.98 * reach, "a zone past the floor's circle");
            }
        }
    }
    let zone = parts
        .iter()
        .map(|(xs, ys)| Shape::from(axis_box([xs[0], ys[0], floor], [xs[1], ys[1], big + m])))
        .reduce(|a, b| Shape::bool(Op::Union, a, b));
    let in_ball: f64 = parts
        .iter()
        .map(|(xs, ys)| integrate2(|x, y| w(x, y) - floor, *xs, *ys))
        .sum();
    // Outside the zones: each round stopped at its same-radius corners and cut by the zone's face
    // at its open ones, with the same-radius corners' pieces.
    let outside_fill: f64 = feet
        .iter()
        .zip(kinds)
        .map(|(f, k)| {
            let mut ys = f.ys;
            for e in 0..2 {
                if matches!(k[e], PostEnd::Other { .. }) {
                    ys[e] += if e == 1 { -m } else { m };
                }
            }
            Foot {
                ys,
                stops: [0, 1].map(|e| (k[e] == PostEnd::Same).then(|| f.corner_stop(e, f.r))),
                ..*f
            }
            .fill()
        })
        .sum::<f64>()
        + same
            .iter()
            .map(|&&(i, e, _, _)| feet[i].corner(e, feet[i].r).piece().volume)
            .sum::<f64>();
    // Within an open corner's zone, at `rho`: each wall's round from the zone's face to its stop,
    // and the corner's piece.
    let in_zone = |&(i, ei, j, ej): &Corner, rho: f64| {
        let part = |f: &Foot, e: usize| {
            let (ys, stops) = if e == 1 {
                ([f.ys[1] - m, f.ys[1]], [None, Some(f.corner_stop(1, rho))])
            } else {
                ([f.ys[0], f.ys[0] + m], [Some(f.corner_stop(0, rho)), None])
            };
            Foot {
                ys,
                r: rho,
                stops,
                ..*f
            }
            .fill()
        };
        part(&feet[i], ei) + part(&feet[j], ej) + feet[i].corner(ei, rho).piece().volume
    };
    let bound = |pick: fn(f64, f64) -> f64| -> f64 {
        open.iter()
            .map(|c| match kinds[c.0][c.1] {
                PostEnd::Other { least, most } => in_zone(c, pick(least, most)),
                _ => 0.0,
            })
            .sum()
    };
    let outside = base_v - in_ball + outside_fill;
    let least = outside + in_ball + bound(f64::min);
    let most = outside + in_ball + bound(f64::max);
    // The limits: each round stopped at its same-radius corners; at an open corner, in the
    // inner limit, stopped where the corner at the smaller radius takes over or, at the larger,
    // short of the zone, and in the outer run on uncut; the lone ends cut.
    let truth = |inner: bool| {
        let mut sweeps = Vec::new();
        let mut cut = Vec::new();
        for (f, k) in feet.iter().zip(kinds) {
            let stops = [0, 1].map(|e| match k[e] {
                PostEnd::Lone => None,
                PostEnd::Same => Some(f.corner_stop(e, f.r)),
                PostEnd::Other { least, .. } if inner => Some(if f.r == least {
                    f.corner_stop(e, least)
                } else {
                    f.clear_stop(e, m)
                }),
                PostEnd::Other { .. } => None,
            });
            let g = Foot { stops, ..*f };
            sweeps.push(g.round_sweep());
            let lone = Foot {
                stops: [0, 1].map(|e| (k[e] != PostEnd::Lone).then_some(0.0)),
                ..*f
            };
            cut.extend(lone.ends(f.r).0);
        }
        for &(i, e, _, _) in corners {
            let f = &feet[i];
            sweeps.push(match kinds[i][e] {
                PostEnd::Other { least, most } => {
                    f.corner_sweep(e, if inner { least } else { most }, m)
                }
                _ => f.corner_sweep(e, f.r, 3.0 * f.r),
            });
        }
        crate::swept::Truth {
            base: base.clone(),
            sweeps,
            cut,
            join: vec![],
        }
    };
    Sound {
        zone,
        outside,
        least,
        most,
        betti: [1, 0, 0],
        contacts,
        away,
        limits: Some(Limits::Swept {
            inner: Box::new(truth(true)),
            outer: Box::new(truth(false)),
        }),
        ..Default::default()
    }
}

/// A post's square for the blended feet: R from 5 to 10, the floor at 0.3R, the side 0.25R to
/// 0.4R, centred, off centre, or with its wall `x = x0` 10⁻² to 0 from the pole.
fn post_square(r: &mut Rng) -> (f64, f64, ([f64; 2], [f64; 2]), f64) {
    let big = r.range(5.0, 10.0);
    let floor = 0.3 * big;
    let side = big * r.range(0.25, 0.4);
    let half = side / 2.0;
    let x0 = match r.next_u64() % 3 {
        0 => -half,
        1 => -big * r.range(0.1, 0.3),
        _ => [1e-2, 1e-3, 1e-6, 0.0][(r.next_u64() % 4) as usize],
    };
    let y0 = r.range(-0.2, 0.2) * big - half;
    let top = big + r.range(1.0, 5.0);
    (big, floor, ([x0, y0], [x0 + side, y0 + side]), top)
}

/// `fillets/posts-on-a-ball`, one wall's foot rounded: the post of [`post_square`], its wall
/// `x = x0` rounded by `r`, a tenth to an eighth of the side. Exact: the turned round, run on and
/// cut by the side faces, as [`post_feet`] says.
pub(super) fn post_foot_round(r: &mut Rng) -> Drawn {
    let (big, floor, sq, top) = post_square(r);
    let rad = (sq.1[0] - sq.0[0]) * r.range(0.1, 0.125);
    post_feet(
        big,
        floor,
        sq,
        top,
        &[(Wall::XLow, rad)],
        FootBlend::Round,
        CornerOther::Miter,
    )
}

/// `fillets/posts-on-a-ball`, two walls' feet or all four rounded in one call, by `fillet` at one
/// radius or by `fillet_radii` at each wall's own: two walls beside each other, two across from
/// each other, or all four; or a long post 8 × 30 about (5, 3), its wall x = 1 beside the pole,
/// the sizes those of a ball of radius 41.23 scaled to R, all four walls rounded 0.5 to 1.3 so
/// scaled, the round of x = 1 reaching over the pole past 1. Exact at one radius, and at two
/// walls across from each other: where two rounded walls meet, the two rounds run on and are
/// mitered. Open, as [`post_feet_mitered`] says, only where two walls beside each other have
/// unequal radii. A post that stands on the ball all round never makes a round whose section misses the
/// plane of the wall it ends on: its edge is the section's nearest point to the axis square to
/// the wall.
pub(super) fn post_feet_round(r: &mut Rng) -> Drawn {
    let [post, one] = r.turns([4, 2]);
    if post == 3 {
        let big = r.range(5.0, 10.0);
        let k = big / 41.23;
        let walls: Vec<(Wall, f64)> = [Wall::XLow, Wall::YLow, Wall::XHigh, Wall::YHigh]
            .into_iter()
            .map(|w| (w, k * r.range(0.5, 1.3)))
            .collect();
        let radii = one == 1;
        let walls: Vec<(Wall, f64)> = if radii {
            walls
        } else {
            walls.iter().map(|w| (w.0, walls[0].1)).collect()
        };
        let sq = ([k, -12.0 * k], [9.0 * k, 18.0 * k]);
        let how = if radii {
            FootBlend::Radii
        } else {
            FootBlend::Round
        };
        return post_feet(
            big,
            0.3 * big,
            sq,
            big + r.range(1.0, 5.0),
            &walls,
            how,
            CornerOther::Miter,
        );
    }
    let (big, floor, sq, top) = post_square(r);
    let side = sq.1[0] - sq.0[0];
    let which: &[Wall] = match post {
        0 => &[Wall::XLow, Wall::YLow],
        1 => &[Wall::XLow, Wall::XHigh],
        _ => &[Wall::XLow, Wall::YLow, Wall::XHigh, Wall::YHigh],
    };
    let radii = one == 1;
    let first = side * r.range(0.08, 0.125);
    let walls: Vec<(Wall, f64)> = which
        .iter()
        .map(|&w| {
            let rad = if radii {
                side * r.range(0.05, 0.125)
            } else {
                first
            };
            (w, rad)
        })
        .collect();
    let how = if radii {
        FootBlend::Radii
    } else {
        FootBlend::Round
    };
    post_feet(big, floor, sq, top, &walls, how, CornerOther::Miter)
}

/// `fillets/posts-on-a-ball`, one wall's foot by `fillet_radii` with its one radius, by
/// `fillet_setback` (no corner has three named edges, so it is `fillet`), or by `fillet_g2`, its
/// tangent offset the radius and its center radius the equal-area one of the section between
/// planes at the angle the wall makes with the sphere at the middle of the edge. The first two
/// are exact; `fillet_g2` is open off the planes, as [`post_feet`] says.
pub(super) fn post_foot_kinds(r: &mut Rng) -> Drawn {
    let (big, floor, sq, top) = post_square(r);
    let rad = (sq.1[0] - sq.0[0]) * r.range(0.1, 0.125);
    let how = match r.turn(3) {
        0 => FootBlend::Radii,
        1 => FootBlend::Setback(rad * r.range(1.5, 3.0)),
        _ => {
            // The angle on the air's side between the wall going up and the sphere going out.
            let x0 = sq.0[0];
            let alpha = (big * big - x0 * x0).sqrt().patan2(x0);
            let d0 = rad / (alpha / 2.0).ptan();
            FootBlend::G2(gn_center_radius(2, gn_equal_area_w(2, alpha), alpha, d0))
        }
    };
    post_feet(
        big,
        floor,
        sq,
        top,
        &[(Wall::XLow, rad)],
        how,
        CornerOther::Miter,
    )
}

/// `fillets/posts-on-a-ball`, the rim of a square hole cut into the ball from `0.3R` up, its wall
/// `x = x0` rounded, chamfered or blended by `fillet_conic`. At a rim the ball's centre is `R − r`
/// from the origin and nearer the axis than the edge, so the contact on the wall stays on it to
/// the edge's ends, where the blend runs on and is cut by the side face: exact. The round is the
/// turned section of [`Foot::fill`]; the chamfer and the conic take off the fan from the edge to
/// their contacts with the circle's segment beyond the chord, the conic's corner where the wall's
/// line meets the sphere's tangent at its contact. The wall's three places are taken in turn, with
/// a round's two kinds.
pub(super) fn hole_rim(r: &mut Rng, fillet: bool) -> Drawn {
    let [at, conic] = r.turns([3, 2]);
    let big = r.range(5.0, 10.0);
    let floor = 0.3 * big;
    let side = big * r.range(0.25, 0.45);
    let half = side / 2.0;
    let x0 = match at {
        0 => -half,
        1 => -big * r.range(0.1, 0.3),
        _ => [1e-2, 1e-3, 1e-6, 0.0][(r.next_u64() % 4) as usize],
    };
    let y0 = r.range(-0.2, 0.2) * big - half;
    let ys = [y0, y0 + side];
    let size = side * r.range(0.1, 0.3);
    let foot = Foot {
        big,
        x0,
        ys,
        r: size,
        hole: true,
        wall: Wall::XLow,
        stops: [None, None],
    };
    let top = big + r.range(1.0, 5.0);
    let w = |x: f64, y: f64| (big * big - x * x - y * y).sqrt();
    let shared = integrate2(|x, y| w(x, y) - floor, [x0, x0 + side], ys);
    let ball = Primitive::Sphere {
        frame: Frame::at([0.0; 3]),
        radius: big,
    };
    let base_v = ball.volume() - shared;
    let base = Shape::bool(
        Op::Difference,
        Shape::from(ball),
        Shape::from(axis_box([x0, ys[0], floor], [x0 + side, ys[1], top])),
    );
    let ym = r.range(0.3, 0.7) * side + ys[0];
    let edge = [x0, ym, w(x0, ym)];
    let (_, a, q) = foot.chamfer_points(size);
    // The faces: the sphere less the cap over the hole, the hole's walls and its floor.
    let (cap, walls) = cap_and_walls(big, floor, [x0, x0 + side], ys);
    let base_a = 4.0 * PI * big * big - cap + walls + side * side;
    let dq = [q[0] - a[0], q[1] - a[1]];
    let line = |t: f64| ([a[0] + t * dq[0], a[1] + t * dq[1]], dq);
    let kind = match (fillet, conic) {
        (true, 0) => 0,
        (true, _) => 2,
        (false, _) => 1,
    };
    let (act, taken, sweep, radii, change) = match kind {
        0 => (
            Act::Fillet,
            foot.fill(),
            foot.round_sweep(),
            vec![],
            foot.area_change(None),
        ),
        1 => (
            Act::Chamfer,
            foot.chamfer_fill(size),
            foot.edge_sweep(a, q, crate::swept::Section::Chord { reach: size * 1.01 }),
            vec![],
            foot.area_change(Some((size, &line))),
        ),
        _ => {
            let rho = [0.3, 0.5, 2f64.sqrt() - 1.0, 0.7][(r.next_u64() % 4) as usize];
            let conic = |t: f64| foot.conic_at(size, rho, t);
            (
                Act::FilletConic,
                foot.conic_fill(size, rho),
                foot.edge_sweep(a, q, foot.conic_section(size, rho)),
                vec![rho],
                foot.area_change(Some((size, &conic))),
            )
        }
    };
    let (cut, join) = foot.ends(size);
    let exact = Exact {
        result_volume: Some(base_v - taken),
        result_area: Some(base_a + change),
        truth: Some(crate::swept::Truth {
            base: base.clone(),
            sweeps: vec![sweep],
            cut,
            join,
        }),
        chain: Some(vec![Step::Act(super::rolling::blend(
            act,
            vec![edge],
            size,
            radii,
        ))]),
        variant: Some(if fillet {
            "fillets/posts-on-a-ball"
        } else {
            "chamfers/posts-on-a-ball"
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// `fillets/posts-on-a-ball`, rims of a square hole in the ball whose rounds no ball can make,
/// which every kernel must refuse; the hole cut from the ball's middle plane up, the sizes those of
/// a ball of radius 41.23 scaled to R. Either a hole 8 × 30 about (12, 0), its wall x = 16 rounded
/// 12 (to 10% less): the ball's centre runs on a circle of radius about 8.4 about the axis square to the
/// wall, nearer that axis than the end walls at y = ±15, so its section never passes their planes
/// and, run on past the edge's ends, would wind on round that axis and cross itself. Or a hole 28.5
/// square about (12, −2), its walls x = 26.25 and y = −16.25 rounded 5.92 (2% to 15% more) in one
/// call: at their corner the two rounds must run on past it, to be trimmed against each other, but
/// the ball's centre on the wall x = 26.25 runs on a circle about the axis square to that wall
/// nearer it than the plane of the wall y = −16.25, so that round's section never reaches the
/// corner and winds as the first does. Each draw is checked to lie at least 2% past that limit.
pub(super) fn hole_rims_past_their_limit(r: &mut Rng) -> Drawn {
    let big = r.range(5.0, 10.0);
    let k = big / 41.23;
    let wrap = r.turn(2) == 0;
    let (lo, hi, walls, rad): ([f64; 2], [f64; 2], &[Wall], f64) = if wrap {
        let cy = r.range(-1.0, 1.0) * k;
        (
            [8.0 * k, cy - 15.0 * k],
            [16.0 * k, cy + 15.0 * k],
            &[Wall::XHigh],
            12.0 * k * r.range(0.9, 1.0),
        )
    } else {
        let c = [r.range(11.5, 12.5) * k, r.range(-2.5, -1.5) * k];
        let half = 14.25 * k;
        (
            [c[0] - half, c[1] - half],
            [c[0] + half, c[1] + half],
            &[Wall::XHigh, Wall::YLow],
            5.92 * k * r.range(1.02, 1.15),
        )
    };
    let mut past = false;
    let mut points = Vec::new();
    for &wall in walls {
        let (x0, ys) = wall.frame(lo, hi);
        let foot = Foot {
            big,
            x0,
            ys,
            r: rad,
            hole: true,
            wall,
            stops: [None, None],
        };
        let (sc, se) = (foot.centre(), foot.edge());
        let reach = ys[0].abs().max(ys[1].abs());
        assert!(
            sc.is_finite() && se > reach,
            "the wall's own round has a ball"
        );
        past |= sc < 0.98 * reach;
        let ym = (ys[0] + ys[1]) / 2.0;
        points.push(wall.place([x0, ym, (se * se - ym * ym).sqrt()]));
    }
    assert!(past, "a draw past its limit");
    let base = Shape::bool(
        Op::Difference,
        Shape::from(Primitive::Sphere {
            frame: Frame::at([0.0; 3]),
            radius: big,
        }),
        Shape::from(axis_box([lo[0], lo[1], 0.0], [hi[0], hi[1], big + 2.0])),
    );
    let exact = Exact {
        chain: Some(vec![Step::Act(super::rolling::blend(
            Act::Fillet,
            points,
            rad,
            vec![],
        ))]),
        variant: Some("fillets/posts-on-a-ball"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The crown of [`vane_on_a_crown`]: a sphere of radius 800 about `(0, 0, c)`, `c = 3 − 100√63`,
/// so a disc of radius 100 under it is 3 high at its rim.
pub(super) const CROWN: f64 = 800.0;

pub(super) fn crown_centre() -> f64 {
    3.0 - 100.0 * 63f64.sqrt()
}

/// The height of the sphere of radius `rad` about the crown's centre over `(x, y)`, and its
/// derivatives in x and y.
fn crown_height(rad: f64, x: f64, y: f64) -> (f64, f64, f64) {
    let w = (rad * rad - x * x - y * y).sqrt();
    (crown_centre() + w, -x / w, -y / w)
}

/// The obround of half-width `half` about the segment from (22, 0) to (88, 0), counter-clockwise
/// from `(22, −half)`, at arc length `t` (taken round its length): the point, the unit tangent and
/// the outward unit normal.
pub(super) fn obround(half: f64, t: f64) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let side = 66.0;
    let arc = PI * half;
    let t = t.rem_euclid(2.0 * (side + arc));
    let turn = |c: f64, from: f64, s: f64| {
        let a = from + s / half;
        let (sn, co) = a.psin_cos();
        ([c + half * co, half * sn], [-sn, co], [co, sn])
    };
    if t < side {
        ([22.0 + t, -half], [1.0, 0.0], [0.0, -1.0])
    } else if t < side + arc {
        turn(88.0, -FRAC_PI_2, t - side)
    } else if t < 2.0 * side + arc {
        ([88.0 - (t - side - arc), half], [-1.0, 0.0], [0.0, 1.0])
    } else {
        turn(22.0, FRAC_PI_2, t - 2.0 * side - arc)
    }
}

/// `fillets/posts-on-a-ball`, the obround vane: a disc of radius 100 whose top is a spherical
/// crown of radius 800 rising to its middle, 3 high at its rim, and a vane 4 wide on it, the
/// obround about the segment from (22, 0) to (88, 0), standing from z = 1 to 31. The vane's foot
/// on the crown is one tangent chain of two straight runs and two half circles, and crosses the
/// crown's seam, the half plane y = 0, x > 0, at both ends. Rounded 2, the ball's centre lies 802
/// from the crown's centre over the obround offset by 4 (the vane's half-width and the radius),
/// and every point of the round lies 2 from that curve; chamfered 1, in each plane square to the
/// edge the cut is the chord between the points 1 straight from the edge on the wall and on the
/// crown, found by Newton's method. Both are known point for point (the truth), and so are their
/// volume and area ([`super::vane`]): the base's volume is the disc by Pappus and the vane less
/// its share of the disc, by the suite's quadrature over the obround; the blend's fill is the
/// divergence theorem over the ring it fills, and its area the canal surface's element or the
/// ruled chord's.
pub(super) fn vane_on_a_crown(r: &mut Rng, round: bool) -> Drawn {
    let c = crown_centre();
    let up_from = (3.0 - c).patan2(100.0);
    let disc = Primitive::Revolve {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![vec![
                Seg::Line {
                    a: [0.0, 0.0],
                    b: [100.0, 0.0],
                },
                Seg::Line {
                    a: [100.0, 0.0],
                    b: [100.0, 3.0],
                },
                Seg::Arc {
                    center: [0.0, c],
                    radius: CROWN,
                    start: up_from,
                    sweep: FRAC_PI_2 - up_from,
                },
                Seg::Line {
                    a: [0.0, c + CROWN],
                    b: [0.0, 0.0],
                },
            ]],
        },
        angle: TAU,
    };
    let vane = Primitive::Extrude {
        frame: Frame::at([0.0, 0.0, 1.0]),
        profile: Profile {
            loops: vec![stadium([22.0, 0.0], 66.0, 2.0)],
        },
        height: 30.0,
    };
    let lift = |rad: f64, p: [f64; 2]| [p[0], p[1], crown_height(rad, p[0], p[1]).0];
    let over = |x: f64, y: f64| crown_height(CROWN, x, y).0 - 1.0;
    // The vane's share of the disc: the crown over the obround, above the vane's floor.
    let ends = |cx: f64, from: f64| {
        integrate2(
            |phi, rho| {
                let (sn, co) = phi.psin_cos();
                rho * over(cx + rho * co, rho * sn)
            },
            [from, from + PI],
            [0.0, 2.0],
        )
    };
    let shared = integrate2(over, [22.0, 88.0], [-2.0, 2.0])
        + ends(88.0, -FRAC_PI_2)
        + ends(22.0, FRAC_PI_2);
    let obround_area = 66.0 * 4.0 + PI * 4.0;
    let base_v = disc.volume() + vane.volume() - shared;
    let disc_area = disc.area();
    let base = Shape::bool(Op::Union, Shape::from(disc), Shape::from(vane));
    let length = |half: f64| 2.0 * (66.0 + PI * half);
    let crown_point = [0.0, 0.0, c];
    let (sweep, act, size, measures) = if round {
        let rad = 2.0;
        let big = CROWN + rad;
        let spine = crate::swept::Spine::sample(
            |t| {
                let (p, tan, n) = obround(4.0, t);
                let (z, zx, zy) = crown_height(big, p[0], p[1]);
                let centre = [p[0], p[1], z];
                let toward = [0, 1, 2].map(|k| (crown_point[k] - centre[k]) / big);
                (
                    centre,
                    [tan[0], tan[1], zx * tan[0] + zy * tan[1]],
                    [[-n[0], -n[1], 0.0], toward],
                )
            },
            0.0,
            length(4.0),
            8192,
            true,
        );
        (
            crate::swept::Sweep {
                spine,
                section: crate::swept::Section::Round {
                    radius: rad,
                    reach: 3.3,
                },
                fill: true,
            },
            Act::Fillet,
            rad,
            super::vane::round_measures(rad),
        )
    } else {
        let d = 1.0;
        // The edge's point at `t`, its tangent, and the outline's normal there.
        let edge = |t: f64| {
            let (p, tan, n) = obround(2.0, t);
            let (z, zx, zy) = crown_height(CROWN, p[0], p[1]);
            let dz = zx * tan[0] + zy * tan[1];
            let l = (1.0 + dz * dz).sqrt();
            ([p[0], p[1], z], [tan[0] / l, tan[1] / l, dz / l], n)
        };
        let spine = crate::swept::Spine::sample(
            |t| {
                let (e, tan, n) = edge(t);
                let in_plane = |q: Vec3| (0..3).map(|k| (q[k] - e[k]) * tan[k]).sum::<f64>();
                let dist = |q: Vec3| (0..3).map(|k| (q[k] - e[k]).powi(2)).sum::<f64>().sqrt();
                // On the wall: the outline's point at `u` raised to `h`.
                let wall = |[u, h]: [f64; 2]| {
                    let (p, ..) = obround(2.0, u);
                    [p[0], p[1], h]
                };
                let [u, h] = crate::swept::newton(
                    |x| {
                        let q = wall(x);
                        [in_plane(q), dist(q) - d]
                    },
                    [t, e[2] + d],
                    1e-12,
                )
                .unwrap_or_else(|| unreachable!("a contact on the wall"));
                // On the crown: out along the outline's normal by `m`, along it by `v`.
                let on_crown = |[m, v]: [f64; 2]| {
                    lift(
                        CROWN,
                        [e[0] + m * n[0] + v * tan[0], e[1] + m * n[1] + v * tan[1]],
                    )
                };
                let mv = crate::swept::newton(
                    |x| {
                        let q = on_crown(x);
                        [in_plane(q), dist(q) - d]
                    },
                    [d, 0.0],
                    1e-12,
                )
                .unwrap_or_else(|| unreachable!("a contact on the crown"));
                let (a, q) = (wall([u, h]), on_crown(mv));
                let (_, dtan, _) = obround(2.0, t);
                let (_, zx, zy) = crown_height(CROWN, e[0], e[1]);
                (
                    e,
                    [dtan[0], dtan[1], zx * dtan[0] + zy * dtan[1]],
                    [
                        [a[0] - e[0], a[1] - e[1], a[2] - e[2]],
                        [q[0] - e[0], q[1] - e[1], q[2] - e[2]],
                    ],
                )
            },
            0.0,
            length(2.0),
            8192,
            true,
        );
        (
            crate::swept::Sweep {
                spine,
                section: crate::swept::Section::Chord { reach: d * 1.01 },
                fill: true,
            },
            Act::Chamfer,
            d,
            super::vane::chamfer_measures(d),
        )
    };
    let truth = crate::swept::Truth {
        base: base.clone(),
        sweeps: vec![sweep],
        cut: vec![],
        join: vec![],
    };
    // The disc's area, less the crown inside the blend's contact curve, plus the wall above its
    // contact curve, the vane's top and the blend.
    let area =
        disc_area - measures.crown_inside + measures.wall_above + obround_area + measures.blend;
    let (p, ..) = obround(2.0, r.range(0.05, 0.95) * length(2.0));
    let exact = Exact {
        result_volume: Some(base_v + measures.fill),
        result_area: Some(area),
        truth: Some(truth),
        variant: Some(if round {
            "fillets/posts-on-a-ball"
        } else {
            "chamfers/posts-on-a-ball"
        }),
        chain: Some(vec![Step::Act(super::rolling::blend(
            act,
            vec![lift(CROWN, p)],
            size,
            vec![],
        ))]),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shared column's volume against a jittered sample of the ball and the post, and the
    /// cap's antiderivative against quadrature.
    #[test]
    fn a_post_on_a_ball_shares_its_quadrature() {
        let mut rng = Rng::new(17);
        let mut jitter = Rng::new(3);
        for case in 0..6 {
            rng.at_case(case);
            let (ball, post, exact) = post_on_a_ball(&mut rng);
            let both = Shape::bool(Op::Intersection, Shape::from(ball), Shape::from(post));
            let (lo, hi) = crate::oracle::bounds(&both).unwrap();
            let n = 48;
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n as f64).product();
            let mut got = 0.0;
            for i in 0..n {
                for j in 0..n {
                    for k in 0..n {
                        let q = [i, j, k].map(|x| x as f64 + jitter.range(0.0, 1.0));
                        let q = [0, 1, 2].map(|a| lo[a] + q[a] * (hi[a] - lo[a]) / n as f64);
                        if crate::oracle::contains(&both, q) {
                            got += cell;
                        }
                    }
                }
            }
            let v = exact.intersection_volume.unwrap();
            assert!((got - v).abs() < 0.01 * v, "{got} {v}");
        }
        // The cap's antiderivative against the suite's quadrature, on a rectangle off centre.
        let big = 5.0;
        let w = |x: f64, y: f64| (big * big - x * x - y * y).sqrt();
        let q = integrate2(|x, y| 1.0 / w(x, y), [-0.4, 2.1], [-0.6, 1.3]);
        let got = over_square(big, [-0.4, 2.1], [-0.6, 1.3]);
        assert!((got - q).abs() < 1e-12, "{got} {q}");
        // An independent figure for it (scipy's dblquad): 0.98471841155316.
        assert!((got - 0.984_718_411_553_16).abs() < 1e-12);
    }

    /// Each wall's frame placed back where the wall lies: the wall's own point at `X0` and at the
    /// side faces' `Y` is a corner of the square, and the post lies on the side `X > X0`.
    #[test]
    fn a_walls_frame_lands_on_the_square() {
        let (lo, hi) = ([-1.5, 0.5], [2.0, 3.25]);
        for wall in [Wall::XLow, Wall::XHigh, Wall::YLow, Wall::YHigh] {
            let (x0, ys) = wall.frame(lo, hi);
            let corners = [lo, [lo[0], hi[1]], [hi[0], lo[1]], hi];
            for y in ys {
                let p = wall.place([x0, y, 0.0]);
                assert!(
                    corners.iter().any(|c| c[0] == p[0] && c[1] == p[1]),
                    "{wall:?}"
                );
            }
            let inside = wall.place([x0 + 0.1, (ys[0] + ys[1]) / 2.0, 0.0]);
            assert!((lo[0]..=hi[0]).contains(&inside[0]) && (lo[1]..=hi[1]).contains(&inside[1]));
        }
    }

    /// A foot's and a rim's quadrature turned the whole half turn (side faces past the section)
    /// against Pappus on the section; and the chamfer's fan against the triangle by Pappus too,
    /// and the area each changes against Pappus on its curves. With both side faces through the
    /// axis, the area a chamfer cuts from their planes is twice its section.
    #[test]
    fn a_feet_quadrature_turned_a_half_turn_is_pappus() {
        for hole in [false, true] {
            let foot = Foot {
                big: 6.0,
                x0: 0.5,
                ys: [-1e9, 1e9],
                r: 0.8,
                hole,
                wall: Wall::XLow,
                stops: [None, None],
            };
            // Over a half turn the volume is π∬ s ds dx, the section's moment about the axis,
            // here by the same parametrisation in φ and a plain inner integral.
            let (big, x0, r, k) = (foot.big, foot.x0, foot.r, foot.k());
            let sc = foot.centre();
            let phi0 = ((foot.sphere_contact()[0] - (x0 - r)) / r).asin();
            let moment = integrate(
                |phi| {
                    let x = x0 - r + r * phi.sin();
                    let (sphere, arc) = ((big * big - x * x).sqrt(), sc - k * r * phi.cos());
                    r * phi.cos() * (arc * arc - sphere * sphere).abs() / 2.0
                },
                phi0,
                FRAC_PI_2,
            );
            let got = foot.fill();
            assert!(
                (got - PI * moment).abs() < 1e-9 * got,
                "{got} {}",
                PI * moment
            );
            // The chamfer's fan, the triangle, against Pappus on it: its area times π times its
            // centroid's distance from the axis.
            let (e, a, q) = foot.chamfer_points(0.7);
            let area = ((a[0] - e[0]) * (q[1] - e[1]) - (a[1] - e[1]) * (q[0] - e[0])).abs() / 2.0;
            let dq = [q[0] - a[0], q[1] - a[1]];
            let fan = foot.fan_by(
                e,
                |t| ([a[0] + t * dq[0], a[1] + t * dq[1]], dq),
                |s| foot.turned(s),
            );
            let pappus = PI * area * (e[1] + a[1] + q[1]) / 3.0;
            assert!((fan - pappus).abs() < 1e-9 * fan, "{fan} {pappus}");
            // The area a chamfer and a round change, turned a half turn, by Pappus on each
            // curve: the blend's face, less the wall's strip and the sphere's arc to the edge.
            let line = |t: f64| ([a[0] + t * dq[0], a[1] + t * dq[1]], dq);
            let strips = |a: [f64; 2], q: [f64; 2]| {
                PI * ((a[1] * a[1] - e[1] * e[1]).abs() / 2.0 + big * (e[0] - q[0]).abs())
            };
            let face = PI * dq[0].hypot(dq[1]) * (a[1] + q[1]) / 2.0;
            let got = foot.area_change(Some((0.7, &line)));
            let want = face - strips(a, q);
            assert!((got - want).abs() < 1e-9 * want.abs(), "{got} {want}");
            let face = PI * r * (sc * (FRAC_PI_2 - phi0) - k * r * (1.0 - phi0.sin()));
            let got = foot.area_change(None);
            let want = face - strips([x0, sc], foot.sphere_contact());
            assert!((got - want).abs() < 1e-9 * want.abs(), "{got} {want}");
            let flat = Foot {
                ys: [0.0, 0.0],
                ..foot
            };
            let turn = 2.0 * (0.7 / (2.0 * big)).asin();
            let section = area - k * big * big * (turn - turn.sin()) / 2.0;
            let got = flat.area_change(Some((0.7, &line)));
            assert!(
                (got - 2.0 * section).abs() < 1e-9 * section,
                "{got} {section}"
            );
        }
    }

    /// The conic of [`Foot::conic_at`] runs from the wall's contact to the sphere's, tangent to
    /// the lines to its corner, and stays on the air's (or the material's) side of the sphere;
    /// at the circle's weight between two square planes it would be the round.
    #[test]
    fn a_feet_conic_is_tangent_at_its_contacts() {
        for hole in [false, true] {
            let foot = Foot {
                big: 7.0,
                x0: -1.0,
                ys: [-2.0, 2.0],
                r: 0.9,
                hole,
                wall: Wall::XLow,
                stops: [None, None],
            };
            let (d, rho) = (0.9, 0.4);
            let (_, a, q) = foot.chamfer_points(d);
            let (c, _) = foot.conic(d, rho);
            let (p0, d0) = foot.conic_at(d, rho, 0.0);
            let (p1, d1) = foot.conic_at(d, rho, 1.0);
            let cross = |u: [f64; 2], v: [f64; 2]| u[0] * v[1] - u[1] * v[0];
            assert!((p0[0] - a[0]).hypot(p0[1] - a[1]) < 1e-14);
            assert!((p1[0] - q[0]).hypot(p1[1] - q[1]) < 1e-14);
            assert!(cross(d0, [c[0] - a[0], c[1] - a[1]]).abs() < 1e-12);
            assert!(cross(d1, [q[0] - c[0], q[1] - c[1]]).abs() < 1e-12);
            for i in 1..20 {
                let (p, _) = foot.conic_at(d, rho, i as f64 / 20.0);
                let outside = p[0].hypot(p[1]) > foot.big;
                assert_eq!(outside, !hole, "{p:?}");
                assert!(p[0] <= foot.x0);
            }
        }
    }

    /// A jittered sample's count of the points where a case's truth and its base differ, about the
    /// blended wall, against the change its quadrature gives: chamfered posts, and holes' rims
    /// rounded, chamfered and blended by a conic.
    #[test]
    fn blended_feet_and_rims_fill_their_quadrature() {
        let mut rng = Rng::new(8);
        let mut jitter = Rng::new(1);
        let mut draws: Vec<Drawn> = (0..2).map(|_| post_foot_chamfer(&mut rng)).collect();
        draws.extend((0..6).map(|i| {
            rng.at_case(i / 2);
            hole_rim(&mut rng, i % 2 == 0)
        }));
        for (base, _, exact) in draws {
            let truth = exact.truth.unwrap();
            let Some(Step::Act(f)) = exact.chain.as_ref().and_then(|c| c.first()) else {
                panic!("one act");
            };
            let Shape::Bool(op, ball, block) = &base else {
                panic!("ball and block");
            };
            let Shape::Prim(Primitive::Box { frame, size }) = block.as_ref() else {
                panic!("a box");
            };
            let Shape::Prim(Primitive::Sphere { radius: big, .. }) = ball.as_ref() else {
                panic!("a ball");
            };
            let (x0, y0, y1) = (frame.origin[0], frame.origin[1], frame.origin[1] + size[1]);
            let rad = f.size;
            let z = |y: f64| (big * big - x0 * x0 - y * y).sqrt();
            let far = y0.abs().max(y1.abs());
            let lo = [x0 - 2.0 * rad, y0 - 0.5, z(far) - 2.0 * rad];
            let hi = [x0, y1 + 0.5, z(0.0) + 1.5 * rad];
            let n = [16, 80, 80];
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
            let mut got = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for k in 0..n[2] {
                        let q = [i, j, k].map(|x| x as f64 + jitter.range(0.0, 1.0));
                        let q = [0, 1, 2].map(|a| lo[a] + q[a] * (hi[a] - lo[a]) / n[a] as f64);
                        if truth.contains(q) != crate::oracle::contains(&base, q) {
                            got += cell;
                        }
                    }
                }
            }
            let shared = integrate2(
                |x, y| (big * big - x * x - y * y).sqrt() - frame.origin[2],
                [x0, x0 + size[0]],
                [y0, y1],
            );
            let ball_v = 4.0 * PI * big.powi(3) / 3.0;
            let base_v = if *op == Op::Union {
                ball_v + size[0] * size[1] * size[2] - shared
            } else {
                ball_v - shared
            };
            let want = (exact.result_volume.unwrap() - base_v).abs();
            assert!(
                (got - want).abs() < 0.05 * want,
                "{:?}: {got} {want}",
                f.act
            );
        }
    }

    /// The posts' rounded feet. Where exact, a jittered sample's count of the points where the
    /// truth and the base differ, about the post's foot, against the change the figures give.
    /// Where open, the inner limit within the outer at a sample about the zones (or the foot),
    /// and Q5's volumes in order about the base's.
    #[test]
    fn rounded_feet_keep_their_figures() {
        let mut rng = Rng::new(5);
        let mut jitter = Rng::new(2);
        let mut draws: Vec<Drawn> = (0..2).map(|_| post_foot_round(&mut rng)).collect();
        draws.extend((0..8).map(|case| {
            rng.at_case(case);
            post_feet_round(&mut rng)
        }));
        draws.extend((0..4).map(|case| {
            rng.at_case(case);
            post_foot_kinds(&mut rng)
        }));
        let (mut exact_n, mut open_n) = (0, 0);
        for (base, _, exact) in draws {
            let Shape::Bool(_, ball, post) = &base else {
                panic!("ball and post");
            };
            let Shape::Prim(Primitive::Box { frame, size }) = post.as_ref() else {
                panic!("a box");
            };
            let Shape::Prim(Primitive::Sphere { radius: big, .. }) = ball.as_ref() else {
                panic!("a ball");
            };
            let Some(Step::Act(f)) = exact.chain.as_ref().and_then(|c| c.first()) else {
                panic!("one act");
            };
            let rad = if f.act == Act::FilletRadii {
                f.radii.iter().copied().fold(0.0, f64::max)
            } else {
                f.size
            };
            let o = frame.origin;
            let shared = integrate2(
                |x, y| (big * big - x * x - y * y).sqrt() - o[2],
                [o[0], o[0] + size[0]],
                [o[1], o[1] + size[1]],
            );
            let base_v = 4.0 * PI * big.powi(3) / 3.0 + size[0] * size[1] * size[2] - shared;
            let lo = [o[0] - 2.0 * rad, o[1] - 2.0 * rad];
            let hi = [o[0] + size[0] + 2.0 * rad, o[1] + size[1] + 2.0 * rad];
            let far = lo[0]
                .abs()
                .max(hi[0].abs())
                .hypot(lo[1].abs().max(hi[1].abs()));
            let near = |a: f64, b: f64| {
                if a * b <= 0.0 {
                    0.0
                } else {
                    a.abs().min(b.abs())
                }
            };
            let near = near(lo[0], hi[0]).hypot(near(lo[1], hi[1]));
            let z = |d: f64| (big * big - d * d).sqrt();
            let lo = [lo[0], lo[1], z(far) - 2.0 * rad];
            let hi = [hi[0], hi[1], z(near) + 1.5 * rad];
            if let Some(sound) = &exact.sound {
                let Some(Limits::Swept { inner, outer }) = &sound.limits else {
                    panic!("swept limits");
                };
                let bx = sound
                    .zone
                    .as_ref()
                    .and_then(crate::oracle::bounds)
                    .unwrap_or((lo, hi));
                for q in crate::oracle::samples(bx, 3000) {
                    assert!(!inner.contains(q) || outer.contains(q), "{q:?}");
                }
                assert!(base_v <= sound.least && sound.least <= sound.most);
                open_n += 1;
                continue;
            }
            let truth = exact.truth.unwrap();
            // Only within 2r outside the post's square can the blend change anything.
            let ring = |q: Vec3| {
                let dx = (o[0] - q[0]).max(q[0] - o[0] - size[0]).max(0.0);
                let dy = (o[1] - q[1]).max(q[1] - o[1] - size[1]).max(0.0);
                let d = dx.hypot(dy);
                d > 0.0 && d <= 2.0 * rad
            };
            let n =
                [0, 1, 2].map(|k| ((hi[k] - lo[k]) / rad * if k < 2 { 6.0 } else { 8.0 }) as usize);
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
            let mut got = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for l in 0..n[2] {
                        let q = [i, j, l].map(|x| x as f64 + jitter.range(0.0, 1.0));
                        let q = [0, 1, 2].map(|a| lo[a] + q[a] * (hi[a] - lo[a]) / n[a] as f64);
                        if ring(q) && truth.contains(q) != crate::oracle::contains(&base, q) {
                            got += cell;
                        }
                    }
                }
            }
            let want = exact.result_volume.unwrap() - base_v;
            assert!(
                (got - want).abs() < 0.05 * want,
                "{:?}: {got} {want}",
                f.act
            );
            exact_n += 1;
        }
        assert!(exact_n >= 4 && open_n >= 2, "{exact_n} {open_n}");
    }

    /// A mitered corner of two feet on a ball so big its top is nearly a plane, against the
    /// corner of two plane fills of radii `a` and `b` square to each other and to the floor: at
    /// height `z` each fill is `ρ − √(ρ² − (ρ − z)²)` wide out from its wall, and the corner holds
    /// the product of the two widths, so `∫ w_a w_b dz` up to the lower top; at one radius r its
    /// area, two quarter cylinders' over the triangles either side of the crease less the floor's
    /// square, `2r²(π/2 − 1) − r²`. To the ball's curvature, here 10⁻⁴.
    #[test]
    fn a_mitered_post_corner_is_the_plane_corner_on_a_big_ball() {
        let big = 1e4;
        let width = |rho: f64, z: f64| rho - (rho * rho - (rho - z).powi(2)).max(0.0).sqrt();
        for (ra, rb) in [(1.0, 1.0), (1.0, 0.5), (0.4, 0.9)] {
            let (lo, hi) = ([-2.0, -2.0], [2.0, 2.0]);
            let foot = |wall: Wall, r: f64| {
                let (x0, ys) = wall.frame(lo, hi);
                Foot {
                    big,
                    x0,
                    ys,
                    r,
                    hole: false,
                    wall,
                    stops: [None, None],
                }
            };
            let (a, b) = (foot(Wall::XLow, ra), foot(Wall::YLow, rb));
            assert_eq!(a.wall.place([a.x0, a.ys[0], 0.0]), [-2.0, -2.0, 0.0]);
            assert_eq!(b.wall.place([b.x0, b.ys[1], 0.0]), [-2.0, -2.0, 0.0]);
            let (dv, da, kept) = post_miter(&a, 0, &b);
            // The kept end face: where one round stands higher at its wall than the other there,
            // `∫ max(0, h_a(u) − r_b) du` for the fill's height `h(u) = ρ − √(2ρu − u²)` at `u`
            // from its wall, under u = s², and the like the other way; nothing at one radius.
            let height = |rho: f64, u: f64| rho - (2.0 * rho * u - u * u).max(0.0).sqrt();
            let face = |big_r: f64, small: f64| {
                if big_r <= small {
                    return 0.0;
                }
                // Where h(u) = small: 2ρu − u² = (ρ − small)².
                let end = big_r - (big_r * big_r - (big_r - small).powi(2)).sqrt();
                integrate(
                    |s| (height(big_r, s * s) - small) * 2.0 * s,
                    0.0,
                    end.sqrt(),
                )
            };
            let plane_kept = face(ra, rb) + face(rb, ra);
            assert!(
                (kept - plane_kept).abs() < 1e-3 * plane_kept.max(1e-9),
                "{ra} {rb}: {kept} {plane_kept}"
            );
            // Under z = s², which takes out each width's square root at the floor.
            let want = integrate(
                |s| width(ra, s * s) * width(rb, s * s) * 2.0 * s,
                0.0,
                ra.min(rb).sqrt(),
            );
            assert!((dv - want).abs() < 1e-3 * want, "{ra} {rb}: {dv} {want}");
            if ra == rb {
                let r: f64 = ra;
                assert!((want - 2.0 * (5.0 / 6.0 - FRAC_PI_4) * r.powi(3)).abs() < 1e-12);
                let plane = (PI - 3.0) * r * r;
                assert!((da - plane).abs() < 1e-3 * plane, "{da} {plane}");
            }
        }
    }

    /// A mitered corner's truth, what both feet's rounds run on fill outside the corner, on a
    /// grid in plan over the quadrant, each column's top by bisection up from the sphere, against
    /// [`post_miter`]'s volume, at one radius and at two; at one radius the corner's piece is the
    /// one the case's truth holds, and at two the case is open. And the end faces' parts that stay
    /// where the two rounds meet the corner upright at different heights, the square being off
    /// centre: on each side face's plane just past the corner, a grid of the points one round
    /// fills there and the corner's piece does not, against [`post_miter`]'s third figure.
    #[test]
    fn a_mitered_post_corners_truth_fills_what_its_volume_says() {
        let big = 8.0;
        let (lo, hi) = ([-1.0, -1.5], [1.5, 1.0]);
        for (ra, rb, how) in [(0.3, 0.3, FootBlend::Round), (0.35, 0.2, FootBlend::Radii)] {
            let walls = [(Wall::XLow, ra), (Wall::YLow, rb)];
            let (base, _, exact) = post_feet(
                big,
                0.3 * big,
                (lo, hi),
                10.0,
                &walls,
                how,
                CornerOther::Miter,
            );
            let foot = |wall: Wall, r: f64| {
                let (x0, ys) = wall.frame(lo, hi);
                Foot {
                    big,
                    x0,
                    ys,
                    r,
                    hole: false,
                    wall,
                    stops: [None, None],
                }
            };
            let (fa, fb) = (foot(Wall::XLow, ra), foot(Wall::YLow, rb));
            let both = crate::swept::Sweep {
                spine: crate::swept::Spine {
                    points: vec![],
                    tangents: vec![],
                    sides: vec![],
                    closed: false,
                },
                section: crate::swept::Section::Both(Box::new([
                    fa.round_sweep(),
                    fb.round_sweep(),
                ])),
                fill: true,
            };
            if ra == rb {
                let truth = exact.truth.unwrap();
                let pairs: Vec<_> = truth
                    .sweeps
                    .iter()
                    .filter(|w| matches!(w.section, crate::swept::Section::Both(_)))
                    .collect();
                assert_eq!(pairs, [&both]);
            } else {
                assert!(exact.truth.is_none() && exact.sound.is_some());
            }
            let pairs = [&both];
            let (dv, _, kept) = post_miter(&fa, 0, &fb);
            // The kept faces: on the plane y = lo[1] just past the corner (x < lo[0]), between
            // the top of what a fills and of what the piece does, column by column, each top by
            // bisection up from the sphere; on x = lo[0] (y < lo[1]) the like for b. Under
            // u = 0.1·s², the midpoints of 2000 steps in s.
            let top = |held: &dyn Fn(Vec3) -> bool, q: [f64; 2]| {
                let w = (big * big - q[0] * q[0] - q[1] * q[1]).sqrt();
                let at = |z: f64| {
                    held([q[0], q[1], z]) && !crate::oracle::contains(&base, [q[0], q[1], z])
                };
                if !at(w + 1e-9) {
                    return w;
                }
                let (mut a, mut b) = (w + 1e-9, w + 1.0);
                for _ in 0..50 {
                    let m = 0.5 * (a + b);
                    if at(m) {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                0.5 * (a + b)
            };
            let n = 2000;
            let mut faces = 0.0;
            for (f, along) in [(&fa, 0), (&fb, 1)] {
                let run = f.round_sweep();
                for i in 0..n {
                    let s = (i as f64 + 0.5) / n as f64;
                    let u = 0.1 * s * s;
                    let mut q = [lo[0], lo[1]];
                    q[along] -= u;
                    q[1 - along] -= 1e-9;
                    let gap = top(&|p| run.holds(p), q) - top(&|p| both.holds(p), q);
                    faces += gap.max(0.0) * 0.2 * s / n as f64;
                }
            }
            assert!(kept > 0.0, "{kept}");
            assert!(
                (faces - kept).abs() < 0.01 * kept,
                "{ra} {rb}: {faces} {kept}"
            );
            let n = 200;
            let span = 2.0 * ra.max(rb);
            let step = span / n as f64;
            let mut sum = 0.0;
            for i in 0..n {
                for j in 0..n {
                    let q = [
                        lo[0] - span + step * (i as f64 + 0.5),
                        lo[1] - span + step * (j as f64 + 0.5),
                    ];
                    let w = (big * big - q[0] * q[0] - q[1] * q[1]).sqrt();
                    let held = |z: f64| {
                        let p = [q[0], q[1], z];
                        pairs[0].holds(p) && !crate::oracle::contains(&base, p)
                    };
                    if !held(w + 1e-9) {
                        continue;
                    }
                    let (mut a, mut b) = (w + 1e-9, w + span);
                    for _ in 0..30 {
                        let m = 0.5 * (a + b);
                        if held(m) {
                            a = m;
                        } else {
                            b = m;
                        }
                    }
                    sum += step * step * (0.5 * (a + b) - w);
                }
            }
            assert!((sum - dv).abs() < 0.01 * dv, "{ra} {rb}: {sum} {dv}");
        }
    }

    /// The vane's round and chamfer along a straight run, where each is turned about the line
    /// through the crown's centre along y: the round fills, between the wall and the ball's
    /// centre, every point more than 2 from the centre's circle of radius 802 in the plane
    /// y = −4; the chamfer fills what lies on the edge's side of the chord between its contacts,
    /// 1 up the wall and 1 round the crown's great circle from the edge.
    #[test]
    fn a_vanes_blends_along_a_straight_run_are_turned() {
        let mut rng = Rng::new(4);
        let mut jitter = Rng::new(6);
        let c = crown_centre();
        let (mut rounds, mut chamfers) = (0, 0);
        while rounds == 0 || chamfers == 0 {
            let (base, _, exact) = vane_on_a_crown(&mut rng, rounds == 0);
            let Some(Step::Act(f)) = exact.chain.as_ref().and_then(|c| c.first()) else {
                panic!("one act");
            };
            let inner = exact.truth.expect("the truth");
            let mut filled = 0;
            for _ in 0..3000 {
                let (x, y) = (jitter.range(30.0, 80.0), jitter.range(-4.5, -2.0));
                // `s` out from the line through the crown's centre along y, in the plane x, z.
                let s = 799.9 + jitter.range(0.0, 3.0);
                let z = c + (s * s - x * x).sqrt();
                let p = [x, y, z];
                if crate::oracle::contains(&base, p) {
                    continue;
                }
                let want = if f.act == Act::Fillet {
                    // In the plane square to the run, the ball's centre is at y = −4 and
                    // √(802² − 16) out from the line through the crown's centre along y.
                    let sc = (802.0f64 * 802.0 - 16.0).sqrt();
                    let off = (y + 4.0).hypot(s - sc);
                    if y < -4.0 || s > sc {
                        continue;
                    }
                    off > 2.0
                } else {
                    let turn = 2.0 * (1.0f64 / 1600.0).asin();
                    let se = (800.0f64 * 800.0 - 4.0).sqrt();
                    let pe = se.atan2(-2.0);
                    let (e, a) = ([-2.0, se], [-2.0, se + 1.0]);
                    let q = [800.0 * (pe + turn).cos(), 800.0 * (pe + turn).sin()];
                    let side =
                        |u: [f64; 2]| (q[0] - a[0]) * (u[1] - a[1]) - (q[1] - a[1]) * (u[0] - a[0]);
                    side([y, s]) * side(e) > 0.0
                };
                filled += usize::from(want);
                assert_eq!(inner.contains(p), want, "{:?} {p:?}", f.act);
            }
            assert!(filled > 100, "{filled}");
            if f.act == Act::Fillet {
                rounds += 1;
            } else {
                chamfers += 1;
            }
        }
    }

    /// Past a square hole's side faces the rim's blend takes nothing, so there the truth holds a
    /// point just when the base does: on the suite's own sample of the truth's box, on both sides
    /// of the blended wall's plane, for each kind of blend.
    #[test]
    fn a_hole_rims_truth_takes_nothing_past_the_side_faces() {
        let mut rng = Rng::new(1 ^ crate::generate::fnv("fillet-square-hole-rim-in-a-ball"));
        let mut acts = std::collections::BTreeSet::new();
        for i in 0..24 {
            rng.at_case(i / 2);
            let (base, _, exact) = hole_rim(&mut rng, i % 2 == 0);
            let Step::Act(f) = &exact.chain.as_ref().unwrap()[0] else {
                panic!("one act")
            };
            acts.insert(f.act.word());
            let Shape::Bool(_, _, hole) = &base else {
                panic!("a ball less a box")
            };
            let Shape::Prim(Primitive::Box { frame, size }) = &**hole else {
                panic!("a box")
            };
            let ys = [frame.origin[1], frame.origin[1] + size[1]];
            let truth = exact.truth.as_ref().unwrap();
            let pts = crate::oracle::samples(truth.bounds().unwrap(), 4096);
            for p in pts.into_iter().filter(|p| p[1] < ys[0] || p[1] > ys[1]) {
                assert_eq!(
                    truth.contains(p),
                    crate::oracle::contains(&base, p),
                    "{:?} at {p:?}",
                    f.act
                );
            }
        }
        assert_eq!(acts.len(), 3, "{acts:?}");
    }
}
