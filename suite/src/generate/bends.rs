//! Sweeps: a disc carried round a bend as tight as it can take, or tighter, which must be refused,
//! and a profile off a straight path twisted through many turns.

use super::cuts::frame_box;
use super::*;

fn pick(r: &mut Rng, n: usize) -> usize {
    (r.next_u64() % n as u64) as usize
}

/// The path: a line of 10, an arc of radius 5 through a quarter turn, and a line of 10.
const BEND: f64 = 5.0;

fn bent(frame: Frame, rho: f64) -> Primitive {
    Primitive::Sweep {
        frame,
        profile: Profile {
            loops: vec![circle([0.0, 0.0], rho, true)],
        },
        path: vec![
            PathSeg::Line { length: 10.0 },
            PathSeg::Arc {
                radius: BEND,
                angle: FRAC_PI_2,
            },
            PathSeg::Line { length: 10.0 },
        ],
    }
}

/// A disc swept along a line, a quarter turn of radius 5 and a line, at radii that the bend takes,
/// half the bend's radius and a thousandth short of it, held whole by a box round it: by Pappus,
/// `πρ²·ℓ` and `2πρ·ℓ + 2πρ²` with ℓ the path's length.
pub(super) fn sweep_within_bend(r: &mut Rng) -> Drawn {
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = turned_frame(r, origin);
    let rho = BEND * [0.5, 1.0 - 1e-3][pick(r, 2)];
    let len = 20.0 + BEND * FRAC_PI_2;
    let exact = Exact {
        intersection_volume: Some(PI * rho * rho * len),
        intersection_area: Some(TAU * rho * len + TAU * rho * rho),
        variant: Some("constructions/rejects-sweep-tighter-than-its-profile"),
        ..Default::default()
    };
    let around = frame_box(&f, [-25.0, -25.0, -10.0], [25.0, 25.0, 25.0]);
    (bent(f, rho).into(), around.into(), exact)
}

/// The same disc at the bend's radius and a thousandth past it: the solid would meet itself on the
/// bend's axis, and the sweep must be refused.
pub(super) fn sweep_past_bend(r: &mut Rng) -> Drawn {
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = turned_frame(r, origin);
    let rho = BEND * [1.0, 1.0 + 1e-3][pick(r, 2)];
    let exact = Exact {
        variant: Some("constructions/rejects-sweep-tighter-than-its-profile"),
        ..Default::default()
    };
    (
        bent(f, rho).into(),
        frame_box(&f, [0.0; 3], [1.0; 3]).into(),
        exact,
    )
}

/// A disc of radius 0.5 centred 1.5 off a straight path of 10, twisted 4 to 128 whole turns along
/// it. Each section square to the path is the disc turned, so the volume is `A·ℓ` whatever the
/// twist; the side's area is `ℓ·∮√(|r′|² + ω²(r·r′)²) ds` with ω the twist per unit length, by
/// the suite's own quadrature.
pub(super) fn twisted_sweep(r: &mut Rng) -> Drawn {
    use brep_protocol::path::PathCurve;
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = turned_frame(r, origin);
    let (len, rad, off) = (10.0, 0.5, 1.5);
    let turns = [4.0, 16.0, 64.0, 128.0][pick(r, 4)];
    let twist = TAU * turns;
    let path = PathCurve::new(
        3,
        vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        (0..4).map(|k| [0.0, 0.0, len * k as f64 / 3.0]).collect(),
    );
    let a = Primitive::SweepPath {
        frame: f,
        profile: Profile {
            loops: vec![circle([off, 0.0], rad, true)],
        },
        path,
        twist,
    };
    let omega = twist / len;
    // r = (off + rad cos s, rad sin s), r′ = rad(−sin s, cos s), r·r′ = −off·rad·sin s.
    let side = crate::swept::integrate(
        |s| (rad * rad + (omega * off * rad * s.psin()).ppowi(2)).sqrt(),
        0.0,
        TAU,
    );
    let disc = PI * rad * rad;
    let exact = Exact {
        intersection_volume: Some(disc * len),
        intersection_area: Some(len * side + 2.0 * disc),
        variant: Some("constructions/sweep-heavily-twisted"),
        ..Default::default()
    };
    let around = frame_box(&f, [-3.0, -3.0, -1.0], [3.0, 3.0, len + 1.0]);
    (a.into(), around.into(), exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_twisted_sweep_meets_the_protocols_own_measures() {
        for seed in 0..12 {
            let (a, _, e) = twisted_sweep(&mut Rng::new(seed));
            let Shape::Prim(p) = a else { unreachable!() };
            let (v, s) = (e.intersection_volume.unwrap(), e.intersection_area.unwrap());
            assert!((v - p.volume()).abs() < 1e-6 * v, "{v} {}", p.volume());
            assert!((s - p.area()).abs() < 1e-9 * s, "{s} {}", p.area());
        }
    }

    #[test]
    fn a_disc_round_the_bend_meets_pappus() {
        let p = bent(Frame::at([0.0; 3]), 2.5);
        let len = 20.0 + BEND * FRAC_PI_2;
        assert!((p.volume() - PI * 6.25 * len).abs() < 1e-9);
        assert!((p.area() - (TAU * 2.5 * len + TAU * 6.25)).abs() < 1e-9);
    }
}
