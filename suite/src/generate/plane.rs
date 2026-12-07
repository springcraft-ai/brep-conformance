//! Blends worked in a plane: a corner of a prism's profile, or of a turned part's meridian,
//! rounded by the circle a rolling ball leaves there, or cut by a chamfer's chord. A round finds
//! its circle against the whole smooth run on each side of the corner, so a second round lands on
//! an earlier one beside it, or sweeps past it, as the ball does: faces that meet smoothly are one
//! face to the ball.
//!
//! A loop runs counter-clockwise round the material, which lies on its left. A corner where the
//! loop turns left is convex, and its ball lies in the material; where it turns right it is
//! concave, and its ball lies outside. Only lines and circular arcs are handled.

use super::*;
use crate::portable::Portable;

fn sub2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn len2(a: [f64; 2]) -> f64 {
    a[0].phypot(a[1])
}

fn cross2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn unit(v: [f64; 2]) -> [f64; 2] {
    let l = len2(v);
    [v[0] / l, v[1] / l]
}

/// The left normal of a direction.
fn left(u: [f64; 2]) -> [f64; 2] {
    [-u[1], u[0]]
}

/// Where a segment starts and ends.
pub(super) fn ends(s: &Seg) -> ([f64; 2], [f64; 2]) {
    (s.eval(0.0).0, s.eval(1.0).0)
}

/// A segment's unit direction where it starts and where it ends.
fn directions(s: &Seg) -> ([f64; 2], [f64; 2]) {
    (unit(s.eval(0.0).1), unit(s.eval(1.0).1))
}

/// The line or circle a segment lies on, moved `d` to its left: a line along itself, a circle
/// toward its centre where the arc turns left and away from it where it turns right.
#[derive(Clone, Copy, Debug)]
enum Carrier {
    Line { p: [f64; 2], u: [f64; 2] },
    Circle { c: [f64; 2], r: f64 },
}

fn carrier(s: &Seg, d: f64) -> Carrier {
    match *s {
        Seg::Line { a, b } => {
            let u = unit(sub2(b, a));
            let n = left(u);
            Carrier::Line {
                p: [a[0] + d * n[0], a[1] + d * n[1]],
                u,
            }
        }
        Seg::Arc {
            center,
            radius,
            sweep,
            ..
        } => Carrier::Circle {
            c: center,
            r: radius - d * sweep.signum(),
        },
        _ => unreachable!("a blend in a plane meets lines and arcs only"),
    }
}

/// Where two carriers cross.
fn crossings(a: Carrier, b: Carrier) -> Vec<[f64; 2]> {
    match (a, b) {
        (Carrier::Line { p, u }, Carrier::Line { p: q, u: v }) => {
            let det = cross2(u, v);
            if det.abs() < 1e-14 {
                return vec![];
            }
            let t = cross2(sub2(q, p), v) / det;
            vec![[p[0] + t * u[0], p[1] + t * u[1]]]
        }
        (Carrier::Line { p, u }, Carrier::Circle { c, r })
        | (Carrier::Circle { c, r }, Carrier::Line { p, u }) => {
            // |p + t u − c| = r.
            let w = sub2(p, c);
            let b = dot2(w, u);
            let disc = b * b - (dot2(w, w) - r * r);
            if disc < 0.0 {
                return vec![];
            }
            let s = disc.sqrt();
            [-b - s, -b + s]
                .iter()
                .map(|&t| [p[0] + t * u[0], p[1] + t * u[1]])
                .collect()
        }
        (Carrier::Circle { c, r }, Carrier::Circle { c: e, r: q }) => {
            let d = len2(sub2(e, c));
            if d == 0.0 {
                return vec![];
            }
            let a = (d * d + r * r - q * q) / (2.0 * d);
            let h2 = r * r - a * a;
            if h2 < 0.0 {
                return vec![];
            }
            let h = h2.sqrt();
            let u = unit(sub2(e, c));
            let m = [c[0] + a * u[0], c[1] + a * u[1]];
            let n = left(u);
            vec![
                [m[0] + h * n[0], m[1] + h * n[1]],
                [m[0] - h * n[0], m[1] - h * n[1]],
            ]
        }
    }
}

/// Where a circle about `c` touching the segment's line or circle touches it.
fn foot(s: &Seg, c: [f64; 2]) -> [f64; 2] {
    match *s {
        Seg::Line { a, b } => {
            let u = unit(sub2(b, a));
            let t = dot2(sub2(c, a), u);
            [a[0] + t * u[0], a[1] + t * u[1]]
        }
        Seg::Arc { center, radius, .. } => {
            let u = unit(sub2(c, center));
            [center[0] + radius * u[0], center[1] + radius * u[1]]
        }
        _ => unreachable!("a blend in a plane meets lines and arcs only"),
    }
}

/// The parameter of a point of the segment's line or circle, 0 at its start and 1 at its end.
fn param(s: &Seg, q: [f64; 2]) -> f64 {
    match *s {
        Seg::Line { a, b } => {
            let d = sub2(b, a);
            dot2(sub2(q, a), d) / dot2(d, d)
        }
        Seg::Arc {
            center,
            start,
            sweep,
            ..
        } => {
            let at = (q[1] - center[1]).patan2(q[0] - center[0]);
            // The angle along the sweep from its start, within half a turn past either end.
            let along = ((at - start) * sweep.signum()).rem_euclid(TAU);
            let along = if along > sweep.abs() + 0.5 * (TAU - sweep.abs()) {
                along - TAU
            } else {
                along
            };
            along / sweep.abs()
        }
        _ => unreachable!("a blend in a plane meets lines and arcs only"),
    }
}

/// The part of a segment from parameter `t0` to `t1`.
fn part(s: &Seg, t0: f64, t1: f64) -> Seg {
    match *s {
        Seg::Line { a, b } => {
            let at = |t: f64| [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
            Seg::Line {
                a: at(t0),
                b: at(t1),
            }
        }
        Seg::Arc {
            center,
            radius,
            start,
            sweep,
        } => Seg::Arc {
            center,
            radius,
            start: start + t0 * sweep,
            sweep: (t1 - t0) * sweep,
        },
        _ => unreachable!("a blend in a plane meets lines and arcs only"),
    }
}

/// How far `q` lies from the segment.
pub(super) fn distance(s: &Seg, q: [f64; 2]) -> f64 {
    // An arc's every point is its radius from its centre.
    if let Seg::Arc { center, radius, .. } = *s
        && len2(sub2(q, center)) <= 1e-12 * radius
    {
        return radius;
    }
    let (a, b) = ends(s);
    let t = param(s, q);
    if (0.0..=1.0).contains(&t) {
        len2(sub2(q, foot(s, q)))
    } else {
        len2(sub2(q, a)).min(len2(sub2(q, b)))
    }
}

/// Whether the segments meet without a turn: the first's end is the second's start, and their
/// directions agree there.
fn smooth(a: &Seg, b: &Seg) -> bool {
    let (u, v) = (directions(a).1, directions(b).0);
    cross2(u, v).abs() < 1e-9 && dot2(u, v) > 0.0
}

/// The loop rebuilt with the segments from `i` to `j` (cyclically, `i` before `j`) replaced: `i`
/// kept up to `ti`, then `mid`, then `j` from `tj`. Segments shorter than a part in 10¹² of the
/// loop's size are dropped, so a blend that meets its neighbour exactly leaves no sliver.
fn rebuilt(lp: &[Seg], i: usize, ti: f64, mid: Vec<Seg>, j: usize, tj: f64) -> Vec<Seg> {
    let n = lp.len();
    let size = lp.iter().map(Seg::length).sum::<f64>();
    let mut out = vec![part(&lp[i], 0.0, ti)];
    out.extend(mid);
    out.push(part(&lp[j], tj, 1.0));
    let mut k = (j + 1) % n;
    while k != i {
        out.push(lp[k].clone());
        k = (k + 1) % n;
    }
    out.retain(|s| s.length() > 1e-12 * size);
    out
}

/// The smooth runs either side of the corner after segment `at`: the indices back from `at`, and
/// on from the next, while the loop carries on without a turn.
fn runs(lp: &[Seg], at: usize) -> (Vec<usize>, Vec<usize>) {
    runs_within(lp, at, lp.len() / 2)
}

/// As [`runs`], each run at most `cap` long, and the two never sharing a segment.
fn runs_within(lp: &[Seg], at: usize, cap: usize) -> (Vec<usize>, Vec<usize>) {
    let n = lp.len();
    let mut back = vec![at];
    while back.len() < cap && back.len() < n - 1 {
        let k = *back.last().unwrap_or(&at);
        let prev = (k + n - 1) % n;
        if prev == (at + 1) % n || !smooth(&lp[prev], &lp[k]) {
            break;
        }
        back.push(prev);
    }
    let mut on = vec![(at + 1) % n];
    while on.len() < cap {
        let k = *on.last().unwrap_or(&at);
        let next = (k + 1) % n;
        if back.contains(&next) || !smooth(&lp[k], &lp[next]) {
            break;
        }
        on.push(next);
    }
    (back, on)
}

/// Whether the loop turns left at the corner after segment `at`.
pub(super) fn turns_left(lp: &[Seg], at: usize) -> bool {
    let n = lp.len();
    cross2(directions(&lp[at]).1, directions(&lp[(at + 1) % n]).0) > 0.0
}

/// The corner after segment `at` rounded by a circle of radius `r`: the circle tangent to the
/// smooth run on each side, on the material's side of a convex corner and outside a concave one,
/// that touches each run within it and crosses no part of the loop. `None` where no circle does.
pub(super) fn round(lp: &[Seg], at: usize, r: f64) -> Option<Vec<Seg>> {
    candidates(lp, at, r, true)
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, _, b)| b)
}

/// The corner after segment `at` rounded by the contract's own rule: a ball of radius `r` whose
/// contacts lie on the two smooth runs that meet at the corner, each on its material's side, the
/// ball free to reach past other sides' lines. `None` where no ball fits, and where more than one
/// does, since the contract does not choose between them.
pub(super) fn round_by_contacts(lp: &[Seg], at: usize, r: f64) -> Option<Vec<Seg>> {
    let scale = lp.iter().map(Seg::length).sum::<f64>();
    let mut found: Vec<([f64; 2], Vec<Seg>)> = Vec::new();
    for (_, c, b) in candidates(lp, at, r, false) {
        if !found
            .iter()
            .any(|(d, _)| len2(sub2(*d, c)).sqrt() < 1e-9 * scale)
        {
            found.push((c, b));
        }
    }
    if found.len() == 1 {
        found.pop().map(|(_, b)| b)
    } else {
        None
    }
}

/// Every circle of radius `r` tangent to a segment of each run that meets at the corner after
/// `at`, its feet on those segments and the circle on the material's side of each; where `fits`,
/// also crossing no segment of the loop. Each with its centre's squared distance from the corner
/// over the loop's length, its centre and the loop it leaves.
fn candidates(lp: &[Seg], at: usize, r: f64, fits: bool) -> Vec<(f64, [f64; 2], Vec<Seg>)> {
    let side = if turns_left(lp, at) { 1.0 } else { -1.0 };
    // The contract's rule reaches along the whole of each smooth face.
    let (back, on) = if fits {
        runs(lp, at)
    } else {
        runs_within(lp, at, lp.len())
    };
    let corner = ends(&lp[at]).1;
    let scale = lp.iter().map(Seg::length).sum::<f64>();
    let mut out = Vec::new();
    for &i in &back {
        for &j in &on {
            for c in crossings(carrier(&lp[i], side * r), carrier(&lp[j], side * r)) {
                let (fi, fj) = (foot(&lp[i], c), foot(&lp[j], c));
                let (ti, tj) = (param(&lp[i], fi), param(&lp[j], fj));
                let tol = 1e-9;
                if !(-tol..=1.0 + tol).contains(&ti) || !(-tol..=1.0 + tol).contains(&tj) {
                    continue;
                }
                // The circle must lie on its side of each run it touches, and cross nothing.
                let clear = !fits || lp.iter().all(|s| distance(s, c) >= r * (1.0 - 1e-9));
                let sided = [(i, fi), (j, fj)].iter().all(|&(k, f)| {
                    let (_, d) = lp[k].eval(param(&lp[k], f).clamp(0.0, 1.0));
                    side * cross2(d, sub2(c, f)) > 0.0
                });
                if !clear || !sided {
                    continue;
                }
                let (ti, tj) = (ti.clamp(0.0, 1.0), tj.clamp(0.0, 1.0));
                let a0 = (fi[1] - c[1]).patan2(fi[0] - c[0]);
                let a1 = (fj[1] - c[1]).patan2(fj[0] - c[0]);
                let sweep = side * ((a1 - a0) * side).rem_euclid(TAU);
                let arc = Seg::Arc {
                    center: c,
                    radius: r,
                    start: a0,
                    sweep,
                };
                let blended = rebuilt(lp, i, ti, vec![arc], j, tj);
                out.push((len2(sub2(c, corner)) / scale, c, blended));
            }
        }
    }
    out
}

/// The point of the segment, from its end back (`back`) or from its start on, at the straight
/// distance `d` from `p`: the first such point, by parameter from that end.
fn at_distance(s: &Seg, p: [f64; 2], d: f64, back: bool) -> Option<f64> {
    let ring = Carrier::Circle { c: p, r: d };
    let own = carrier(s, 0.0);
    let mut ts: Vec<f64> = crossings(own, ring)
        .into_iter()
        .map(|q| param(s, q))
        .filter(|t| (0.0..=1.0).contains(t))
        .collect();
    ts.sort_by(f64::total_cmp);
    if back { ts.last() } else { ts.first() }.copied()
}

/// The corner after segment `at` cut by a chamfer's chord: from the point `d0` straight back from
/// the corner along the segment before it to the point `d1` on along the one after. Each contact
/// must lie on the segment at the corner.
pub(super) fn chamfer(lp: &[Seg], at: usize, d0: f64, d1: f64) -> Option<Vec<Seg>> {
    let n = lp.len();
    let next = (at + 1) % n;
    let corner = ends(&lp[at]).1;
    let ti = at_distance(&lp[at], corner, d0, true)?;
    let tj = at_distance(&lp[next], corner, d1, false)?;
    let (fi, fj) = (lp[at].eval(ti).0, lp[next].eval(tj).0);
    Some(rebuilt(
        lp,
        at,
        ti,
        vec![Seg::Line { a: fi, b: fj }],
        next,
        tj,
    ))
}

/// The loop through `pts`, sharp at every corner.
pub(super) fn sharp(pts: &[[f64; 2]]) -> Vec<Seg> {
    let n = pts.len();
    (0..n)
        .map(|i| Seg::Line {
            a: pts[i],
            b: pts[(i + 1) % n],
        })
        .collect()
}

/// The index of the segment that ends at `p`.
pub(super) fn ending_at(lp: &[Seg], p: [f64; 2]) -> usize {
    lp.iter()
        .position(|s| len2(sub2(ends(s).1, p)) < 1e-9)
        .unwrap_or_else(|| panic!("no segment of the loop ends at {p:?}"))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The centre of the loop's arc of radius `r`.
    pub(in crate::generate) fn centre(lp: &[Seg], r: f64) -> [f64; 2] {
        lp.iter()
            .find_map(|s| match *s {
                Seg::Arc { center, radius, .. } if (radius - r).abs() < 1e-12 => Some(center),
                _ => None,
            })
            .unwrap()
    }

    fn area(lp: &[Seg]) -> f64 {
        Profile {
            loops: vec![lp.to_vec()],
        }
        .area()
    }

    /// A square's corner rounded by r loses the corner less a quarter disc, r²(1 − π/4).
    #[test]
    fn a_square_corner_rounds_as_its_closed_form() {
        let lp = sharp(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
        let b = round(&lp, 0, 2.0).unwrap();
        assert!((area(&b) - (100.0 - 4.0 * (1.0 - PI / 4.0))).abs() < 1e-12);
        let c = chamfer(&lp, 0, 2.0, 3.0).unwrap();
        assert!((area(&c) - 97.0).abs() < 1e-12);
    }

    /// Between two convex corners a second round can only stay clear of the first or meet its
    /// end: a first round that fits leaves room for a smaller second one before it. Next to a
    /// concave round a convex one lands on it, the two circles touching from outside: an S-curve.
    #[test]
    fn a_second_round_meets_the_first_or_lands_on_it() {
        let lp = sharp(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]]);
        let first = round(&lp, 1, 2.5).unwrap();
        let at = ending_at(&first, [10.0, 0.0]);
        let second = round(&first, at, 2.5).unwrap();
        assert_eq!(second.len(), 5);
        assert!(round(&first, at, 2.6).is_none());
        // And concave next to convex: the circles touch from outside.
        let l = sharp(&[
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [4.0, 4.0],
            [4.0, 6.0],
            [0.0, 6.0],
        ]);
        let inner = round(&l, 2, 1.5).unwrap();
        assert!(!turns_left(&l, 2));
        let at = ending_at(&inner, [4.0, 6.0]);
        let outer = round(&inner, at, 1.0).unwrap();
        let d = len2(sub2(centre(&outer, 1.0), centre(&inner, 1.5)));
        assert!((d - 2.5).abs() < 1e-12, "{d}");
    }

    /// Where the short side AB survives, the two rounds stay clear; the arc of the first round
    /// `r1` survives unless the second swept it away.
    fn outcome(lp: &[Seg], r1: f64) -> (bool, bool) {
        let ab = lp.iter().any(|s| match *s {
            Seg::Line { a, b } => a[1].abs() < 1e-12 && b[1].abs() < 1e-12,
            _ => false,
        });
        let first = lp
            .iter()
            .any(|s| matches!(*s, Seg::Arc { radius, .. } if radius == r1));
        (ab, first)
    }

    fn two(pts: &[[f64; 2]], r1: f64, r2: f64, pocket: bool) -> Option<Vec<Seg>> {
        let lp = if pocket {
            let rev: Vec<[f64; 2]> = pts.iter().rev().copied().collect();
            sharp(&rev)
        } else {
            sharp(pts)
        };
        let (a, b) = (pts[0], pts[1]);
        let first = round_by_contacts(&lp, ending_at(&lp, a), r1)?;
        round_by_contacts(&first, ending_at(&first, b), r2)
    }

    /// The bounds of two convex rounds at the ends of a short side, by the contract's rule that
    /// each contact stays on its face: on a rectangle 2 wide after a first round of 1.5, a second
    /// stays clear below 0.5 and lands up to 1; with sides at 120° to AB and a first round of 3,
    /// it stays clear below 2√3 − 3, lands up to 1 + 2/√3 and sweeps the first away past that; and
    /// after a first round of 1 there, two balls fit a second of 2, so the contract leaves it open.
    /// A pocket, the solid outside the same outline, has the same rounds concave.
    #[test]
    fn convex_rounds_at_a_short_sides_ends_land_and_sweep_by_their_contacts() {
        let rect = [[0.0, 0.0], [2.0, 0.0], [2.0, 10.0], [0.0, 10.0]];
        for pocket in [false, true] {
            let lp = two(&rect, 1.5, 0.4, pocket).unwrap();
            assert_eq!(outcome(&lp, 1.5), (true, true));
            let lp = two(&rect, 1.5, 0.75, pocket).unwrap();
            assert_eq!(outcome(&lp, 1.5), (false, true));
            let c = centre(&lp, 0.75);
            assert!((c[0] - 1.25).abs() < 1e-12 && (c[1] - (1.5 - 0.5f64.sqrt())).abs() < 1e-12);
            assert!(two(&rect, 1.5, 1.2, pocket).is_none());
        }
        let (h, w) = (10.0 * 3f64.sqrt() / 2.0, 5.0);
        let lean = [[0.0, 0.0], [2.0, 0.0], [2.0 + w, h], [-w, h]];
        let meet = 2.0 * 3f64.sqrt() - 3.0;
        let far = 1.0 + 2.0 / 3f64.sqrt();
        for pocket in [false, true] {
            let at = |r2: f64| outcome(&two(&lean, 3.0, r2, pocket).unwrap(), 3.0);
            assert_eq!(at(0.3), (true, true));
            assert_eq!(at(meet - 1e-3), (true, true));
            assert_eq!(at(meet + 1e-3), (false, true));
            assert_eq!(at(1.0), (false, true));
            assert_eq!(at(far - 1e-3), (false, true));
            assert_eq!(at(far + 1e-3), (false, false));
            assert_eq!(at(2.5), (false, false));
            assert!(two(&lean, 1.0, 1.0, pocket).is_some());
            assert!(two(&lean, 1.0, 2.0, pocket).is_none());
        }
    }
}
