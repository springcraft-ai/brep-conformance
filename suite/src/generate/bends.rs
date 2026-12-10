//! Sweeps: a disc carried round a bend as tight as it can take, or tighter, which must be refused,
//! and a profile off a straight path twisted through many turns. Lofts through equal sections,
//! with holes and curved outlines, which leave one answer: their prism.

use super::cuts::frame_box;
use super::faces::ellipse_arc;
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
        variant: Some("constructions/sweep-round-a-bend-at-its-limit"),
        ..Default::default()
    };
    let around = frame_box(&f, [-25.0, -25.0, -10.0], [25.0, 25.0, 25.0]);
    (bent(f, rho).into(), around.into(), exact)
}

/// The same disc a thousandth past the bend's radius, 5·10⁻³ past it: the solid would cross itself
/// about the bend's axis, and the sweep must be refused. At the bend's radius itself the disc only
/// touches the axis, a solid touching itself that may be built, so no case is drawn there.
pub(super) fn sweep_past_bend(r: &mut Rng) -> Drawn {
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = turned_frame(r, origin);
    let rho = BEND * (1.0 + 1e-3);
    let exact = Exact {
        variant: Some("constructions/sweep-round-a-bend-at-its-limit"),
        ..Default::default()
    };
    (
        bent(f, rho).into(),
        frame_box(&f, [0.0; 3], [1.0; 3]).into(),
        exact,
    )
}

/// A disc of radius 0.5 centred 1.5 off a straight path of 10, twisted 4, 16, 64 or 128 whole turns
/// along it, taken in turn. Each section square to the path is the disc turned, so the volume is
/// `A·ℓ` whatever the twist; the side's area is `ℓ·∮√(|r′|² + ω²(r·r′)²) ds` with ω the twist per
/// unit length, by the suite's own quadrature.
pub(super) fn twisted_sweep(r: &mut Rng) -> Drawn {
    use brep_protocol::path::PathCurve;
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let f = turned_frame(r, origin);
    let (len, rad, off) = (10.0, 0.5, 1.5);
    let turns = [4.0, 16.0, 64.0, 128.0][r.turn(4)];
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

fn square(half: f64, start: usize) -> Vec<Seg> {
    let c = [[-half, -half], [half, -half], [half, half], [-half, half]];
    let mut segs: Vec<Seg> = (0..4)
        .map(|i| Seg::Line {
            a: c[i],
            b: c[(i + 1) % 4],
        })
        .collect();
    segs.rotate_left(start % 4);
    segs
}

/// A loft through `n` equal sections from `outline(k)`, 3 to 5 apart, whose one answer is the
/// prism of the first.
fn equal_loft(r: &mut Rng, outline: impl Fn(usize) -> Profile, test: &'static str) -> Drawn {
    let origin = [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)];
    let frame = turned_frame(r, origin);
    let n = 3 + pick(r, 2);
    let (mut heights, mut profiles, mut h) = (Vec::new(), Vec::new(), 0.0);
    for k in 0..n {
        profiles.push(outline(k));
        heights.push(h);
        if k + 1 < n {
            h += r.range(3.0, 5.0);
        }
    }
    let prism = Primitive::Extrude {
        frame,
        profile: outline(0),
        height: h,
    };
    let exact = Exact {
        loft: Some(LoftThrough {
            frame,
            profiles,
            heights,
            outline: Vec::new(),
        }),
        loft_is_b: true,
        variant: Some(test),
        ..Default::default()
    };
    (prism.clone().into(), prism.into(), exact)
}

/// A smooth loft through equal sections with holes is the holed prism, `(A − a)·h`, whatever
/// order each section lists its loops in: a square of 24 with a hole of radius 6, the hole listed
/// first in every other section, or with two holes of radius 3 listed in opposite orders, so a
/// kernel pairing holes by their place in the list crosses them. The one hole and the two are
/// taken in turn.
pub(super) fn holed_equal_lofts(r: &mut Rng) -> Drawn {
    let two = r.turn(2) == 1;
    let start = pick(r, 4);
    let outline = move |k: usize| {
        let outer = square(12.0, start + k);
        let mut loops = if two {
            vec![
                outer,
                circle([-6.0, 0.0], 3.0, false),
                circle([6.0, 0.0], 3.0, false),
            ]
        } else {
            vec![outer, circle([0.0, 0.0], 6.0, false)]
        };
        if k % 2 == 1 {
            loops.reverse();
        }
        Profile { loops }
    };
    equal_loft(r, outline, "constructions/loft-through-sections-with-holes")
}

/// A smooth loft through equal circles of radius 5 is the cylinder, and through equal ellipses of
/// semi-axes 6 and 3, each starting a quarter turn on from the one below, the elliptic cylinder.
/// The circles and the ellipses are taken in turn.
pub(super) fn curved_equal_lofts(r: &mut Rng) -> Drawn {
    let ellipse = r.turn(2) == 1;
    let outline = move |k: usize| {
        let lp = if ellipse {
            let t0 = FRAC_PI_2 * k as f64;
            (0..4)
                .map(|i| {
                    let t = t0 + FRAC_PI_2 * i as f64;
                    ellipse_arc(6.0, 3.0, t, t + FRAC_PI_2)
                })
                .collect()
        } else {
            circle([0.0, 0.0], 5.0, true)
        };
        Profile { loops: vec![lp] }
    };
    equal_loft(
        r,
        outline,
        "constructions/loft-through-ellipses-and-rounded-rectangles",
    )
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
    fn an_equal_loft_is_its_prism_by_area() {
        for seed in 0..8 {
            for draw in [holed_equal_lofts, curved_equal_lofts] {
                let (_, b, e) = draw(&mut Rng::new(seed));
                let Shape::Prim(Primitive::Extrude { profile, .. }) = b else {
                    unreachable!()
                };
                for p in &e.loft.unwrap().profiles {
                    assert!((p.area() - profile.area()).abs() < 1e-12 * profile.area());
                }
                let want = [
                    24.0 * 24.0 - 36.0 * PI,
                    24.0 * 24.0 - 18.0 * PI,
                    25.0 * PI,
                    18.0 * PI,
                ];
                assert!(want.iter().any(|w| (w - profile.area()).abs() < 1e-9));
            }
        }
    }

    #[test]
    fn a_heavily_twisted_sweep_has_the_moments_of_its_turning_disc() {
        // Over whole turns the disc's centre, 1.5 off the path, averages to the path: the first
        // moment is A·ℓ·(0, 0, ℓ/2); ∫x² dV averages the disc's moments about both axes,
        // A·ℓ·(off²/2 + ρ²/4); ∫z² dV is A·ℓ³/3.
        use brep_protocol::path::PathCurve;
        let (len, rad, off) = (10.0, 0.5, 1.5);
        let a = PI * rad * rad;
        for turns in [4.0, 16.0, 64.0, 128.0] {
            let p = Primitive::SweepPath {
                frame: Frame::at([0.0; 3]),
                profile: Profile {
                    loops: vec![circle([off, 0.0], rad, true)],
                },
                path: PathCurve::new(
                    3,
                    vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
                    (0..4).map(|k| [0.0, 0.0, len * k as f64 / 3.0]).collect(),
                ),
                twist: TAU * turns,
            };
            let m = crate::mass::of(&p);
            let v = a * len;
            assert!((m.v - v).abs() < 1e-9 * v);
            let f = [0.0, 0.0, v * len / 2.0];
            for (got, want) in m.f.iter().zip(f) {
                assert!((got - want).abs() < 1e-7 * v * len, "{turns} {:?}", m.f);
            }
            let xx = v * (off * off / 2.0 + rad * rad / 4.0);
            assert!(
                (m.s[0][0] - xx).abs() < 1e-7 * xx,
                "{turns} {} {xx}",
                m.s[0][0]
            );
            let zz = v * len * len / 3.0;
            assert!((m.s[2][2] - zz).abs() < 1e-9 * zz);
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
