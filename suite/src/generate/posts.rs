//! Square posts on a ball: the unblended post, ball ∪ post, whose measures the suite works by its
//! own quadrature over the post's square.

use super::*;
use crate::portable::Portable;
use crate::swept::{integrate, integrate2};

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
    let (x0, y0) = match r.next_u64() % 4 {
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

/// A square post on a ball whose wall `x = x0`, facing −x, has its foot rounded by `r`.
struct Foot {
    big: f64,
    x0: f64,
    ys: [f64; 2],
    r: f64,
}

impl Foot {
    /// The sphere and the wall, and so the round, are the same in every plane through the line
    /// `y = z = 0`: in such a plane, with `s` the distance from that line, the ball's centre is
    /// `(x0 − r, s_c)` with `s_c = √((R + r)² − (x0 − r)²)`.
    fn centre(&self) -> f64 {
        ((self.big + self.r).ppowi(2) - (self.x0 - self.r).ppowi(2)).sqrt()
    }

    /// The fill's volume between the post's side faces `y = y0` and `y = y1`. In the plane at
    /// angle θ from +y about the x axis, the section lies between the sphere `s = √(R² − x²)` and
    /// the ball's arc, from the sphere's contact to the wall; each point of it at `s` runs round
    /// from `θ = acos(y1/s)` to `acos(y0/s)`, so the volume is
    /// `∬ s·(acos(y0/s) − acos(y1/s)) ds dx`, with x along the ball's arc as
    /// `x0 − r + r·sin φ`, so the integrand stays smooth, by the suite's quadrature.
    fn fill(&self) -> f64 {
        let (big, x0, r) = (self.big, self.x0, self.r);
        let sc = self.centre();
        // The sphere's contact lies on the line from the origin to the centre.
        let xt = (x0 - r) * big / (big + r);
        let phi0 = ((xt - (x0 - r)) / r).pasin();
        let [y0, y1] = self.ys;
        integrate(
            |phi| {
                let (sn, co) = phi.psin_cos();
                let x = x0 - r + r * sn;
                let (lo, hi) = ((big * big - x * x).sqrt(), sc - r * co);
                r * co
                    * integrate(
                        |s| {
                            s * ((y0 / s).clamp(-1.0, 1.0).pacos()
                                - (y1 / s).clamp(-1.0, 1.0).pacos())
                        },
                        lo,
                        hi.max(lo),
                    )
            },
            phi0,
            FRAC_PI_2,
        )
    }

    /// The round as a truth on `base`: the ball's centre runs on the circle of radius `s_c` in
    /// the plane `x = x0 − r`, past both side faces, and what it fills past them is cut away.
    fn truth(&self, base: Shape) -> crate::swept::Truth {
        let (big, x0, r) = (self.big, self.x0, self.r);
        let sc = self.centre();
        let [y0, y1] = self.ys;
        let (t0, t1) = (((y1 + 2.0 * r) / sc).pacos(), ((y0 - 2.0 * r) / sc).pacos());
        let spine = crate::swept::Spine::sample(
            |t| {
                let (sn, co) = t.psin_cos();
                let c = [x0 - r, sc * co, sc * sn];
                let q = big + r;
                (
                    c,
                    [0.0, -sc * sn, sc * co],
                    [[1.0, 0.0, 0.0], [-c[0] / q, -c[1] / q, -c[2] / q]],
                )
            },
            t0,
            t1,
            512,
            false,
        );
        let se = (big * big - x0 * x0).sqrt();
        let reach = r.phypot(sc - se) * 1.01;
        let ball: Shape = Primitive::Sphere {
            frame: Frame::at([0.0; 3]),
            radius: big,
        }
        .into();
        let past = |lo: f64, hi: f64| {
            Shape::bool(
                Op::Difference,
                Shape::from(axis_box([x0 - 3.0 * r, lo, 0.0], [x0, hi, big + 2.0 * r])),
                ball.clone(),
            )
        };
        crate::swept::Truth {
            base,
            sweeps: vec![crate::swept::Sweep {
                spine,
                section: crate::swept::Section::Round { radius: r, reach },
                fill: true,
            }],
            cut: vec![past(y1, y1 + 4.0 * r), past(y0 - 4.0 * r, y0)],
            join: vec![],
        }
    }
}

impl Foot {
    /// The edge's point, the wall's contact and the sphere's contact of a chamfer of `d` in the
    /// plane through the x axis, as `(x, s)`: the wall's `d` up the wall, the sphere's the chord
    /// `d` from the edge, `2·asin(d/2R)` round the circle.
    fn chamfer_points(&self, d: f64) -> ([f64; 2], [f64; 2], [f64; 2], f64) {
        let (big, x0) = (self.big, self.x0);
        let se = (big * big - x0 * x0).sqrt();
        let pe = se.patan2(x0);
        let turn = 2.0 * (d / (2.0 * big)).pasin();
        let (sn, co) = (pe + turn).psin_cos();
        ([x0, se], [x0, se + d], [big * co, big * sn], turn)
    }

    /// `g(s) = s·(acos(y0/s) − acos(y1/s))`: summed over a region of the plane through the x axis,
    /// the volume the region makes turned between the side faces.
    fn turned(&self, s: f64) -> f64 {
        let [y0, y1] = self.ys;
        s * ((y0 / s).clamp(-1.0, 1.0).pacos() - (y1 / s).clamp(-1.0, 1.0).pacos())
    }

    /// A chamfer's fill of `d` between the side faces: in each plane through the x axis, the
    /// triangle on the edge and the two contacts less the circle's segment that bulges into it
    /// past the chord, each turned as in [`Foot::fill`]. The triangle by the collapsed square
    /// `e + u·((a − e) + v·(q − a))`, whose Jacobian is `u` times twice the triangle's area
    /// (M. G. Duffy, SIAM J. Numer. Anal. 19, 1982, pp. 1260–1262); the segment in polar form,
    /// between the chord `ρ = h/cos(φ − φ_m)` and the circle.
    fn chamfer_fill(&self, d: f64) -> f64 {
        let big = self.big;
        let (e, a, q, turn) = self.chamfer_points(d);
        let (ae, qa) = ([a[0] - e[0], a[1] - e[1]], [q[0] - a[0], q[1] - a[1]]);
        let twice = (ae[0] * qa[1] - ae[1] * qa[0]).abs();
        let triangle = integrate2(
            |u, v| {
                let p = [0, 1].map(|k| e[k] + u * (ae[k] + v * qa[k]));
                u * twice * self.turned(p[1])
            },
            [0.0, 1.0],
            [0.0, 1.0],
        );
        let pe = e[1].patan2(e[0]);
        let (h, pm) = (big * (turn / 2.0).pcos(), pe + turn / 2.0);
        let segment = integrate(
            |phi| {
                let sn = phi.psin();
                let from = h / (phi - pm).pcos();
                integrate(|rho| rho * self.turned(rho * sn), from, big)
            },
            pe,
            pe + turn,
        );
        triangle - segment
    }

    /// The chamfer as a truth on `base`: the edge's circle, past both side faces, with the chord
    /// between its contacts in each plane through the x axis; what it fills past the side faces
    /// is cut away.
    fn chamfer_truth(&self, d: f64, base: Shape) -> crate::swept::Truth {
        let (big, x0, r) = (self.big, self.x0, d);
        let (e, a, q, _) = self.chamfer_points(d);
        let se = e[1];
        let [y0, y1] = self.ys;
        let (t0, t1) = (((y1 + 2.0 * r) / se).pacos(), ((y0 - 2.0 * r) / se).pacos());
        let spine = crate::swept::Spine::sample(
            |t| {
                let (sn, co) = t.psin_cos();
                let side = |p: [f64; 2]| [p[0] - e[0], (p[1] - e[1]) * co, (p[1] - e[1]) * sn];
                (
                    [x0, se * co, se * sn],
                    [0.0, -se * sn, se * co],
                    [side(a), side(q)],
                )
            },
            t0,
            t1,
            512,
            false,
        );
        let ball: Shape = Primitive::Sphere {
            frame: Frame::at([0.0; 3]),
            radius: big,
        }
        .into();
        let past = |lo: f64, hi: f64| {
            Shape::bool(
                Op::Difference,
                Shape::from(axis_box([x0 - 3.0 * r, lo, 0.0], [x0, hi, big + 2.0 * r])),
                ball.clone(),
            )
        };
        crate::swept::Truth {
            base,
            sweeps: vec![crate::swept::Sweep {
                spine,
                section: crate::swept::Section::Chord { reach: d * 1.01 },
                fill: true,
            }],
            cut: vec![past(y1, y1 + 4.0 * r), past(y0 - 4.0 * r, y0)],
            join: vec![],
        }
    }
}

/// `fillets/posts-on-a-ball`, one wall's foot rounded: the post of [`post_on_a_ball`], centred,
/// off centre or with its wall 10⁻² to 0 from the pole, its wall `x = x0` rounded `r` where it
/// meets the ball. The sphere and the wall are both turned into themselves about the x axis, so
/// the round is the plane round in each plane through that axis, turned, and cut by the post's
/// side faces at its ends: its volume by the suite's quadrature over the section, the base's by
/// the post's.
pub(super) fn post_foot_round(r: &mut Rng) -> Drawn {
    post_foot(r, false)
}

/// `fillets/posts-on-a-ball`, one wall's foot chamfered: as [`post_foot_round`], the chamfer's
/// contacts the straight distance `d` from the edge up the wall and on the sphere, its cut the
/// cone through the two contact circles.
pub(super) fn post_foot_chamfer(r: &mut Rng) -> Drawn {
    post_foot(r, true)
}

fn post_foot(r: &mut Rng, chamfer: bool) -> Drawn {
    let big = r.range(5.0, 10.0);
    let floor = 0.3 * big;
    let side = big * r.range(0.25, 0.45);
    let half = side / 2.0;
    let x0 = match r.next_u64() % 3 {
        0 => -half,
        1 => -big * r.range(0.1, 0.3),
        _ => [1e-2, 1e-3, 1e-6, 0.0][(r.next_u64() % 4) as usize],
    };
    let y0 = r.range(-0.2, 0.2) * big - half;
    let ys = [y0, y0 + side];
    let rad = side * r.range(0.1, 0.3);
    let foot = Foot {
        big,
        x0,
        ys,
        r: rad,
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
    let exact = Exact {
        result_volume: Some(
            base_v
                + if chamfer {
                    foot.chamfer_fill(rad)
                } else {
                    foot.fill()
                },
        ),
        truth: Some(if chamfer {
            foot.chamfer_truth(rad, base.clone())
        } else {
            foot.truth(base.clone())
        }),
        chain: Some(vec![Step::Act(super::rolling::blend(
            if chamfer { Act::Chamfer } else { Act::Fillet },
            vec![edge],
            rad,
            vec![],
        ))]),
        variant: Some("fillets/posts-on-a-ball"),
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
        for _ in 0..6 {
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

    /// The fill's quadrature turned the whole half turn (side faces past the section) against
    /// Pappus on its section, and against a jittered sample of the truth on a post.
    #[test]
    fn a_post_foots_round_fills_its_quadrature() {
        let foot = Foot {
            big: 6.0,
            x0: 0.5,
            ys: [-20.0, 20.0],
            r: 0.8,
        };
        // Over a half turn the volume is π∬ s ds dx, the section's moment about the axis, here
        // by the same parametrisation in φ and a plain inner integral.
        let (big, x0, r) = (foot.big, foot.x0, foot.r);
        let sc = foot.centre();
        let xt = (x0 - r) * big / (big + r);
        let phi0 = ((xt - (x0 - r)) / r).asin();
        let moment = integrate(
            |phi| {
                let x = x0 - r + r * phi.sin();
                let (lo, hi) = ((big * big - x * x).sqrt(), sc - r * phi.cos());
                r * phi.cos() * (hi * hi - lo * lo) / 2.0
            },
            phi0,
            FRAC_PI_2,
        );
        // With |y0|, |y1| past every s the turn is from 0 to π: acos(−1) − acos(1).
        let half_turn = Foot {
            ys: [-1e9, 1e9],
            ..foot
        };
        let got = half_turn.fill();
        assert!(
            (got - PI * moment).abs() < 1e-9 * got,
            "{got} {}",
            PI * moment
        );
        let mut rng = Rng::new(8);
        let mut jitter = Rng::new(1);
        for k in 0..6 {
            let (base, _, exact) = post_foot(&mut rng, k % 2 == 1);
            let truth = exact.truth.unwrap();
            let Shape::Bool(_, _, post) = &base else {
                panic!("ball ∪ post");
            };
            let Shape::Prim(Primitive::Box { frame, size }) = post.as_ref() else {
                panic!("a box");
            };
            let (x0, y0, y1) = (frame.origin[0], frame.origin[1], frame.origin[1] + size[1]);
            let Some(Step::Act(f)) = exact.chain.as_ref().and_then(|c| c.first()) else {
                panic!("one fillet");
            };
            let (rad, big) = (f.size, f.points[0][2].hypot(x0).hypot(f.points[0][1]));
            let z = |y: f64| (big * big - x0 * x0 - y * y).sqrt();
            let far = y0.abs().max(y1.abs());
            let lo = [x0 - 1.5 * rad, y0 - 0.5, z(far) - 1.5 * rad];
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
            let Shape::Bool(_, ball, _) = &base else {
                unreachable!()
            };
            let Shape::Prim(Primitive::Sphere { radius, .. }) = ball.as_ref() else {
                panic!("a ball");
            };
            let shared = integrate2(
                |x, y| (radius * radius - x * x - y * y).sqrt() - frame.origin[2],
                [x0, x0 + size[0]],
                [y0, y1],
            );
            let base_v = 4.0 * PI * radius.powi(3) / 3.0 + size[0] * size[1] * size[2] - shared;
            let want = exact.result_volume.unwrap() - base_v;
            assert!((got - want).abs() < 0.05 * want, "{got} {want}");
        }
    }
}
