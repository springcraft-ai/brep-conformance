//! Rounds left open within limits where a chain turns more tightly than its ball: the contract
//! bounds each such turn by a ball about it, and the volumes inside that ball are worked here.

use super::*;

/// A square convex corner of a prism, its upright edge rounded `rho`, under a top loop rounded by a
/// larger `r`. In the corner's own frame the turn of the trimmed path of centres is the origin,
/// `u` and `v` run square to the two walls, which stand at `u = r` and `v = r`, the top is at
/// `w = r`, and the upright round's axis is at `u = v = r − rho`. The figures hold while the ball
/// of radius [`SquareTurn::reach`] about the turn meets nothing else of the prism: no other
/// corner, no end of either run and not the bottom.
#[derive(Clone, Copy, Debug)]
pub(super) struct SquareTurn {
    pub r: f64,
    pub rho: f64,
}

impl SquareTurn {
    /// The radius `r(1 + 1/sin(α/2))` of the ball about the turn within which the result is open,
    /// with α = 90° the angle between the path's two branches.
    pub(super) fn reach(&self) -> f64 {
        self.r * (1.0 + std::f64::consts::SQRT_2)
    }

    /// The volume inside the ball that the prism holds and the pivoting ball's result does not.
    /// At height `w = r sin t` above the turn the pivoting result is the quadrant `u, v ≤ 0`
    /// swelled by `s = r cos t`; the prism's section less that is two strips `s < u ≤ r` (and `v`
    /// alike) cut by the ball's disc of radius `b = √(R² − w²)`, each `∫ √(b² − u²) du` from `s`
    /// to `r`, and the square corner `[0, r]²` less the upright round's spandrel and the quarter
    /// disc of radius `s`. The disc holds that corner whole, as `b ≥ √(R² − r²) > √2·r`.
    pub(super) fn taken(&self) -> f64 {
        let (r, rho, big) = (self.r, self.rho, self.reach());
        let k = 1.0 - FRAC_PI_4;
        // ∫ √(b² − u²) du from 0 to u.
        let strip = |u: f64, b: f64| 0.5 * (u * (b * b - u * u).sqrt() + b * b * (u / b).pasin());
        crate::swept::integrate(
            |t| {
                let (sin, cos) = t.psin_cos();
                let (w, s) = (r * sin, r * cos);
                let b = (big * big - w * w).sqrt();
                let section =
                    2.0 * (strip(r, b) - strip(s, b)) + r * r - rho * rho * k - FRAC_PI_4 * s * s;
                section * r * cos
            },
            0.0,
            FRAC_PI_2,
        )
    }

    /// The prism's volume inside the ball, in cylindrical coordinates about the upright through the
    /// turn: along each bearing θ the prism reaches out to its wall or its upright round, `d(θ)`,
    /// and at distance ρ out the ball spans `±q`, `q = √(R² − ρ²)`, cut by the top at `w = r`. The
    /// radial integral is closed; the bearing's is split where `d` meets `R`, meets `√(R² − r²)`
    /// (where the top starts to cut the ball) or changes from wall to round.
    pub(super) fn held(&self) -> f64 {
        let (r, rho, big) = (self.r, self.rho, self.reach());
        let knee = (big * big - r * r).sqrt();
        let lift = |p: f64| -(big * big - p * p).max(0.0).ppowf(1.5) / 3.0;
        let radial = |m: f64| {
            if m <= knee {
                0.5 * r * m * m + lift(m) - lift(0.0)
            } else {
                0.5 * r * knee * knee + 2.0 * lift(m) - lift(knee) - lift(0.0)
            }
        };
        let near = r - rho;
        let (t1, t2) = (near.patan2(r), r.patan2(near));
        let wall = |t: f64| {
            let (sin, cos) = t.psin_cos();
            if (t1..=t2).contains(&t) {
                let along = near * (cos + sin);
                along + (along * along - 2.0 * near * near + rho * rho).sqrt()
            } else {
                let mut d = f64::INFINITY;
                if cos > 1e-300 {
                    d = d.min(r / cos);
                }
                if sin > 0.0 {
                    d = d.min(r / sin);
                }
                d
            }
        };
        let mut cuts = vec![-PI, -FRAC_PI_2, 0.0, t1, t2, FRAC_PI_2, PI];
        for x in [big, knee] {
            let (a, b) = ((r / x).pacos(), (r / x).pasin());
            cuts.extend([a, -a, b, PI - b]);
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        cuts.windows(2)
            .map(|w| crate::swept::integrate(|t| radial(big.min(wall(t))), w[0], w[1]))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ball's share of the corner against a direct sum over its plan: for each `u`, the
    /// length in `v` the prism and the ball's disc share, at each height `w`, by the midpoint rule
    /// in `w` and `u` and the exact chord in `v`.
    #[test]
    fn a_square_turns_volumes_meet_a_sum_over_slices() {
        let t = SquareTurn { r: 1.5, rho: 0.5 };
        // The draft's figure for what each ball may add, 4.616929.
        assert!((t.taken() - 4.616929).abs() < 1e-6, "{}", t.taken());
        let (r, rho, big) = (t.r, t.rho, t.reach());
        let near = r - rho;
        let n = 1200;
        let (dw, du) = ((big + r) / n as f64, 2.0 * big / n as f64);
        let mut held = 0.0;
        for i in 0..n {
            let w = -big + dw * (i as f64 + 0.5);
            let b = (big * big - w * w).max(0.0).sqrt();
            for j in 0..n {
                let u = -big + du * (j as f64 + 0.5);
                if u > r || u.abs() >= b {
                    continue;
                }
                let c = (b * b - u * u).sqrt();
                let mut top = c.min(r);
                if u > near {
                    top = top.min(near + (rho * rho - (u - near).ppowi(2)).max(0.0).sqrt());
                }
                held += (top + c).max(0.0) * du * dw;
            }
        }
        assert!((held - t.held()).abs() < 0.1, "{held} {}", t.held());
    }
}
