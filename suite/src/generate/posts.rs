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
}
