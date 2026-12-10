//! The hole twin of the post sunk into a leaning wall: the post's rod cut from a block whose
//! inside wall leans, the foot round run into the floor and the wall in one call.
//!
//! The block is what the post's solid leaves of the space in front of the wall, from the floor
//! up to `HIGH`: its bottom is the post's floor, its leaning side the wall's face, and the post a
//! hole through it, sunk 1 into that side. The edges the call names, the hole's rim on the bottom
//! and the bottom's edge along the side either side of the hole, are convex here where they were
//! concave there, and the third edge where they meet, the hole's line into the side, is convex
//! too. Exchanging the solid and the space round it gives the same round, so what this round
//! takes is what the post's rounds fill, and the result's volume and area follow from the post's
//! figures and the block's closed forms.

use super::sunk_post::{LEANS, POST_FIGURES, ROUND, SunkPost};
use super::*;
use crate::portable::Portable;
use std::f64::consts::PI;

/// The block's height, under the lowest point of the post's cap, and its reach in front.
const HIGH: f64 = 6.0;
const FRONT: f64 = 10.0;
const HALF: f64 = 10.0;
/// The post's radius, and its axis's distance in front of the wall's face.
const RHO: f64 = 2.0;
const GAP: f64 = 1.0;

/// The post's section in front of the face, square to its axis: the disc less the segment past
/// the chord 1 from its centre.
fn section() -> f64 {
    8.0 * PI / 3.0 + 3f64.sqrt()
}

/// The block for `lean`: x in [−10, 10], y from −10 to the face `y = z tan λ`, z in [0, 6], less
/// the post.
pub(super) fn block(lean: f64) -> Shape {
    let (s, c) = lean.psin_cos();
    let t = s / c;
    let body = Primitive::Extrude {
        frame: Frame {
            origin: [-HALF, 0.0, 0.0],
            x: [0.0, 1.0, 0.0],
            y: [0.0, 0.0, 1.0],
            z: [1.0, 0.0, 0.0],
        },
        profile: Profile {
            loops: vec![vec![
                Seg::Line {
                    a: [-FRONT, 0.0],
                    b: [0.0, 0.0],
                },
                Seg::Line {
                    a: [0.0, 0.0],
                    b: [HIGH * t, HIGH],
                },
                Seg::Line {
                    a: [HIGH * t, HIGH],
                    b: [-FRONT, HIGH],
                },
                Seg::Line {
                    a: [-FRONT, HIGH],
                    b: [-FRONT, 0.0],
                },
            ]],
        },
        height: 2.0 * HALF,
    };
    // The rod, from below the bottom to above the top, along the face.
    let up = [0.0, s, c];
    let foot = [0.0, -GAP / c, 0.0];
    let below = 1.0 / c;
    let rod = Primitive::Cylinder {
        frame: Frame {
            origin: [foot[0], foot[1] - up[1] * below, foot[2] - up[2] * below],
            x: [1.0, 0.0, 0.0],
            y: [0.0, c, -s],
            z: up,
        },
        radius: RHO,
        height: (HIGH + 2.0) / c,
    };
    Shape::bool(Op::Difference, body, rod)
}

/// The block's volume and area. Its plan in the y-z plane is the trapezoid from y = −10 to the
/// face, `10·H + H² tan λ / 2`, 20 long; the hole takes its horizontal section, the section
/// square to the axis over cos λ, up the height. Faces: the bottom and top, each the plan's
/// width less the hole's section; the leaning side, `H/cos λ` up the slope, less the hole's
/// chord `2√3` wide along it; the front y = −10 and the two trapezoidal ends; and the hole's
/// side in front of the face, `4π/3` of its turn of radius 2, each generator `H/cos λ` long.
pub(super) fn block_measures(lean: f64) -> (f64, f64) {
    let (s, c) = lean.psin_cos();
    let t = s / c;
    let h = HIGH;
    let end = FRONT * h + h * h * t / 2.0;
    let hole = section() / c;
    let volume = 2.0 * HALF * end - hole * h;
    let bottom = 2.0 * HALF * FRONT - hole;
    let top = 2.0 * HALF * (FRONT + h * t) - hole;
    let side = (2.0 * HALF - 2.0 * 3f64.sqrt()) * h / c;
    let front = 2.0 * HALF * h;
    let side_of_hole = RHO * (4.0 * PI / 3.0) * h / c;
    let area = bottom + top + side + front + 2.0 * end + side_of_hole;
    (volume, area)
}

/// The result for draw `k` of the post's leans: the block less what the post's rounds fill. The
/// post's figures less its base are the fills' volume and their faces' change, in which the wall
/// round's two end sections count as new faces; here they are taken from the block's ends.
pub(super) fn hole_result(k: usize) -> (f64, f64) {
    let p = SunkPost {
        lean: LEANS[k].to_radians(),
        r: ROUND,
    };
    let (v, a) = block_measures(p.lean);
    let [pv, pa] = POST_FIGURES[k];
    let ends = 2.0 * p.wall_section();
    (
        v - (pv - p.base_volume()),
        a + (pa - p.base_area()) - 2.0 * ends,
    )
}

/// The suite's membership: the block with both rounds' wedges taken.
fn truth(p: &SunkPost) -> crate::swept::Truth {
    let sweep = |path: &super::ballpath::Path, closed: bool| crate::swept::Sweep {
        spine: path.spine(128, closed),
        section: crate::swept::Section::Round {
            radius: p.r,
            reach: p.r * 2.5,
        },
        fill: false,
    };
    crate::swept::Truth {
        base: block(p.lean),
        sweeps: vec![sweep(&p.wall_path(), false), sweep(&p.post_path(), true)],
        cut: vec![],
        join: vec![],
    }
}

/// `fillets/post-hole-in-a-leaning-wall`: the post's rod cut from a block whose inside wall
/// leans back, forward or stands upright, sunk 1 into that wall; one call rounds the hole's rim
/// on the bottom and the bottom's edge along the wall either side, all convex, and they meet at
/// the hole's line into the wall, convex too: the rounds run to their edges' ends and are trimmed
/// against each other. Volume and area exact, by exchange with the post. The leans are taken in
/// turn.
pub(super) fn post_hole_in_a_leaning_wall(r: &mut Rng) -> Drawn {
    let k = r.turn(LEANS.len());
    let p = SunkPost {
        lean: LEANS[k].to_radians(),
        r: ROUND,
    };
    let (volume, area) = hole_result(k);
    let base = block(p.lean);
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![Step::Act(rolling::blend(
            Act::Fillet,
            p.named(r.range(4.0, 8.0)),
            p.r,
            vec![],
        ))]),
        truth: Some(truth(&p)),
        variant: Some("fillets/post-hole-in-a-leaning-wall"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The block's volume from its faces by the divergence theorem with the field p/3: the
    /// bottom and the leaning side pass through the x-axis and carry nothing; the top `H·A/3`;
    /// the front and the ends `10·A/3`; the hole's side, its inward normal at turn φ from
    /// straight out of the wall giving `p·n = −cos φ − 2`, over generators `H/cos λ` long.
    #[test]
    fn the_blocks_faces_hold_its_volume() {
        for lean in LEANS {
            let (s, c) = lean.to_radians().psin_cos();
            let t = s / c;
            let (v, _) = block_measures(lean.to_radians());
            let top = 2.0 * HALF * (FRONT + HIGH * t) - section() / c;
            let end = FRONT * HIGH + HIGH * HIGH * t / 2.0;
            let hole = 2.0 * HIGH / c * (-2.0 * (2.0 * PI / 3.0).sin() - 2.0 * (4.0 * PI / 3.0));
            let flux = HIGH * top + FRONT * 2.0 * HALF * HIGH + 2.0 * HALF * end + hole;
            assert!(
                (flux / 3.0 - v).abs() < 1e-11,
                "{lean}: {} against {v}",
                flux / 3.0
            );
        }
    }

    /// The drawn block holds the closed form's volume, by a jittered grid over the suite's own
    /// point test, to its noise.
    #[test]
    fn the_drawn_block_holds_its_volume() {
        for lean in LEANS {
            let shape = block(lean.to_radians());
            let (v, _) = block_measures(lean.to_radians());
            let (lo, hi) = ([-10.0, -10.0, 0.0], [10.0, 1.0, 6.0]);
            let n = [60usize, 66, 36];
            let mut jit = Rng::new(3);
            let cell: f64 = (0..3).map(|k| (hi[k] - lo[k]) / n[k] as f64).product();
            let mut got = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for k in 0..n[2] {
                        let q = [i, j, k].map(|x| x as f64 + jit.range(0.0, 1.0));
                        let p = [0, 1, 2].map(|a| lo[a] + q[a] * (hi[a] - lo[a]) / n[a] as f64);
                        if crate::oracle::contains(&shape, p) {
                            got += cell;
                        }
                    }
                }
            }
            assert!((got - v).abs() < 2e-3 * v, "{lean}: {got} against {v}");
        }
    }

    /// The upright figures: the block less the fills the post's test works in the plane.
    #[test]
    fn the_upright_hole_is_the_posts_complement() {
        let p = SunkPost {
            lean: 0.0,
            r: ROUND,
        };
        let (v, a) = hole_result(0);
        let (bv, ba) = block_measures(0.0);
        let [pv, pa] = POST_FIGURES[0];
        // What the round takes and what it changes of the faces, both from the post.
        assert!((bv - v - (pv - p.base_volume())).abs() < 1e-9);
        assert!((a - ba - (pa - p.base_area()) + 4.0 * p.wall_section()).abs() < 1e-9);
        // The block upright: 20 × 10 × 6 less the hole, 6(8π/3 + √3).
        assert!((bv - (1200.0 - 6.0 * section())).abs() < 1e-11);
    }

    /// The truth takes the corner along the wall's foot and around the hole's front, and keeps
    /// points past the ball.
    #[test]
    fn the_truth_takes_the_corners() {
        for (k, lean) in LEANS.iter().enumerate() {
            let p = SunkPost {
                lean: lean.to_radians(),
                r: ROUND,
            };
            let t = truth(&p);
            let c = p.lean.pcos();
            // Along the wall's foot at x = 6, a little in front of the face and above the floor.
            let gone = [6.0, -0.05, 0.05];
            let kept = [6.0, -2.0, 2.0];
            assert!(!t.contains(gone), "{k}");
            assert!(t.contains(kept), "{k}");
            // At the hole's front, just outside it on the floor.
            let front = -(GAP + RHO) / c;
            assert!(!t.contains([0.0, front - 0.05, 0.05]), "{k}");
            assert!(t.contains([0.0, front - 1.5, 0.3]), "{k}");
        }
    }

    #[test]
    fn the_family_draws_quickly() {
        let mut r = Rng::new(7);
        let start = std::time::Instant::now();
        for case in 0..3 {
            r.at_case(case);
            let (_, _, e) = post_hole_in_a_leaning_wall(&mut r);
            assert!(e.result_volume.unwrap() > 1000.0);
        }
        assert!(start.elapsed().as_secs_f64() < 3.0);
    }
}
