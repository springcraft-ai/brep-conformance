//! A round along an edge whose convexity flips partway: a box's flat top meeting a saddle-topped
//! slab, convex on one side of the middle, flat there, and concave on the other.

use super::rolling::blend;
use super::*;
use crate::portable::Portable;

/// The saddle's twist: the slab's top is `z = 10 + K·x·y`.
const K: f64 = 0.02;

/// The slab over x 0 to 10, y −10 to 10, one cubic span each way, whose top is the saddle
/// `z = 10 + K·x·y`. A Bernstein basis reproduces a bilinear function from its values at the
/// control abscissae, so the heights are `10 + 4(i/3)(j/3) − 2(i/3)`.
fn saddle_slab() -> Primitive {
    Primitive::Slab {
        frame: Frame::at([0.0, -10.0, 0.0]),
        size: [10.0, 20.0],
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        heights: (0..4)
            .map(|i| {
                (0..4)
                    .map(|j| {
                        let (u, v) = (i as f64 / 3.0, j as f64 / 3.0);
                        10.0 + 4.0 * u * v - 2.0 * u
                    })
                    .collect()
            })
            .collect(),
    }
}

/// The saddle's upward unit normal at `(x, y)`.
fn saddle_normal(x: f64, y: f64) -> Vec3 {
    let n = [-K * y, -K * x, 1.0];
    let q = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
    [n[0] / q, n[1] / q, n[2] / q]
}

/// The area a round of radius `r` takes off (or fills in) between two lines meeting at the angle
/// `π − β`, in the plane square to their edge: the circle tangent to both, its contacts
/// `r·tan(β/2)` from the edge, leaves `r²(tan(β/2) − β/2)`.
fn section(r: f64, beta: f64) -> f64 {
    r * r * ((beta / 2.0).ptan() - beta / 2.0)
}

/// `fillets/convexity-flips-along-an-edge`: a box (−10, −10, 0) to (0, 10, 10) joined to the
/// saddle slab, their tops meeting along x = 0 in an edge that is convex for y < 0, flat at
/// y = 0 and concave for y > 0, filleted at r = 1. In each plane y = const the two tops are lines
/// at the angle `β = atan(K·|y|)`, so the round there is near the circle tangent to them: it
/// takes `r²(tan(β/2) − β/2)` per unit length on the convex side and fills as much on the
/// concave side, and its contacts lie no more than `r·tan(β/2)` from the edge. The saddle twists
/// along the edge, so the round is no exact circle in those planes, and the case is sound: the
/// solid is unchanged outside a box about the edge, the round touches the tops tangentially just
/// past its contacts, takes off the sharp edge on the convex side, stays within a rod of 0.15
/// about the edge, and has no crease where β is past the scan's turn (y = ±7.5 and ±9.5; at
/// y = ±5, β is under a tenth of a radian, too little for a ray grid to tell from a sharp edge).
pub(super) fn convexity_flips_along_an_edge(rng: &mut Rng) -> Drawn {
    let r = 1.0;
    let base = Shape::bool(
        Op::Union,
        axis_box([-10.0, -10.0, 0.0], [0.0, 10.0, 10.0]),
        saddle_slab(),
    );
    // Both halves hold 2000: the saddle's twist integrates to nothing over y.
    let whole = 4000.0;
    let zone = axis_box([-2.0, -11.0, 8.0], [2.0, 11.0, 11.0]);
    // The base within the zone: 2 deep under the box's top and under the saddle, 4 × 20 in plan.
    let outside = whole - 160.0;
    let one_side = crate::swept::integrate(|y| section(r, (K * y).patan()), 0.0, 10.0);
    // What each half takes or fills is near `one_side`; a margin of as much again for the twist.
    let (least, most) = (whole - 2.0 * one_side, whole + 2.0 * one_side);
    let band = 0.15;
    let rod_y = |y0: f64, y1: f64| rod([0.0, y0, 10.0], [0.0, y1, 10.0], band);
    let inner = Shape::bool(Op::Difference, base.clone(), rod_y(-10.5, 0.0));
    let outer = Shape::bool(Op::Union, base.clone(), rod_y(0.0, 10.0));
    let mut contacts = Vec::new();
    let mut away = Vec::new();
    let mut scans = Vec::new();
    for y in [-9.5, -7.5, -5.0, 5.0, 7.5, 9.5] {
        let beta = (K * f64::abs(y)).patan();
        let reach = r * (beta / 2.0).ptan();
        // Just past each contact, each top is as it was.
        let x = 1.5 * reach;
        contacts.push(([-x, y, 10.0], [0.0, 0.0, 1.0]));
        let xs = x * beta.pcos();
        contacts.push(([xs, y, 10.0 + K * xs * y], saddle_normal(xs, y)));
        let n = saddle_normal(0.0, y);
        let mid = [n[0], 0.0, 1.0 + n[2]];
        let q = mid[0].phypot(mid[2]);
        let out = [mid[0] / q, 0.0, mid[2] / q];
        if y < 0.0 {
            // On the bisector inside the sharp edge, a third of the way to the round, which lies
            // `r(sec(β/2) − 1)` in from it.
            let deep = r * (1.0 / (beta / 2.0).pcos() - 1.0) / 3.0;
            away.push([-deep * out[0], y, 10.0 - deep * out[2]]);
        }
        if y.abs() > 6.0 {
            let along = [-out[0], 0.0, -out[2]];
            scans.push(Scan {
                from: [out[0], y, 10.0 + out[2]],
                along,
                across: [[0.0, 1.0, 0.0], [out[2], 0.0, -out[0]]],
                half: 0.3,
                size: r,
                curvature: false,
                same: Vec::new(),
            });
        }
    }
    // The edge named on its convex half or its concave half.
    let y0 = rng.range(2.0, 8.0)
        * if rng.next_u64().is_multiple_of(2) {
            -1.0
        } else {
            1.0
        };
    let exact = Exact {
        variant: Some("fillets/convexity-flips-along-an-edge"),
        chain: Some(vec![Step::Act(blend(
            Act::Fillet,
            vec![[0.0, y0, 10.0]],
            r,
            vec![],
        ))]),
        sound: Some(Sound {
            zone: Some(zone.into()),
            outside,
            least,
            most,
            betti: [1, 0, 0],
            contacts,
            away,
            limits: Some(Limits::Between {
                inner: Box::new(inner),
                outer: Box::new(outer),
            }),
            scans,
            ..Default::default()
        }),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slab's top is the saddle and holds 2000, and the section's closed form meets the
    /// circle's.
    #[test]
    fn the_saddle_slab_and_its_sections_meet_their_closed_forms() {
        let slab = saddle_slab();
        assert!((slab.volume() - 2000.0).abs() < 1e-9, "{}", slab.volume());
        for (u, v) in [(0.2, 0.7), (0.9, 0.1), (0.5, 0.5)] {
            let (x, y) = (10.0 * u, 20.0 * v - 10.0);
            for dz in [-1e-9, 1e-9] {
                let inside =
                    crate::oracle::contains(&slab.clone().into(), [x, y, 10.0 + K * x * y + dz]);
                assert_eq!(inside, dz < 0.0, "{x} {y}");
            }
        }
        // The section by Green's theorem round the triangle less the circle's arc: with the
        // contacts t = r·tan(β/2) from the corner, the kite of the corner and the centre has area
        // r·t, and the circle's sector π − (π − β) = β wide takes r²β/2.
        let (r, beta) = (1.0, 0.3f64);
        let t = r * (beta / 2.0).tan();
        assert!((section(r, beta) - (r * t - r * r * beta / 2.0)).abs() < 1e-15);
        let mut rng = Rng::new(4);
        let (_, _, exact) = convexity_flips_along_an_edge(&mut rng);
        let sound = exact.sound.unwrap();
        assert!(sound.most - sound.least < 0.01 && sound.most > sound.least);
        assert_eq!(sound.contacts.len(), 12);
        assert_eq!(sound.scans.len(), 4);
    }
}
