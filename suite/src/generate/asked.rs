//! Queries on solids where the answer is degenerate or easy to get wrong: sections lying in a face
//! or a hair from a crest, the nearest point past a cone's apex, and distances across clearances,
//! between skew rods and between solids whose boxes overlap while they stay clear.

use super::cuts::frame_box;
use super::*;

fn any_origin(r: &mut Rng) -> Vec3 {
    [r.range(-5.0, 5.0), r.range(-5.0, 5.0), r.range(-5.0, 5.0)]
}

fn line(a: [f64; 2], b: [f64; 2]) -> Seg {
    Seg::Line { a, b }
}

fn polygon_prism(frame: Frame, pts: &[[f64; 2]], height: f64) -> Primitive {
    let n = pts.len();
    Primitive::Extrude {
        frame,
        profile: Profile {
            loops: vec![(0..n).map(|i| line(pts[i], pts[(i + 1) % n])).collect()],
        },
        height,
    }
}

fn sectioned(
    p: Primitive,
    at: Vec3,
    normal: Vec3,
    length: f64,
    rho: f64,
    test: &'static str,
) -> Drawn {
    let f = p.frame();
    let exact = Exact {
        section: Some(Section {
            origin: framed(&f, at).0,
            normal: framed(&f, normal).1,
            loops: 1,
            length,
            rho,
        }),
        variant: Some(test),
        ..Default::default()
    };
    (p.clone().into(), p.into(), exact)
}

/// A plane lying in a face cuts the part of the plane the solid holds: a 10 × 20 × 30 box at its
/// bottom or top, the 10 × 20 rectangle of 60 round; a step, 20 × 20 × 5 under 10 × 20 × 5, at the
/// ledge, the whole 20 × 20 outline and not the ledge alone or the upper block's section. The
/// three are taken in turn. Or, under `queries/section-through-a-cylinders-axis`, a plane lying in
/// no face: a cylinder of radius 5 and height 10 cut through its axis, which crosses its side along
/// two lines, one of them often the seam, leaving the rectangle 2r × h.
pub(super) fn section_in_face(r: &mut Rng, cylinder: bool) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let test = "queries/section-in-a-face";
    let kind = if cylinder { 3 } else { r.turn(3) };
    match kind {
        0 | 1 => {
            let z = [0.0, 30.0][kind];
            let p = Primitive::Box {
                frame: f,
                size: [10.0, 20.0, 30.0],
            };
            sectioned(p, [0.0, 0.0, z], [0.0, 0.0, 1.0], 60.0, f64::INFINITY, test)
        }
        2 => {
            // The step's side, x across and up the frame's z, run 20 along the side's normal.
            let side = Frame {
                origin,
                x: f.x,
                y: f.z,
                z: scale3(f.y, -1.0),
            };
            let pts = [
                [0.0, 0.0],
                [20.0, 0.0],
                [20.0, 5.0],
                [10.0, 5.0],
                [10.0, 10.0],
                [0.0, 10.0],
            ];
            let p = polygon_prism(side, &pts, 20.0);
            // In the step's own frame its up is y.
            sectioned(
                p,
                [0.0, 5.0, 0.0],
                [0.0, 1.0, 0.0],
                80.0,
                f64::INFINITY,
                test,
            )
        }
        _ => {
            let turn = r.range(0.0, TAU);
            let (s, c) = turn.psin_cos();
            let p = Primitive::Cylinder {
                frame: f,
                radius: 5.0,
                height: 10.0,
            };
            sectioned(
                p,
                [0.0; 3],
                [c, s, 0.0],
                40.0,
                f64::INFINITY,
                "queries/section-through-a-cylinders-axis",
            )
        }
    }
}

/// A ball of radius 5 cut along (−1, −1, 1) at 4.5 and at 4.999 from its centre, a hair below its
/// crest, taken in turn: one small circle of radius `√(25 − d²)`.
pub(super) fn section_near_crest(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let d: f64 = [4.5, 4.999][r.turn(2)];
    let s = 1.0 / 3f64.sqrt();
    let n = [-s, -s, s];
    let rho = (25.0 - d * d).sqrt();
    let p = Primitive::Sphere {
        frame: f,
        radius: 5.0,
    };
    sectioned(
        p,
        scale3(n, d),
        n,
        TAU * rho,
        rho,
        "queries/section-near-a-crest-or-touching",
    )
}

/// A cone with an apex, its base of radius 5 and its apex 10 above, and points past the apex: from
/// (6, 0, 14) the nearest point is the apex, √52 away, though the cone's surface continued past it
/// (a sheet the solid does not hold) passes √12.8 away; from (0, 0, 15) on the axis, the apex at 5.
pub(super) fn closest_past_apex(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let p = cone(f, 5.0, 0.0, 10.0);
    let apex = at_frame(&f, [0.0, 0.0, 10.0]);
    let turn = r.range(0.0, TAU);
    let (s, c) = turn.psin_cos();
    let exact = Exact {
        closest: vec![
            (
                at_frame(&f, [6.0 * c, 6.0 * s, 14.0]),
                52f64.sqrt(),
                Some(apex),
            ),
            (at_frame(&f, [0.0, 0.0, 15.0]), 5.0, Some(apex)),
        ],
        variant: Some("queries/closest-on-far-nappe-and-spindle-sheet"),
        ..Default::default()
    };
    (p.clone().into(), p.into(), exact)
}

/// Solids apart by a closed form: a dowel of radius 10 − c in a hole of radius 10 through a
/// plate, c = 0.002, 0.02 and 0.2, at c; rods of radii 1 and 1.5 crossing square with their axes 4
/// apart, at 1.5; a unit ball 6 up the axis of a ring of major radius 10 and tube 2, at √136 − 3;
/// and unit cubes corner to corner, at √2. The four pairs are taken in turn, and the dowel's three
/// clearances in turn among its cases.
pub(super) fn clearances(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let [pair, clear] = r.turns([4, 3]);
    let (a, b, gap, tunnels): (Shape, Shape, f64, u64) = match pair {
        0 => {
            let c = [0.002, 0.02, 0.2][clear];
            let plate = Primitive::Extrude {
                frame: f,
                profile: Profile {
                    loops: vec![
                        vec![
                            line([-15.0, -15.0], [15.0, -15.0]),
                            line([15.0, -15.0], [15.0, 15.0]),
                            line([15.0, 15.0], [-15.0, 15.0]),
                            line([-15.0, 15.0], [-15.0, -15.0]),
                        ],
                        circle([0.0, 0.0], 10.0, false),
                    ],
                },
                height: 5.0,
            };
            let dowel = Primitive::Cylinder {
                frame: Frame {
                    origin: at_frame(&f, [0.0, 0.0, -3.0]),
                    ..f
                },
                radius: 10.0 - c,
                height: 11.0,
            };
            (plate.into(), dowel.into(), c, 1)
        }
        1 => (
            rod(
                at_frame(&f, [-8.0, 0.0, 0.0]),
                at_frame(&f, [8.0, 0.0, 0.0]),
                1.0,
            )
            .into(),
            rod(
                at_frame(&f, [0.0, -8.0, 4.0]),
                at_frame(&f, [0.0, 8.0, 4.0]),
                1.5,
            )
            .into(),
            1.5,
            0,
        ),
        2 => (
            Primitive::Torus {
                frame: f,
                major: 10.0,
                minor: 2.0,
            }
            .into(),
            sphere(at_frame(&f, [0.0, 0.0, 6.0]), 1.0).into(),
            136f64.sqrt() - 3.0,
            1,
        ),
        _ => (
            frame_box(&f, [0.0; 3], [1.0; 3]).into(),
            frame_box(&f, [2.0, 2.0, 0.0], [3.0, 3.0, 1.0]).into(),
            2f64.sqrt(),
            0,
        ),
    };
    let exact = Exact {
        intersection_volume: Some(0.0),
        distance: Some(gap),
        betti_union: Some([2, tunnels, 0]),
        variant: Some("queries/distance-across-a-clearance-and-skew-rods"),
        ..Default::default()
    };
    (a, b, exact)
}

/// Solids whose boxes overlap while they stay clear, or that touch: an L with a 2 mm cube in its
/// notch, 1.5 from it; a cube in a closed cavity, 1 from its walls; a block over a cube, overlapping
/// it in plan, 1 above; a pin of radius 2 in a hole of radius 2, touching, and 10⁻⁴ oversize,
/// sharing `π((2 + 10⁻⁴)² − 4)·L`, about ten times what the operands' bound lets pass for nothing.
/// The five are taken in turn. Each asks `interference` too, held to the same shared volume and
/// gap.
pub(super) fn clear_inside_the_box(r: &mut Rng) -> Drawn {
    let origin = any_origin(r);
    let f = turned_frame(r, origin);
    let kind = r.turn(5);
    let (a, b, gap, shared): (Shape, Shape, f64, f64) = match kind {
        0 => {
            let pts = [
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 2.0],
                [2.0, 2.0],
                [2.0, 10.0],
                [0.0, 10.0],
            ];
            (
                polygon_prism(f, &pts, 2.0).into(),
                frame_box(&f, [3.5, 3.5, 0.0], [5.5, 5.5, 2.0]).into(),
                1.5,
                0.0,
            )
        }
        1 => (
            Shape::bool(
                Op::Difference,
                frame_box(&f, [0.0; 3], [10.0; 3]),
                frame_box(&f, [2.0; 3], [8.0; 3]),
            ),
            frame_box(&f, [3.0; 3], [7.0; 3]).into(),
            1.0,
            0.0,
        ),
        2 => (
            frame_box(&f, [0.0, 0.0, 3.0], [4.0, 4.0, 5.0]).into(),
            frame_box(&f, [2.0, 2.0, 0.0], [6.0, 6.0, 2.0]).into(),
            1.0,
            0.0,
        ),
        _ => {
            let over = [0.0, 1e-4][kind - 3];
            let plate = Primitive::Extrude {
                frame: f,
                profile: Profile {
                    loops: vec![
                        vec![
                            line([-6.0, -6.0], [6.0, -6.0]),
                            line([6.0, -6.0], [6.0, 6.0]),
                            line([6.0, 6.0], [-6.0, 6.0]),
                            line([-6.0, 6.0], [-6.0, -6.0]),
                        ],
                        circle([0.0, 0.0], 2.0, false),
                    ],
                },
                height: 8.0,
            };
            let pin = Primitive::Cylinder {
                frame: Frame {
                    origin: at_frame(&f, [0.0, 0.0, -2.0]),
                    ..f
                },
                radius: 2.0 + over,
                height: 12.0,
            };
            let ring = (2.0 + over) * (2.0 + over) - 4.0;
            (plate.into(), pin.into(), 0.0, PI * ring * 8.0)
        }
    };
    let exact = Exact {
        intersection_volume: Some(shared),
        distance: Some(gap),
        interference: true,
        variant: Some("queries/interference-inside-the-box-but-clear"),
        ..Default::default()
    };
    (a, b, exact)
}
