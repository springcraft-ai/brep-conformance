//! Blends worked in a plane: a corner of a prism's profile, or of a turned part's meridian,
//! rounded by the circle a rolling ball leaves there, or cut by a chamfer's chord. A round finds
//! its circle against the whole smooth run on each side of the corner, so a second round lands on
//! an earlier one of the other convexity beside it, as the ball does: faces that meet smoothly are
//! one face to the ball. Beside an earlier round of the same convexity, [`round_past`] keeps the
//! face running on past the smooth edge and trims the new round against the earlier one.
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
    candidates(lp, at, r)
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, _, b)| b)
}

/// The corner after segment `at` rounded by the contract's rule where a contact may reach, from
/// the side, a smooth edge with an earlier round of the same convexity beyond it. The circle of
/// radius `r` is tangent to the line or circle of each segment at the corner, as if the face ran
/// on past its end; where its contact on one side lies past that segment's far end, the segment
/// there must meet smoothly an arc turning the way the corner does, an earlier round of the same
/// convexity, and the new round is trimmed against it where the two circles cross, along a
/// crease. The result is the loop less the region between the circle and the corner, or with it
/// filled at a concave corner. `None` where no circle, or more than one, touches both sides; where
/// both contacts run past their segments; where the arc beyond is not of the corner's convexity,
/// which the ball rolls over instead; and where the trim does not close: the round's arc between
/// its contacts must cross the loop once, on that earlier arc, and the face's run past its end
/// must cross the loop nowhere.
pub(super) fn round_past(lp: &[Seg], at: usize, r: f64) -> Option<Vec<Seg>> {
    let n = lp.len();
    let next = (at + 1) % n;
    let side = if turns_left(lp, at) { 1.0 } else { -1.0 };
    let tol = 1e-9;
    let found: Vec<([f64; 2], f64, f64)> =
        crossings(carrier(&lp[at], side * r), carrier(&lp[next], side * r))
            .into_iter()
            .filter_map(|c| {
                let (fi, fj) = (foot(&lp[at], c), foot(&lp[next], c));
                let (ti, tj) = (param(&lp[at], fi), param(&lp[next], fj));
                // Each contact on the corner's side of its segment's far end, the circle on the
                // material's side of each.
                let sided = [(at, fi), (next, fj)].iter().all(|&(k, f)| {
                    let (_, d) = lp[k].eval(param(&lp[k], f).clamp(0.0, 1.0));
                    side * cross2(d, sub2(c, f)) > 0.0
                });
                (ti <= 1.0 + tol && tj >= -tol && sided).then_some((c, ti, tj))
            })
            .collect();
    let [(c, ti, tj)] = found[..] else {
        return None;
    };
    let (fi, fj) = (foot(&lp[at], c), foot(&lp[next], c));
    let a0 = (fi[1] - c[1]).patan2(fi[0] - c[0]);
    let a1 = (fj[1] - c[1]).patan2(fj[0] - c[0]);
    let sweep = side * ((a1 - a0) * side).rem_euclid(TAU);
    let arc = Seg::Arc {
        center: c,
        radius: r,
        start: a0,
        sweep,
    };
    let circle = Carrier::Circle { c, r };
    // Where the round's arc crosses segment `k`: the parameters along each.
    let cuts = |k: usize| -> Vec<(f64, f64)> {
        crossings(circle, carrier(&lp[k], 0.0))
            .into_iter()
            .map(|q| (param(&arc, q), param(&lp[k], q)))
            .filter(|&(s, t)| (tol..=1.0 - tol).contains(&s) && (0.0..=1.0).contains(&t))
            .collect()
    };
    let past_back = ti < -tol;
    let past_on = tj > 1.0 + tol;
    if !past_back && !past_on {
        // An ordinary round: its arc crosses nothing.
        let clear = (0..n)
            .filter(|&k| k != at && k != next)
            .all(|k| cuts(k).is_empty());
        return clear.then(|| {
            rebuilt(
                lp,
                at,
                ti.clamp(0.0, 1.0),
                vec![arc],
                next,
                tj.clamp(0.0, 1.0),
            )
        });
    }
    if past_back && past_on {
        return None;
    }
    // The earlier round beyond the face's far end, and the run of the face past it.
    let (earlier, run) = if past_back {
        ((at + n - 1) % n, (fi, ends(&lp[at]).0))
    } else {
        ((next + 1) % n, (ends(&lp[next]).1, fj))
    };
    let joined = if past_back {
        smooth(&lp[earlier], &lp[at])
    } else {
        smooth(&lp[next], &lp[earlier])
    };
    let same = matches!(lp[earlier], Seg::Arc { sweep, .. } if sweep.signum() == side);
    if !joined || !same {
        return None;
    }
    let crease = cuts(earlier);
    let [(_, tc)] = crease[..] else {
        return None;
    };
    let others = (0..n).filter(|&k| k != at && k != next && k != earlier);
    if others.clone().any(|k| !cuts(k).is_empty()) {
        return None;
    }
    // The face's run past its end, from one contact to the segment's end, crosses nothing.
    let (p, q) = run;
    let along = Seg::Line { a: p, b: q };
    let crossed = others.into_iter().any(|k| {
        crossings(carrier(&along, 0.0), carrier(&lp[k], 0.0))
            .into_iter()
            .any(|x| {
                (0.0..=1.0).contains(&param(&along, x)) && (0.0..=1.0).contains(&param(&lp[k], x))
            })
    });
    if crossed {
        return None;
    }
    let at_crease = lp[earlier].eval(tc).0;
    Some(if past_back {
        let s0 = (at_crease[1] - c[1]).patan2(at_crease[0] - c[0]);
        let trimmed = Seg::Arc {
            center: c,
            radius: r,
            start: s0,
            sweep: side * ((a1 - s0) * side).rem_euclid(TAU),
        };
        rebuilt(lp, earlier, tc, vec![trimmed], next, tj)
    } else {
        let ae = (at_crease[1] - c[1]).patan2(at_crease[0] - c[0]);
        let trimmed = Seg::Arc {
            center: c,
            radius: r,
            start: a0,
            sweep: side * ((ae - a0) * side).rem_euclid(TAU),
        };
        rebuilt(lp, at, ti, vec![trimmed], earlier, tc)
    })
}

/// Every circle of radius `r` tangent to a segment of each run that meets at the corner after
/// `at`, its feet on those segments and the circle on the material's side of each,
/// also crossing no segment of the loop. Each with its centre's squared distance from the corner
/// over the loop's length, its centre and the loop it leaves.
fn candidates(lp: &[Seg], at: usize, r: f64) -> Vec<(f64, [f64; 2], Vec<Seg>)> {
    let side = if turns_left(lp, at) { 1.0 } else { -1.0 };
    let (back, on) = runs(lp, at);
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
                let clear = lp.iter().all(|s| distance(s, c) >= r * (1.0 - 1e-9));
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

    /// The two rounds at the ends of a short side AB = [0, `len`] on y = 0, each in either order,
    /// convex or, reversed, as a pocket.
    fn two(pts: &[[f64; 2]], r1: f64, r2: f64, pocket: bool, a_first: bool) -> Option<Vec<Seg>> {
        let lp = if pocket {
            let rev: Vec<[f64; 2]> = pts.iter().rev().copied().collect();
            sharp(&rev)
        } else {
            sharp(pts)
        };
        let order = if a_first {
            [(pts[0], r1), (pts[1], r2)]
        } else {
            [(pts[1], r2), (pts[0], r1)]
        };
        let first = round_past(&lp, ending_at(&lp, order[0].0), order[0].1)?;
        round_past(&first, ending_at(&first, order[1].0), order[1].1)
    }

    /// The area of a convex polygon less the spandrels of convex rounds at some of its corners,
    /// each `(corner, radius)`, by slices: along each line x = const the points held are found
    /// between the crossings with every side, every round's circle and its kite, the corner, the
    /// two contacts and the centre, which hold its spandrel less the disc.
    fn sliced(pts: &[[f64; 2]], rounds: &[(usize, f64)]) -> f64 {
        let n = pts.len();
        let inside = |p: [f64; 2], poly: &[[f64; 2]]| {
            let m = poly.len();
            (0..m).all(|i| cross2(sub2(poly[(i + 1) % m], poly[i]), sub2(p, poly[i])) >= 0.0)
        };
        // Each spandrel as its kite and its circle.
        let kites: Vec<([[f64; 2]; 4], [f64; 2], f64)> = rounds
            .iter()
            .map(|&(i, r)| {
                let (p, q, o) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
                let (u, v) = (unit(sub2(p, q)), unit(sub2(o, q)));
                let half = cross2(v, u).atan2(dot2(u, v)) / 2.0;
                let reach = r / half.tan();
                let fu = [q[0] + reach * u[0], q[1] + reach * u[1]];
                let fv = [q[0] + reach * v[0], q[1] + reach * v[1]];
                let b = unit([u[0] + v[0], u[1] + v[1]]);
                let d = r / half.sin();
                let c = [q[0] + d * b[0], q[1] + d * b[1]];
                ([q, fv, c, fu], c, r)
            })
            .collect();
        let held = |p: [f64; 2]| {
            inside(p, pts)
                && kites
                    .iter()
                    .all(|(k, c, r)| !inside(p, k) || len2(sub2(p, *c)) <= *r)
        };
        let (lo, hi) = pts
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                (a.min(p[0]), b.max(p[0]))
            });
        let m = 40_000;
        let dx = (hi - lo) / m as f64;
        (0..m)
            .map(|k| {
                let x = lo + (k as f64 + 0.5) * dx;
                // Where the line x crosses each side, kite edge and circle.
                let mut ys: Vec<f64> = Vec::new();
                let mut edges: Vec<([f64; 2], [f64; 2])> =
                    (0..n).map(|i| (pts[i], pts[(i + 1) % n])).collect();
                for (kite, c, r) in &kites {
                    edges.extend((0..4).map(|i| (kite[i], kite[(i + 1) % 4])));
                    let w = r * r - (x - c[0]).powi(2);
                    if w > 0.0 {
                        ys.extend([c[1] - w.sqrt(), c[1] + w.sqrt()]);
                    }
                }
                for (a, b) in edges {
                    if (a[0] - x) * (b[0] - x) < 0.0 {
                        ys.push(a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]));
                    }
                }
                ys.sort_by(f64::total_cmp);
                ys.windows(2)
                    .filter(|w| held([x, 0.5 * (w[0] + w[1])]))
                    .map(|w| w[1] - w[0])
                    .sum::<f64>()
                    * dx
            })
            .sum()
    }

    /// On a rectangle 2 wide and 10 tall, a first round of 1.5 at A = (0, 0) and a second of 0.75
    /// at B = (2, 0) overlap on AB, both convex: the second keeps its radius, its centre at
    /// (1.25, 0.75), and crosses the first where `1.5 − √(1.5² − (1.5 − x)²) = 0.75 − √(0.75² −
    /// (x − 1.25)²)`. The section taken is the first's spandrel up to the crease and the second's
    /// after it, each `∫ r − √(r² − (x − c)²) dx` in closed form; the outline loses the sides the
    /// two contacts leave and gains the two arcs to the crease. In either order, and as a pocket.
    #[test]
    fn rounds_of_one_convexity_on_a_short_side_trim_at_a_crease() {
        let rect = [[0.0, 0.0], [2.0, 0.0], [2.0, 10.0], [0.0, 10.0]];
        let (r1, r2, c1, c2) = (1.5f64, 0.75f64, 1.5f64, 1.25f64);
        let f1 = |x: f64| r1 - (r1 * r1 - (r1 - x).powi(2)).sqrt();
        let f2 = |x: f64| r2 - (r2 * r2 - (x - c2).powi(2)).sqrt();
        // The crease, where f1 falls to meet f2 rising, by bisection over the overlap.
        let (mut a, mut b) = (c2, c1);
        for _ in 0..200 {
            let m = 0.5 * (a + b);
            if f1(m) > f2(m) { a = m } else { b = m }
        }
        let x = 0.5 * (a + b);
        // ∫ √(r² − u²) du.
        let g = |u: f64, r: f64| 0.5 * (u * (r * r - u * u).sqrt() + r * r * (u / r).asin());
        let taken = (r1 * x - (g(x - c1, r1) - g(-c1, r1)))
            + (r2 * (2.0 - x) - (g(0.75, r2) - g(x - c2, r2)));
        let want_area = 20.0 - taken;
        let y = f1(x);
        let t1 = (y - r1).atan2(x - c1).rem_euclid(TAU) - PI;
        let t2 = (y - r2).atan2(x - c2);
        let want_len = (10.0 - r1) + 2.0 + (10.0 - r2) + r1 * t1.abs() + r2 * t2.abs();
        for pocket in [false, true] {
            for a_first in [false, true] {
                let lp = two(&rect, r1, r2, pocket, a_first).unwrap();
                let p = Profile {
                    loops: vec![lp.clone()],
                };
                assert!(
                    (p.area().abs() - want_area).abs() < 1e-12,
                    "{} {want_area}",
                    p.area()
                );
                assert!(
                    (p.perimeter() - want_len).abs() < 1e-12,
                    "{} {want_len}",
                    p.perimeter()
                );
                // Five segments: the two sides, the top and the two arcs, which meet at a crease.
                assert_eq!(lp.len(), 5);
                assert!(!lp.windows(2).all(|w| smooth(&w[0], &w[1])));
            }
        }
        // And against the slices.
        let sl = sliced(&rect, &[(0, r1), (1, r2)]);
        assert!((sl - want_area).abs() < 1e-6, "{sl} {want_area}");
        // Clear of each other, the rounds take their spandrels whole.
        let lp = two(&rect, 1.0, 0.5, false, true).unwrap();
        let k = 1.0 - PI / 4.0;
        let area = Profile { loops: vec![lp] }.area();
        assert!((area - (20.0 - k * 1.25)).abs() < 1e-12);
    }

    /// Where the sides beside AB lean apart at 120°, the trimmed rounds against the slices, in
    /// either order and as a pocket; and a second round so large that its arc crosses the side
    /// beyond the first round, where the trim does not close and there is no result.
    #[test]
    fn leaning_rounds_of_one_convexity_trim_or_leave_no_result() {
        let (h, w) = (10.0 * 3f64.sqrt() / 2.0, 5.0);
        let lean = [[0.0, 0.0], [2.0, 0.0], [2.0 + w, h], [-w, h]];
        let base = Profile {
            loops: vec![sharp(&lean)],
        }
        .area();
        for (r1, r2) in [(3.0, 0.3), (3.0, 1.0), (3.0, 2.0), (2.4, 1.8), (3.0, 3.0)] {
            let sl = sliced(&lean, &[(0, r1), (1, r2)]);
            for pocket in [false, true] {
                for a_first in [false, true] {
                    let lp = two(&lean, r1, r2, pocket, a_first).unwrap();
                    let area = Profile { loops: vec![lp] }.area().abs();
                    assert!((area - sl).abs() < 1e-6, "{r1} {r2}: {area} {sl}");
                    assert!(area < base);
                }
            }
        }
        // A second round whose contact runs on past where A stood, the face's run past the
        // first round's edge lying outside the solid: the trim still closes.
        for (r1, r2) in [(3.0, 5.0), (2.0, 8.0)] {
            let lp = two(&lean, r1, r2, false, true).unwrap();
            let area = Profile { loops: vec![lp] }.area();
            let sl = sliced(&lean, &[(0, r1), (1, r2)]);
            assert!((area - sl).abs() < 1e-6, "{r1} {r2}: {area} {sl}");
        }
        // A round of 0.5 at A, then 8 at B: the second's arc crosses AD past the first round,
        // so the trim does not close. And a first round of 4 at B has its contact past A.
        assert!(two(&lean, 0.5, 8.0, false, true).is_none());
        assert!(two(&lean, 3.0, 4.0, false, false).is_none());
    }

    /// A convex round beside an earlier concave one is not trimmed: it rolls over, and
    /// [`round_past`] leaves it to [`round`].
    #[test]
    fn a_round_beside_one_of_the_other_convexity_is_not_trimmed() {
        let l = sharp(&[
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [4.0, 4.0],
            [4.0, 6.0],
            [0.0, 6.0],
        ]);
        let inner = round(&l, 2, 1.5).unwrap();
        let at = ending_at(&inner, [4.0, 6.0]);
        assert!(round_past(&inner, at, 1.0).is_none());
        assert!(round(&inner, at, 1.0).is_some());
    }
}
