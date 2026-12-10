//! A round run down the crease where two earlier rounds meet. A box's two top edges at one corner
//! are rounded `r` in one call: the third edge there, the upright, is sharp and of the same
//! convexity, so the two rounds are trimmed against each other along a crease, the plane quarter
//! ellipse x = y, (x − r)² + (z − c)² = r², c = 10 − r. The crease leaves the top of the upright
//! tangent to it, so the two are one chain: a second call rounding the upright at `r′` rolls its
//! ball up the upright and on along the crease ("Where the named chain itself runs on across an
//! earlier fillet, the ball rolls along it there"), touching both earlier rounds, until it dies
//! out where they meet flush at the top, at (r, r, 10). Its centre follows the plane ellipse x = y,
//! (x − r)² + (z − c)² = (r − r′)². At r′ = r the centre stands still at (r, r, c), and the corner
//! is the ball's octant; past r no ball of `r′` can touch the rounds of `r` from inside, and the
//! call must be refused. The concave twin is the room whose floor meets two walls at the corner:
//! the same figures, filled for taken.

use super::ballpath::{self, Param, Path, Piece, Segment, Side, Surf};
#[cfg(test)]
use super::ballpath::{add, dot, mul, norm};
use super::*;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

const SIDE: f64 = 20.0;
const TALL: f64 = 10.0;
/// The earlier rounds' radius.
const R: f64 = 2.0;
const C: f64 = TALL - R;

/// The round after the earlier two, convex or concave, at `rr`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Crease {
    pub rr: f64,
}

#[cfg_attr(not(test), allow(dead_code))]
impl Crease {
    fn plane(o: Vec3, n: Vec3) -> Surf {
        Surf::Plane { o, n }
    }

    /// The earlier round along x, and the one along y.
    fn round_x() -> Surf {
        Surf::Cyl {
            o: [0.0, R, C],
            a: [1.0, 0.0, 0.0],
            r: R,
        }
    }

    fn round_y() -> Surf {
        Surf::Cyl {
            o: [R, 0.0, C],
            a: [0.0, 1.0, 0.0],
            r: R,
        }
    }

    /// The path of centres for `rr < R`: up the upright, then round the crease.
    pub(super) fn path(&self) -> Path {
        let rr = self.rr;
        let s2 = std::f64::consts::FRAC_1_SQRT_2;
        let up = Segment {
            a: Side::one(Self::plane([0.0; 3], [0.0, 1.0, 0.0])),
            sa: rr,
            b: Side::one(Self::plane([0.0; 3], [1.0, 0.0, 0.0])),
            sb: rr,
            param: Param::Along([0.0, 0.0, 1.0]),
            t0: 0.0,
            t1: C,
        };
        let round = Segment {
            a: Side::one(Self::round_x()),
            sa: -rr,
            b: Side::one(Self::round_y()),
            sb: -rr,
            param: Param::Turn {
                o: [R, R, C],
                a: [-s2, s2, 0.0],
                x: [-s2, -s2, 0.0],
            },
            t0: 0.0,
            t1: FRAC_PI_2,
        };
        Path::build(&[up, round], [rr, rr, 0.0])
    }

    /// Along the ray `o + λu` from a centre inside the box, where it leaves the box as the first
    /// call left it: by the upright's planes (1, 2), the earlier rounds (3, 4), the top (5) or the
    /// bottom (6). The box is convex there, so the first way out is the only one.
    pub(super) fn cast(o: Vec3, u: Vec3) -> (f64, u32) {
        let mut best = (f64::INFINITY, 0u32);
        let mut take = |l: f64, id: u32, ok: bool| {
            if ok && l > 0.0 && l < best.0 {
                best = (l, id);
            }
        };
        let at = |l: f64| [o[0] + l * u[0], o[1] + l * u[1], o[2] + l * u[2]];
        if u[1] < 0.0 {
            let l = -o[1] / u[1];
            take(l, 1, at(l)[2] <= C);
        }
        if u[0] < 0.0 {
            let l = -o[0] / u[0];
            take(l, 2, at(l)[2] <= C);
        }
        for (k, s) in [Self::round_x(), Self::round_y()].iter().enumerate() {
            if let Some(&l) = s.hits(o, u).last() {
                let p = at(l);
                take(l, 3 + k as u32, p[1 - k] <= R && p[2] >= C);
            }
        }
        if u[2] > 0.0 {
            let l = (TALL - o[2]) / u[2];
            let p = at(l);
            take(l, 5, p[0] >= R && p[1] >= R);
        }
        if u[2] < 0.0 {
            take(-o[2] / u[2], 6, true);
        }
        best
    }

    /// What the second round takes from the box, or fills in the room, and the change it makes
    /// to the area: by the tube formula and the canal surface's element along the crease, in
    /// closed form along the upright. The strips it takes from the planes are `r′` by `c` each,
    /// from the earlier rounds `r·r′` each (unrolled, the contact stands `r′·sin ψ` past the crease
    /// at the angle ψ round the round), and from the bottom the spandrel.
    pub(super) fn second(&self) -> (f64, f64) {
        let rr = self.rr;
        let spandrel = rr * rr * (1.0 - FRAC_PI_4);
        if rr == R {
            // The ball's octant about (r, r, c): what lies in the cube [0, r]² × [c, 10] inside
            // both rounds, 2r³/3, less the octant; the rounds' faces in the cube, r² each, give
            // way to the octant's πr²/2.
            let v = spandrel * C + R * R * R * (2.0 / 3.0 - PI / 6.0);
            let a = -2.0 * rr * C + FRAC_PI_2 * rr * C - spandrel - 2.0 * R * R + PI * R * R / 2.0;
            return (v, a);
        }
        let path = self.path();
        let mut v = spandrel * C;
        let mut round = FRAC_PI_2 * rr * C;
        // Pieces past the first: the crease.
        let crease_path = Path::new(path.pieces[1..].to_vec(), path.at(1, path.pieces[1].t0).c);
        v += ballpath::volume(&crease_path, rr, &Self::cast, 1e-12);
        round += ballpath::round_area(&crease_path, rr, 1e-13);
        let a = round - 2.0 * rr * C - 2.0 * R * rr - spandrel;
        (v, a)
    }

    /// The suite's membership for the result: the box, or the room, less, or with, what the
    /// first call's two rounds and the second's leave.
    pub(super) fn truth(&self, concave: bool) -> crate::swept::Truth {
        let straight = |a: Surf, b: Surf, along: Vec3, start: Vec3| {
            Path::new(
                vec![Piece {
                    a,
                    sa: R,
                    b,
                    sb: R,
                    param: Param::Along(along),
                    t0: -1.0,
                    t1: SIDE + 1.0,
                }],
                start,
            )
        };
        let top = Self::plane([0.0, 0.0, TALL], [0.0, 0.0, -1.0]);
        let along_x = straight(
            Self::plane([0.0; 3], [0.0, 1.0, 0.0]),
            top,
            [1.0, 0.0, 0.0],
            [-1.0, R, C],
        );
        let along_y = straight(
            Self::plane([0.0; 3], [1.0, 0.0, 0.0]),
            top,
            [0.0, 1.0, 0.0],
            [R, -1.0, C],
        );
        let mut paths = vec![along_x, along_y];
        if self.rr < R {
            paths.push(self.path());
        }
        let mirror = |p: Vec3| {
            if concave {
                [p[0], p[1], TALL - p[2]]
            } else {
                p
            }
        };
        let mut sweeps: Vec<crate::swept::Sweep> = paths
            .iter()
            .map(|p| {
                let mut spine = p.spine(64, false);
                if concave {
                    for q in spine.points.iter_mut() {
                        *q = mirror(*q);
                    }
                    for q in spine.tangents.iter_mut() {
                        q[2] = -q[2];
                    }
                    for s in spine.sides.iter_mut() {
                        for q in s.iter_mut() {
                            q[2] = -q[2];
                        }
                    }
                }
                crate::swept::Sweep {
                    spine,
                    section: crate::swept::Section::Round {
                        radius: R,
                        reach: R * 2.5,
                    },
                    fill: concave,
                }
            })
            .collect();
        if self.rr < R
            && let crate::swept::Section::Round { radius, reach } = &mut sweeps[2].section
        {
            *radius = self.rr;
            *reach = self.rr * 2.5;
        }
        let mut join = Vec::new();
        let mut cut: Vec<Shape> = Vec::new();
        if concave {
            // The floor fills run on past the room's far sides: nothing is filled there.
            cut.push(axis_box([SIDE, -10.0, -10.0], [SIDE + 5.0, 30.0, TALL + 5.0]).into());
            cut.push(axis_box([-10.0, SIDE, -10.0], [30.0, SIDE + 5.0, TALL + 5.0]).into());
        }
        if self.rr == R {
            // The corner the octant leaves: the cube [0, r]² × [c, 10] outside the ball.
            let cube = axis_box([0.0, 0.0, C], [R, R, TALL]);
            let corner = Shape::bool(Op::Difference, cube, sphere([R, R, C], R));
            let corner = if concave {
                Shape::bool(
                    Op::Difference,
                    axis_box([0.0, 0.0, 0.0], [R, R, R]),
                    sphere([R, R, R], R),
                )
            } else {
                corner
            };
            // Along the upright below, the spandrel the r-ball leaves.
            let (lo, hi) = if concave { (R, TALL) } else { (0.0, C) };
            let post = Shape::bool(
                Op::Difference,
                axis_box([0.0, 0.0, lo], [R, R, hi]),
                Primitive::Cylinder {
                    frame: Frame::at([R, R, lo]),
                    radius: R,
                    height: hi - lo,
                },
            );
            let both = Shape::bool(Op::Union, corner, post);
            if concave {
                join.push(both);
            } else {
                cut.push(both);
            }
        }
        crate::swept::Truth {
            base: if concave { Self::room() } else { Self::block() },
            sweeps,
            cut,
            join,
        }
    }

    pub(super) fn block() -> Shape {
        axis_box([0.0; 3], [SIDE, SIDE, TALL]).into()
    }

    /// The room: a block with a box cut from it, open at the top and on its far sides, its floor
    /// z = 0 and its walls x = 0 and y = 0.
    pub(super) fn room() -> Shape {
        Shape::bool(
            Op::Difference,
            axis_box([-4.0, -4.0, -4.0], [SIDE, SIDE, TALL]),
            axis_box([0.0, 0.0, 0.0], [SIDE + 4.0, SIDE + 4.0, TALL + 4.0]),
        )
    }

    /// The first call's change, the same for both: each round takes or fills its spandrel along
    /// the side, and the two overlap in the corner by r³(5/3 − π/2). Its area: the strips 2r wide
    /// give way to rounds πr/2 wide, each round's trimmed corner r²(π/2 − 1) short, and the top
    /// gains back the r² square both strips took.
    fn first() -> (f64, f64) {
        let spandrel = R * R * (1.0 - FRAC_PI_4);
        let v = 2.0 * SIDE * spandrel - R * R * R * (5.0 / 3.0 - FRAC_PI_2);
        let a = -2.0 * SIDE * 2.0 * R
            + R * R
            + 2.0 * (SIDE * FRAC_PI_2 * R - R * R * (FRAC_PI_2 - 1.0));
        (v, a)
    }

    /// The result's volume and area, box or room. Where a round ends on a flat face, the face
    /// loses the round's spandrel in the box and gains it in the room: the first call's two
    /// rounds at the far faces x = 20 and y = 20, and the second's at the bottom of the box, or
    /// at the room's top, which `second` counts as lost.
    pub(super) fn measures(&self, concave: bool) -> (f64, f64) {
        let (v1, a1) = Self::first();
        let (v2, a2) = self.second();
        let spandrel = |r: f64| r * r * (1.0 - FRAC_PI_4);
        if concave {
            let ends = 2.0 * spandrel(R) + 2.0 * spandrel(self.rr);
            (4064.0 + v1 + v2, 2496.0 + a1 + a2 + ends)
        } else {
            (4000.0 - v1 - v2, 1600.0 + a1 + a2 - 2.0 * spandrel(R))
        }
    }
}

/// The second round's radii drawn below r: what the engine works out, and a hair under the
/// limit, 2·10⁻⁶ under it, which is past the limit's `10·ε` margin and must be built.
const RADII: [f64; 2] = [1.0, R * (1.0 - 1e-6)];

/// `fillets/down-the-crease-of-two-earlier-rounds`: the box's two top edges at a corner rounded,
/// then the upright there, which runs on down the crease; or the room's floor edges, then its
/// corner. Exact; at r′ = r the corner is the ball's octant (at the limit, Formed). Each radius in
/// the box and in the room is taken in turn.
pub(super) fn down_the_crease(r: &mut Rng) -> Drawn {
    let [k, room] = r.turns([3, 2]);
    let concave = room == 1;
    let rr = if k < 2 { RADII[k] } else { R };
    let c = Crease { rr };
    let (v, a) = FIGURES[usize::from(concave)][k];
    let z = if concave { 0.0 } else { TALL };
    let at = r.range(4.0, 16.0);
    let base = if concave {
        Crease::room()
    } else {
        Crease::block()
    };
    let exact = Exact {
        result_volume: Some(v),
        result_area: Some(a),
        chain: Some(vec![
            Step::Act(rolling::blend(
                Act::Fillet,
                vec![[at, 0.0, z], [0.0, at, z]],
                R,
                vec![],
            )),
            Step::Act(rolling::blend(
                Act::Fillet,
                vec![[0.0, 0.0, r.range(1.0, 7.0)]],
                rr,
                vec![],
            )),
        ]),
        truth: Some(c.truth(concave)),
        variant: Some("fillets/down-the-crease-of-two-earlier-rounds"),
        at_limit: (k == 2).then_some(AtLimit::Formed),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The same with the second radius past the first: along the crease the ball would have to touch
/// the two rounds of radius r from inside, which only a ball of r or less can do. The refusal
/// table's row "A radius too large for the faces its ball must fit on", for every fillet: the
/// second call must be refused. The box and the room are taken in turn.
pub(super) fn down_the_crease_too_big(r: &mut Rng) -> Drawn {
    let concave = r.turn(2) == 1;
    let rr = if r.next_u64().is_multiple_of(2) {
        R * (1.0 + 1e-6)
    } else {
        R * r.range(1.1, 1.4)
    };
    let z = if concave { 0.0 } else { TALL };
    let at = r.range(4.0, 16.0);
    let base = if concave {
        Crease::room()
    } else {
        Crease::block()
    };
    let exact = Exact {
        chain: Some(vec![
            Step::Act(rolling::blend(
                Act::Fillet,
                vec![[at, 0.0, z], [0.0, at, z]],
                R,
                vec![],
            )),
            Step::Act(rolling::blend(
                Act::Fillet,
                vec![[0.0, 0.0, r.range(1.0, 7.0)]],
                rr,
                vec![],
            )),
        ]),
        variant: Some("fillets/down-the-crease-of-two-earlier-rounds"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The results, volume then area: box then room, at r′ = 1, a hair under r, and r. From
/// `Crease::measures`; the tests compute them again and check them by a second method.
const FIGURES: [[(f64, f64); 3]; 2] = [
    [
        (3964.435582487386, 1559.032678358382),
        (3958.41888304924, 1553.938050961976),
        (3958.418866962737, 1553.9380400259),
    ],
    [
        (4099.564417512614, 2458.895511417228),
        (4105.58111695076, 2455.08849160681),
        (4105.581133037263, 2455.088484104361),
    ],
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swept::mesh_area;

    #[test]
    fn the_crease_figures_are_the_rounds_own() {
        for (concave, row) in [false, true].into_iter().zip(FIGURES) {
            for (rr, want) in [RADII[0], RADII[1], R].into_iter().zip(row) {
                let (v, a) = Crease { rr }.measures(concave);
                assert!((v - want.0).abs() < 1e-9, "{concave} {rr}: {v}");
                assert!((a - want.1).abs() < 1e-9, "{concave} {rr}: {a}");
            }
        }
    }

    /// The second round's volume by the divergence theorem, (1/3)∮ p·n over what it takes: the
    /// planes x = 0, y = 0 and z = 0 pass through the origin and add nothing; on each earlier
    /// round the strip between the crease and the contact, where p·n = r − r sin ψ + c cos ψ
    /// and the strip is r′ sin ψ wide; on the ball's surface p·n = −c·u − r′, up the upright in
    /// closed form and along the crease by a double integral. Its area against a mesh.
    #[test]
    fn the_crease_round_agrees_with_the_divergence_theorem_and_a_mesh() {
        let rr = RADII[0];
        let c = Crease { rr };
        let path = c.path();
        let strip = R * rr * (R * (1.0 - FRAC_PI_4) + C / 2.0);
        let upright = C * rr * rr * (2.0 - FRAC_PI_2);
        let k = 1;
        let crease = ballpath::adaptive(
            &|t| {
                let q = path.at(k, t);
                let (e2, th) = ballpath::frame(q.d1, q.d2);
                let speed = norm(q.dc);
                ballpath::adaptive(
                    &|a| {
                        let u = add(mul(q.d1, a.cos()), mul(e2, a.sin()));
                        let element = rr * (speed - rr * dot(u, q.ddc) / speed);
                        (-dot(q.c, u) - rr) * element
                    },
                    0.0,
                    th,
                    1e-14,
                )
            },
            path.pieces[k].t0,
            path.pieces[k].t1,
            1e-13,
        );
        let by_flux = (2.0 * strip + upright + crease) / 3.0;
        let (v, _) = c.second();
        eprintln!("taken {v:.13} by flux {by_flux:.13}");
        assert!((v - by_flux).abs() < 1e-10, "{v} against {by_flux}");
        let p1 = &path.pieces[k];
        let meshed = mesh_area(
            &|t, s| {
                let q = path.at(k, t);
                let (e2, th) = ballpath::frame(q.d1, q.d2);
                let (sn, cs) = (s * th).sin_cos();
                add(q.c, mul(add(mul(q.d1, cs), mul(e2, sn)), rr))
            },
            p1.t0,
            p1.t1,
            800,
            32,
        );
        let crease_path = Path::new(path.pieces[1..].to_vec(), path.at(1, p1.t0).c);
        let round = ballpath::round_area(&crease_path, rr, 1e-13);
        eprintln!("round {round:.12} by mesh {meshed:.12}");
        assert!(
            (round - meshed).abs() < 1e-8 * round,
            "{round} against {meshed}"
        );
    }

    /// The area of the plane window `o + u·e1 + v·e2`, u in [0, w], v in [0, h], that the
    /// result's material lies against on the side `n`: by rows, each found by sampling the
    /// suite's membership a hair off the plane and bisecting where it changes.
    fn window(
        t: &crate::swept::Truth,
        off: f64,
        o: Vec3,
        e1: Vec3,
        e2: Vec3,
        [w, h]: [f64; 2],
        n: Vec3,
    ) -> f64 {
        let (rows, cols) = (400, 200);
        let at = |u: f64, v: f64| add(add(add(o, mul(e1, u)), mul(e2, v)), mul(n, off));
        let mut area = 0.0;
        for j in 0..rows {
            let v = (j as f64 + 0.5) / rows as f64 * h;
            let inside = |u: f64| t.contains(at(u, v));
            let mut cuts = Vec::new();
            let mut last = inside(0.0);
            let start = last;
            for i in 1..=cols {
                let (mut lo, mut hi) =
                    ((i - 1) as f64 / cols as f64 * w, i as f64 / cols as f64 * w);
                let now = inside(hi);
                if now != last {
                    for _ in 0..50 {
                        let mid = 0.5 * (lo + hi);
                        if inside(mid) == last {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    cuts.push(0.5 * (lo + hi));
                    last = now;
                }
            }
            let mut edges = vec![0.0];
            edges.extend(cuts);
            edges.push(w);
            let length: f64 = edges
                .windows(2)
                .enumerate()
                .filter(|(k, _)| (k % 2 == 0) == start)
                .map(|(_, e)| e[1] - e[0])
                .sum();
            area += length * h / rows as f64;
        }
        area
    }

    /// The flat faces measured one by one on the suite's own membership, against their closed
    /// forms, and the result's area put together again from them: the planes' strips, the far
    /// faces' spandrels and the end of the second round, then the curved faces.
    #[test]
    fn the_area_is_the_sum_of_its_faces_measured_one_by_one() {
        let sp = |r: f64| r * r * (1.0 - FRAC_PI_4);
        for concave in [false, true] {
            for rr in [RADII[0], R] {
                let c = Crease { rr };
                let t = c.truth(concave);
                let into = if concave { -1.0 } else { 1.0 };
                let (bottom, top) = if concave { (TALL, 0.0) } else { (0.0, TALL) };
                // The windows, their closed forms and what the base had there.
                let ex = [1.0, 0.0, 0.0];
                let ey = [0.0, 1.0, 0.0];
                let ez = [0.0, 0.0, 1.0];
                let wall = SIDE * TALL - SIDE * R - rr * C;
                let faces = [
                    (
                        [0.0, 0.0, top],
                        ex,
                        ey,
                        [SIDE, SIDE],
                        [0.0, 0.0, -into],
                        SIDE * SIDE - (2.0 * SIDE * R - R * R),
                        SIDE * SIDE,
                    ),
                    (
                        [0.0; 3],
                        ex,
                        ez,
                        [SIDE, TALL],
                        [0.0, 1.0, 0.0],
                        wall,
                        SIDE * TALL,
                    ),
                    (
                        [0.0; 3],
                        ey,
                        ez,
                        [SIDE, TALL],
                        [1.0, 0.0, 0.0],
                        wall,
                        SIDE * TALL,
                    ),
                    (
                        [SIDE, 0.0, 0.0],
                        ey,
                        ez,
                        [SIDE, TALL],
                        [-1.0, 0.0, 0.0],
                        if concave { sp(R) } else { SIDE * TALL - sp(R) },
                        if concave { 0.0 } else { SIDE * TALL },
                    ),
                    (
                        [0.0, SIDE, 0.0],
                        ex,
                        ez,
                        [SIDE, TALL],
                        [0.0, -1.0, 0.0],
                        if concave { sp(R) } else { SIDE * TALL - sp(R) },
                        if concave { 0.0 } else { SIDE * TALL },
                    ),
                    (
                        [0.0, 0.0, bottom],
                        ex,
                        ey,
                        [SIDE, SIDE],
                        [0.0, 0.0, into],
                        if concave {
                            sp(rr)
                        } else {
                            SIDE * SIDE - sp(rr)
                        },
                        if concave { 0.0 } else { SIDE * SIDE },
                    ),
                ];
                let mut area = if concave { 2496.0 } else { 0.0 };
                for (k, (o, e1, e2, size, n, want, had)) in faces.into_iter().enumerate() {
                    // The room's floor and walls are probed on their empty side: the face is
                    // what the fills leave of the window.
                    let got = window(
                        &t,
                        if o[2] == bottom && e2 == ey {
                            1e-7
                        } else {
                            1e-9
                        },
                        o,
                        e1,
                        e2,
                        size,
                        n,
                    );
                    let got = if concave && k < 3 {
                        size[0] * size[1] - got
                    } else {
                        got
                    };
                    assert!(
                        (got - want).abs() < 5e-3,
                        "{concave} {rr} {o:?} {e1:?} {e2:?}: {got} against {want}"
                    );
                    area += want - if concave { had } else { 0.0 };
                }
                // The faces the windows leave out: the box's are all in them; the room's keep
                // their area. The curved faces: the earlier rounds less what the second takes,
                // R·r′ each, and the second round itself.
                let earlier = SIDE * FRAC_PI_2 * R - R * R * (FRAC_PI_2 - 1.0) - R * rr;
                let second = if rr == R {
                    FRAC_PI_2 * R * C + PI * R * R / 2.0
                } else {
                    let path = c.path();
                    let p1 = &path.pieces[1];
                    let crease = Path::new(path.pieces[1..].to_vec(), path.at(1, p1.t0).c);
                    FRAC_PI_2 * rr * C + ballpath::round_area(&crease, rr, 1e-13)
                };
                area += 2.0 * earlier + second;
                let (_, a) = c.measures(concave);
                eprintln!("{concave} {rr}: faces {area:.10} measures {a:.10}");
                assert!(
                    (area - a).abs() < 1e-9,
                    "{concave} {rr}: {area} against {a}"
                );
            }
        }
    }

    #[test]
    #[ignore = "prints the figures for the table"]
    fn print_crease_figures() {
        for concave in [false, true] {
            for rr in [RADII[0], RADII[1], R] {
                let (v, a) = Crease { rr }.measures(concave);
                eprintln!("concave {concave} r' {rr}: ({v:.12}, {a:.12})");
            }
        }
    }
}
