//! A post sunk into a leaning wall, its foot rounded into the floor and the wall in one call.
//! The wall's face leans back (or forward) by `lean` from the line y = 0 on the floor; the post,
//! of radius 2, stands parallel to that face with its axis 1 in front of it, so the post runs into
//! the wall along two straight lines. Named: the post's foot on the floor, an ellipse, and the
//! wall's foot on either side, both concave. Where they meet, the third edge, the post's line into
//! the wall, is concave too: the two rounds run to their edges' ends and are trimmed against each
//! other (the corner table's row for two named edges and a sharp edge of the same convexity), so
//! the result is the solid with both rounds' run-on fills added. Each fill is the tube formula
//! along its path of centres, less what the other solids already hold along each ray.

use super::ballpath::{self, Param, Path, Piece, Spans, Surf, add, dot, mul, norm, sub, unit};
use super::*;
use crate::portable::Portable;
use std::f64::consts::PI;

/// The post's radius, and how far its axis stands in front of the wall's face.
const RHO: f64 = 2.0;
const GAP: f64 = 1.0;
/// The wall's thickness, square to its face, and its height; the floor's extent.
const THICK: f64 = 3.0;
const HIGH: f64 = 10.0;
const HALF: f64 = 10.0;
/// The post's cap, square to its axis, with its centre at this height.
const CAP: f64 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SunkPost {
    pub lean: f64,
    pub r: f64,
}

/// Where along a ray each stretch's ends come from, so that a change shows as a new kind.
type Ends = Vec<(f64, f64, u32, u32)>;

#[cfg_attr(not(test), allow(dead_code))]
impl SunkPost {
    /// Up the wall's face, and square to it into the wall.
    fn up(&self) -> Vec3 {
        let (s, c) = self.lean.psin_cos();
        [0.0, s, c]
    }

    fn inward(&self) -> Vec3 {
        let (s, c) = self.lean.psin_cos();
        [0.0, c, -s]
    }

    /// The post's axis meets the floor here.
    fn foot(&self) -> Vec3 {
        [0.0, -GAP / self.lean.pcos(), 0.0]
    }

    /// How far along the axis from its foot the cap stands.
    fn cap(&self) -> f64 {
        CAP / self.lean.pcos()
    }

    fn post(&self) -> Surf {
        Surf::Cyl {
            o: self.foot(),
            a: self.up(),
            r: RHO,
        }
    }

    fn floor() -> Surf {
        Surf::Plane {
            o: [0.0; 3],
            n: [0.0, 0.0, 1.0],
        }
    }

    fn face(&self) -> Surf {
        Surf::Plane {
            o: [0.0; 3],
            n: mul(self.inward(), -1.0),
        }
    }

    /// The wall's foot round: its centre in the y-z plane, and its contacts with the floor and the
    /// wall.
    fn wall_round(&self) -> (Vec3, Vec3, Vec3) {
        let f = [0.0, -1.0, 0.0];
        let b = unit(add(f, self.up()));
        // Half the angle between the floor and the face, seen from the air.
        let half = 0.5 * dot(f, self.up()).pacos();
        let c = mul(b, self.r / half.psin());
        (c, [0.0, c[1], 0.0], add(c, mul(self.inward(), self.r)))
    }

    /// The fill along the wall's foot as stretches of the ray `o + λu`: the kite between the
    /// foot, the two contacts and the centre, less the round's disc, for |x| ≤ 10.
    fn wall_fill(&self, o: Vec3, u: Vec3) -> Ends {
        let (c, _, _) = self.wall_round();
        let up = self.up();
        let m = self.inward();
        // Half-planes n·p ≤ h, numbered for the kind.
        let sides = [
            ([0.0, 0.0, -1.0], 0.0, 4),
            (m, 0.0, 5),
            ([0.0, -1.0, 0.0], -c[1], 6),
            (up, dot(c, up), 7),
            ([1.0, 0.0, 0.0], HALF, 10),
            ([-1.0, 0.0, 0.0], HALF, 10),
        ];
        let (mut lo, mut hi, mut slo, mut shi) = (f64::NEG_INFINITY, f64::INFINITY, 0, 0);
        for (n, h, id) in sides {
            let d = dot(n, u);
            let g = dot(n, o) - h;
            if d == 0.0 {
                if g > 0.0 {
                    return vec![];
                }
                continue;
            }
            let l = -g / d;
            if d > 0.0 && l < hi {
                (hi, shi) = (l, id);
            } else if d < 0.0 && l > lo {
                (lo, slo) = (l, id);
            }
        }
        if hi <= lo {
            return vec![];
        }
        // The disc about the round's axis, along x.
        let q = [0.0, o[1] - c[1], o[2] - c[2]];
        let v = [0.0, u[1], u[2]];
        let disc = ballpath::quadratic(dot(v, v), 2.0 * dot(q, v), dot(q, q) - self.r * self.r);
        less_ends(vec![(lo, hi, slo, shi)], &disc_cut(&disc, 8))
    }

    /// The wall as a stretch of the ray: between its face and its back.
    fn wall_cut(&self, o: Vec3, u: Vec3) -> Ends {
        let m = self.inward();
        let (g, d) = (dot(o, m), dot(u, m));
        if d == 0.0 {
            return if (0.0..=THICK).contains(&g) {
                vec![(f64::NEG_INFINITY, f64::INFINITY, 3, 3)]
            } else {
                vec![]
            };
        }
        let (a, b) = (-g / d, (THICK - g) / d);
        vec![(a.min(b), a.max(b), 3, 3)]
    }

    /// The post as a stretch of the ray.
    fn post_cut(&self, o: Vec3, u: Vec3) -> Ends {
        disc_cut(&self.post().hits(o, u), 2)
    }

    /// The path of the wall's foot round, along x.
    pub(super) fn wall_path(&self) -> Path {
        let (c, _, _) = self.wall_round();
        Path::new(
            vec![Piece {
                a: Self::floor(),
                sa: self.r,
                b: self.face(),
                sb: self.r,
                param: Param::Along([1.0, 0.0, 0.0]),
                t0: -HALF,
                t1: HALF,
            }],
            [-HALF, c[1], c[2]],
        )
    }

    /// The path of the post's foot round: `r` above the floor, `2 + r` from the axis, by angle
    /// about the axis from the front.
    pub(super) fn post_path(&self) -> Path {
        let out = mul(self.inward(), -1.0);
        let s = (self.r - (RHO + self.r) * dot(out, [0.0, 0.0, 1.0])) / self.up()[2];
        let start = add(add(self.foot(), mul(self.up(), s)), mul(out, RHO + self.r));
        Path::new(
            vec![Piece {
                a: Self::floor(),
                sa: self.r,
                b: self.post(),
                sb: self.r,
                param: Param::Turn {
                    o: self.foot(),
                    a: self.up(),
                    x: out,
                },
                t0: -PI,
                t1: PI,
            }],
            start,
        )
    }

    /// The first face the ray from a centre meets of the two its ball touches.
    fn first_face(o: Vec3, u: Vec3, faces: &[(Surf, u32)], r: f64) -> (f64, u32) {
        let mut best = (f64::INFINITY, 0);
        for &(s, id) in faces {
            for l in s.hits(o, u) {
                if l >= r * (1.0 - 1e-9) && l < best.0 {
                    best = (l, id);
                    break;
                }
            }
        }
        best
    }

    /// What a ray from the wall round's centre keeps: past the ball, short of the floor and the
    /// face, less the post.
    fn wall_spans(&self, o: Vec3, u: Vec3) -> Spans {
        let (hi, id) = Self::first_face(o, u, &[(Self::floor(), 0), (self.face(), 1)], self.r);
        spans(
            less_ends(vec![(self.r, hi, 0, id)], &self.post_cut(o, u)),
            id,
        )
    }

    /// What a ray from the post round's centre keeps: past the ball, short of the floor and the
    /// post, less the wall and the wall round's fill.
    fn post_spans(&self, o: Vec3, u: Vec3) -> Spans {
        let (hi, id) = Self::first_face(o, u, &[(Self::floor(), 0), (self.post(), 2)], self.r);
        let kept = less_ends(vec![(self.r, hi, 0, id)], &self.wall_cut(o, u));
        spans(less_ends(kept, &self.wall_fill(o, u)), id)
    }

    /// What the two rounds fill beyond what the solid held.
    pub(super) fn filled(&self) -> (f64, f64) {
        let w = ballpath::volume_sets(&self.wall_path(), &|o, u| self.wall_spans(o, u), 1e-12);
        let p = ballpath::volume_sets(&self.post_path(), &|o, u| self.post_spans(o, u), 1e-12);
        (w, p)
    }

    /// The solid's volume: the floor slab, the wall above it, and the post above the floor in
    /// front of the wall. The post's section in front of the face is the disc less the segment
    /// past the chord 1 from its centre, 8π/3 + √3, with first moment −2√3 along the face's
    /// normal; its length from the floor to the cap is `cap − w·tan(lean)`.
    pub(super) fn base_volume(&self) -> f64 {
        let (s, c) = self.lean.psin_cos();
        let t = s / c;
        let section = 8.0 * PI / 3.0 + 3f64.sqrt();
        let floor = 2.0 * HALF * 16.0 * 3.0;
        let wall = 2.0 * HALF * THICK * HIGH / c;
        floor + wall + self.cap() * section + 2.0 * 3f64.sqrt() * t
    }

    /// The solid: the floor slab, the leaning wall, the post.
    pub(super) fn base(&self) -> Shape {
        let (s, c) = self.lean.psin_cos();
        let t = s / c;
        let w = THICK / c;
        let wall = Primitive::Extrude {
            frame: Frame {
                origin: [-HALF, 0.0, 0.0],
                x: [0.0, 1.0, 0.0],
                y: [0.0, 0.0, 1.0],
                z: [1.0, 0.0, 0.0],
            },
            profile: Profile {
                loops: vec![vec![
                    Seg::Line {
                        a: [-t, -1.0],
                        b: [-t + w, -1.0],
                    },
                    Seg::Line {
                        a: [-t + w, -1.0],
                        b: [HIGH * t + w, HIGH],
                    },
                    Seg::Line {
                        a: [HIGH * t + w, HIGH],
                        b: [HIGH * t, HIGH],
                    },
                    Seg::Line {
                        a: [HIGH * t, HIGH],
                        b: [-t, -1.0],
                    },
                ]],
            },
            height: 2.0 * HALF,
        };
        let below = 1.0 / c;
        let post = Primitive::Cylinder {
            frame: Frame {
                origin: sub(self.foot(), mul(self.up(), below)),
                x: [1.0, 0.0, 0.0],
                y: self.inward(),
                z: self.up(),
            },
            radius: RHO,
            height: self.cap() + below,
        };
        let floor = axis_box([-HALF, -10.0, -3.0], [HALF, 6.0, 0.0]);
        Shape::bool(Op::Union, Shape::bool(Op::Union, floor, wall), post)
    }

    /// The suite's membership: the solid with both rounds' fills.
    pub(super) fn truth(&self) -> crate::swept::Truth {
        let sweep = |p: &Path, closed: bool| crate::swept::Sweep {
            spine: p.spine(128, closed),
            section: crate::swept::Section::Round {
                radius: self.r,
                reach: self.r * 2.5,
            },
            fill: true,
        };
        crate::swept::Truth {
            base: self.base(),
            sweeps: vec![
                sweep(&self.wall_path(), false),
                sweep(&self.post_path(), true),
            ],
            cut: vec![],
            join: vec![],
        }
    }

    /// The angle of `p` about the post's axis, from straight out of the wall.
    fn turn_of(&self, p: Vec3) -> f64 {
        let q = sub(p, self.foot());
        q[0].patan2(-dot(q, self.inward()))
    }

    /// Whether `p` lies in the post round's fill, run on all round: past the ball nearest it,
    /// within the arc between its contacts, and short of the floor and the post along that ray
    /// (`slack` of it past them, for points on those faces).
    fn in_post_fill(&self, path: &Path, p: Vec3, slack: f64) -> bool {
        let (_, c) = path.foot(p, self.turn_of(p));
        let q = sub(p, c.c);
        let d = norm(q);
        if d < self.r {
            return false;
        }
        let u = mul(q, 1.0 / d);
        let (e2, th) = ballpath::frame(c.d1, c.d2);
        let a = dot(u, e2).patan2(dot(u, c.d1));
        if !(-1e-12..=th + 1e-12).contains(&a) {
            return false;
        }
        let hit = Self::first_face(c.c, u, &[(Self::floor(), 0), (self.post(), 2)], self.r).0;
        d <= hit * (1.0 + slack)
    }

    /// Whether `p` lies in the wall round's fill: the kite between the foot, the contacts and
    /// the centre, out of the round's disc, for |x| ≤ 10; `slack` past the floor and the face.
    fn in_wall_fill(&self, p: Vec3, slack: f64) -> bool {
        let (c, _, _) = self.wall_round();
        let q = [0.0, p[1] - c[1], p[2] - c[2]];
        p[0].abs() <= HALF
            && p[2] >= -slack
            && dot(p, self.inward()) <= slack
            && p[1] >= c[1]
            && dot(p, self.up()) <= dot(c, self.up())
            && dot(q, q) >= self.r * self.r
    }

    /// Whether `p` lies inside the post, above the floor and below the cap.
    fn in_post(&self, p: Vec3) -> bool {
        let q = sub(p, self.foot());
        let s = dot(q, self.up());
        let off = sub(q, mul(self.up(), s));
        dot(off, off) < RHO * RHO && p[2] > 0.0 && s < self.cap()
    }

    /// Whether `p` lies inside the wall, above the floor.
    fn in_wall(&self, p: Vec3) -> bool {
        let g = dot(p, self.inward());
        g > 0.0 && g < THICK && p[2] > 0.0
    }

    /// The area of the wall round's section: the kite less the sector.
    pub(super) fn wall_section(&self) -> f64 {
        let f = [0.0, -1.0, 0.0];
        let half = 0.5 * dot(f, self.up()).pacos();
        self.r * self.r * (1.0 / half.ptan() - (PI - 2.0 * half) / 2.0)
    }

    /// The solid's area. The floor slab's six faces, less the wall's and the post's footprints on
    /// its top: the wall's 20 by `3/cos λ`, the post's ellipse, semi-axes 2 and `2/cos λ`, less
    /// the segment past the face, `(8π/3 + √3)/cos λ`. The wall's front and back, each 20 by
    /// `10/cos λ`, the front less the strip within the post, `2√3` wide from the floor to the
    /// cap's plane, `8/cos λ − tan λ` long; its top and its two ends, each `30/cos λ`. The post's
    /// side in front of the face, `4π/3` of its turn, each generator from the floor to the cap
    /// `8/cos λ + 2 cos φ tan λ` long; and its cap, the disc less the segment.
    pub(super) fn base_area(&self) -> f64 {
        let (s, c) = self.lean.psin_cos();
        let t = s / c;
        let w = THICK / c;
        let section = 8.0 * PI / 3.0 + 3f64.sqrt();
        let floor = 2.0 * (20.0 * 16.0 + 20.0 * 3.0 + 16.0 * 3.0) - 20.0 * w - section / c;
        let wall =
            2.0 * 20.0 * HIGH / c - 2.0 * 3f64.sqrt() * (CAP / c - t) + 20.0 * w + 2.0 * HIGH * w;
        let post = 64.0 * PI / 3.0 / c + 4.0 * 3f64.sqrt() * t + section;
        floor + wall + post
    }

    /// The integral of `weight` over each part of the round about `path` that `keep` holds,
    /// by the canal surface's element.
    fn round_by(
        &self,
        path: &Path,
        keep: &dyn Fn(Vec3) -> bool,
        weight: &dyn Fn(&ballpath::Centre, Vec3) -> f64,
        tol: f64,
    ) -> f64 {
        let r = self.r;
        path.over(
            |k, t| {
                let c = path.at(k, t);
                let (e2, th) = ballpath::frame(c.d1, c.d2);
                let speed = norm(c.dc);
                let dir = |a: f64| add(mul(c.d1, a.cos()), mul(e2, a.sin()));
                let held = |a: f64| keep(add(c.c, mul(dir(a), r)));
                let cuts = dense_breaks(&|a| u32::from(held(a)), 0.0, th);
                cuts.windows(2)
                    .filter(|w| held(0.5 * (w[0] + w[1])))
                    .map(|w| {
                        ballpath::adaptive(
                            &|a| {
                                let u = dir(a);
                                weight(&c, u) * r * (speed - r * dot(u, c.ddc) / speed)
                            },
                            w[0],
                            w[1],
                            tol * 1e-2,
                        )
                    })
                    .sum::<f64>()
            },
            tol,
        )
    }

    /// The faces of what the two rounds add, each with `weight` at its points and its outward
    /// normal there: the floor, the wall's face and the post's side they cover, the two rounds'
    /// surfaces where neither the solid nor the other fill holds them, and the wall round's
    /// ends at x = ±10.
    fn added_faces(&self, weight: &dyn Fn(Vec3, Vec3) -> f64, tol: f64) -> [f64; 6] {
        let (wp, pp) = (self.wall_path(), self.post_path());
        let fills = |p: Vec3| self.in_wall_fill(p, 1e-12) || self.in_post_fill(&pp, p, 1e-9);
        let down = [0.0, 0.0, -1.0];
        let floor = held_integral(
            &|y, x| [x, y, 0.0],
            &|p| p[1] < 0.0 && !self.in_post(add(p, [0.0, 0.0, 1e-9])) && fills(p),
            &|p| weight(p, down),
            [-6.0, 0.0],
            [-HALF, HALF],
            tol,
        );
        let m = self.inward();
        let face = held_integral(
            &|s, x| add([x, 0.0, 0.0], mul(self.up(), s)),
            &|p| !self.in_post(add(p, mul(m, -1e-9))) && fills(p),
            &|p| weight(p, m),
            [0.0, 3.0],
            [-HALF, HALF],
            tol,
        );
        let out = mul(m, -1.0);
        let radial = |f: f64| add(mul(out, f.cos()), mul([1.0, 0.0, 0.0], f.sin()));
        let post = held_integral(
            &|s, f| add(add(self.foot(), mul(self.up(), s)), mul(radial(f), RHO)),
            &|p| p[2] >= 0.0 && dot(p, m) <= 0.0 && fills(p),
            &|p| {
                let f = self.turn_of(p);
                RHO * weight(p, mul(radial(f), -1.0))
            },
            [-1.0, 4.0],
            [-2.0 * PI / 3.0, 2.0 * PI / 3.0],
            tol,
        );
        let wall_round = self.round_by(
            &wp,
            &|p| !self.in_post(p) && !self.in_post_fill(&pp, p, -1e-12),
            &|c, u| weight(add(c.c, mul(u, self.r)), mul(u, -1.0)),
            tol,
        );
        let post_round = self.round_by(
            &pp,
            &|p| !self.in_wall(p) && !self.in_wall_fill(p, -1e-12),
            &|c, u| weight(add(c.c, mul(u, self.r)), mul(u, -1.0)),
            tol,
        );
        // The ends are plane sections, `weight` taken at their centroid's height: exact for the
        // weights used here, constant or linear across them.
        let (c, f, w) = self.wall_round();
        let a = self.wall_section();
        let mid = mul(add(add(c, f), w), 1.0 / 3.0);
        let ends = a
            * (weight([HALF, mid[1], mid[2]], [1.0, 0.0, 0.0])
                + weight([-HALF, mid[1], mid[2]], [-1.0, 0.0, 0.0]));
        [floor, face, post, wall_round, post_round, ends]
    }

    /// Points to name the edges by: the post's foot at its front, and the wall's foot either
    /// side, `x` out.
    pub(super) fn named(&self, x: f64) -> Vec<Vec3> {
        let front = -(GAP + RHO) / self.lean.pcos();
        vec![[0.0, front, 0.0], [-x, 0.0, 0.0], [x, 0.0, 0.0]]
    }
}

/// The points in [a, b] where `kind` changes, as `ballpath::breaks` finds them, on a grid 16
/// times as fine: the stretches the other fill takes from a round's arc, or from a face, begin
/// as slivers.
fn dense_breaks(kind: &dyn Fn(f64) -> u32, a: f64, b: f64) -> Vec<f64> {
    let n = 16;
    let mut out = vec![a];
    for i in 0..n {
        let lo = a + (b - a) * i as f64 / n as f64;
        let hi = if i + 1 == n {
            b
        } else {
            a + (b - a) * (i + 1) as f64 / n as f64
        };
        out.extend(ballpath::breaks(kind, lo, hi).into_iter().skip(1));
    }
    out
}

/// As `ballpath::held_integral`, on the finer grid, and the outer integral split into stretches
/// no longer than a quarter.
fn held_integral(
    at: &dyn Fn(f64, f64) -> Vec3,
    inside: &dyn Fn(Vec3) -> bool,
    weight: &dyn Fn(Vec3) -> f64,
    s: [f64; 2],
    t: [f64; 2],
    tol: f64,
) -> f64 {
    let run = |v: f64| {
        let held = |u: f64| inside(at(u, v));
        let cuts = dense_breaks(&|u: f64| u32::from(held(u)), s[0], s[1]);
        cuts.windows(2)
            .filter(|w| held(0.5 * (w[0] + w[1])))
            .map(|w| ballpath::adaptive(&|u| weight(at(u, v)), w[0], w[1], tol * 1e-2))
            .sum::<f64>()
    };
    let n = ((t[1] - t[0]) / 0.25).ceil().max(1.0) as usize;
    (0..n)
        .map(|i| {
            let lo = t[0] + (t[1] - t[0]) * i as f64 / n as f64;
            let hi = t[0] + (t[1] - t[0]) * (i + 1) as f64 / n as f64;
            ballpath::adaptive(&run, lo, hi, tol / n as f64)
        })
        .sum()
}

/// The stretch between a pair of roots, as a cut, its ends from `id`.
fn disc_cut(roots: &[f64], id: u32) -> Ends {
    match roots {
        [a, b] => vec![(*a, *b, id, id)],
        _ => vec![],
    }
}

/// Stretches less cuts, keeping where each end came from.
fn less_ends(kept: Ends, cuts: &Ends) -> Ends {
    let mut out = kept;
    for &(a, b, sa, sb) in cuts {
        if b <= a {
            continue;
        }
        out = out
            .into_iter()
            .flat_map(|(x, y, sx, sy)| {
                let mut v = Vec::new();
                if a > x {
                    v.push((x, a.min(y), sx, if a < y { sa } else { sy }));
                }
                if b < y {
                    v.push((b.max(x), y, if b > x { sb } else { sx }, sy));
                }
                v.into_iter().filter(|w| w.1 > w.0)
            })
            .collect();
    }
    out
}

/// The kept stretches, and a kind from where their ends come from and the face the ray stops at.
fn spans(kept: Ends, face: u32) -> Spans {
    let mut kind = face;
    for &(_, _, a, b) in &kept {
        kind = kind.wrapping_mul(131).wrapping_add(a * 16 + b + 1);
    }
    (kept.iter().map(|w| [w.0, w.1]).collect(), kind)
}

/// Each lean's result: volume and area, the engine's figures. The upright wall's are checked in
/// the plane in the tests (volume to 5e-8, area to 3e-5); every lean's fills agree with the
/// divergence theorem over the faces they add to 3e-8, a check that takes an hour
/// (`print_post_figures`).
pub(super) const POST_FIGURES: [[f64; 2]; 3] = [
    [1644.2453009180135, 1346.926059549395],
    [1650.6483879216942, 1355.0430978413212],
    [1651.4848070998137, 1347.7767869212662],
];

/// `fillets/post-sunk-into-a-leaning-wall`: a post stands in a wall that leans back or forward,
/// parallel to its face and sunk into it; one call rounds the post's foot and the wall's foot
/// either side, both concave, and they meet at the post's line into the wall, concave too: the
/// rounds run to their edges' ends and are trimmed against each other, as the corner table has
/// it for two named edges and a sharp edge of the same convexity. Volume and area exact. The leans
/// are taken in turn.
pub(super) fn post_sunk_into_a_leaning_wall(r: &mut Rng) -> Drawn {
    let k = r.turn(LEANS.len());
    let p = config(k);
    let base = p.base();
    let exact = Exact {
        result_volume: Some(POST_FIGURES[k][0]),
        result_area: Some(POST_FIGURES[k][1]),
        chain: Some(vec![Step::Act(rolling::blend(
            Act::Fillet,
            p.named(r.range(4.0, 8.0)),
            p.r,
            vec![],
        ))]),
        truth: Some(p.truth()),
        variant: Some("fillets/post-sunk-into-a-leaning-wall"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The leans drawn, in degrees: upright, back and forward; and the rounds' radius.
pub(super) const LEANS: [f64; 3] = [0.0, 8.0, -8.0];
pub(super) const ROUND: f64 = 0.8;

fn config(k: usize) -> SunkPost {
    SunkPost {
        lean: LEANS[k].to_radians(),
        r: ROUND,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The upright wall, worked in the plane. The wall's fill is its section, a square of 0.8
    /// less the quarter disc, 20 long, less the chord of the post, 2√(4 − (y + 1)²), across each
    /// point of the section. The post's fill turns the section of a quarter torus, ρ from 2 to
    /// 2.8 about the axis at y = −1, each point's circle kept where it lies short of the wall's
    /// fill, y < −0.8 + √(0.64 − (z − 0.8)²): an arc of 2ρ(π − acos((1 + y_w)/ρ)). Heights by
    /// z = 0.8(1 − cos θ), so that the quarter disc's edge is smooth in θ.
    fn upright() -> ([f64; 2], f64) {
        let r = ROUND;
        let q = |f: &dyn Fn(f64) -> f64, a: f64, b: f64| ballpath::adaptive(f, a, b, 1e-14);
        let height = |th: f64| (r - r * th.cos(), r * th.sin(), -r + r * th.sin());
        let section = r * r * (1.0 - PI / 4.0);
        let chord = |y: f64| 2.0 * (4.0 - (y + 1.0) * (y + 1.0)).sqrt();
        let wall = 20.0 * section
            - q(
                &|th| {
                    let (_, dz, yw) = height(th);
                    dz * q(&chord, yw, 0.0)
                },
                0.0,
                PI / 2.0,
            );
        let arc = |rho: f64, yw: f64| 2.0 * rho * (PI - ((1.0 + yw) / rho).acos());
        let post = q(
            &|th| {
                let (_, dz, yw) = height(th);
                dz * q(&|rho| arc(rho, yw), 2.0, 2.0 + r - r * th.sin())
            },
            0.0,
            PI / 2.0,
        );
        // Area. The floor: the wall's strip 0.8 wide less the post's disc, and the annulus of the
        // post's fill short of the strip. The face: the strip 0.8 high less the post's 2√3. The
        // post: its side in front of the face, 8π/3 round, up to 0.8. The wall's round, each arc
        // point's line along x less where the post or its fill holds it, |x| below
        // √(ρ_max(z)² − (y + 1)²) with ρ_max(z) = 2.8 − √(0.64 − (z − 0.8)²); the post's round,
        // each arc point's circle short of the wall's fill; the wall's fill's two ends.
        let s3 = 3f64.sqrt();
        let floor = 20.0 * r - q(&chord, -r, 0.0) + q(&|rho| arc(rho, -r), 2.0, 2.0 + r);
        let face = r * (20.0 - 2.0 * s3);
        let side = 2.0 * (4.0 * PI / 3.0) * r;
        let rmax = |z: f64| 2.0 + r - (r * r - (z - r) * (z - r)).max(0.0).sqrt();
        let wall_round = q(
            &|a| {
                let (y, z) = (-r + r * a.sin(), r - r * a.cos());
                r * (20.0 - 2.0 * (rmax(z).powi(2) - (y + 1.0).powi(2)).max(0.0).sqrt())
            },
            0.0,
            PI / 2.0,
        );
        let post_round = q(
            &|b| {
                let (rho, z) = (2.0 + r - r * b.sin(), r - r * b.cos());
                let yw = -r + (r * r - (z - r) * (z - r)).max(0.0).sqrt();
                r * arc(rho, yw)
            },
            0.0,
            PI / 2.0,
        );
        let p = config(0);
        let area = p.base_area() - floor - face - side + wall_round + post_round + 2.0 * section;
        ([wall, post], area)
    }

    #[test]
    fn the_upright_figures_agree_in_the_plane() {
        let ([wall, post], area) = upright();
        let p = config(0);
        let [v, a] = POST_FIGURES[0];
        let want = p.base_volume() + wall + post;
        assert!((v - want).abs() < 5e-8, "{v} against {want}");
        assert!((a - area).abs() < 3e-5, "{a} against {area}");
    }

    #[test]
    fn the_fills_are_the_tables() {
        for (k, [v, _]) in POST_FIGURES.iter().enumerate() {
            let p = config(k);
            let (w, f) = p.filled();
            let got = p.base_volume() + w + f;
            assert!((got - v).abs() < 1e-9 * v, "{k}: {got} against {v}");
        }
    }

    #[test]
    #[ignore = "prints the figures for the table"]
    fn print_post_figures() {
        std::thread::scope(|sc| {
            for (k, lean) in LEANS.iter().enumerate() {
                sc.spawn(move || {
                    let p = config(k);
                    let (w, f) = p.filled();
                    let [fl, fa, po, wr, pr, en] = p.added_faces(&|_, _| 1.0, 1e-11);
                    let a = p.base_area() - fl - fa - po + wr + pr + en;
                    let v = p.base_volume() + w + f;
                    let flux: f64 = p.added_faces(&|q, n| dot(q, n), 1e-11).iter().sum();
                    eprintln!(
                        "lean {lean}: pieces {:?} wall fill {w:.12} post fill {f:.12} by flux \
                         {:.12}; [{v:?}, {a:?}]",
                        [fl, fa, po, wr, pr, en],
                        flux / 3.0
                    );
                });
            }
        });
    }
}
