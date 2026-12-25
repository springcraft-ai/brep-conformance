//! Solids that touch at a point: a corner or a tip on a curved wall, a cavity turned against an end
//! face, a sphere and a torus tangent where their surfaces cross. And edits that carry a face into
//! one it did not meet before, which api.md has the two trim each other at: a round hole moved or
//! grown out through a plate's side or moved into another hole, and a side drafted into a hole.

use super::cuts::{disc_overlap, ends};
use super::*;

/// The volume and area of a `w × d × h` plate whose round hole of radius `r` breaks out of one
/// side, its centre `e` inside that side, `|e| < r`. The hole's disc loses its segment past the
/// side, `r²α − e·r·sin α` with `cos α = e/r`, and the side loses the chord, `2r·sin α`.
fn broken_out([w, d, h]: Vec3, r: f64, e: f64) -> (f64, f64) {
    let alpha = (e / r).pacos();
    let s = r * alpha.psin();
    let plan = w * d - (r * r * (PI - alpha) + e * s);
    let rim = 2.0 * (w + d) - 2.0 * s + 2.0 * r * (PI - alpha);
    (plan * h, 2.0 * plan + rim * h)
}

/// The point `e` inside one side of a `w × d` plate, midway along it. The sides are x = 0, x = w,
/// y = 0 and y = d.
fn by_side(side: usize, w: f64, d: f64, e: f64) -> [f64; 2] {
    match side {
        0 => [e, d / 2.0],
        1 => [w - e, d / 2.0],
        2 => [w / 2.0, e],
        _ => [w / 2.0, d - e],
    }
}

/// A `w × d × h` plate with round holes, each a centre and a radius.
fn plate([w, d, h]: Vec3, holes: &[([f64; 2], f64)]) -> Primitive {
    let mut plan = polygon(&[[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]]);
    for &(c, r) in holes {
        plan.loops.push(circle(c, r, false));
    }
    prism_xy(plan, h)
}

/// `s` less a round hole through it, up from below z = 0 to past z = `h`.
fn drilled(s: impl Into<Shape>, c: [f64; 2], radius: f64, h: f64) -> Shape {
    let hole = Primitive::Cylinder {
        frame: Frame::at([c[0], c[1], -1.0]),
        radius,
        height: h + 2.0,
    };
    Shape::bool(Op::Difference, s, hole)
}

fn moved_by(x: f64, y: f64) -> Option<[[f64; 4]; 3]> {
    Some([[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, 0.0]])
}

fn result((volume, area): (f64, f64), test: &'static str) -> Exact {
    Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some(test),
        ..Default::default()
    }
}

/// A round hole moved from a plate's middle until it breaks out of one side, each side in turn, its
/// axis short of the side or past it: the hole becomes an open notch and the side two faces.
pub(super) fn hole_moved_through_a_side(r: &mut Rng) -> FeatureDraw {
    let size = [r.range(30.0, 40.0), r.range(30.0, 40.0), r.range(3.0, 8.0)];
    let [w, d, h] = size;
    let rad = r.range(3.0, 5.0);
    let e = rad * r.range(-0.5, 0.7);
    let (from, to) = ([w / 2.0, d / 2.0], by_side(r.turn(4), w, d, e));
    (
        plate(size, &[(from, rad)]),
        face_act(
            Act::MoveFaces,
            vec![on_hole(from[0], from[1], rad, h)],
            0.0,
            moved_by(to[0] - from[0], to[1] - from[1]),
        ),
        drilled(axis_box([0.0; 3], size), to, rad, h),
        result(
            broken_out(size, rad, e),
            "modify/move-a-hole-through-a-side",
        ),
    )
}

/// The same notch made by growing a round hole that stands near a side until it breaks out of it.
pub(super) fn hole_grown_through_a_side(r: &mut Rng) -> FeatureDraw {
    let size = [r.range(30.0, 40.0), r.range(30.0, 40.0), r.range(3.0, 8.0)];
    let [w, d, h] = size;
    let rad = r.range(2.0, 4.0);
    // The axis stands e inside the side, and the grown radius passes it.
    let e = rad + r.range(0.5, 2.0);
    let grown = e + r.range(0.5, 2.0);
    let c = by_side(r.turn(4), w, d, e);
    (
        plate(size, &[(c, rad)]),
        face_act(
            Act::OffsetFaces,
            vec![on_hole(c[0], c[1], rad, h)],
            rad - grown,
            None,
        ),
        drilled(axis_box([0.0; 3], size), c, grown, h),
        result(
            broken_out(size, grown, e),
            "modify/grow-a-hole-through-a-side",
        ),
    )
}

/// One of a plate's two round holes moved until it overlaps the other, and the two open into one.
/// They share a lens: the segment of each disc past the chord where the circles cross.
pub(super) fn holes_moved_together(r: &mut Rng) -> FeatureDraw {
    let size = [48.0, r.range(20.0, 30.0), r.range(3.0, 8.0)];
    let [w, d, h] = size;
    let (r1, r2) = (r.range(3.0, 5.0), r.range(3.0, 5.0));
    let least = (r1 - r2).abs();
    let apart = least + (r1 + r2 - least) * r.range(0.25, 0.75);
    let (from, still) = ([10.0, d / 2.0], [34.0, d / 2.0]);
    let to = [still[0] - apart, d / 2.0];
    // Half the angle of each circle that lies within the other.
    let a1 = ((apart * apart + r1 * r1 - r2 * r2) / (2.0 * apart * r1)).pacos();
    let a2 = ((apart * apart + r2 * r2 - r1 * r1) / (2.0 * apart * r2)).pacos();
    let plan = w * d - r1 * r1 * (PI - a1) - r2 * r2 * (PI - a2) - apart * r1 * a1.psin();
    let rim = 2.0 * (w + d) + 2.0 * r1 * (PI - a1) + 2.0 * r2 * (PI - a2);
    let one = drilled(axis_box([0.0; 3], size), to, r1, h);
    (
        plate(size, &[(from, r1), (still, r2)]),
        face_act(
            Act::MoveFaces,
            vec![on_hole(from[0], from[1], r1, h)],
            0.0,
            moved_by(to[0] - from[0], 0.0),
        ),
        drilled(one, still, r2, h),
        result(
            (plan * h, 2.0 * plan + rim * h),
            "modify/move-a-hole-into-another",
        ),
    )
}

/// The volume and area of a `w × d × h` plate with a round hole of radius `r` about `(cx, d/2)`,
/// its side x = 0 leaned in to the plane x = t·z, which meets the hole's wall below the top and
/// passes its axis by `u` there, `|u| < r`.
///
/// Of the hole's disc `D(v)` lies short of the line `v` past its axis, and `∫ D dv` up to `u` is
/// `u·D(u) + ⅔s³`, with `s = √(r² − u²)`. The plane is `√(1 + t²)` times its shadow on x = 0, from
/// which the hole takes `D(u)/t`. The hole's wall stands `h` high past the plane's top edge, and
/// `x/t` high short of it.
fn leaned([w, d, h]: Vec3, cx: f64, r: f64, t: f64) -> (f64, f64) {
    let u = t * h - cx;
    let beta = PI - (u / r).pacos();
    let s = (r * r - u * u).sqrt();
    let short = r * r * beta + u * s;
    let volume =
        w * d * h - PI * r * r * h - d * t * h * h / 2.0 + (u * short + 2.0 / 3.0 * s * s * s) / t;
    let floor = w * d - PI * r * r;
    let top = (w - t * h) * d - (PI * r * r - short);
    let flanks = 2.0 * (w * h - t * h * h / 2.0);
    let plane = (1.0 + t * t).sqrt() * (d * h - short / t);
    let wall = 2.0 * r * (PI - beta) * h + 2.0 * r * (cx * beta - s) / t;
    (volume, floor + top + d * h + flanks + plane + wall)
}

/// A plate's side drafted until it cuts into the hole beside it: the plate cut by the tilted plane.
pub(super) fn side_drafted_into_a_hole(r: &mut Rng) -> FeatureDraw {
    let size = [r.range(30.0, 40.0), r.range(16.0, 24.0), r.range(8.0, 12.0)];
    let [_, d, h] = size;
    let rad = r.range(2.0, 4.0);
    let cx = rad + r.range(2.0, 4.0);
    // The side's top edge comes to stand past the hole's near wall, short of its far one.
    let t = (cx + rad * r.range(-0.6, 0.6)) / h;
    let c = [cx, d / 2.0];
    let mut f = face_act(Act::Draft, vec![[0.0, d / 4.0, h / 2.0]], t.patan(), None);
    f.pull = Some(([0.0; 3], [0.0, 0.0, 1.0]));
    // What the tilted plane takes: a wedge drawn in the xz plane and run across the plate.
    let wedge = Primitive::Extrude {
        frame: Frame {
            origin: [0.0, d + 1.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 0.0, 1.0],
            z: [0.0, -1.0, 0.0],
        },
        profile: polygon(&[
            [-t - 1.0, -1.0],
            [-t, -1.0],
            [t * (h + 1.0), h + 1.0],
            [-t - 1.0, h + 1.0],
        ]),
        height: d + 2.0,
    };
    let whole = drilled(axis_box([0.0; 3], size), c, rad, h);
    (
        plate(size, &[(c, rad)]),
        f,
        Shape::bool(Op::Difference, whole, wedge),
        result(leaned(size, cx, rad, t), "modify/draft-a-side-into-a-hole"),
    )
}

fn placed(r: &mut Rng) -> Frame {
    Frame::along([0; 3].map(|_| r.range(-2.0, 2.0)), r.direction())
}

/// A block turned round a cavity on its axis that touches an end face at one point, taken in turn:
/// a cone open at the foot with its tip on the top, two cones base to base with a tip on each end,
/// or a ball that touches both ends. The profile touches the axis without crossing it, as a horn
/// torus's does, so `revolve` must build it, held to Pappus. The block's interior is a ring round
/// the cavity, `[1, 1, 0]`. The points of contact close the ring's hole, so the closed set has no
/// tunnel, and has a void where the cavity is shut at both ends; B19 takes either.
pub(super) fn cavity_touching_a_face(r: &mut Rng) -> Drawn {
    let (rad, h) = (r.range(6.0, 9.0), r.range(8.0, 11.0));
    let rho = rad * r.range(0.4, 0.7);
    let kind = r.turn(3);
    let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
    let foot = [if kind == 0 { rho } else { 0.0 }, 0.0];
    let mut lp = vec![
        line(foot, [rad, 0.0]),
        line([rad, 0.0], [rad, h]),
        line([rad, h], [0.0, h]),
    ];
    match kind {
        0 => lp.push(line([0.0, h], foot)),
        1 => lp.extend([line([0.0, h], [rho, h / 2.0]), line([rho, h / 2.0], foot)]),
        _ => lp.push(Seg::Arc {
            center: [0.0, h / 2.0],
            radius: h / 2.0,
            start: FRAC_PI_2,
            sweep: -PI,
        }),
    }
    let frame = placed(r);
    let a = Primitive::Revolve {
        frame,
        profile: Profile { loops: vec![lp] },
        angle: TAU,
    };
    // A tool at the outer wall, a quarter radian round from the frame's x.
    let on_wall = [rad * 0.25_f64.pcos(), rad * 0.25_f64.psin(), h / 3.0];
    let b = crossing(r, at_frame(&frame, on_wall), h / 2.0);
    let exact = Exact {
        betti_a: Some([1, 0, u64::from(kind != 0)]),
        betti_a_interior: Some([1, 1, 0]),
        variant: Some("constructions/revolve-cavity-touching-a-face"),
        ..Default::default()
    };
    (a.into(), b.into(), exact)
}

/// A sphere across a torus's tube, tangent to it at a point of the inner equator: its centre lies
/// in the mid-plane, `major + d` from the axis, and its radius is `minor + d`. At that point the
/// sphere stands inside the tube along the equator and outside it along the tube's circle, so the
/// surfaces cross there and their intersection curve crosses itself, as two rods' does in
/// `rod_node`. Cut level at z, the torus is a ring between circles of radii
/// `major ± √(minor² − z²)` and the sphere a disc, so they share what the disc shares with the outer
/// circle and not with the inner one. Whole millimetres of translation place the pair.
pub(super) fn sphere_tangent_across_a_torus(r: &mut Rng) -> Drawn {
    const SIZES: [[f64; 3]; 8] = [
        [4.0, 2.0, 1.0],
        [8.0, 4.0, 2.0],
        [3.0, 2.0, 1.0],
        [8.0, 2.0, 1.5],
        [8.0, 2.0, 0.5],
        [5.0, 3.0, 0.5],
        [6.0, 1.0, 0.25],
        [6.0, 4.0, 1.5],
    ];
    let [major, minor, d] = SIZES[r.turn(8)];
    let at = [0; 3].map(|_| r.grid(-9.0, 9.0, 1.0));
    let a = sphere([at[0] + major + d, at[1], at[2]], minor + d);
    let b = Primitive::Torus {
        frame: Frame::at(at),
        major,
        minor,
    };
    let level = |z: f64| {
        let half = (minor * minor - z * z).sqrt();
        let disc = ((minor + d).ppowi(2) - z * z).sqrt();
        disc_overlap(major + half, disc, major + d) - disc_overlap(major - half, disc, major + d)
    };
    let exact = Exact {
        intersection_volume: Some(2.0 * ends(level, 0.0, minor)),
        variant: Some("booleans/degenerate/sphere-crossing-a-torus-tangent-to-it"),
        ..Default::default()
    };
    (a.into(), b.into(), exact)
}

/// A ball about `f`'s origin whose surface passes through the point `corner` of `f`.
fn ball_through(r: &mut Rng, f: &Frame, corner: Vec3) -> Primitive {
    Primitive::Sphere {
        frame: Frame::along(f.origin, r.direction()),
        radius: corner.iter().map(|s| s * s).sum::<f64>().sqrt(),
    }
}

/// A box in a ball, one corner on the sphere and the opposite one at the centre. The ball less the
/// box has a void that touches its skin at a point.
pub(super) fn box_corner_on_a_sphere_from_inside(r: &mut Rng) -> Drawn {
    let size = [0; 3].map(|_| r.range(1.0, 3.0));
    let frame = placed(r);
    let ball = ball_through(r, &frame, size);
    let b = Primitive::Box { frame, size };
    let exact = Exact {
        intersection_volume: Some(b.volume()),
        intersection_area: Some(b.area()),
        variant: Some("booleans/touching/box-corner-on-a-sphere-from-inside"),
        ..Default::default()
    };
    (ball.into(), b.into(), exact)
}

/// A box outside a ball, its nearest corner on the sphere. Joined, they are two pieces that touch
/// at a point.
pub(super) fn box_corner_on_a_sphere_from_outside(r: &mut Rng) -> Drawn {
    let corner = [0; 3].map(|_| r.range(1.0, 3.0));
    let size = [0; 3].map(|_| r.range(1.0, 3.0));
    let frame = placed(r);
    let ball = ball_through(r, &frame, corner);
    let b = Primitive::Box {
        frame: Frame {
            origin: at_frame(&frame, corner),
            ..frame
        },
        size,
    };
    let exact = Exact {
        intersection_volume: Some(0.0),
        intersection_area: Some(0.0),
        distance: Some(0.0),
        variant: Some("booleans/touching/box-corner-on-a-sphere-from-outside"),
        ..Default::default()
    };
    (ball.into(), b.into(), exact)
}

/// A cone inside a cylinder, square to its axis, with its base centred on the axis and its apex on
/// the wall. The cylinder less the cone has a void that touches its skin at a point.
pub(super) fn cone_apex_on_a_cylinder_from_inside(r: &mut Rng) -> Drawn {
    let radius = r.grid(3.0, 8.0, 1.0);
    let bottom = r.range(0.5, 2.0);
    let frame = placed(r);
    let a = Primitive::Cylinder {
        frame: Frame {
            origin: at_frame(&frame, [0.0, 0.0, -radius]),
            ..frame
        },
        radius,
        height: 2.0 * radius,
    };
    let b = cone(
        Frame::along(frame.origin, frame.x.map(|v| -v)),
        bottom,
        0.0,
        radius,
    );
    let exact = Exact {
        intersection_volume: Some(b.volume()),
        intersection_area: Some(b.area()),
        variant: Some("booleans/touching/cone-apex-on-a-cylinder-from-inside"),
        ..Default::default()
    };
    (a.into(), b.into(), exact)
}

#[cfg(test)]
mod tests {
    use super::super::robust::gauss;
    use super::*;
    use crate::oracle;

    fn meets(got: (f64, f64), want: (f64, f64)) {
        assert!((got.0 - want.0).abs() < 1e-11 * want.0, "{got:?} {want:?}");
        assert!((got.1 - want.1).abs() < 1e-11 * want.1, "{got:?} {want:?}");
    }

    /// The prism on an outline, measured by the protocol's own integrals round a profile.
    fn drawn(loops: Vec<Vec<Seg>>, h: f64) -> (f64, f64) {
        let p = prism_xy(Profile { loops }, h);
        (p.volume(), p.area())
    }

    /// A plate with a notch in its side x = 0, drawn as the outline it has.
    fn notch([w, d, h]: Vec3, r: f64, e: f64) -> (f64, f64) {
        let half = (r * r - e * e).sqrt();
        let (lo, hi) = ([0.0, d / 2.0 - half], [0.0, d / 2.0 + half]);
        let line = |a: [f64; 2], b: [f64; 2]| Seg::Line { a, b };
        let start = half.atan2(-e);
        let outline = vec![
            line([0.0, 0.0], [w, 0.0]),
            line([w, 0.0], [w, d]),
            line([w, d], [0.0, d]),
            line([0.0, d], hi),
            Seg::Arc {
                center: [e, d / 2.0],
                radius: r,
                start,
                sweep: -2.0 * start,
            },
            line(lo, [0.0, 0.0]),
        ];
        drawn(vec![outline], h)
    }

    #[test]
    fn a_hole_broken_out_of_a_side_leaves_the_notch_drawn() {
        for e in [-2.0, -0.3, 0.0, 1.1, 2.8] {
            let size = [35.0, 31.0, 6.0];
            meets(broken_out(size, 4.0, e), notch(size, 4.0, e));
        }
    }

    #[test]
    fn two_holes_moved_together_leave_the_opening_drawn() {
        let mut r = Rng::new(5);
        for i in 0..20 {
            r.at_case(i);
            let (base, f, _, exact) = holes_moved_together(&mut r);
            let Primitive::Extrude {
                profile, height, ..
            } = base
            else {
                panic!("a plate")
            };
            let round = |k: usize| match profile.loops[k][0] {
                Seg::Arc { center, radius, .. } => (center, radius),
                _ => panic!("a round hole"),
            };
            let ((from, r1), (c2, r2)) = (round(1), round(2));
            let c1 = [from[0] + f.matrix.unwrap()[0][3], from[1]];
            // Where the circles cross above their line of centres, found by halving.
            let past = |q: f64| {
                let p = [c1[0] + r1 * q.cos(), r1 * q.sin()];
                (p[0] - c2[0]).hypot(p[1]) > r2
            };
            let (mut lo, mut hi) = (0.0, PI);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if past(mid) { hi = mid } else { lo = mid }
            }
            let q2 = (r1 * lo.sin()).atan2(c1[0] + r1 * lo.cos() - c2[0]);
            let arc = |center, radius, start, sweep| Seg::Arc {
                center,
                radius,
                start,
                sweep,
            };
            let opening = vec![
                arc(c1, r1, -lo, -2.0 * (PI - lo)),
                arc(c2, r2, q2, -2.0 * q2),
            ];
            let want = drawn(vec![profile.loops[0].clone(), opening], height);
            meets(
                (exact.result_volume.unwrap(), exact.result_area.unwrap()),
                want,
            );
        }
    }

    /// A circle of the torus about its axis lies in the sphere along one arc, so the volume is also
    /// the integral of those arcs over the tube's section.
    #[test]
    fn a_sphere_across_a_torus_shares_the_arcs_it_takes_of_the_torus_s_circles() {
        let mut r = Rng::new(3);
        for i in 0..8 {
            r.at_case(i);
            let (a, b, exact) = sphere_tangent_across_a_torus(&mut r);
            let (
                Shape::Prim(Primitive::Sphere { frame, radius }),
                Shape::Prim(Primitive::Torus {
                    frame: axis,
                    major,
                    minor,
                }),
            ) = (a, b)
            else {
                panic!("a sphere and a torus")
            };
            let c = frame.origin[0] - axis.origin[0];
            let arc = |rho: f64, z: f64| {
                let cos = (rho * rho + c * c + z * z - radius * radius) / (2.0 * rho * c);
                2.0 * rho * cos.clamp(-1.0, 1.0).acos()
            };
            // z = minor·sin u and ρ = major + minor·cos u·sin v take the roots off the ends.
            let got = gauss(-FRAC_PI_2, FRAC_PI_2, 48, |u, k| {
                let half = minor * u.cos();
                k * half
                    * gauss(-FRAC_PI_2, FRAC_PI_2, 48, |v, k| {
                        k * half * v.cos() * arc(major + half * v.sin(), minor * u.sin())
                    })
            });
            let want = exact.intersection_volume.unwrap();
            assert!((got - want).abs() < 1e-7 * want, "{got} against {want}");
        }
    }

    /// Cut level at z, the drafted plate is a plate `t·z` shorter, whole, holed or notched. Its
    /// volume is the integral of that section, and its sides' area that of the section's outline,
    /// with the leaning side `√(1 + t²)` times as high.
    #[test]
    fn a_side_drafted_into_a_hole_is_its_level_sections_added_up() {
        let ([w, d, h], cx, r) = ([33.0, 19.0, 9.0], 6.5, 3.0);
        for past in [-0.6, 0.0, 0.6] {
            let t: f64 = (cx + past * r) / h;
            let slant = (1.0 + t * t).sqrt();
            // The plan and the outline of the section at z, the leaning side's part apart.
            let section = |z: f64| {
                let (long, e) = (w - t * z, cx - t * z);
                if e >= r {
                    let rim = 2.0 * long + d + TAU * r;
                    return (long * d - PI * r * r, rim, d);
                }
                let (plan, area) = notch([long, d, 1.0], r, e);
                let lean = d - 2.0 * (r * r - e * e).sqrt();
                (plan, area - 2.0 * plan - lean, lean)
            };
            let reach = (cx - r) / t;
            let over = |g: &dyn Fn(f64) -> f64| {
                // The section's outline starts into the hole as a square root.
                gauss(0.0, reach, 4, |z, k| k * g(z))
                    + gauss(0.0, (h - reach).sqrt(), 64, |q, k| {
                        k * 2.0 * q * g(reach + q * q)
                    })
            };
            let volume = over(&|z| section(z).0);
            let sides = over(&|z| section(z).1 + slant * section(z).2);
            let ends = section(0.0).0 + section(h).0;
            meets(leaned([w, d, h], cx, r, t), (volume, sides + ends));
        }
    }

    /// The edit each case asks for, done by hand to the hole or the side its point names, leaves
    /// the solid the case wants: the same points of a grid lie in both.
    #[test]
    fn each_edit_leaves_the_solid_its_case_wants() {
        let families: [fn(&mut Rng) -> FeatureDraw; 4] = [
            hole_moved_through_a_side,
            hole_grown_through_a_side,
            holes_moved_together,
            side_drafted_into_a_hole,
        ];
        let mut r = Rng::new(7);
        for (family, i) in (0..4).flat_map(|k| (0..8).map(move |i| (k, i))) {
            r.at_case(i);
            let (base, f, want, _) = families[family](&mut r);
            let (lo, hi) = oracle::bounds(&base.clone().into()).unwrap();
            assert_eq!(lo, [0.0; 3]);
            let Primitive::Extrude { profile, .. } = base else {
                panic!("a plate")
            };
            let mut holes: Vec<([f64; 2], f64)> = profile.loops[1..]
                .iter()
                .map(|l| match l[0] {
                    Seg::Arc { center, radius, .. } => (center, radius),
                    _ => panic!("a round hole"),
                })
                .collect();
            let p = f.points[0];
            assert!(p[2] > 0.0 && p[2] < hi[2]);
            let (c, rad) = &mut holes[0];
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            // How far in the side x = 0 stands at a point.
            let side = |q: Vec3| {
                f.pull.map_or(0.0, |(o, d)| {
                    (0..3).map(|k| (q[k] - o[k]) * d[k]).sum::<f64>() * f.size.tan()
                })
            };
            if f.act == Act::Draft {
                assert!(p[0] == 0.0 && y.abs() > *rad);
            } else {
                // The point is on the hole's wall and clear of every quarter turn, where a kernel
                // may part the wall. Its normal points at the axis, so an offset shrinks the hole.
                assert!((x.hypot(y) - *rad).abs() < 1e-12);
                assert!((2.0 * y.atan2(x)).sin().abs() > 0.5);
                *rad -= f.size;
                if let Some(m) = f.matrix {
                    *c = [c[0] + m[0][3], c[1] + m[1][3]];
                }
            }
            if family < 2 {
                // The hole breaks out midway along each side in turn.
                let [w, d, h] = hi;
                let (x, y) = [(0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 1.0)][i % 4];
                let near = |t: f64| t + (0.5 - t) * 1e-3;
                let q = [w * near(x), d * near(y), h / 2.0];
                assert!(!oracle::contains(&want, q), "case {i} of family {family}");
            }
            for k in 0..60 * 60 * 5 {
                let at = [k % 60, k / 60 % 60, k / 3600];
                let step = [60.0, 60.0, 5.0];
                let q = [0, 1, 2].map(|j| hi[j] * (at[j] as f64 + 0.37) / step[j]);
                let kept = q[0] > side(q)
                    && holes
                        .iter()
                        .all(|(c, r)| (q[0] - c[0]).hypot(q[1] - c[1]) > *r);
                let wanted = oracle::contains(&want, q);
                assert_eq!(kept, wanted, "case {i} of family {family} at {q:?}");
            }
        }
    }

    /// The corner or the apex lies on the wall and the rest of the solid clear of it.
    #[test]
    fn a_corner_and_an_apex_touch_the_wall_at_one_point() {
        let far = |p: Vec3, q: Vec3| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
        let mut r = Rng::new(9);
        for i in 0..50 {
            r.at_case(i);
            for inside in [true, false] {
                let (a, b, exact) = if inside {
                    box_corner_on_a_sphere_from_inside(&mut r)
                } else {
                    box_corner_on_a_sphere_from_outside(&mut r)
                };
                let (
                    Shape::Prim(Primitive::Sphere {
                        frame: ball,
                        radius,
                    }),
                    Shape::Prim(Primitive::Box { frame, size }),
                ) = (a, b)
                else {
                    panic!("a ball and a box")
                };
                let mut gaps: Vec<f64> = (0..8)
                    .map(|k| {
                        let c = [0, 1, 2].map(|j| if k >> j & 1 == 1 { size[j] } else { 0.0 });
                        let gap = far(at_frame(&frame, c), ball.origin) - radius;
                        if inside { -gap } else { gap }
                    })
                    .collect();
                gaps.sort_by(f64::total_cmp);
                assert!(gaps[0].abs() < 1e-12 && gaps[1] > 1e-3, "{gaps:?}");
                // From inside the two share the box, so no distance is stated.
                assert_eq!(exact.distance, (!inside).then_some(0.0));
                let shared = if inside { size.iter().product() } else { 0.0 };
                assert_eq!(exact.intersection_volume, Some(shared));
            }
            let (a, b, _) = cone_apex_on_a_cylinder_from_inside(&mut r);
            let (
                Shape::Prim(Primitive::Cylinder {
                    frame,
                    radius,
                    height,
                }),
                Shape::Prim(Primitive::Cone {
                    frame: cone,
                    bottom,
                    top,
                    height: long,
                }),
            ) = (a, b)
            else {
                panic!("a cylinder and a cone")
            };
            assert_eq!(top, 0.0);
            let mid = at_frame(&frame, [0.0, 0.0, height / 2.0]);
            let apex = at_frame(&cone, [0.0, 0.0, long]);
            assert!(far(cone.origin, mid) < 1e-12);
            assert!((far(apex, mid) - radius).abs() < 1e-12);
            assert!((0..3).map(|k| cone.z[k] * frame.z[k]).sum::<f64>().abs() < 1e-12);
            assert!(bottom < radius && bottom < height / 2.0);
        }
    }

    /// A turn moves every point off the axis round a circle, and circles add nothing to the Euler
    /// characteristic `b₀ − b₁ + b₂`. So that of the closed set is the number of points where the
    /// profile touches the axis, and that of the interior, which has none, is zero.
    #[test]
    fn a_cavity_s_betti_numbers_count_the_points_on_its_axis() {
        let mut r = Rng::new(11);
        for i in 0..3 {
            r.at_case(i);
            let (a, _, exact) = cavity_touching_a_face(&mut r);
            let Shape::Prim(Primitive::Revolve { profile, .. }) = a else {
                panic!("a turned block")
            };
            let on_axis = profile.loops[0]
                .iter()
                .filter(|s| match s {
                    Seg::Line { a, .. } => a[0] == 0.0,
                    // The ball's arc starts at its top, where the line before it ends.
                    Seg::Arc {
                        center,
                        radius,
                        start,
                        ..
                    } => (center[0] + radius * start.cos()).abs() < 1e-12,
                    _ => panic!("a line or an arc"),
                })
                .count();
            let euler = |b: Option<[u64; 3]>| {
                let b = b.unwrap();
                assert_eq!(b[0], 1);
                b[0] as i64 - b[1] as i64 + b[2] as i64
            };
            assert_eq!(on_axis, [1, 2, 2][i]);
            assert_eq!(euler(exact.betti_a), on_axis as i64);
            assert_eq!(euler(exact.betti_a_interior), 0);
        }
    }
}
