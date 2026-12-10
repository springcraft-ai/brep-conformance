//! A cut across a spline top's C¹ knot line, the edge the cut traces then rounded or chamfered.

use super::rolling::blend;
use super::*;
use crate::swept;
use std::f64::consts::SQRT_2;

/// The slab's side, and the line y = `CUT` the box cuts it along.
const SIDE: f64 = 20.0;
const CUT: f64 = 10.0;

/// The top `z = F(x)` over the slab, level along y: the cubic B-spline on the knots 0, 0, 0, 0,
/// ½, ½, 1, 1, 1, 1 over x/20 with heights 3, 3, 3, 7, 7, 7. Inserting the double knot once more
/// splits it into the Béziers 3, 3, 3, 5 and 5, 7, 7, 7 (W. Boehm, "Inserting new knots into
/// B-spline curves", Computer-Aided Design 12, 1980), so with `s` the fraction along each half
/// `F = 3 + 2s³` and then `F = 7 − 2(1 − s)³`: only C¹ at x = 10, its curvature 0.12 one side and
/// −0.12 the other, and level at both ends. `F` and its first two derivatives in x.
pub(super) fn top(x: f64) -> [f64; 3] {
    if x <= CUT {
        let s = x / 10.0;
        [3.0 + 2.0 * s * s * s, 0.6 * s * s, 0.12 * s]
    } else {
        let s = 1.0 - (x - 10.0) / 10.0;
        [7.0 - 2.0 * s * s * s, 0.6 * s * s, -0.12 * s]
    }
}

fn slab() -> Primitive {
    let rows = [3.0, 3.0, 3.0, 7.0, 7.0, 7.0].map(|h| vec![h; 4]).to_vec();
    Primitive::Slab {
        frame: Frame::at([0.0; 3]),
        size: [SIDE, SIDE],
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        heights: rows,
    }
}

/// The traced edge's length, `∫√(1 + F′²) dx`, each half by itself.
pub(super) fn edge_length() -> f64 {
    let ds = |x: f64| (1.0 + top(x)[1].powi(2)).sqrt();
    swept::integrate(ds, 0.0, CUT) + swept::integrate(ds, CUT, SIDE)
}

/// The top's upward unit normal at x.
fn normal(x: f64) -> Vec3 {
    let f = top(x)[1];
    let n = (1.0 + f * f).sqrt();
    [-f / n, 0.0, 1.0 / n]
}

/// The result's volume and area. The slab cut to y ≤ 10 holds `10·∫F = 1000` (`∫F` is 35 over
/// the first half and 65 over the second), its faces the floor 200, the top `10·L`, the sides
/// y = 0 and y = 10 `∫F = 100` each, and the ends x = 0 and x = 20, 30 and 70. The top's normal
/// has no part along y, so every section square to the edge is the right-angle corner between
/// the cut's face and the top, whatever the top's curvature: the round's square less its quarter
/// disc, `(1 − π/4)r²`, its centroid a fixed way off the edge in the plane of the top's normal
/// and y; the chamfer's triangle `d²/2`. The tube formula takes the section times the length of
/// its centre's path less its moment times the path's turning (Pappus); the path runs parallel
/// to the edge `r` off along the top's normal, so its length is the edge's `L` plus `r` times the
/// turning, and the turning is nothing, the top being level at both ends: `A·L`. Likewise the
/// strips the blend takes from the top and from the cut's face are `r·L` each, and its own face
/// `(π/2)·r·L`, or the chamfer's `√2·d·L`. At the ends the top is level, so the sections there
/// lie in the end faces, each of which loses one.
pub(super) fn knot_cut_result(fillet: bool, size: f64) -> (f64, f64) {
    let l = edge_length();
    let (section, face) = if fillet {
        (size * size * (1.0 - FRAC_PI_4), FRAC_PI_2 * size * l)
    } else {
        (size * size / 2.0, SQRT_2 * size * l)
    };
    (
        1000.0 - section * l,
        500.0 + 10.0 * l - 2.0 * size * l + face - 2.0 * section,
    )
}

/// The blend as a sweep: the ball's centre `r` in from the cut's face and from the top, or the
/// chamfer's triangle on the edge, each half of the edge by itself.
fn sweeps(fillet: bool, size: f64) -> Vec<swept::Sweep> {
    [(0.0, CUT), (CUT, SIDE)]
        .into_iter()
        .map(|(lo, hi)| {
            if fillet {
                swept::Sweep {
                    spine: swept::Spine::sample(
                        |x| {
                            let [f, d, dd] = top(x);
                            let n = normal(x);
                            let g = (1.0 + d * d).sqrt();
                            // n′ = −F″/(1 + F′²)^{3/2}·(1, 0, F′).
                            let k = -dd / (g * g * g);
                            let c = [x - size * n[0], CUT - size, f - size * n[2]];
                            let dc = [1.0 - size * k, 0.0, d - size * k * d];
                            (c, dc, [n, [0.0, 1.0, 0.0]])
                        },
                        lo,
                        hi,
                        512,
                        false,
                    ),
                    section: swept::Section::Round {
                        radius: size,
                        reach: size * SQRT_2 * 1.01,
                    },
                    fill: false,
                }
            } else {
                swept::Sweep {
                    spine: swept::Spine::sample(
                        |x| {
                            let [f, d, _] = top(x);
                            let n = normal(x);
                            (
                                [x, CUT, f],
                                [1.0, 0.0, d],
                                [[-size * n[0], 0.0, -size * n[2]], [0.0, -size, 0.0]],
                            )
                        },
                        lo,
                        hi,
                        512,
                        false,
                    ),
                    section: swept::Section::Ruled,
                    fill: false,
                }
            }
        })
        .collect()
}

/// A slab 20 × 20 whose spline top is only C¹ across its knot line x = 10, cut by the box y ≥ 10,
/// which leaves a traced edge where the top meets the cut's face, crossing the knot line; that
/// edge then rounded `r` (1, or 0.5 to 2) or chamfered `d` alike, named on the knot line or
/// anywhere along it. The blend's section is the same corner all along, so the volume and area
/// are the section and the strips times the edge's length, by Pappus with no turning.
pub(super) fn cut_across_a_knot_then_blended(r: &mut Rng, fillet: bool) -> Drawn {
    let size = if r.next_u64().is_multiple_of(2) {
        1.0
    } else {
        r.range(0.5, 2.0)
    };
    let x = if r.next_u64().is_multiple_of(2) {
        CUT
    } else {
        r.range(2.0, 18.0)
    };
    let (volume, area) = knot_cut_result(fillet, size);
    let tool = axis_box([-1.0, CUT, -1.0], [SIDE + 1.0, SIDE + 1.0, 10.0]);
    let cut = Shape::bool(Op::Difference, slab(), tool.clone());
    let act = if fillet { Act::Fillet } else { Act::Chamfer };
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(vec![
            Step::Cut(tool.into()),
            Step::Act(blend(act, vec![[x, CUT, top(x)[0]]], size, vec![])),
        ]),
        truth: Some(swept::Truth {
            base: cut.clone(),
            sweeps: sweeps(fillet, size),
            cut: vec![],
            join: vec![],
        }),
        variant: Some(if fillet {
            "fillets/across-a-repeated-knot"
        } else {
            "chamfers/across-a-repeated-knot"
        }),
        ..Default::default()
    };
    (slab().into(), cut, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(what: &str, got: f64, want: f64, tol: f64) {
        assert!(
            (got - want).abs() <= tol * want.abs().max(1.0),
            "{what}: {got} against {want}"
        );
    }

    /// The top is the spline's: level at the ends, 5 on the knot line with slope 0.6 from both
    /// sides, and its curvature changing sign there.
    #[test]
    fn the_top_is_c1_across_the_knot() {
        assert_eq!(top(0.0), [3.0, 0.0, 0.0]);
        assert_eq!(top(SIDE), [7.0, 0.0, 0.0]);
        let (a, b) = (top(CUT), top(CUT + 1e-12));
        near("height", b[0], a[0], 1e-11);
        near("slope", b[1], a[1], 1e-11);
        assert!(a[2] > 0.1 && b[2] < -0.1);
    }

    /// Against a script in the scratch notes: the edge's length by adaptive quadrature, and the
    /// round's volume and area from a triangulated mesh of it (the flux of `(0, y − 10, 0)`, which
    /// only the round carries, and the sum of its triangles), on meshes of 1000 × 100 to
    /// 4000 × 400 cells extrapolated, which agree to 2·10⁻⁹.
    #[test]
    fn the_blend_keeps_the_meshes_volume_and_area() {
        let l = edge_length();
        near("length", l, 20.687842962441, 1e-12);
        for (r, taken, face) in [
            (1.0, 4.439649095217, 32.496387734696),
            (2.0, 17.758596380866, 64.992775469391),
        ] {
            let (v, a) = knot_cut_result(true, r);
            near("volume", 1000.0 - v, taken, 1e-9);
            // The round's face less the strips it takes and the two end sections.
            near(
                "area",
                a - (500.0 + 10.0 * l),
                face - 2.0 * r * l - 2.0 * (1000.0 - v) / l,
                1e-10,
            );
        }
        // The chamfer's triangle and face, in closed form.
        let (v, a) = knot_cut_result(false, 1.0);
        near("chamfer volume", v, 1000.0 - l / 2.0, 1e-14);
        near(
            "chamfer area",
            a,
            500.0 + 10.0 * l - 2.0 * l + SQRT_2 * l - 1.0,
            1e-14,
        );
    }

    /// The truth takes the corner between the ball and the edge, on both sides of the knot line,
    /// and keeps the ball; the chamfer's takes its triangle.
    #[test]
    fn the_truth_takes_the_corner_and_keeps_the_ball() {
        let cut = Shape::bool(
            Op::Difference,
            slab(),
            axis_box([-1.0, CUT, -1.0], [SIDE + 1.0, SIDE + 1.0, 10.0]),
        );
        for fillet in [true, false] {
            let truth = swept::Truth {
                base: cut.clone(),
                sweeps: sweeps(fillet, 1.0),
                cut: vec![],
                join: vec![],
            };
            for x in [1.0, 6.0, 9.9, 10.1, 14.0, 19.0] {
                let [f, ..] = top(x);
                let n = normal(x);
                // Along the bisector from the edge, into the solid.
                let at = |t: f64| [x - t * n[0], CUT - t, f - t * n[2]];
                let (gone, kept) = if fillet { (0.25, 0.35) } else { (0.45, 0.55) };
                assert!(!truth.contains(at(gone)), "{fillet} {x}");
                assert!(truth.contains(at(kept)), "{fillet} {x}");
                assert!(truth.contains(at(1.5)), "{fillet} {x}");
            }
        }
    }

    /// The cases draw quickly.
    #[test]
    fn the_family_draws_quickly() {
        let mut r = Rng::new(7);
        let start = std::time::Instant::now();
        for i in 0..8 {
            let (_, _, e) = cut_across_a_knot_then_blended(&mut r, i % 2 == 0);
            assert!(e.result_volume.unwrap() > 950.0);
        }
        assert!(start.elapsed().as_secs_f64() < 8.0);
    }
}
