//! The eave of a house under a roof slab whose lower long edges are rounded: the house's near
//! wall stands askew to the roof's edge, so along it the flat of the roof's underside narrows
//! under the ball and the eave's contact rolls over the tangent edge onto the rim's round partway.
//! Only the near wall's top edge is named: at each end the round runs on, as if the wall and the
//! roof ran on, and is cut by the next wall's plane continued (the corner table's row for one
//! named edge). The roof may be tilted and the walls may lean.

use super::ballpath::{
    self, Param, Path, Segment, Side, Span, Surf, add, cross, dot, mul, norm, sub, unit,
};
use super::*;
use crate::portable::Portable;

/// The roof: x' ∈ [−6, 6], z' ∈ [3, 6], y' ∈ [−8, 8] in its own coordinates, its two lower long
/// edges rounded `rim`.
const HALF: f64 = 6.0;
const UNDER: f64 = 3.0;
const TOP: f64 = 6.0;
const LONG: f64 = 8.0;

/// How far past the near wall's ends the path of centres runs on, beyond where the next walls'
/// planes cut the whole section away.
const EXT: f64 = 2.0;

/// A house under the roof, and its near eave's round.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Eaves {
    /// The eave's radius and the rim's.
    pub r: f64,
    pub rim: f64,
    /// The roof turned by `tilt` about the x axis through (0, 0, 3).
    pub tilt: f64,
    /// The house's corners in plan, clockwise from above, where the walls cross the plane z = 3;
    /// the near wall runs from the first to the second.
    pub corners: [[f64; 2]; 4],
    /// Each wall's lean: its outward normal turned up by this angle, about the line where it
    /// crosses z = 3.
    pub lean: [f64; 4],
}

#[cfg_attr(not(test), allow(dead_code))]
impl Eaves {
    /// The roof's axes in the world: x', y', z'.
    fn axes(&self) -> [Vec3; 3] {
        let (s, c) = self.tilt.psin_cos();
        [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]
    }

    fn pivot(&self) -> Vec3 {
        [0.0, 0.0, UNDER]
    }

    /// A point of the roof's coordinates in the world.
    fn world(&self, p: Vec3) -> Vec3 {
        let [x, y, z] = self.axes();
        add(
            self.pivot(),
            add(add(mul(x, p[0]), mul(y, p[1])), mul(z, p[2] - UNDER)),
        )
    }

    /// A world point in the roof's coordinates.
    fn local(&self, p: Vec3) -> Vec3 {
        let q = sub(p, self.pivot());
        let [x, y, z] = self.axes();
        [dot(q, x), dot(q, y), dot(q, z) + UNDER]
    }

    /// Where the underside's flat meets the rim's round, in x'.
    fn tangent(&self) -> f64 {
        -HALF + self.rim
    }

    fn underside(&self) -> Surf {
        Surf::Plane {
            o: self.pivot(),
            n: mul(self.axes()[2], -1.0),
        }
    }

    fn rim_axis(&self) -> Surf {
        Surf::Cyl {
            o: self.world([self.tangent(), 0.0, UNDER + self.rim]),
            a: self.axes()[1],
            r: self.rim,
        }
    }

    /// Wall `i`'s plane: a point on it and its outward unit normal.
    fn wall(&self, i: usize) -> (Vec3, Vec3) {
        let (p, q) = (self.corners[i], self.corners[(i + 1) % 4]);
        let e = unit([q[0] - p[0], q[1] - p[1], 0.0]);
        // Clockwise from above, the outside lies to the left of each wall's run.
        let out = [-e[1], e[0], 0.0];
        let (s, c) = self.lean[i].psin_cos();
        ([p[0], p[1], UNDER], [out[0] * c, out[1] * c, s])
    }

    fn wall_surf(&self, i: usize) -> Surf {
        let (o, n) = self.wall(i);
        Surf::Plane { o, n }
    }

    /// The upright corner between wall `i − 1` and wall `i`: a point on it and its direction.
    fn corner_line(&self, i: usize) -> (Vec3, Vec3) {
        let (_, na) = self.wall((i + 3) % 4);
        let (_, nb) = self.wall(i);
        let c = self.corners[i];
        let d = unit(cross(na, nb));
        // Upward.
        (
            [c[0], c[1], UNDER],
            if d[2] < 0.0 { mul(d, -1.0) } else { d },
        )
    }

    /// The roof as the ball sees it: the underside's flat, and past the tangent line the rim's
    /// round.
    fn roof(&self) -> Side {
        Side {
            parts: vec![
                (
                    self.underside(),
                    Some((self.world([self.tangent(), 0.0, UNDER]), self.axes()[0])),
                ),
                (self.rim_axis(), None),
            ],
        }
    }

    fn p3(&self, i: usize) -> Vec3 {
        [self.corners[i][0], self.corners[i][1], UNDER]
    }

    /// The direction of the near wall's top edge, from its first corner to its second.
    fn along(&self) -> Vec3 {
        let (_, n) = self.wall(0);
        let down = mul(self.axes()[2], -1.0);
        let along = unit(cross(n, down));
        if dot(along, sub(self.p3(1), self.p3(0))) < 0.0 {
            mul(along, -1.0)
        } else {
            along
        }
    }

    /// The planes that cut the round's ends: the walls before and after the near wall, each kept
    /// on the house's side.
    fn ends(&self) -> [(Vec3, Vec3); 2] {
        [self.wall(3), self.wall(1)]
    }

    /// The path of the eave's centres along the near wall, run on past both ends, split where the
    /// roof's contact passes between the flat and the rim's round.
    pub(super) fn path(&self) -> Path {
        let r = self.r;
        let along = self.along();
        let (_, n) = self.wall(0);
        let down = mul(self.axes()[2], -1.0);
        let t0 = dot(self.p3(0), along) - EXT;
        let t1 = dot(self.p3(1), along) + EXT;
        let start = add(
            add(self.p3(0), mul(along, -EXT)),
            add(mul(n, r), mul(down, r)),
        );
        Path::build(
            &[Segment {
                a: Side::one(self.wall_surf(0)),
                sa: r,
                b: self.roof(),
                sb: r,
                param: Param::Along(along),
                t0,
                t1,
            }],
            start,
        )
    }

    /// Along the ray `o + λu` from a centre, where it meets the roof: the underside's flat (1),
    /// the rim's round (2) or the roof's side (3).
    fn roof_hit(&self, o: Vec3, u: Vec3) -> (f64, u32) {
        let min = self.r * (1.0 - 1e-9);
        let mut best = (f64::INFINITY, 0u32);
        let mut take = |l: f64, id: u32| {
            if l >= min && l < best.0 {
                best = (l, id);
            }
        };
        let lo = self.local(o);
        let [ax, ay, az] = self.axes();
        let lu = [dot(u, ax), dot(u, ay), dot(u, az)];
        if lu[2] > 0.0 {
            let l = (UNDER - lo[2]) / lu[2];
            if lo[0] + l * lu[0] >= self.tangent() {
                take(l, 1);
            }
        }
        let rim = Surf::Cyl {
            o: [self.tangent(), 0.0, UNDER + self.rim],
            a: [0.0, 1.0, 0.0],
            r: self.rim,
        };
        for l in rim.hits(lo, lu) {
            let p = add(lo, mul(lu, l));
            if p[0] <= self.tangent() && p[2] <= UNDER + self.rim {
                take(l, 2);
            }
        }
        if lu[0] < 0.0 {
            let l = (-HALF - lo[0]) / lu[0];
            if lo[2] + l * lu[2] >= UNDER + self.rim {
                take(l, 3);
            }
        }
        best
    }

    /// What the ray from a centre keeps of the eave's fill: past the ball, short of the roof and
    /// the near wall, and on the house's side of both end planes, which are the bounds that move.
    pub(super) fn span(&self, o: Vec3, u: Vec3) -> Span {
        self.span_shifted(o, u, [0.0; 2])
    }

    /// As `span`, with the end planes pushed out by `shift`.
    fn span_shifted(&self, o: Vec3, u: Vec3, shift: [f64; 2]) -> Span {
        let (mut hi, face) = self.roof_hit(o, u);
        let mut hi_kind = 0;
        let (p0, n0) = self.wall(0);
        let d0 = dot(u, n0);
        if d0 < 0.0 {
            let l = -dot(sub(o, p0), n0) / d0;
            if l < hi {
                hi = l;
                hi_kind = 3;
            }
        }
        let (mut lo, mut lo_kind) = (self.r, 0);
        let (mut dlo, mut dhi) = (0.0, 0.0);
        for (k, (p, n)) in self.ends().into_iter().enumerate() {
            let h = dot(sub(o, p), n) - shift[k];
            let d = dot(u, n);
            if d == 0.0 {
                if h > 0.0 {
                    return (0.0, 0.0, 99, 0.0, 0.0);
                }
                continue;
            }
            let l = -h / d;
            if d > 0.0 && l < hi {
                (hi, hi_kind, dhi) = (l, k + 1, 1.0 / d);
            } else if d < 0.0 && l > lo {
                (lo, lo_kind, dlo) = (l, k + 1, 1.0 / d);
            }
        }
        if hi <= lo {
            return (0.0, 0.0, 98, 0.0, 0.0);
        }
        let kind = face * 16 + lo_kind as u32 * 4 + hi_kind as u32;
        (lo, hi, kind, dlo, dhi)
    }

    /// Where, in the section at `c`, an end plane (pushed out by `shift`) starts or stops
    /// cutting: the rays it runs along, the rays on which it crosses the ball, and those on which
    /// it meets the near wall, the underside or the rim, all from its line in the section.
    fn events(&self, c: &ballpath::Centre, e2: Vec3, shift: [f64; 2]) -> Vec<f64> {
        let mut out = Vec::new();
        let (p0, n0) = self.wall(0);
        let Surf::Plane { o: uo, n: un } = self.underside() else {
            unreachable!()
        };
        for (k, (o, n)) in self.ends().into_iter().enumerate() {
            let h = dot(sub(c.c, o), n) - shift[k];
            let (a, b) = (dot(n, c.d1), dot(n, e2));
            let big = a.hypot(b);
            if big < 1e-14 {
                continue;
            }
            let phi = b.patan2(a);
            out.push(phi + std::f64::consts::FRAC_PI_2);
            out.push(phi - std::f64::consts::FRAC_PI_2);
            let k = -h / (self.r * big);
            if k.abs() <= 1.0 {
                let w = k.pacos();
                out.push(phi + w);
                out.push(phi - w);
            }
            // The plane's line in the section: a point and a direction.
            let q0 = add(c.c, mul(add(mul(c.d1, a), mul(e2, b)), -h / (big * big)));
            let v = mul(add(mul(c.d1, -b), mul(e2, a)), 1.0 / big);
            let mut at = |s: f64| {
                let q = sub(add(q0, mul(v, s)), c.c);
                out.push(dot(q, e2).patan2(dot(q, c.d1)));
            };
            for (fo, fnn) in [(p0, n0), (uo, un)] {
                let d = dot(fnn, v);
                if d.abs() > 1e-14 {
                    at(-dot(sub(q0, fo), fnn) / d);
                }
            }
            for s in self.rim_axis().hits(q0, v) {
                at(s);
            }
        }
        out
    }

    /// The points of the section at a centre where an end plane, square to `n`, may begin or
    /// end cutting it, or cutting a strip the section bounds: the centre, the two contacts, the
    /// corner where the near wall meets the underside, the tangent line and the near wall's line
    /// on the underside beside the roof's contact, and the point of the ball's arc that reaches
    /// furthest along `n`, or the centre where that lies off the arc.
    fn section_points(&self, c: &ballpath::Centre, n: Vec3) -> [Vec3; 7] {
        let r = self.r;
        let (p0, n0) = self.wall(0);
        let Surf::Plane { o: uo, n: un } = self.underside() else {
            unreachable!()
        };
        let e = unit(cross(n0, un));
        let f = cross(n0, e);
        let touch = add(c.c, mul(c.d1, r));
        let corner = add(touch, mul(f, dot(sub(uo, touch), un) / dot(f, un)));
        let roof = add(c.c, mul(c.d2, r));
        let y = self.local(roof)[1];
        let tangent = self.world([self.tangent(), y, UNDER]);
        let [ax, ay, az] = self.axes();
        let ln = [dot(n0, ax), dot(n0, ay), dot(n0, az)];
        let lp = self.local(p0);
        let xe = lp[0] - (ln[1] * (y - lp[1]) + ln[2] * (UNDER - lp[2])) / ln[0];
        let edge = self.world([xe, y, UNDER]);
        let (e2, th) = ballpath::frame(c.d1, c.d2);
        let a = dot(n, e2).patan2(dot(n, c.d1));
        let far = if (0.0..=th).contains(&a) {
            add(c.c, mul(add(mul(c.d1, a.cos()), mul(e2, a.sin())), r))
        } else {
            c.c
        };
        [c.c, touch, roof, corner, tangent, edge, far]
    }

    /// Where along the path each of the section's points crosses each end plane (pushed out by
    /// `shift`), by Newton's method with a central difference: the integrands along the path
    /// jump or turn sharply there, so the integrals are cut there.
    fn knots(&self, path: &Path, shift: [f64; 2]) -> Vec<f64> {
        let along = self.along();
        let mut out = Vec::new();
        for (k, (o, n)) in self.ends().into_iter().enumerate() {
            for i in 0..7 {
                let g =
                    |t: f64| dot(sub(self.section_points(&path.locate(t), n)[i], o), n) - shift[k];
                let mut t = dot(o, along);
                for _ in 0..60 {
                    let d = 1e-6;
                    let step = g(t) * 2.0 * d / (g(t + d) - g(t - d));
                    t -= step;
                    if step.is_nan() || step.abs() < 1e-15 {
                        break;
                    }
                }
                if g(t).abs() < 1e-9 {
                    out.push(t);
                }
            }
        }
        out
    }

    /// Where the centre crosses each end plane, in their order.
    fn centre_knots(&self, path: &Path) -> [f64; 2] {
        let along = self.along();
        self.ends().map(|(o, n)| {
            let mut t = dot(o, along);
            for _ in 0..40 {
                let c = path.locate(t);
                let step = dot(sub(c.c, o), n) / dot(c.dc, n);
                t -= step;
                if step.abs() < 1e-15 {
                    break;
                }
            }
            t
        })
    }

    /// What the eave fills.
    pub(super) fn filled(&self, path: &Path) -> f64 {
        ballpath::volume_span(
            path,
            &|o, u| self.span(o, u),
            &|c, e2| self.events(c, e2, [0.0; 2]),
            &self.knots(path, [0.0; 2]),
            1e-12,
        )[0]
    }

    /// Whether `p` lies in the fill the ball leaves along the path run on, before the end planes
    /// cut it: past the ball, within the arc between its contacts as seen from the nearest centre,
    /// and short of the roof and the near wall along that ray (`slack` of it past them, for
    /// points on those faces).
    fn in_fill(&self, path: &Path, p: Vec3, slack: f64) -> bool {
        let (_, c) = path.foot(p, dot(p, self.along()));
        let q = sub(p, c.c);
        let d = norm(q);
        if d < self.r {
            return false;
        }
        let u = mul(q, 1.0 / d);
        let (e2, th) = ballpath::frame(c.d1, c.d2);
        let a = dot(u, e2).patan2(dot(u, c.d1));
        if !(0.0..=th).contains(&a) {
            return false;
        }
        let mut hit = self.roof_hit(c.c, u).0;
        let (p0, n0) = self.wall(0);
        let d0 = dot(u, n0);
        if d0 < 0.0 {
            hit = hit.min(-dot(sub(c.c, p0), n0) / d0);
        }
        d <= hit * (1.0 + slack)
    }

    /// The faces the end planes cut from the fill, each in polar coordinates about the centre
    /// that lies on its plane: along each ray in the plane, from where it leaves the balls to
    /// where it meets the roof or the near wall, where the points between lie in the fill.
    fn ends_area(&self, path: &Path) -> f64 {
        let [a, b] = self.ends_each(path);
        a + b
    }

    /// The faces the end planes cut, before the near wall's start and after its end.
    fn ends_each(&self, path: &Path) -> [f64; 2] {
        let r = self.r;
        let along = self.along();
        self.ends()
            .into_iter()
            .zip(self.centre_knots(path))
            .map(|((_, n), t)| {
                // The centre on the plane.
                let c0 = path.locate(t).c;
                let x = unit(sub(self.wall(0).1, mul(n, dot(self.wall(0).1, n))));
                let y = cross(n, x);
                // From the centre along u, where the ray leaves the last ball, the distance from
                // the path rising through r once.
                let lo = |u: Vec3| {
                    let gap = |l: f64| {
                        let p = add(c0, mul(u, l));
                        norm(sub(p, path.foot(p, dot(p, along)).1.c)) - r
                    };
                    crate::swept::brent(gap, 0.5 * r, 3.0 * r, 1e-15).unwrap_or(3.0 * r)
                };
                let hi = |u: Vec3| {
                    let mut h = self.roof_hit(c0, u).0;
                    let (p0, n0) = self.wall(0);
                    let d0 = dot(u, n0);
                    if d0 < 0.0 {
                        h = h.min(-dot(sub(c0, p0), n0) / d0);
                    }
                    h
                };
                let dir = |a: f64| {
                    let (s, c) = a.psin_cos();
                    add(mul(x, c), mul(y, s))
                };
                let span = |a: f64| {
                    let u = dir(a);
                    let (l, h) = (lo(u), hi(u));
                    let held = h > l && self.in_fill(path, add(c0, mul(u, 0.5 * (l + h))), 1e-9);
                    (l, h, held)
                };
                let kind = |a: f64| {
                    let u = dir(a);
                    let (_, h, held) = span(a);
                    let (_, face) = self.roof_hit(c0, u);
                    if !held {
                        0
                    } else if h < self.roof_hit(c0, u).0 {
                        9
                    } else {
                        1 + face
                    }
                };
                let cuts = ballpath::breaks(&kind, -std::f64::consts::PI, std::f64::consts::PI);
                cuts.windows(2)
                    .map(|w| {
                        ballpath::adaptive(
                            &|a| {
                                let (l, h, held) = span(a);
                                if held { (h * h - l * l) / 2.0 } else { 0.0 }
                            },
                            w[0],
                            w[1],
                            1e-13,
                        )
                    })
                    .sum::<f64>()
            })
            .collect::<Vec<f64>>()
            .try_into()
            .expect("two ends")
    }

    /// Whether `p` lies on the house's side of both end planes.
    fn kept(&self, p: Vec3) -> bool {
        self.ends().iter().all(|&(o, n)| dot(sub(p, o), n) <= 0.0)
    }

    /// The area the eave takes from the near wall: between the wall's top edge and the ball's
    /// contact, square to the edge within the wall, between the end planes.
    fn wall_strip(&self, path: &Path) -> f64 {
        let (_, n0) = self.wall(0);
        let Surf::Plane { o: uo, n: un } = self.underside() else {
            unreachable!()
        };
        let e = unit(cross(n0, un));
        let f = cross(n0, e);
        let r = self.r;
        path.over_cut(
            |k, t| {
                let c = path.at(k, t);
                let touch = add(c.c, mul(c.d1, r));
                // The edge lies h along f from the contact.
                let h = dot(sub(uo, touch), un) / dot(f, un);
                let (lo, hi) = self.kept_run(touch, mul(f, h));
                h.abs() * (hi - lo).max(0.0) * dot(e, c.dc).abs()
            },
            &self.knots(path, [0.0; 2]),
            1e-13,
        )
    }

    /// The part of the segment from `p` to `p + v`, by its fraction along, that lies on the
    /// house's side of both end planes.
    fn kept_run(&self, p: Vec3, v: Vec3) -> (f64, f64) {
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for (o, n) in self.ends() {
            let h = dot(sub(p, o), n);
            let d = dot(v, n);
            if d == 0.0 {
                if h > 0.0 {
                    return (0.0, 0.0);
                }
            } else if d > 0.0 {
                hi = hi.min(-h / d);
            } else {
                lo = lo.max(-h / d);
            }
        }
        (lo, hi)
    }

    /// A point of the roof's underside or rim, unrolled: x' on the flat, and past the tangent line
    /// on round the rim by arc length; y' as it is.
    fn rolled(&self, x: f64, y: f64) -> Vec3 {
        if x >= self.tangent() {
            return self.world([x, y, UNDER]);
        }
        let g = (self.tangent() - x) / self.rim;
        let (s, c) = g.psin_cos();
        self.world([
            self.tangent() - self.rim * s,
            y,
            UNDER + self.rim * (1.0 - c),
        ])
    }

    /// The area the eave takes from the roof: unrolled, between the line where the near wall's
    /// plane meets the underside and the ball's contact, at each y' along the contact, kept between
    /// the end planes.
    fn roof_strip(&self, path: &Path) -> f64 {
        self.roof_strip_by(path, &|_| 1.0)
    }

    /// The integral of `weight` over the strip the eave takes from the roof.
    fn roof_strip_by(&self, path: &Path, weight: &dyn Fn(Vec3) -> f64) -> f64 {
        path.over_cut(
            |k, t| self.roof_strip_at(weight, &path.at(k, t)),
            &self.knots(path, [0.0; 2]),
            1e-13,
        )
    }

    /// The integrand of `roof_strip_by` at a centre: the run along x′ from the roof's contact
    /// to the near wall's line, kept between the end planes, by how fast y′ moves.
    fn roof_strip_at(&self, weight: &dyn Fn(Vec3) -> f64, c: &ballpath::Centre) -> f64 {
        let [ax, ay, az] = self.axes();
        let (p0, n0) = self.wall(0);
        // The wall's plane on the underside: x' at y'.
        let ln = [dot(n0, ax), dot(n0, ay), dot(n0, az)];
        let lp = self.local(p0);
        let edge = |y: f64| lp[0] - (ln[1] * (y - lp[1]) + ln[2] * (UNDER - lp[2])) / ln[0];
        let p = self.local(add(c.c, mul(c.d2, self.r)));
        let x = if p[0] < self.tangent() {
            let h = [p[0] - self.tangent(), p[2] - (UNDER + self.rim)];
            self.tangent() - self.rim * (-h[0]).patan2(-h[1])
        } else {
            p[0]
        };
        let y = p[1];
        let xe = edge(y);
        let at = |s: f64| self.rolled(x + s * (xe - x), y);
        let cuts = ballpath::breaks(&|s: f64| u32::from(self.kept(at(s))), 0.0, 1.0);
        let kept: f64 = cuts
            .windows(2)
            .filter(|w| self.kept(at(0.5 * (w[0] + w[1]))))
            .map(|w| ballpath::adaptive(&|s| weight(at(s)), w[0], w[1], 1e-14))
            .sum();
        (xe - x).abs() * kept * dot(c.dc, ay).abs()
    }

    /// The result's volume and area.
    pub(super) fn measures(&self) -> (f64, f64) {
        let path = self.path();
        let (v, a) = self.base_measures();
        let fill = self.filled(&path);
        let round = ballpath::round_area_kept(
            &path,
            self.r,
            &|p| self.kept(p),
            &|c, e2| self.events(c, e2, [0.0; 2]),
            &self.knots(&path, [0.0; 2]),
            1e-13,
        );
        (
            v + fill,
            a - self.wall_strip(&path) - self.roof_strip(&path) + round + self.ends_area(&path),
        )
    }

    /// The house's corners, at the floor (z = 0) and under the roof, in order.
    fn house_corners(&self) -> ([Vec3; 4], [Vec3; 4]) {
        let under = self.underside();
        let Surf::Plane { o: uo, n: un } = under else {
            unreachable!()
        };
        let meet = |i: usize, o: Vec3, n: Vec3| {
            let (lo, ld) = self.corner_line(i);
            let l = dot(sub(o, lo), n) / dot(ld, n);
            add(lo, mul(ld, l))
        };
        (
            [0, 1, 2, 3].map(|i| meet(i, [0.0; 3], [0.0, 0.0, 1.0])),
            [0, 1, 2, 3].map(|i| meet(i, uo, un)),
        )
    }

    /// The volume and area of roof and house joined.
    pub(super) fn base_measures(&self) -> (f64, f64) {
        let rim = self.rim;
        let spandrel = rim * rim * (1.0 - std::f64::consts::FRAC_PI_4);
        let section = 2.0 * HALF * (TOP - UNDER) - 2.0 * spandrel;
        // The section's outline: the underside's flat, the two sides above the rims, the top and
        // the two rims' quarter arcs.
        let perimeter = (2.0 * HALF - 2.0 * rim)
            + 2.0 * (TOP - UNDER - rim)
            + 2.0 * HALF
            + std::f64::consts::PI * rim;
        let roof_v = section * 2.0 * LONG;
        let roof_a = perimeter * 2.0 * LONG + 2.0 * section;
        let (bottom, top) = self.house_corners();
        // The house: a hexahedron of planar faces, by the divergence theorem.
        let quad = |p: [Vec3; 4]| {
            let n = add(
                cross(sub(p[1], p[0]), sub(p[2], p[0])),
                cross(sub(p[2], p[0]), sub(p[3], p[0])),
            );
            mul(n, 0.5)
        };
        let faces: Vec<[Vec3; 4]> = {
            let mut f = vec![
                [bottom[3], bottom[2], bottom[1], bottom[0]],
                [top[0], top[1], top[2], top[3]],
            ];
            for i in 0..4 {
                let j = (i + 1) % 4;
                f.push([bottom[i], bottom[j], top[j], top[i]]);
            }
            f
        };
        let oriented: Vec<Vec3> = faces.iter().map(|&f| quad(f)).collect();
        let centre = mul(
            top.iter()
                .chain(bottom.iter())
                .fold([0.0; 3], |a, &b| add(a, b)),
            1.0 / 8.0,
        );
        let mut vol = 0.0;
        let mut walls = 0.0;
        for (k, (f, n)) in faces.iter().zip(&oriented).enumerate() {
            // Outward: away from the house's centre.
            let s = if dot(sub(f[0], centre), *n) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            vol += s * dot(f[0], *n) / 3.0;
            if k >= 2 {
                walls += norm(*n);
            }
        }
        let floor = norm(oriented[0]);
        let ceiling = norm(oriented[1]);
        (roof_v + vol.abs(), roof_a - ceiling + walls + floor)
    }

    /// The roof slab.
    fn roof_solid(&self) -> Shape {
        let rim = self.rim;
        let outline = crate::profile::rounded(
            &[[-HALF, UNDER], [HALF, UNDER], [HALF, TOP], [-HALF, TOP]],
            &[rim, rim, 0.0, 0.0],
        );
        let [ax, ay, az] = self.axes();
        // The profile drawn in x' and z', run along −y' from y' = 8.
        let roof = Primitive::Extrude {
            frame: Frame {
                origin: add(add(self.pivot(), mul(az, -UNDER)), mul(ay, LONG)),
                x: ax,
                y: az,
                z: mul(ay, -1.0),
            },
            profile: Profile {
                loops: vec![outline],
            },
            height: 2.0 * LONG,
        };
        roof.into()
    }

    /// The roof and the house as one solid.
    pub(super) fn base(&self) -> Shape {
        let big = 60.0;
        let mut house: Shape = axis_box([-30.0, -30.0, 0.0], [30.0, 30.0, 4.5]).into();
        for i in 0..4 {
            let (o, n) = self.wall(i);
            let z = mul(n, -1.0);
            let x = unit(cross(z, [0.0, 0.0, 1.0]));
            let y = cross(z, x);
            let half_space = Primitive::Box {
                frame: Frame {
                    origin: sub(o, add(mul(x, big / 2.0), mul(y, big / 2.0))),
                    x,
                    y,
                    z,
                },
                size: [big, big, big],
            };
            house = Shape::bool(Op::Intersection, house, half_space);
        }
        Shape::bool(Op::Union, self.roof_solid(), house)
    }

    /// A point on the near eave, `f` of the way along the wall's top edge.
    pub(super) fn eave_point(&self, f: f64) -> Vec3 {
        let (_, top) = self.house_corners();
        add(mul(top[0], 1.0 - f), mul(top[1], f))
    }

    /// The suite's membership: the base, the fill the ball leaves along the path run on, and
    /// past each end plane, outside the roof, nothing filled.
    pub(super) fn truth(&self, path: &Path) -> crate::swept::Truth {
        let big = 60.0;
        let cut = self
            .ends()
            .into_iter()
            .map(|(o, n)| {
                let x = unit(cross(n, [0.0, 0.0, 1.0]));
                let y = cross(n, x);
                let beyond: Shape = Primitive::Box {
                    frame: Frame {
                        origin: sub(o, add(mul(x, big / 2.0), mul(y, big / 2.0))),
                        x,
                        y,
                        z: n,
                    },
                    size: [big, big, big],
                }
                .into();
                let near = axis_box([-8.0, -9.0, 0.5], [-1.0, 9.0, 5.0]);
                Shape::bool(
                    Op::Difference,
                    Shape::bool(Op::Intersection, beyond, near),
                    self.roof_solid(),
                )
            })
            .collect();
        crate::swept::Truth {
            base: self.base(),
            sweeps: vec![crate::swept::Sweep {
                spine: path.spine(128, false),
                section: crate::swept::Section::Round {
                    radius: self.r,
                    reach: self.r * 2.5,
                },
                fill: true,
            }],
            cut,
            join: vec![],
        }
    }
}

/// Each house's result: volume and area, the engine's figures, checked in the tests by slices,
/// the divergence theorem, the rate the fill grows, a second parameter for the strips and the
/// round's own tangents.
const EAVE_FIGURES: [[f64; 2]; 4] = [
    [683.9985425932198, 615.4897700896294],
    [682.7891619697821, 615.5472499146073],
    [685.4047689810909, 615.9446478465101],
    [680.8569011607412, 613.7066795094071],
];

/// The houses drawn: corners at z = 3 (clockwise from above), the eaves' and rim's radii, the
/// roof's tilt and each wall's lean, in degrees. The first wall comes within the eave's reach of
/// the rim's tangent line, x = −5.5, partway along: 1.1 from it at its start and 0.3 at its end.
pub(super) fn houses() -> Vec<Eaves> {
    let skew = |a: [f64; 2], b: [f64; 2], wide: f64| {
        let e = unit([b[0] - a[0], b[1] - a[1], 0.0]);
        let n = [e[1], -e[0]];
        [
            a,
            b,
            [b[0] + wide * n[0], b[1] + wide * n[1]],
            [a[0] + wide * n[0], a[1] + wide * n[1]],
        ]
    };
    let deg = |d: f64| d.to_radians();
    vec![
        // Askew: the contact crosses onto the rim partway along the first wall.
        Eaves {
            r: 0.8,
            rim: 0.5,
            tilt: 0.0,
            corners: skew([-4.4, -3.0], [-5.2, 3.0], 6.0),
            lean: [0.0; 4],
        },
        // Parallel to the rim, 0.3 from its tangent line: the contact on the round all along.
        Eaves {
            r: 0.8,
            rim: 0.5,
            tilt: 0.0,
            corners: skew([-5.2, -3.0], [-5.2, 3.0], 6.0),
            lean: [0.0; 4],
        },
        // Under a roof tilted 5.5°, the walls leaning 4° back and forward.
        Eaves {
            r: 0.8,
            rim: 0.5,
            tilt: deg(5.5),
            corners: skew([-4.4, -3.0], [-5.2, 3.0], 6.0),
            lean: [deg(4.0), deg(-4.0), deg(4.0), deg(-4.0)],
        },
        // Parallel, under the tilted roof, the near wall leaning back.
        Eaves {
            r: 0.8,
            rim: 0.5,
            tilt: deg(5.5),
            corners: skew([-5.2, -3.0], [-5.2, 3.0], 6.0),
            lean: [deg(-4.0), 0.0, 0.0, 0.0],
        },
    ]
}

/// `fillets/eave-askew-over-a-rounded-rim`: a house under a roof slab whose lower long edges are
/// rounded, the near wall's top edge named and rounded. The wall stands askew to the rim, so the
/// round's contact on the roof rolls over the tangent edge onto the rim's round partway along; or
/// parallel to the rim, with the contact on the round all along; the roof may be tilted and the
/// walls lean. The round runs on past the wall's ends and is cut by the next walls' planes
/// continued, as the corner table has it for one named edge. Volume and area exact.
pub(super) fn eave_askew_over_a_rounded_rim(r: &mut Rng) -> Drawn {
    let k = (r.next_u64() % EAVE_FIGURES.len() as u64) as usize;
    let h = &houses()[k];
    let path = h.path();
    let base = h.base();
    let exact = Exact {
        result_volume: Some(EAVE_FIGURES[k][0]),
        result_area: Some(EAVE_FIGURES[k][1]),
        chain: Some(vec![Step::Act(rolling::blend(
            Act::Fillet,
            vec![h.eave_point(r.range(0.25, 0.75))],
            h.r,
            vec![],
        ))]),
        truth: Some(h.truth(&path)),
        variant: Some("fillets/eave-askew-over-a-rounded-rim"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

/// The near eave chamfered instead of rounded: the cut through the two lines `d` back from the
/// edge, one down the wall and one out along the roof's underside, each square to the edge. A
/// concave edge's chamfer adds the triangular prism between the wall, the underside and the cut,
/// run on past the wall's ends and cut by the next walls' planes, as `chamfer` ends at one named
/// edge. Every face is a plane, so the prism is a triangle along the edge between two end planes:
/// its three lateral edges parallel, its volume the triangle's area times their mean length.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bevel {
    /// The edge's two ends (on the end planes) and its unit direction.
    pub e: [Vec3; 2],
    pub u: Vec3,
    /// The unit directions down the wall and out along the underside, square to the edge.
    pub down: Vec3,
    pub out: Vec3,
    pub d: f64,
}

impl Eaves {
    /// The near eave's chamfer of `d`.
    pub(super) fn bevel(&self, d: f64) -> Bevel {
        let (_, top) = self.house_corners();
        let u = self.along();
        let (_, n0) = self.wall(0);
        let az = self.axes()[2];
        let mut down = unit(cross(u, n0));
        if dot(down, az) > 0.0 {
            down = mul(down, -1.0);
        }
        let mut out = unit(cross(u, az));
        if dot(out, n0) < 0.0 {
            out = mul(out, -1.0);
        }
        Bevel {
            e: [top[0], top[1]],
            u,
            down,
            out,
            d,
        }
    }
}

impl Bevel {
    /// The lateral line `d` along `dir` from the edge, cut by the two end planes: its ends.
    fn line(&self, h: &Eaves, dir: Vec3) -> [Vec3; 2] {
        let p = add(self.e[0], mul(dir, self.d));
        let ends = h.ends();
        ends.map(|(o, n)| add(p, mul(self.u, dot(sub(o, p), n) / dot(self.u, n))))
    }

    /// The edge's line and the lines down the wall and out along the underside, each cut by the
    /// end planes.
    pub(super) fn lines(&self, h: &Eaves) -> [[Vec3; 2]; 3] {
        [self.e, self.line(h, self.down), self.line(h, self.out)]
    }

    /// The underside's strip the prism lies against, split at the rim's tangent line: the part on
    /// the flat, which the prism covers, and the part past it, which the prism's top leaves bare
    /// under the rim's round or out past the roof. In the roof's own `x', y'`, by clipping the
    /// strip's quadrilateral at `x' = tangent`.
    pub(super) fn top_split(&self, h: &Eaves) -> (f64, f64) {
        let [e, _, o] = self.lines(h);
        let quad: Vec<[f64; 2]> = [e[0], e[1], o[1], o[0]]
            .iter()
            .map(|&p| {
                let l = h.local(p);
                [l[0], l[1]]
            })
            .collect();
        let t = h.tangent();
        let clip = |keep: &dyn Fn([f64; 2]) -> bool| {
            let mut poly = Vec::new();
            for i in 0..quad.len() {
                let (a, b) = (quad[i], quad[(i + 1) % quad.len()]);
                if keep(a) {
                    poly.push(a);
                }
                if keep(a) != keep(b) {
                    let f = (t - a[0]) / (b[0] - a[0]);
                    poly.push([t, a[1] + f * (b[1] - a[1])]);
                }
            }
            let mut twice = 0.0;
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                twice += a[0] * b[1] - a[1] * b[0];
            }
            0.5 * twice.abs()
        };
        (clip(&|p| p[0] >= t), clip(&|p| p[0] < t))
    }

    /// The prism's volume, and the change in area it makes: the wall's strip and the flat's part
    /// of the underside's strip covered, the bare part of its top, the cut's face and the two end
    /// triangles added.
    pub(super) fn measures(&self, h: &Eaves) -> (f64, f64) {
        let [e, w, o] = self.lines(h);
        let len = |l: [Vec3; 2]| norm(sub(l[1], l[0]));
        let (le, lw, lo) = (len(e), len(w), len(o));
        let section = 0.5 * self.d * self.d * norm(cross(self.down, self.out));
        let volume = section * (le + lw + lo) / 3.0;
        let width = norm(sub(mul(self.down, self.d), mul(self.out, self.d)));
        let (covered, bare) = self.top_split(h);
        let tri = |k: usize| 0.5 * norm(cross(sub(w[k], e[k]), sub(o[k], e[k])));
        let area =
            -self.d * (le + lw) / 2.0 - covered + bare + width * (lw + lo) / 2.0 + tri(0) + tri(1);
        (volume, area)
    }

    /// The prism as a shape: past the wall, under the underside, on the edge's side of the cut and
    /// on the house's side of both end planes.
    pub(super) fn prism(&self, h: &Eaves) -> Shape {
        let [e, w, o] = self.lines(h);
        let (p0, n0) = h.wall(0);
        let az = h.axes()[2];
        let mut m = unit(cross(self.u, sub(o[0], w[0])));
        if dot(m, sub(e[0], w[0])) < 0.0 {
            m = mul(m, -1.0);
        }
        let side = |p: Vec3, n: Vec3| -> Shape {
            let y = unit(cross(n, self.u));
            let y = if norm(y) > 0.5 {
                y
            } else {
                unit(cross(n, [0.0, 0.0, 1.0]))
            };
            halfspace(p, n, y).into()
        };
        let [(o3, n3), (o1, n1)] = h.ends();
        [
            side(h.pivot(), mul(az, -1.0)),
            side(w[0], m),
            side(o3, mul(n3, -1.0)),
            side(o1, mul(n1, -1.0)),
        ]
        .into_iter()
        .fold(side(p0, n0), |a, b| Shape::bool(Op::Intersection, a, b))
    }
}

/// The houses the chamfer is drawn on: the rounded eave's four, where the cut's line out along
/// the underside runs off the flat onto the rim's round (or, parallel, lies on it all along), and
/// two where the wall stands clear of the tangent line by more than the distance, so that the
/// cut stays on its faces: upright and parallel, and under the tilted roof with the walls leaning.
pub(super) fn bevel_houses() -> Vec<(Eaves, bool)> {
    let mut out: Vec<(Eaves, bool)> = houses().into_iter().map(|h| (h, true)).collect();
    let deg = |d: f64| d.to_radians();
    let rect = |x: f64| [[x, -3.0], [x, 3.0], [x + 6.0, 3.0], [x + 6.0, -3.0]];
    out.push((
        Eaves {
            r: 0.8,
            rim: 0.5,
            tilt: 0.0,
            corners: rect(-4.4),
            lean: [0.0; 4],
        },
        false,
    ));
    out.push((
        Eaves {
            r: 0.8,
            rim: 0.5,
            tilt: deg(5.5),
            corners: rect(-4.4),
            lean: [deg(4.0), deg(-4.0), deg(4.0), deg(-4.0)],
        },
        false,
    ));
    out
}

/// `chamfers/eave-askew-over-a-rounded-rim`: the near eave of each house under the roof whose
/// lower long edges are rounded, chamfered 0.8 instead of rounded. Where the cut's line out along
/// the underside runs off the flat onto the rim's round, api.md lets a kernel refuse the cut or
/// cut as if the faces ran on: a refusal passes, and a build must be the base with the prism cut
/// as if the underside ran on flat. Where the wall stands clear, the cut stays on its faces and
/// must be built. Run on past the wall's ends and cut by the next walls' planes. Volume and area
/// exact.
pub(super) fn eave_askew_chamfered(r: &mut Rng) -> Drawn {
    let all = bevel_houses();
    let (h, runs_off) = &all[(r.next_u64() % all.len() as u64) as usize];
    let bevel = h.bevel(0.8);
    let (v0, a0) = h.base_measures();
    let (dv, da) = bevel.measures(h);
    let base = h.base();
    let want = Shape::bool(Op::Union, base.clone(), bevel.prism(h));
    let exact = Exact {
        result_volume: Some(v0 + dv),
        result_area: Some(a0 + da),
        chain: Some(vec![Step::Act(rolling::blend(
            Act::Chamfer,
            vec![h.eave_point(r.range(0.25, 0.75))],
            bevel.d,
            vec![],
        ))]),
        variant: Some("chamfers/eave-askew-over-a-rounded-rim"),
        at_limit: runs_off.then_some(AtLimit::Formed),
        ..Default::default()
    };
    (base, want, exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

    /// Where the arc of the ball between its contacts is cut, the end planes' crossings among
    /// them.
    fn arc_cuts(
        h: &Eaves,
        c: &ballpath::Centre,
        e2: Vec3,
        th: f64,
        keep: &dyn Fn(f64) -> bool,
    ) -> Vec<f64> {
        let mut cuts = ballpath::breaks(&|a| u32::from(keep(a)), 0.0, th);
        for e in h.events(c, e2, [0.0; 2]) {
            let e = e.rem_euclid(std::f64::consts::TAU);
            if e > 0.0 && e < th {
                cuts.push(e);
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts
    }

    /// The flux of a field out of the fill, given its normal part `field(p, n)` at a point `p`
    /// of the boundary whose outward normal is `n`.
    pub(super) fn flux_of(h: &Eaves, path: &Path, field: &dyn Fn(Vec3, Vec3) -> f64) -> f64 {
        let (_, n0) = h.wall(0);
        let wall_n = mul(n0, -1.0);
        let wall = wall_strip_by(h, path, &|p| field(p, wall_n));
        let [_, _, az] = h.axes();
        let rim_axis = |p: Vec3| {
            let l = h.local(p);
            h.world([h.tangent(), l[1], UNDER + h.rim])
        };
        let roof = h.roof_strip_by(path, &|p| {
            if h.local(p)[0] >= h.tangent() {
                field(p, az)
            } else {
                field(p, unit(sub(rim_axis(p), p)))
            }
        });
        let ends: f64 = h
            .ends()
            .iter()
            .zip(h.ends_each(path))
            .map(|(&(o, n), a)| field(o, n) * a)
            .sum();
        let r = h.r;
        let round = path.over_cut(
            |k, t| {
                let c = path.at(k, t);
                let (e2, th) = ballpath::frame(c.d1, c.d2);
                let speed = norm(c.dc);
                let dir = |a: f64| add(mul(c.d1, a.cos()), mul(e2, a.sin()));
                let keep = |a: f64| h.kept(add(c.c, mul(dir(a), r)));
                let cuts = arc_cuts(h, &c, e2, th, &|a| keep(a));
                cuts.windows(2)
                    .filter(|w| keep(0.5 * (w[0] + w[1])))
                    .map(|w| {
                        ballpath::adaptive(
                            &|a| {
                                let u = dir(a);
                                field(add(c.c, mul(u, r)), mul(u, -1.0))
                                    * r
                                    * (speed - r * dot(u, c.ddc) / speed)
                            },
                            w[0],
                            w[1],
                            1e-14,
                        )
                    })
                    .sum::<f64>()
            },
            &h.knots(path, [0.0; 2]),
            1e-13,
        );
        wall + roof + ends + round
    }

    /// The wall's strip with a weight, as `wall_strip`, by the same segments.
    fn wall_strip_by(h: &Eaves, path: &Path, weight: &dyn Fn(Vec3) -> f64) -> f64 {
        let (_, n0) = h.wall(0);
        let Surf::Plane { o: uo, n: un } = h.underside() else {
            unreachable!()
        };
        let e = unit(cross(n0, un));
        let f = cross(n0, e);
        let r = h.r;
        path.over_cut(
            |k, t| {
                let c = path.at(k, t);
                let touch = add(c.c, mul(c.d1, r));
                let hh = dot(sub(uo, touch), un) / dot(f, un);
                let (lo, hi) = h.kept_run(touch, mul(f, hh));
                if hi <= lo {
                    return 0.0;
                }
                let at = |s: f64| add(touch, mul(f, hh * s));
                hh.abs()
                    * ballpath::adaptive(&|s| weight(at(s)), lo, hi, 1e-14)
                    * dot(e, c.dc).abs()
            },
            &h.knots(path, [0.0; 2]),
            1e-13,
        )
    }

    /// The fill's volume by Cavalieri: the area of its slice by each plane square to the near
    /// wall's run, in polar coordinates about the centre on that plane.
    fn fill_by_slices(h: &Eaves, path: &Path) -> f64 {
        let r = h.r;
        let along = h.along();
        let n0 = h.wall(0).1;
        let x = unit(sub(n0, mul(along, dot(n0, along))));
        let y = cross(along, x);
        let slice = |s: f64| {
            let mut t = s;
            for _ in 0..40 {
                let c = path.locate(t);
                let step = (dot(c.c, along) - s) / dot(c.dc, along);
                t -= step;
                if step.abs() < 1e-15 {
                    break;
                }
            }
            let c0 = path.locate(t).c;
            let dir = |a: f64| {
                let (sn, cs) = a.psin_cos();
                add(mul(x, cs), mul(y, sn))
            };
            let span = |a: f64| {
                let u = dir(a);
                let (lo, hi, kind, _, _) = h.span(c0, u);
                if kind >= 98 {
                    return (0.0, 0.0, 0);
                }
                let gap = |l: f64| {
                    let p = add(c0, mul(u, l));
                    norm(sub(p, path.foot(p, dot(p, along)).1.c)) - r
                };
                let out = crate::swept::brent(gap, 0.5 * r, 3.0 * r, 1e-15).unwrap_or(0.0);
                let lo = lo.max(out);
                let held = hi > lo && h.in_fill(path, add(c0, mul(u, 0.5 * (lo + hi))), 1e-9);
                (lo, hi, if held { 1 + kind } else { 0 })
            };
            let cuts =
                ballpath::breaks(&|a| span(a).2, -std::f64::consts::PI, std::f64::consts::PI);
            cuts.windows(2)
                .map(|w| {
                    ballpath::adaptive(
                        &|a| {
                            let (lo, hi, k) = span(a);
                            if k > 0 {
                                (hi * hi - lo * lo) / 2.0
                            } else {
                                0.0
                            }
                        },
                        w[0],
                        w[1],
                        1e-13,
                    )
                })
                .sum::<f64>()
        };
        let mut at: Vec<f64> = h.ends().iter().map(|(o, _)| dot(*o, along)).collect();
        at.push(dot(h.p3(0), along) - 1.5);
        at.push(dot(h.p3(1), along) + 1.5);
        at.sort_by(f64::total_cmp);
        at.windows(2)
            .map(|w| ballpath::adaptive(&slice, w[0], w[1], 1e-11))
            .sum()
    }

    /// The roof's strip by y′ rather than along the path: at each y′ the contact found by halving
    /// the path, the run from it to the near wall's line kept between the end planes.
    fn roof_by_y(h: &Eaves, path: &Path) -> f64 {
        let [_, ay, _] = h.axes();
        let width = |y: f64| {
            let (mut lo, mut hi) = (path.pieces[0].t0, path.pieces[path.pieces.len() - 1].t1);
            for _ in 0..100 {
                let m = 0.5 * (lo + hi);
                let c = path.locate(m);
                if h.local(add(c.c, mul(c.d2, h.r)))[1] < y {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            let c = path.locate(lo);
            h.roof_strip_at(&|_| 1.0, &c) / dot(c.dc, ay)
        };
        let mut ys: Vec<f64> = h
            .knots(path, [0.0; 2])
            .into_iter()
            .map(|t| {
                let c = path.locate(t);
                h.local(add(c.c, mul(c.d2, h.r)))[1]
            })
            .collect();
        ys.extend([-5.0, 5.0]);
        ys.sort_by(f64::total_cmp);
        let mut sum = 0.0;
        for w in ys.windows(2) {
            let n = ((w[1] - w[0]) / 0.05).ceil().max(1.0);
            for i in 0..n as usize {
                let a = w[0] + (w[1] - w[0]) * i as f64 / n;
                let b = w[0] + (w[1] - w[0]) * (i + 1) as f64 / n;
                sum += ballpath::adaptive(&width, a, b, 1e-12);
            }
        }
        sum
    }

    #[test]
    fn the_eave_fills_agree_by_slices_and_flux() {
        for k in [0, 2, 3] {
            let h = &houses()[k];
            let path = h.path();
            let fill = h.filled(&path);
            // By slices, where the end planes are square to the near wall's run.
            if k == 0 {
                let sliced = fill_by_slices(h, &path);
                assert!(
                    (fill - sliced).abs() < 1e-10,
                    "{k}: {fill} against {sliced}"
                );
            }
            // The divergence theorem about the top of the near wall's first corner. Where the
            // contact crosses the tangent line the faces' measures close only to some 4e-7, as
            // ∮ n dA shows, a part in 10⁹ of the result's area; this bounds the fill to match.
            let q = h.house_corners().1[0];
            let flux = flux_of(h, &path, &|p, n| dot(sub(p, q), n)) / 3.0;
            assert!((fill - flux).abs() < 3e-7, "{k}: {fill} against {flux}");
        }
    }

    #[test]
    fn the_eave_ends_are_the_rate_the_fill_grows() {
        for k in [0, 2] {
            let h = &houses()[k];
            let path = h.path();
            // Each end by the rate the volume grows as its plane is pushed out, Richardson's
            // extrapolation of central differences.
            for (e, area) in h.ends_each(&path).into_iter().enumerate() {
                let at = |d: f64| {
                    let mut shift = [0.0; 2];
                    shift[e] = d;
                    ballpath::volume_span(
                        &path,
                        &|o, u| h.span_shifted(o, u, shift),
                        &|c, e2| h.events(c, e2, shift),
                        &h.knots(&path, shift),
                        1e-12,
                    )[0]
                };
                let diff = |d: f64| (at(d) - at(-d)) / (2.0 * d);
                let rate = (4.0 * diff(1e-3) - diff(2e-3)) / 3.0;
                assert!((area - rate).abs() < 5e-9, "{k}: {area} against {rate}");
            }
        }
    }

    #[test]
    fn the_eave_strips_agree_by_another_parameter() {
        for k in [0, 2, 3] {
            let h = &houses()[k];
            let path = h.path();
            let (along, by_y) = (h.roof_strip(&path), roof_by_y(h, &path));
            assert!((along - by_y).abs() < 1e-9, "{k}: {along} against {by_y}");
        }
        // The square wall under the flat roof: the strip is the height from the centre's path
        // to the roof, over the wall's run, worked in the plane.
        let h = &houses()[0];
        let path = h.path();
        let (p, q) = (h.p3(0), h.p3(1));
        let run = norm(sub(q, p));
        let n0 = h.wall(0).1;
        let height = |s: f64| {
            let x = p[0] + (q[0] - p[0]) * s / run + h.r * n0[0];
            let dx = x + 5.5;
            if dx >= 0.0 {
                h.r
            } else {
                3.0 - (3.5 - (1.69 - dx * dx).sqrt())
            }
        };
        let bend = (p[0] + h.r * n0[0] + 5.5) * run / (p[0] - q[0]);
        let want = ballpath::adaptive(&height, 0.0, bend, 1e-14)
            + ballpath::adaptive(&height, bend, run, 1e-14);
        let got = h.wall_strip(&path);
        assert!((got - want).abs() < 1e-11, "{got} against {want}");
    }

    #[test]
    fn the_eave_round_agrees_with_its_own_tangents() {
        let h = &houses()[0];
        let path = h.path();
        // The round by the area element |X_t × X_a| of its point X(t, a) = c + r·u(a), both
        // tangents by central differences, over the kept pieces of each arc, those that meet at
        // an end plane's crossing joined: against the canal surface's element.
        let r = h.r;
        let x = |t: f64, a: f64| {
            let c = path.locate(t);
            let (e2, _) = ballpath::frame(c.d1, c.d2);
            add(c.c, mul(add(mul(c.d1, a.cos()), mul(e2, a.sin())), r))
        };
        let d = 1e-5;
        let quadrature = path.over_cut(
            |_, t| {
                let c = path.locate(t);
                let (e2, th) = ballpath::frame(c.d1, c.d2);
                let at = |a: f64| add(c.c, mul(add(mul(c.d1, a.cos()), mul(e2, a.sin())), r));
                let cuts = arc_cuts(h, &c, e2, th, &|a| h.kept(at(a)));
                let mut held: Vec<[f64; 2]> = Vec::new();
                for w in cuts.windows(2) {
                    if h.kept(at(0.5 * (w[0] + w[1]))) {
                        match held.last_mut() {
                            Some(l) if l[1] == w[0] => l[1] = w[1],
                            _ => held.push([w[0], w[1]]),
                        }
                    }
                }
                held.iter()
                    .map(|w| {
                        ballpath::adaptive(
                            &|a| {
                                let xt = mul(sub(x(t + d, a), x(t - d, a)), 0.5 / d);
                                let xa = mul(sub(x(t, a + d), x(t, a - d)), 0.5 / d);
                                norm(cross(xt, xa))
                            },
                            w[0],
                            w[1],
                            1e-10,
                        )
                    })
                    .sum::<f64>()
            },
            &h.knots(&path, [0.0; 2]),
            1e-9,
        );
        let round = ballpath::round_area_kept(
            &path,
            r,
            &|q| h.kept(q),
            &|c, e2| h.events(c, e2, [0.0; 2]),
            &h.knots(&path, [0.0; 2]),
            1e-13,
        );
        assert!(
            (round - quadrature).abs() < 1e-8 * round,
            "{round} against {quadrature}"
        );
    }

    /// The control: the wall parallel to the rim, the ball on the rim all along, so the fill is
    /// one section, 6 long, worked in the plane: the quadrilateral from the centre (−6, 2.3)
    /// round the wall's contact, the wall's top and the tangent line to the rim's contact, less
    /// the rim's segment and the ball's sector.
    #[test]
    fn the_parallel_eave_is_its_section_times_its_length() {
        let h = &houses()[1];
        let path = h.path();
        let k = [-5.5 - 0.5 * 0.5 / 1.3, 3.5 - 0.5 * 1.2 / 1.3];
        let pts = [[-6.0, 2.3], [-5.2, 2.3], [-5.2, 3.0], [-5.5, 3.0], k];
        let poly: f64 = (0..5)
            .map(|i| {
                let (p, q) = (pts[i], pts[(i + 1) % 5]);
                p[0] * q[1] - q[0] * p[1]
            })
            .sum::<f64>()
            .abs()
            / 2.0;
        let phi = (0.5f64 / 1.3).asin();
        let segment = 0.25 * (phi - phi.sin()) / 2.0;
        let th = (k[1] - 2.3).atan2(k[0] + 6.0);
        let section = poly - segment - 0.64 * th / 2.0;
        let fill = h.filled(&path);
        assert!(
            (fill - 6.0 * section).abs() < 1e-11,
            "{fill} against {}",
            6.0 * section
        );
        // Area: the wall's 0.7 by 6, the underside's 0.3 and the rim's arc 0.5·φ by 6, the round's
        // arc 0.8·θ by 6, and two ends each the section.
        let (_, a0) = h.base_measures();
        let (_, a) = h.measures();
        let want = a0 - 4.2 - (0.3 + 0.5 * phi) * 6.0 + 0.8 * th * 6.0 + 2.0 * section;
        assert!((a - want).abs() < 1e-10, "{a} against {want}");
    }

    #[test]
    fn the_eave_figures_are_the_rounds_own() {
        for (k, h) in houses().iter().enumerate() {
            let (v, a) = h.measures();
            let [fv, fa] = EAVE_FIGURES[k];
            assert!((v - fv).abs() < 1e-9 * v, "{k}: {v} against {fv}");
            assert!((a - fa).abs() < 1e-9 * a, "{k}: {a} against {fa}");
        }
    }

    /// The area of the result's face in the plane window `o + u·e1 + v·e2`, u in [0, w], v in
    /// [0, h], whose outward normal is `n`: where the suite's membership holds a hair inside and
    /// not a hair outside, by rows, each sampled and bisected where that changes.
    fn face_window(
        t: &crate::swept::Truth,
        o: Vec3,
        e1: Vec3,
        e2: Vec3,
        [w, h]: [f64; 2],
        n: Vec3,
    ) -> f64 {
        let (rows, cols) = (400, 400);
        let on = |u: f64, v: f64| {
            let p = add(add(o, mul(e1, u)), mul(e2, v));
            t.contains(sub(p, mul(n, 1e-9))) && !t.contains(add(p, mul(n, 1e-9)))
        };
        let mut area = 0.0;
        for j in 0..rows {
            let v = (j as f64 + 0.5) / rows as f64 * h;
            let mut last = on(0.0, v);
            let mut from = if last { Some(0.0) } else { None };
            for i in 1..=cols {
                let (mut lo, mut hi) =
                    ((i - 1) as f64 / cols as f64 * w, i as f64 / cols as f64 * w);
                let now = on(hi, v);
                if now != last {
                    for _ in 0..50 {
                        let mid = 0.5 * (lo + hi);
                        if on(mid, v) == last {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let cut = 0.5 * (lo + hi);
                    if now {
                        from = Some(cut);
                    } else if let Some(f) = from.take() {
                        area += (cut - f) * h / rows as f64;
                    }
                    last = now;
                }
            }
            if let Some(f) = from {
                area += (w - f) * h / rows as f64;
            }
        }
        area
    }

    /// The flat faces of the parallel house measured one by one on the suite's own membership,
    /// against their closed forms, and the result's area put together from them and the curved
    /// faces in closed form: the far rim whole, the near rim less the arc 0.5·φ the fill covers,
    /// and the round's arc 0.8·θ, each 6 long.
    #[test]
    fn the_parallel_area_is_the_sum_of_its_faces_measured_one_by_one() {
        let h = &houses()[1];
        let path = h.path();
        let t = h.truth(&path);
        let [ax, ay, az] = h.axes();
        let neg = |v: Vec3| mul(v, -1.0);
        let k: [f64; 2] = [-5.5 - 0.5 * 0.5 / 1.3, 3.5 - 0.5 * 1.2 / 1.3];
        let phi = (0.5f64 / 1.3).asin();
        let th = (k[1] - 2.3).atan2(k[0] + 6.0);
        let section = h.filled(&path) / 6.0;
        let rim_section = 2.0 * HALF * (TOP - UNDER) - 2.0 * 0.25 * (1.0 - FRAC_PI_4);
        let mut faces: Vec<(Vec3, Vec3, Vec3, [f64; 2], Vec3, f64)> = vec![
            // The floor, 6 by 6.
            (
                [-9.0, -8.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [14.0, 16.0],
                [0.0, 0.0, -1.0],
                36.0,
            ),
            // The underside's flat, 11 by 16, less the ceiling and the 0.3 by 6 the fill covers.
            (
                h.world([-HALF, -LONG, UNDER]),
                ax,
                ay,
                [12.0, 16.0],
                neg(az),
                176.0 - 36.0 - 1.8,
            ),
            (
                h.world([-HALF, -LONG, TOP]),
                ax,
                ay,
                [12.0, 16.0],
                az,
                192.0,
            ),
            // The sides above the rims, 2.5 by 16.
            (
                h.world([-HALF, -LONG, UNDER]),
                ay,
                az,
                [16.0, 3.0],
                neg(ax),
                40.0,
            ),
            (h.world([HALF, -LONG, UNDER]), ay, az, [16.0, 3.0], ax, 40.0),
            (
                h.world([-HALF, -LONG, UNDER]),
                ax,
                az,
                [12.0, 3.0],
                neg(ay),
                rim_section,
            ),
            (
                h.world([-HALF, LONG, UNDER]),
                ax,
                az,
                [12.0, 3.0],
                ay,
                rim_section,
            ),
        ];
        // The walls, 6 by 3 up to the underside: the near one less its 0.7 by 6 strip, the two
        // beside it with the fill's ends.
        for (i, want) in [18.0 - 4.2, 18.0 + section, 18.0, 18.0 + section]
            .into_iter()
            .enumerate()
        {
            let (o, n) = h.wall(i);
            let e1 = unit(cross(n, [0.0, 0.0, 1.0]));
            let e2 = [0.0, 0.0, 1.0];
            faces.push((
                sub(sub(o, mul(e1, 9.0)), mul(e2, 3.6)),
                e1,
                e2,
                [18.0, 5.0],
                n,
                want,
            ));
        }
        let mut flat = 0.0;
        for (o, e1, e2, size, n, want) in faces {
            let got = face_window(&t, o, e1, e2, size, n);
            assert!(
                (got - want).abs() < 0.05,
                "{o:?} {e1:?} {e2:?}: {got} against {want}"
            );
            flat += want;
        }
        let rims = 2.0 * FRAC_PI_2 * 0.5 * 16.0 - 0.5 * phi * 6.0;
        let want = flat + rims + 0.8 * th * 6.0;
        let (_, a) = h.measures();
        assert!((a - want).abs() < 1e-10, "{a} against {want}");
    }

    #[test]
    #[ignore = "prints the figures for the table"]
    fn print_eave_figures() {
        for h in houses() {
            let (v, a) = h.measures();
            eprintln!("[{v:?}, {a:?}],");
        }
    }
}

#[cfg(test)]
mod bevel_tests {
    use super::*;

    /// The prism's six corners from its planes, each solved where three meet, not along its lines.
    fn corners(h: &Eaves, b: &Bevel) -> [Vec3; 6] {
        let solve = |p: [(Vec3, Vec3); 3]| {
            // n_i · x = n_i · o_i, by Cramer's rule.
            let [(o0, n0), (o1, n1), (o2, n2)] = p;
            let (c0, c1, c2) = (dot(n0, o0), dot(n1, o1), dot(n2, o2));
            let det = dot(n0, cross(n1, n2));
            mul(
                add(
                    add(mul(cross(n1, n2), c0), mul(cross(n2, n0), c1)),
                    mul(cross(n0, n1), c2),
                ),
                1.0 / det,
            )
        };
        let wall = h.wall(0);
        let under = (h.pivot(), h.axes()[2]);
        // The cut's plane through the lines d down the wall and d out along the underside.
        let pw = add(b.e[0], mul(b.down, b.d));
        let po = add(b.e[0], mul(b.out, b.d));
        let cut = (pw, cross(b.u, sub(po, pw)));
        let [s, t] = h.ends();
        [s, t]
            .iter()
            .flat_map(|&end| {
                [
                    solve([wall, under, end]),
                    solve([wall, cut, end]),
                    solve([under, cut, end]),
                ]
            })
            .collect::<Vec<_>>()
            .try_into()
            .unwrap()
    }

    /// The prism's volume and faces from its corners alone: each face's area by the cross
    /// products of its polygon, the volume by the divergence theorem over the faces.
    fn by_corners(c: &[Vec3; 6]) -> (f64, [f64; 5]) {
        // Corners 0..3 at the start plane (edge, wall's line, underside's line), 3..6 at the end.
        let faces: [Vec<usize>; 5] = [
            vec![0, 1, 4, 3],
            vec![0, 3, 5, 2],
            vec![1, 2, 5, 4],
            vec![0, 2, 1],
            vec![3, 4, 5],
        ];
        let centre = mul(c.iter().fold([0.0; 3], |a, &b| add(a, b)), 1.0 / 6.0);
        let mut vol = 0.0;
        let mut areas = [0.0; 5];
        for (k, f) in faces.iter().enumerate() {
            let mut n = [0.0; 3];
            for i in 1..f.len() - 1 {
                n = add(n, cross(sub(c[f[i]], c[f[0]]), sub(c[f[i + 1]], c[f[0]])));
            }
            areas[k] = 0.5 * norm(n);
            let s = if dot(sub(c[f[0]], centre), n) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            vol += s * dot(sub(c[f[0]], centre), n) / 6.0;
        }
        (vol, areas)
    }

    /// Each house's prism by its corners: the volume, the wall's strip, the underside's strip,
    /// the cut's face and the end triangles, against the draw's lateral lines; and the split of
    /// the underside's strip at the tangent line by a grid over it.
    #[test]
    fn the_eave_s_bevel_meets_its_corners() {
        for (h, runs_off) in bevel_houses() {
            let b = h.bevel(0.8);
            let (dv, da) = b.measures(&h);
            let c = corners(&h, &b);
            let (vol, [wall, under, cut, t0, t1]) = by_corners(&c);
            assert!((vol - dv).abs() < 1e-12, "{h:?}: {vol} {dv}");
            // The grid: the strip's quadrilateral in the roof's x', y', bilinear between its
            // corners, its share past the tangent line.
            let q = [c[0], c[3], c[5], c[2]].map(|p| h.local(p));
            let n = 2000;
            let mut past = 0.0;
            let mut whole = 0.0;
            for i in 0..n {
                for j in 0..n {
                    let (s, t) = ((i as f64 + 0.5) / n as f64, (j as f64 + 0.5) / n as f64);
                    let at = |k: usize| {
                        (1.0 - s) * (1.0 - t) * q[0][k]
                            + s * (1.0 - t) * q[1][k]
                            + s * t * q[2][k]
                            + (1.0 - s) * t * q[3][k]
                    };
                    let dx = [
                        (1.0 - t) * (q[1][0] - q[0][0]) + t * (q[2][0] - q[3][0]),
                        (1.0 - t) * (q[1][1] - q[0][1]) + t * (q[2][1] - q[3][1]),
                    ];
                    let dy = [
                        (1.0 - s) * (q[3][0] - q[0][0]) + s * (q[2][0] - q[1][0]),
                        (1.0 - s) * (q[3][1] - q[0][1]) + s * (q[2][1] - q[1][1]),
                    ];
                    let jac = (dx[0] * dy[1] - dx[1] * dy[0]).abs();
                    whole += jac;
                    if at(0) < h.tangent() {
                        past += jac;
                    }
                }
            }
            let cell = 1.0 / (n * n) as f64;
            let (past, whole) = (past * cell, whole * cell);
            assert!((whole - under).abs() < 1e-9, "{whole} {under}");
            let (covered, bare) = b.top_split(&h);
            assert!((covered + bare - under).abs() < 1e-12);
            assert!((bare - past).abs() < 2e-3 * under, "{h:?}: {bare} {past}");
            assert_eq!(bare > 1e-9, runs_off, "{h:?}: {bare}");
            let got = -wall - covered + bare + cut + t0 + t1;
            assert!((got - da).abs() < 1e-12, "{h:?}: {got} {da}");
        }
    }

    /// The prism's shape is its planes: a point is in it where it is past the wall, under the
    /// underside, on the edge's side of the cut and between the end planes.
    #[test]
    fn the_eave_s_bevel_shape_is_its_planes() {
        let mut checked = 0;
        for (h, _) in bevel_houses() {
            let b = h.bevel(0.8);
            let prism = b.prism(&h);
            let [(o3, n3), (o1, n1)] = h.ends();
            let (p0, n0) = h.wall(0);
            let az = h.axes()[2];
            let pw = add(b.e[0], mul(b.down, b.d));
            let po = add(b.e[0], mul(b.out, b.d));
            let held = |p: Vec3| {
                let ex = sub(p, b.e[0]);
                // In the section: the edge's side of the chord from the wall's line to the
                // underside's.
                let chord = cross(b.u, sub(po, pw));
                let same = dot(chord, sub(p, pw)) * dot(chord, sub(b.e[0], pw)) >= 0.0;
                dot(sub(p, p0), n0) >= 0.0
                    && dot(ex, az) <= 0.0
                    && same
                    && dot(sub(p, o3), n3) <= 0.0
                    && dot(sub(p, o1), n1) <= 0.0
            };
            let mut rng = Rng::new(3);
            for _ in 0..20000 {
                let p = [
                    rng.range(-7.0, -3.5),
                    rng.range(-5.0, 5.0),
                    rng.range(1.5, 3.8),
                ];
                let steady = [[1e-6, 0.0, 0.0], [0.0, 1e-6, 0.0], [0.0, 0.0, 1e-6]]
                    .iter()
                    .flat_map(|o| [1.0, -1.0].map(|m| add(p, mul(*o, m))))
                    .all(|q| held(q) == held(p));
                if steady {
                    assert_eq!(crate::oracle::contains(&prism, p), held(p), "{p:?} {h:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 100000, "{checked}");
    }
}
