//! A lens prism's upright tip edges rounded alone, each round running the edge's length and cut by
//! the caps' planes at its ends.

use super::rolling::blend;
use super::*;

/// The lens of discs of radius `big` about (±d, 0), its top tip (and its bottom one too when `both`)
/// rounded in plan by the circle of radius `r` inside both discs and tangent to both: centre
/// (0, ±c) with `c = √((big − r)² − d²)`, touching the disc about (−d, 0) at the angle `θ` about
/// that centre, `cos θ = d/(big − r)`, and the other disc at `π − θ` about its own. A sharp tip
/// lies at the angle `β`, `cos β = d/big`. Counter-clockwise.
pub(super) fn rounded_lens(big: f64, d: f64, r: f64, both: bool) -> Vec<Seg> {
    let beta = (d / big).pacos();
    let rho = big - r;
    let theta = (d / rho).pacos();
    let c = (rho * rho - d * d).sqrt();
    let low = if both { theta } else { beta };
    let mut loop_ = vec![
        Seg::Arc {
            center: [-d, 0.0],
            radius: big,
            start: -low,
            sweep: low + theta,
        },
        Seg::Arc {
            center: [0.0, c],
            radius: r,
            start: theta,
            sweep: PI - 2.0 * theta,
        },
        Seg::Arc {
            center: [d, 0.0],
            radius: big,
            start: PI - theta,
            sweep: theta + low,
        },
    ];
    if both {
        loop_.push(Seg::Arc {
            center: [0.0, -c],
            radius: r,
            start: PI + theta,
            sweep: PI - 2.0 * theta,
        });
    }
    loop_
}

/// The rounded lens's area and perimeter, by Green's theorem: an arc about `(p, q)` of radius `ρ`
/// from `a` to `b` adds `½[ρ²(b − a) + ρp(sin b − sin a) − ρq(cos b − cos a)]` to the area. The
/// arcs on the discs run from `−β` (or `−θ`) to `θ`, the round's from `θ` to `π − θ`:
/// `big²(θ + λ) − d·big(sin θ + sin λ) + k(½r²(π − 2θ) + r·c·cos θ)` for `k` rounded tips, `λ`
/// being `θ` or `β`; and the perimeter `2big(θ + λ) + k·r(π − 2θ)`.
pub(super) fn plan(big: f64, d: f64, r: f64, both: bool) -> (f64, f64) {
    let beta = (d / big).pacos();
    let rho = big - r;
    let theta = (d / rho).pacos();
    let c = (rho * rho - d * d).sqrt();
    let (low, k) = if both { (theta, 2.0) } else { (beta, 1.0) };
    let area = big * big * (theta + low) - d * big * (theta.psin() + low.psin())
        + k * (r * r * (PI - 2.0 * theta) / 2.0 + r * c * theta.pcos());
    let perimeter = 2.0 * big * (theta + low) + k * r * (PI - 2.0 * theta);
    (area, perimeter)
}

/// The lens itself, its tips sharp.
fn sharp_lens(big: f64, d: f64) -> Vec<Seg> {
    let beta = (d / big).pacos();
    vec![
        Seg::Arc {
            center: [-d, 0.0],
            radius: big,
            start: -beta,
            sweep: 2.0 * beta,
        },
        Seg::Arc {
            center: [d, 0.0],
            radius: big,
            start: PI - beta,
            sweep: 2.0 * beta,
        },
    ]
}

fn prism(outline: Vec<Seg>, len: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![outline],
        },
        height: len,
    }
}

/// The lens prism (discs of radius `big` about (±d, 0), `len` up z) with only its upright tip
/// edges rounded, both or the top one alone, and not the caps' edges. Each round runs the edge's
/// whole length and on past its ends into the air, where the caps' planes cut it, so the result is
/// the prism on the lens rounded in plan: its volume `len` times the plan's area, its area twice
/// that and `len` times the perimeter. Rounds from a tenth to 0.9 of `big − d`, past which no
/// circle inside both discs is tangent to both. One tip and both are taken in turn.
pub(super) fn tip_edges_alone(r: &mut Rng) -> FeatureDraw {
    let big = r.range(4.0, 10.0);
    let len = big * r.range(2.0, 3.0);
    let d = big * r.range(0.2, 0.6);
    let both = r.turn(2) == 1;
    let rad = (big - d) * r.range(0.1, 0.9);
    let tip = (big * big - d * d).sqrt();
    let m = len / 2.0;
    let points = if both {
        vec![[0.0, tip, m], [0.0, -tip, m]]
    } else {
        vec![[0.0, tip, m]]
    };
    let (a, p) = plan(big, d, rad, both);
    let exact = Exact {
        result_volume: Some(len * a),
        result_area: Some(2.0 * a + len * p),
        variant: Some("fillets/every-edge-of-a-curved-solid"),
        ..Default::default()
    };
    (
        prism(sharp_lens(big, d), len),
        blend(Act::Fillet, points, rad, vec![]),
        prism(rounded_lens(big, d, rad, both), len).into(),
        exact,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against a script in the scratch notes, which integrates the plan's width and its
    /// boundary's arc length over y by adaptive quadrature; and against the outline's own
    /// area and perimeter.
    #[test]
    fn the_plan_keeps_the_quadratures_area_and_perimeter() {
        for (big, d, r, both, area, perimeter) in [
            (6.0, 2.0, 1.0, true, 65.960853524685, 29.468774921728),
            (6.0, 2.0, 1.0, false, 65.981257287626, 29.505900468953),
            (8.0, 3.0, 4.5, true, 100.146805930052, 35.849727245708),
            (5.0, 1.0, 0.4, false, 58.673436064793, 27.386249585217),
        ] {
            let (a, p) = plan(big, d, r, both);
            assert!((a - area).abs() < 1e-10, "{a} {area}");
            assert!((p - perimeter).abs() < 1e-10, "{p} {perimeter}");
            let outline = Profile {
                loops: vec![rounded_lens(big, d, r, both)],
            };
            assert!((outline.area() - a).abs() < 1e-10, "{}", outline.area());
            assert!((outline.perimeter() - p).abs() < 1e-10);
        }
    }

    /// The round's circle touches both discs from inside, and its ends meet the discs' arcs.
    #[test]
    fn the_round_meets_both_arcs() {
        let (big, d, r) = (7.0, 2.5, 1.5);
        let segs = rounded_lens(big, d, r, true);
        for (k, s) in segs.iter().enumerate() {
            let Seg::Arc {
                center,
                radius,
                start,
                sweep,
            } = *s
            else {
                panic!("an arc");
            };
            let end = start + sweep;
            let to = [
                center[0] + radius * end.pcos(),
                center[1] + radius * end.psin(),
            ];
            let Seg::Arc {
                center: c2,
                radius: r2,
                start: s2,
                ..
            } = segs[(k + 1) % segs.len()]
            else {
                panic!("an arc");
            };
            let from = [c2[0] + r2 * s2.pcos(), c2[1] + r2 * s2.psin()];
            assert!((to[0] - from[0]).hypot(to[1] - from[1]) < 1e-12, "{k}");
        }
        let c = ((big - r) * (big - r) - d * d).sqrt();
        assert!(((d).hypot(c) - (big - r)).abs() < 1e-12);
    }

    /// The cases draw quickly, and the round takes a little from the lens.
    #[test]
    fn the_family_draws_quickly() {
        let mut r = Rng::new(7);
        let start = std::time::Instant::now();
        for case in 0..8 {
            r.at_case(case);
            let (base, _, _, e) = tip_edges_alone(&mut r);
            let Primitive::Extrude {
                profile, height, ..
            } = base
            else {
                panic!("a prism");
            };
            let v = e.result_volume.unwrap();
            assert!(v < profile.area() * height && v > 0.9 * profile.area() * height);
        }
        assert!(start.elapsed().as_secs_f64() < 8.0);
    }
}
