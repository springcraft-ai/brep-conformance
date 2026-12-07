//! Rolling-ball blends past a box's edges: rounds that land on earlier rounds, rounds of turned
//! parts' rims where a plane meets a sphere or a torus, and others whose result is a profile or a
//! meridian worked exactly in its plane.

use super::plane;
use super::*;
use crate::portable::Portable;

/// The point of a turned part's meridian at `p`, turned to `phi` about the z axis.
fn turned(p: [f64; 2], phi: f64) -> Vec3 {
    [p[0] * phi.pcos(), p[0] * phi.psin(), p[1]]
}

fn one_loop(lp: Vec<Seg>) -> Profile {
    Profile { loops: vec![lp] }
}

fn revolved(lp: Vec<Seg>) -> Primitive {
    Primitive::Revolve {
        frame: Frame::at([0.0; 3]),
        profile: one_loop(lp),
        angle: TAU,
    }
}

fn extruded(lp: Vec<Seg>, h: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: one_loop(lp),
        height: h,
    }
}

pub(super) fn blend(act: Act, points: Vec<Vec3>, size: f64, radii: Vec<f64>) -> Feature {
    Feature {
        act,
        points,
        size,
        pull: None,
        radii,
        matrix: None,
    }
}

/// Two corners of a profile next to each other, rounded one call after the other: `first` at `r0`
/// and then `second` at `r1`, each corner named by where it stands. The loop the two rounds leave,
/// or `None` where the second ball does not fit.
fn two_rounds(
    pts: &[[f64; 2]],
    first: [f64; 2],
    r0: f64,
    second: [f64; 2],
    r1: f64,
) -> Option<Vec<Seg>> {
    let lp = plane::sharp(pts);
    let a = plane::round(&lp, plane::ending_at(&lp, first), r0)?;
    plane::round(&a, plane::ending_at(&a, second), r1)
}

/// An L prism's concave inner corner and the convex corner at the far end of the short step
/// beside it, rounded one call after the other, in either order. The step is shorter than the two
/// rounds' reach along it in a third of the cases, so the second round lands on the first and the
/// two make an S-curve; in a third the rounds exactly meet; in the rest they stay clear. Two convex
/// corners cannot do this: a first round that fits leaves room before it for any second one
/// small enough to land on it. The result is the prism on the loop the rounds leave, worked in the
/// profile: circle tangency, times the height.
pub(super) fn onto_an_earlier_round_prism(r: &mut Rng) -> Drawn {
    loop {
        let (t, s, arm) = (r.range(4.0, 7.0), r.range(2.0, 3.5), r.range(5.0, 9.0));
        let (w, h) = (s + arm, r.range(3.0, 8.0));
        let pts = [
            [0.0, 0.0],
            [w, 0.0],
            [w, t],
            [arm, t],
            [arm, t + arm],
            [0.0, t + arm],
        ];
        let (inner, outer) = ([arm, t], [w, t]);
        // The convex round fits the arm t thick; the concave one is drawn against the step.
        let ro = t * r.range(0.15, 0.45);
        let ri = match r.next_u64() % 3 {
            0 => (s - ro) * r.range(0.3, 0.95),
            1 => s - ro,
            _ => (s - ro) + r.range(0.3, 1.5),
        };
        if ri <= 0.05 {
            continue;
        }
        let concave_first = r.next_u64().is_multiple_of(2);
        let z = h * r.range(0.2, 0.8);
        let at = |p: [f64; 2]| vec![[p[0], p[1], z]];
        let (a, b, ra, rb) = if concave_first {
            (inner, outer, ri, ro)
        } else {
            (outer, inner, ro, ri)
        };
        let Some(done) = two_rounds(&pts, a, ra, b, rb) else {
            continue;
        };
        let profile = one_loop(done.clone());
        let (area, len) = (profile.area(), profile.perimeter());
        let steps = vec![
            Step::Act(blend(Act::Fillet, at(a), ra, vec![])),
            Step::Act(blend(Act::Fillet, at(b), rb, vec![])),
        ];
        let exact = Exact {
            result_volume: Some(area * h),
            result_area: Some(2.0 * area + len * h),
            chain: Some(steps),
            variant: Some("fillets/onto-an-earlier-round/prism"),
            ..Default::default()
        };
        return (
            extruded(plane::sharp(&pts), h).into(),
            extruded(done, h).into(),
            exact,
        );
    }
}

/// Two corners of a loop next to each other, each named by where it stands.
type Pair = ([f64; 2], [f64; 2]);

/// A turned part's meridian, counter-clockwise from the axis, and the corners off the axis two
/// rounds may take, each with the next corner along: a shoulder between two cylinders, a cone
/// running into a cylinder, a ball's cap on a cylinder, and a blind bore's mouth and floor.
fn meridian(r: &mut Rng) -> (Vec<Seg>, Vec<Pair>) {
    match r.next_u64() % 4 {
        0 => {
            let (big, small) = (r.range(6.0, 10.0), r.range(2.5, 4.5));
            let (h1, h2) = (r.range(3.0, 6.0), r.range(9.0, 13.0));
            let pts = [
                [0.0, 0.0],
                [big, 0.0],
                [big, h1],
                [small, h1],
                [small, h2],
                [0.0, h2],
            ];
            (
                plane::sharp(&pts),
                vec![([big, h1], [small, h1]), ([small, h1], [big, h1])],
            )
        }
        1 => {
            let (big, small) = (r.range(6.0, 10.0), r.range(2.5, 4.5));
            let (h1, rise, h2) = (r.range(3.0, 6.0), r.range(1.5, 4.0), r.range(13.0, 16.0));
            let pts = [
                [0.0, 0.0],
                [big, 0.0],
                [big, h1],
                [small, h1 + rise],
                [small, h2],
                [0.0, h2],
            ];
            (
                plane::sharp(&pts),
                vec![
                    ([big, h1], [small, h1 + rise]),
                    ([small, h1 + rise], [big, h1]),
                ],
            )
        }
        2 => {
            // A cylinder of radius `rad` capped by a ball of radius `cap` > `rad` about the axis.
            let (rad, h) = (r.range(4.0, 7.0), r.range(4.0, 8.0));
            let cap = rad * r.range(1.3, 2.0);
            let zc = h - (cap * cap - rad * rad).sqrt();
            let start = (h - zc).patan2(rad);
            let lp = vec![
                Seg::Line {
                    a: [0.0, 0.0],
                    b: [rad, 0.0],
                },
                Seg::Line {
                    a: [rad, 0.0],
                    b: [rad, h],
                },
                Seg::Arc {
                    center: [0.0, zc],
                    radius: cap,
                    start,
                    sweep: FRAC_PI_2 - start,
                },
                Seg::Line {
                    a: [0.0, zc + cap],
                    b: [0.0, 0.0],
                },
            ];
            (lp, vec![([rad, 0.0], [rad, h]), ([rad, h], [rad, 0.0])])
        }
        _ => {
            let (rad, bore) = (r.range(7.0, 10.0), r.range(2.5, 4.5));
            let (h, floor) = (r.range(8.0, 12.0), r.range(3.0, 5.0));
            let pts = [
                [0.0, 0.0],
                [rad, 0.0],
                [rad, h],
                [bore, h],
                [bore, floor],
                [0.0, floor],
            ];
            (
                plane::sharp(&pts),
                vec![([rad, h], [bore, h]), ([bore, h], [rad, h])],
            )
        }
    }
}

/// [`onto_an_earlier_round_prism`] in a turned part's meridian: two corners next to each other
/// rounded one call after the other, the second landing on the first or staying clear of it, worked
/// in the meridian and turned, so the volume is Pappus's.
pub(super) fn onto_an_earlier_round_turned(r: &mut Rng) -> Drawn {
    loop {
        let (lp, pairs) = meridian(r);
        let (a, b) = pairs[(r.next_u64() % pairs.len() as u64) as usize];
        // The side between them, and the rounds drawn to reach past it about half the time.
        let side = ((b[0] - a[0]).phypot(b[1] - a[1])).min(6.0);
        let ra = side * r.range(0.2, 0.7);
        let rb = side * r.range(0.2, 0.9);
        let Some(first) = plane::round(&lp, plane::ending_at(&lp, a), ra) else {
            continue;
        };
        let Some(second) = plane::round(&first, plane::ending_at(&first, b), rb) else {
            continue;
        };
        let phi = r.range(0.0, TAU);
        let steps = vec![
            Step::Act(blend(Act::Fillet, vec![turned(a, phi)], ra, vec![])),
            Step::Act(blend(Act::Fillet, vec![turned(b, phi + 1.0)], rb, vec![])),
        ];
        let want = revolved(second);
        let exact = Exact {
            result_volume: Some(want.volume()),
            result_area: Some(want.area()),
            chain: Some(steps),
            variant: Some("fillets/onto-an-earlier-round/turned"),
            ..Default::default()
        };
        return (revolved(lp).into(), want.into(), exact);
    }
}

/// A plane meeting a sphere or a torus round a circle, that rim rounded, chamfered or cut by two
/// distances: a hemisphere's equator, whose round's centre lies inside the ball `r` above the flat
/// and `R − r` from the ball's centre; and a ring whose section is a quarter of a torus's tube,
/// its outer rim rounded about a circle `√((ρ − r)² − r²)` out from the tube's centre. The
/// result is the meridian with that corner rounded or cut, turned; a chamfer's cut is the cone
/// through its two contact circles, each the straight distance from the edge.
pub(super) fn turned_rim(r: &mut Rng) -> FeatureDraw {
    loop {
        let (lp, corner, rho) = if r.next_u64().is_multiple_of(2) {
            let big = r.range(6.0, 12.0);
            let lp = vec![
                Seg::Line {
                    a: [0.0, 0.0],
                    b: [big, 0.0],
                },
                Seg::Arc {
                    center: [0.0, 0.0],
                    radius: big,
                    start: 0.0,
                    sweep: FRAC_PI_2,
                },
                Seg::Line {
                    a: [0.0, big],
                    b: [0.0, 0.0],
                },
            ];
            (lp, [big, 0.0], big)
        } else {
            let (major, tube) = (r.range(15.0, 25.0), r.range(3.0, 6.0));
            let lp = vec![
                Seg::Line {
                    a: [major, 0.0],
                    b: [major + tube, 0.0],
                },
                Seg::Arc {
                    center: [major, 0.0],
                    radius: tube,
                    start: 0.0,
                    sweep: FRAC_PI_2,
                },
                Seg::Line {
                    a: [major, tube],
                    b: [major, 0.0],
                },
            ];
            (lp, [major + tube, 0.0], tube)
        };
        let at = plane::ending_at(&lp, corner);
        let size = rho * r.range(0.08, 0.3);
        let phi = r.range(0.0, TAU);
        let edge = turned(corner, phi);
        let (act, done, radii, points) = match r.next_u64() % 3 {
            0 => (Act::Fillet, plane::round(&lp, at, size), vec![], vec![edge]),
            1 => (
                Act::Chamfer,
                plane::chamfer(&lp, at, size, size),
                vec![],
                vec![edge],
            ),
            _ => {
                // The first distance along the flat, which the face point names.
                let d2 = size * r.range(0.4, 0.9);
                let face = turned([corner[0] - size * 1.5, 0.0], phi);
                (
                    Act::ChamferTwo,
                    plane::chamfer(&lp, at, size, d2),
                    vec![d2],
                    vec![edge, face],
                )
            }
        };
        let Some(done) = done else {
            continue;
        };
        let exact = Exact {
            variant: Some("fillets/turned-rim-on-a-sphere-spheroid-or-torus"),
            ..Default::default()
        };
        let feature = blend(act, points, size, radii);
        return (revolved(lp), feature, revolved(done).into(), exact);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The issue's worked figures: a hemisphere R 10 rounded 2 has its round's centre at (√60, 2);
    /// a quarter tube R 20, r 5 rounded 1 at (20 + √15, 1).
    #[test]
    fn turned_rims_round_about_their_closed_form_centres() {
        let hemi = vec![
            Seg::Line {
                a: [0.0, 0.0],
                b: [10.0, 0.0],
            },
            Seg::Arc {
                center: [0.0, 0.0],
                radius: 10.0,
                start: 0.0,
                sweep: FRAC_PI_2,
            },
            Seg::Line {
                a: [0.0, 10.0],
                b: [0.0, 0.0],
            },
        ];
        let c = plane::tests::centre(&plane::round(&hemi, 0, 2.0).unwrap(), 2.0);
        assert!((c[0] - 60f64.sqrt()).abs() < 1e-12 && (c[1] - 2.0).abs() < 1e-12);
        let tube = vec![
            Seg::Line {
                a: [20.0, 0.0],
                b: [25.0, 0.0],
            },
            Seg::Arc {
                center: [20.0, 0.0],
                radius: 5.0,
                start: 0.0,
                sweep: FRAC_PI_2,
            },
            Seg::Line {
                a: [20.0, 5.0],
                b: [20.0, 0.0],
            },
        ];
        let c = plane::tests::centre(&plane::round(&tube, 0, 1.0).unwrap(), 1.0);
        assert!((c[0] - 20.0 - 15f64.sqrt()).abs() < 1e-12);
        assert!((c[1] - 1.0).abs() < 1e-12);
    }

    /// The prism family draws each outcome: the second round landing on the first (an arc cut
    /// short of its quarter turn), the two meeting end to end, and the two apart.
    #[test]
    fn the_prism_family_lands_meets_and_stays_clear() {
        let mut rng = Rng::new(7);
        let (mut lands, mut meets, mut clear) = (0, 0, 0);
        for _ in 0..60 {
            let (_, want, _) = onto_an_earlier_round_prism(&mut rng);
            let Shape::Prim(Primitive::Extrude { profile, .. }) = want else {
                unreachable!()
            };
            let lp = &profile.loops[0];
            let arcs: Vec<usize> = (0..lp.len())
                .filter(|&i| matches!(lp[i], Seg::Arc { .. }))
                .collect();
            let short = arcs.iter().any(|&i| match lp[i] {
                Seg::Arc { sweep, .. } => (sweep.abs() - FRAC_PI_2).abs() > 1e-9,
                _ => false,
            });
            let touching = arcs.windows(2).any(|w| w[1] == w[0] + 1);
            match (short, touching) {
                (true, _) => lands += 1,
                (false, true) => meets += 1,
                _ => clear += 1,
            }
        }
        assert!(
            lands > 5 && meets > 5 && clear > 5,
            "{lands} {meets} {clear}"
        );
    }
}
