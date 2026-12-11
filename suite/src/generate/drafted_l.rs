//! A drafted L rounded all over: its six uprights (one concave), its top loop and its floor loop,
//! in one call, or its concave upright first and then the rest.

use super::rolling::{blend, dot3, sub3, unit_3};
use super::*;
use crate::portable::Portable;
use crate::swept::{Section, Spine, Sweep, Truth, integrate};

/// An L on `(0, 0), (a, 0), (a, t), (t, t), (t, b), (0, b)`, `h` tall, its walls drafted `al`
/// (narrowing upward); its concave upright, at `(t, t)`, rounded `rho`, then everything else `r`.
struct DraftedL {
    a: f64,
    b: f64,
    t: f64,
    h: f64,
    al: f64,
    rho: f64,
    r: f64,
}

/// The concave corner's index, and its walls': the wall y = t ends there, the wall x = t starts.
const CONCAVE: usize = 3;

impl DraftedL {
    fn outline(&self) -> Vec<[f64; 2]> {
        let (a, b, t) = (self.a, self.b, self.t);
        vec![[0.0, 0.0], [a, 0.0], [a, t], [t, t], [t, b], [0.0, b]]
    }

    /// Each wall's outward unit normal, wall `i` running from corner `i` to corner `i + 1`, and the
    /// plane `n·x = c` it lies in.
    fn walls(&self) -> Vec<(Vec3, f64)> {
        let pts = self.outline();
        let (s, c) = (self.al.psin(), self.al.pcos());
        (0..6)
            .map(|i| {
                let (p, q) = (pts[i], pts[(i + 1) % 6]);
                let len = (q[0] - p[0]).phypot(q[1] - p[1]);
                let inward = [-(q[1] - p[1]) / len, (q[0] - p[0]) / len];
                let n = [-inward[0] * c, -inward[1] * c, s];
                (n, n[0] * p[0] + n[1] * p[1])
            })
            .collect()
    }

    /// The core's section at height z: the outline moved in by what puts it `r` from the walls.
    fn section(&self, z: f64) -> Vec<[f64; 2]> {
        inset(
            &self.outline(),
            self.r / self.al.pcos() + z * self.al.ptan(),
        )
    }

    /// The concave round's axis: a point at z = 0 and its upward unit direction.
    fn axis(&self) -> (Vec3, Vec3) {
        let w = self.walls();
        let (n1, n2) = (w[CONCAVE - 1].0, w[CONCAVE].0);
        let c = dot3(n1, n2);
        let k = self.rho / (1.0 + c);
        let p = [
            self.t + k * (n1[0] + n2[0]),
            self.t + k * (n1[1] + n2[1]),
            k * (n1[2] + n2[2]),
        ];
        let d = unit_3(cross3(n1, n2));
        let d = if d[2] > 0.0 { d } else { d.map(|x| -x) };
        // Slide along the axis to z = 0.
        let l = -p[2] / d[2];
        ([p[0] + l * d[0], p[1] + l * d[1], 0.0], d)
    }

    /// The point on the core's fill cylinder, of radius ρ + r, at angle `ph` from the direction to
    /// the first wall's tangent line toward the second's, at height `z`, with its derivative and
    /// the unit direction from the axis.
    fn on_fill(&self, ph: f64, z: f64) -> (Vec3, Vec3, Vec3) {
        let (o, d) = self.axis();
        let w = self.walls();
        let (n1, n2) = (w[CONCAVE - 1].0, w[CONCAVE].0);
        let u1 = n1.map(|x| -x);
        let u2 = unit_3(sub3(
            n2.map(|x| -x),
            u1.map(|x| x * dot3(n2.map(|y| -y), u1)),
        ));
        let rc = self.rho + self.r;
        let dir = [0, 1, 2].map(|k| ph.pcos() * u1[k] + ph.psin() * u2[k]);
        let ddir = [0, 1, 2].map(|k| -ph.psin() * u1[k] + ph.pcos() * u2[k]);
        let lam = (z - o[2] - rc * dir[2]) / d[2];
        let dlam = -rc * ddir[2] / d[2];
        let p = [0, 1, 2].map(|k| o[k] + rc * dir[k] + lam * d[k]);
        let dp = [0, 1, 2].map(|k| rc * ddir[k] + dlam * d[k]);
        (p, dp, dir)
    }

    /// The angle the fill's cylinder turns through: π less the angle between the walls' normals.
    fn span(&self) -> f64 {
        let w = self.walls();
        dot3(w[CONCAVE - 1].0, w[CONCAVE].0)
            .clamp(-1.0, 1.0)
            .pacos()
    }

    /// Where the fill's tangent line on wall `n` (of the core) meets the height `z`.
    fn tangent_hit(&self, n: Vec3, z: f64) -> Vec3 {
        let (o, d) = self.axis();
        let rc = self.rho + self.r;
        let foot = [0, 1, 2].map(|k| o[k] - rc * n[k]);
        let l = (z - foot[2]) / d[2];
        [0, 1, 2].map(|k| foot[k] + l * d[k])
    }

    /// The result's volume and area by Steiner's formula on the core (the L moved in by r, its
    /// concave upright filled by the cylinder of radius ρ + r about the round's axis), whose
    /// positive reach lets it hold for a set that is not convex (H. Federer, "Curvature measures",
    /// Trans. AMS 93, 1959): `V = V′ + S′r + M′r² + 4πr³/3` and `A = S′ + 2M′r + 4πr²`. `V′` by
    /// the core's sections, quadratic in height, so Simpson's rule is exact, and the fill's
    /// oblique prism; `S′` its faces; `M′` half of each edge's length times its exterior angle,
    /// the concave upright's taken by the fill, whose cylinder adds `−A_cyl/(2(ρ + r))` and whose
    /// two elliptic end edges add `½∫ψ ds`, the angle and length varying round the arc.
    fn figures(&self) -> (f64, f64) {
        let r = self.r;
        let (z0, z1) = (r, self.h - r);
        let rise = z1 - z0;
        let shoelace = |p: &[[f64; 2]]| {
            (0..p.len())
                .map(|i| {
                    let (u, v) = (p[i], p[(i + 1) % p.len()]);
                    u[0] * v[1] - v[0] * u[1]
                })
                .sum::<f64>()
                / 2.0
        };
        let (lo, mid, hi) = (
            self.section(z0),
            self.section((z0 + z1) / 2.0),
            self.section(z1),
        );
        let vl = rise / 6.0 * (shoelace(&lo) + 4.0 * shoelace(&mid) + shoelace(&hi));
        let ca = self.al.pcos();
        let len = |p: [f64; 2], q: [f64; 2]| (q[0] - p[0]).phypot(q[1] - p[1]);
        let mut sl = shoelace(&lo) + shoelace(&hi);
        for i in 0..6 {
            let j = (i + 1) % 6;
            sl += (len(lo[i], lo[j]) + len(hi[i], hi[j])) / 2.0 * rise / ca;
        }
        let walls = self.walls();
        let up = [0.0, 0.0, 1.0];
        let psi_top = dot3(up, walls[0].0).pacos();
        let psi_bot = (-dot3(up, walls[0].0)).pacos();
        let mut m = 0.0;
        for i in 0..6 {
            let j = (i + 1) % 6;
            m += 0.5 * psi_top * len(hi[i], hi[j]) + 0.5 * psi_bot * len(lo[i], lo[j]);
        }
        for k in (0..6).filter(|&k| k != CONCAVE) {
            let (p, q) = ([lo[k][0], lo[k][1], z0], [hi[k][0], hi[k][1], z1]);
            let turn = dot3(walls[(k + 5) % 6].0, walls[k].0)
                .clamp(-1.0, 1.0)
                .pacos();
            m += 0.5 * turn * dot3(sub3(q, p), sub3(q, p)).sqrt();
        }
        let (n1, n2) = (walls[CONCAVE - 1].0, walls[CONCAVE].0);
        let c = dot3(n1, n2);
        let rc = self.rho + r;
        let air = PI - c.pacos();
        let (_, d) = self.axis();
        let across = rc * rc * (1.0 / (air / 2.0).ptan() - (PI - air) / 2.0);
        let axial = rise / d[2];
        let fill = across * axial;
        let cyl = rc * (PI - air) * axial;
        let strip = rc / (air / 2.0).ptan();
        let s = sl - 2.0 * strip * axial + cyl + 2.0 * across / d[2];
        let corner = |z: f64, p: [f64; 2]| [p[0], p[1], z];
        for n in [n1, n2] {
            let top = sub3(self.tangent_hit(n, z1), corner(z1, hi[CONCAVE]));
            let bot = sub3(self.tangent_hit(n, z0), corner(z0, lo[CONCAVE]));
            m -= 0.5 * psi_top * dot3(top, top).sqrt() + 0.5 * psi_bot * dot3(bot, bot).sqrt();
        }
        let span = self.span();
        for (z, face) in [(z1, up), (z0, [0.0, 0.0, -1.0])] {
            m += 0.5
                * integrate(
                    |ph| {
                        let (_, dp, dir) = self.on_fill(ph, z);
                        let psi = (-dot3(face, dir)).clamp(-1.0, 1.0).pacos();
                        psi * dot3(dp, dp).sqrt()
                    },
                    0.0,
                    span,
                );
        }
        m -= cyl / (2.0 * rc);
        let v0 = vl + fill;
        (
            v0 + s * r + m * r * r + 4.0 * PI / 3.0 * r.ppowi(3),
            s + 2.0 * m * r + 4.0 * PI * r * r,
        )
    }

    /// The L as half-spaces: its two arms, each a drafted box, together.
    fn solid(&self) -> Shape {
        let w = self.walls();
        let floor = ([0.0, 0.0, -1.0], 0.0);
        let top = ([0.0, 0.0, 1.0], self.h);
        let arm = |ks: [usize; 4]| {
            let mut planes = vec![floor, top];
            planes.extend(ks.iter().map(|&k| w[k]));
            planes_shape(&planes)
        };
        Shape::bool(Op::Union, arm([0, 1, 2, 5]), arm([0, 3, 4, 5]))
    }

    /// The L with its concave upright filled at ρ: the kite between the two walls and the planes
    /// through the axis square to them, from the floor to the top, less the round's cylinder.
    fn filled(&self) -> Shape {
        let w = self.walls();
        let (n1, n2) = (w[CONCAVE - 1], w[CONCAVE]);
        let (o, d) = self.axis();
        let side = |n: Vec3| {
            // The plane through the axis holding `n`; the corner lies against `n`.
            let m = unit_3(cross3(d, n));
            let corner = [self.t, self.t, 0.0];
            let m = if dot3(m, sub3(corner, o)) > 0.0 {
                m
            } else {
                m.map(|x| -x)
            };
            ([-m[0], -m[1], -m[2]], -dot3(m, o))
        };
        let kite = planes_shape(&[
            ([-n1.0[0], -n1.0[1], -n1.0[2]], -n1.1),
            ([-n2.0[0], -n2.0[1], -n2.0[2]], -n2.1),
            side(n1.0),
            side(n2.0),
            ([0.0, 0.0, -1.0], 0.0),
            ([0.0, 0.0, 1.0], self.h),
        ]);
        let (l0, l1) = (-1.0 / d[2], (self.h + 1.0) / d[2]);
        let bore = rod(
            [0, 1, 2].map(|k| o[k] + l0 * d[k]),
            [0, 1, 2].map(|k| o[k] + l1 * d[k]),
            self.rho,
        );
        Shape::bool(
            Op::Union,
            self.solid(),
            Shape::bool(Op::Difference, kite, bore),
        )
    }

    /// The result, point for point: the filled L less, along each convex edge, what lies between
    /// the ball and the edge (a rolling ball's sweep about the core's edge, the fill's elliptic
    /// ends included), and at each convex corner, what lies in its normal cone outside the ball
    /// about the core's corner.
    fn truth(&self) -> Truth {
        let r = self.r;
        let (z0, z1) = (r, self.h - r);
        let (lo, hi) = (self.section(z0), self.section(z1));
        let walls = self.walls();
        let up = [0.0, 0.0, 1.0];
        let down = [0.0, 0.0, -1.0];
        let round = Section::Round {
            radius: r,
            reach: 2.0 * r,
        };
        let line = |p: Vec3, q: Vec3, sides: [Vec3; 2]| Sweep {
            spine: Spine::sample(
                |s| {
                    let x = [0, 1, 2].map(|k| p[k] + s * (q[k] - p[k]));
                    (x, sub3(q, p), sides)
                },
                0.0,
                1.0,
                4,
                false,
            ),
            section: round.clone(),
            fill: false,
        };
        let mut sweeps = Vec::new();
        let (n1, n2) = (walls[CONCAVE - 1].0, walls[CONCAVE].0);
        for (z, ring, face) in [(z1, &hi, up), (z0, &lo, down)] {
            for i in 0..6 {
                let j = (i + 1) % 6;
                let mut p = [ring[i][0], ring[i][1], z];
                let mut q = [ring[j][0], ring[j][1], z];
                if j == CONCAVE {
                    q = self.tangent_hit(n1, z);
                }
                if i == CONCAVE {
                    p = self.tangent_hit(n2, z);
                }
                sweeps.push(line(p, q, [face, walls[i].0]));
            }
            let spine = Spine::sample(
                |ph| {
                    let (p, dp, dir) = self.on_fill(ph, z);
                    (p, dp, [face, dir.map(|x| -x)])
                },
                0.0,
                self.span(),
                256,
                false,
            );
            sweeps.push(Sweep {
                spine,
                section: round.clone(),
                fill: false,
            });
        }
        let mut cut = Vec::new();
        for k in (0..6).filter(|&k| k != CONCAVE) {
            let (wa, wb) = (walls[(k + 5) % 6].0, walls[k].0);
            sweeps.push(line(
                [lo[k][0], lo[k][1], z0],
                [hi[k][0], hi[k][1], z1],
                [wa, wb],
            ));
            for (z, ring, face) in [(z1, &hi, up), (z0, &lo, down)] {
                let v = [ring[k][0], ring[k][1], z];
                // The normal cone of the corner: on the side of each plane through two of its
                // normals that holds the third.
                let mut cone: Option<Shape> = None;
                for (x, y, other) in [(face, wa, wb), (wa, wb, face), (wb, face, wa)] {
                    let m = unit_3(cross3(x, y));
                    let m = if dot3(m, other) > 0.0 {
                        m
                    } else {
                        m.map(|e| -e)
                    };
                    let h = halfspace(v, m, unit_3(x));
                    cone = Some(match cone {
                        None => h.into(),
                        Some(s) => Shape::bool(Op::Intersection, s, h),
                    });
                }
                let cone = cone.unwrap_or_else(|| unreachable!("three planes"));
                cut.push(Shape::bool(Op::Difference, cone, sphere(v, r)));
            }
        }
        Truth {
            base: self.filled(),
            sweeps,
            cut,
            join: vec![],
        }
    }
}

/// The half-spaces `n·x ≤ c`, `n` unit, together.
fn planes_shape(planes: &[(Vec3, f64)]) -> Shape {
    let mut shape: Option<Shape> = None;
    for &(n, c) in planes {
        let y = unit_3(cross3(
            n,
            if n[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            },
        ));
        let h = halfspace(n.map(|x| x * c), n.map(|x| -x), y);
        shape = Some(match shape {
            None => h.into(),
            Some(s) => Shape::bool(Op::Intersection, s, h),
        });
    }
    shape.unwrap_or_else(|| unreachable!("a solid has faces"))
}

/// A drafted L, 0° to 5°, rounded all over: its six uprights, one concave, and both loops in one
/// call at r; or its concave upright first at ρ, then the five convex uprights and both loops at
/// r. Either way the concave upright is filled first, and the result is the union of the balls of
/// radius r inside the L so filled, which rolls the rims over the fill. Volume and area by
/// Steiner's formula on its core ([`DraftedL::figures`]); the shape point for point by the
/// filled L less each convex edge's rolling sweep and each convex corner's cone. One call and two
/// are taken in turn.
pub(super) fn drafted_l_rounded_all_over(r: &mut Rng) -> Drawn {
    let t = r.range(5.5, 7.0);
    let l = DraftedL {
        a: r.range(13.0, 16.0),
        b: r.range(12.0, 15.0),
        t,
        h: r.range(6.0, 8.0),
        al: r.range(0.0, 5.0).to_radians(),
        rho: 0.0,
        r: r.range(1.0, 1.5),
    };
    let one = r.turn(2) == 0;
    let l = DraftedL {
        rho: if one { l.r } else { l.r * r.range(0.7, 1.4) },
        ..l
    };
    l_case(&l, one)
}

fn l_case(l: &DraftedL, one: bool) -> Drawn {
    let pts = l.outline();
    let s = l.h * l.al.ptan();
    // A point on each upright at mid-height, moved in with its walls' draft.
    let uprights: Vec<Vec3> = inset(&pts, s / 2.0)
        .iter()
        .map(|p| [p[0], p[1], l.h / 2.0])
        .collect();
    // A point in the middle of each top and each floor edge. The loops turn sharply at every
    // corner, so no edge's tangent chain runs on to the next: each is named. After the concave
    // upright alone is rounded, the two edges beside it and the fill's arc between are one chain,
    // named once, by the first.
    let mid = |ring: &[[f64; 2]], i: usize, z: f64| {
        let (p, q) = (ring[i], ring[(i + 1) % 6]);
        [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, z]
    };
    let top_ring = inset(&pts, s);
    let rims = |skip: Option<usize>| -> Vec<Vec3> {
        (0..6)
            .filter(|&i| Some(i) != skip)
            .flat_map(|i| [mid(&top_ring, i, l.h), mid(&pts, i, 0.0)])
            .collect()
    };
    let steps = if one {
        let mut points = uprights;
        points.extend(rims(None));
        vec![Step::Act(blend(Act::Fillet, points, l.r, vec![]))]
    } else {
        let mut rest: Vec<Vec3> = (0..6)
            .filter(|&k| k != CONCAVE)
            .map(|k| uprights[k])
            .collect();
        rest.extend(rims(Some(CONCAVE)));
        vec![
            Step::Act(blend(Act::Fillet, vec![uprights[CONCAVE]], l.rho, vec![])),
            Step::Act(blend(Act::Fillet, rest, l.r, vec![])),
        ]
    };
    let (volume, area) = l.figures();
    let base = l.solid();
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        chain: Some(steps),
        truth: Some(l.truth()),
        variant: Some("fillets/rim-after-a-concave-round"),
        ..Default::default()
    };
    (base.clone(), base, exact)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worked(al: f64, rho: f64) -> DraftedL {
        DraftedL {
            a: 14.0,
            b: 12.0,
            t: 6.0,
            h: 7.0,
            al: al.to_radians(),
            rho,
            r: 1.5,
        }
    }

    /// The spec's worked figures; undrafted they equal a separate sum over the core's faces and
    /// edges, and drafted a Monte Carlo of the distance to the core agrees within its error.
    #[test]
    fn the_worked_figures() {
        for (l, want) in [
            (worked(3.0, 1.5), (717.5278312, 482.1061133)),
            (worked(3.0, 2.0), (720.3522474, 481.6312200)),
            (worked(0.0, 1.5), (782.0266268, 509.1136699)),
        ] {
            let got = l.figures();
            assert!(
                (got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6,
                "{got:?} {want:?}"
            );
        }
    }

    /// Undrafted, the core's figures by hand: the inset L, the fill's square spandrel prism, its
    /// quarter cylinder, and each edge's quarter turn: the same sum another way.
    #[test]
    fn undrafted_by_the_cores_faces_and_edges() {
        let l = worked(0.0, 1.5);
        let (a, b, t, h, rho, r) = (l.a, l.b, l.t, l.h, l.rho, l.r);
        let rc = rho + r;
        let z = h - 2.0 * r;
        // The inset L: arms a − 2r by t − 2r and t − 2r by b − t, plus the fill's spandrel.
        let area =
            (a - 2.0 * r) * (t - 2.0 * r) + (t - 2.0 * r) * (b - t) + rc * rc * (1.0 - FRAC_PI_4);
        let per = 2.0 * (a - 2.0 * r) + 2.0 * (b - 2.0 * r) - 2.0 * rc + FRAC_PI_2 * rc;
        // Convex uprights five quarter turns; rims the outline less the fill's turning, a quarter
        // turn each; the fill's own cylinder bends the other way.
        let m = 5.0 * FRAC_PI_4 * z + 2.0 * FRAC_PI_4 * per - FRAC_PI_4 * z;
        let s = 2.0 * area + per * z;
        let v = area * z + s * r + m * r * r + 4.0 * PI / 3.0 * r.ppowi(3);
        let sa = s + 2.0 * m * r + 4.0 * PI * r * r;
        let got = l.figures();
        assert!(
            (got.0 - v).abs() < 1e-9 && (got.1 - sa).abs() < 1e-9,
            "{got:?} {v} {sa}"
        );
    }

    /// The point-for-point shape holds the stated volume: a jittered grid agrees within its error,
    /// far finer than what filling the concave upright at another radius changes.
    #[test]
    fn the_shape_holds_its_volume() {
        let mut rng = Rng::new(43);
        for l in [worked(3.0, 1.5), worked(3.0, 2.0), worked(0.0, 1.5)] {
            let truth = l.truth();
            let cell = 0.08;
            let hi = [l.a, l.b, l.h];
            let n = hi.map(|x| (x / cell).ceil() as usize);
            let step = [0, 1, 2].map(|k| hi[k] / n[k] as f64);
            let vol = step[0] * step[1] * step[2];
            let mut got = 0.0;
            for i in 0..n[0] {
                for j in 0..n[1] {
                    for k in 0..n[2] {
                        let q = [i, j, k];
                        let q = [0, 1, 2].map(|e| (q[e] as f64 + rng.range(0.0, 1.0)) * step[e]);
                        if truth.contains(q) {
                            got += vol;
                        }
                    }
                }
            }
            let v = l.figures().0;
            assert!((got - v).abs() < 0.25, "{got} {v}");
        }
    }

    /// The loops turn sharply at every corner, so each top and floor edge is named: one call
    /// names all six uprights and all twelve rim edges; two calls name the concave upright, then
    /// the rest, the two rim edges beside the fill once for each loop, as one chain with its arc.
    #[test]
    fn every_edge_is_named() {
        for one in [true, false] {
            let (_, _, e) = l_case(&worked(3.0, 1.5), one);
            let counts: Vec<usize> = e
                .chain
                .unwrap()
                .iter()
                .map(|s| match s {
                    Step::Act(f) => f.points.len(),
                    _ => 0,
                })
                .collect();
            assert_eq!(counts, if one { vec![18] } else { vec![1, 15] });
        }
    }
}
