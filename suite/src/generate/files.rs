//! Cases whose input is a STEP file written by hand, in `suite/fixtures/step/`: what the suite's
//! own writer never puts in a file. A slab whose top is a B-spline surface, written with a loose
//! uncertainty and edges a little off its faces, read and then blended; the same top as each kind
//! of B-spline surface; an assembly placing one part twice; loose curved faces to sew; and files a
//! reader must take with care: a ball bounded only at its poles, an edge through a pole, bounds
//! flagged against their edges, conic edges, a zero-length edge, and a void outside its shell.

use super::cuts::{beyond, frame_box};
use super::*;
use crate::generate::{Fixture, ReadAs};

fn unit(v: Vec3) -> Vec3 {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / n, v[1] / n, v[2] / n]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn plus(a: Vec3, b: Vec3, s: f64) -> Vec3 {
    [a[0] + s * b[0], a[1] + s * b[1], a[2] + s * b[2]]
}

/// A case reading `text` as the solid `a`, whose volume and area are given.
fn read(
    name: &'static str,
    text: &'static str,
    how: ReadAs,
    a: Shape,
    volume: f64,
    area: f64,
    test: &'static str,
) -> Drawn {
    let exact = Exact {
        result_volume: Some(volume),
        result_area: Some(area),
        variant: Some(test),
        fixture: Some(Fixture {
            name,
            text,
            read: how,
            volume,
            area,
            betti: None,
            feature: None,
        }),
        ..Default::default()
    };
    (a.clone(), a, exact)
}

/// A case whose file the kernel must refuse to take, or, flagged, take and find invalid.
fn refused(
    name: &'static str,
    text: &'static str,
    how: ReadAs,
    a: Shape,
    test: &'static str,
) -> Drawn {
    let exact = Exact {
        variant: Some(test),
        fixture: Some(Fixture {
            name,
            text,
            read: how,
            volume: f64::NAN,
            area: f64::NAN,
            betti: None,
            feature: None,
        }),
        ..Default::default()
    };
    (a.clone(), a, exact)
}

fn axis_box(lo: Vec3, hi: Vec3) -> Primitive {
    frame_box(&Frame::at([0.0; 3]), lo, hi)
}

// ---------------------------------------------------------------------------------------------
// The slab: [0, 20]² under the plane z = 5 + x/10 + y/20.

/// The slab's top's outward unit normal.
fn slab_up() -> Vec3 {
    unit([-0.1, -0.05, 1.0])
}

/// The slab as what holds the sample points: a box cut by the half-space under its top.
fn slab() -> Shape {
    let under = beyond([0.0, 0.0, 5.0], slab_up().map(|x| -x), 0.0, 100.0);
    Shape::bool(
        Op::Intersection,
        axis_box([0.0; 3], [20.0, 20.0, 20.0]),
        under,
    )
}

/// The slab's volume and area: its top is a plane over the whole square.
fn slab_measures() -> (f64, f64) {
    // Sides: under 5 + x/10 at y = 0, 6 + x/10 at y = 20, 5 + y/20 at x = 0, 7 + y/20 at x = 20.
    let sides = 120.0 + 140.0 + 110.0 + 150.0;
    (2600.0, 400.0 + 400.0 * 1.0125f64.sqrt() + sides)
}

/// The front top edge, from (0, 0, 5) to (20, 0, 7): its direction, its length, and the angle φ
/// between the outward normals of the faces it joins, `cos φ = 0.05/√1.0125`.
fn front_edge() -> (Vec3, f64, f64) {
    let phi = (dot([0.0, -1.0, 0.0], slab_up())).acos();
    (unit([1.0, 0.0, 0.1]), 20.0 * 1.01f64.sqrt(), phi)
}

/// Where a blend of the front top edge leaves each face, `t` from the edge square to it, and the
/// half-space of the slab's side of the plane through both: the points it keeps, and its frame.
fn cut_back(t: f64) -> (Vec3, Vec3, Primitive) {
    let (e, _, _) = front_edge();
    let (nf, nt) = ([0.0, -1.0, 0.0], slab_up());
    let corner = [0.0, 0.0, 5.0];
    // Into each face, square to the edge.
    let uf = unit(cross(e, nf));
    let ut = unit(cross(nt, e));
    let (tf, tt) = (plus(corner, uf, t), plus(corner, ut, t));
    let m = unit([nf[0] + nt[0], nf[1] + nt[1], nf[2] + nt[2]]);
    let f = Frame {
        origin: tf,
        x: e,
        y: cross(m, e),
        z: m,
    };
    (
        tf,
        tt,
        frame_box(&f, [-100.0, -100.0, -100.0], [100.0, 100.0, 0.0]),
    )
}

/// The slab's front top edge rounded `r`: the slab's points under the plane through the round's
/// tangent lines, or in its cylinder.
fn rounded_slab(r: f64) -> (Shape, Vec3) {
    let (e, _, phi) = front_edge();
    let (tf, _, keep) = cut_back(r * (phi / 2.0).tan());
    let centre = plus(tf, [0.0, -1.0, 0.0], -r);
    let x = unit(cross(e, [0.0, -1.0, 0.0]));
    let rod = Primitive::Cylinder {
        frame: Frame {
            origin: plus(centre, e, -5.0),
            x,
            y: cross(e, x),
            z: e,
        },
        radius: r,
        height: 35.0,
    };
    (
        Shape::bool(Op::Intersection, slab(), Shape::bool(Op::Union, keep, rod)),
        centre,
    )
}

fn slab_case(test: &'static str) -> (Shape, f64, f64, Exact) {
    let (v, s) = slab_measures();
    let mut exact = read(
        "slab-with-spline-top.stp",
        fixture_text!("slab-with-spline-top.stp"),
        ReadAs::Solid,
        slab(),
        v,
        s,
        test,
    )
    .2;
    exact.result_volume = None;
    exact.result_area = None;
    (slab(), v, s, exact)
}

const BLEND: &str = "step/blend-a-read-solid";

/// The slab the blends read, read alone: its top a degree-1 B-spline surface lying exactly in the
/// plane, the file's uncertainty 10⁻⁵ and its edges' lines up to 10⁻⁵ off the faces they bound.
/// It blends nothing, so it is one more kind of spline surface read.
pub(super) fn slab_read(_r: &mut Rng) -> Drawn {
    let (a, v, s, mut exact) = slab_case(KINDS);
    exact.result_volume = Some(v);
    exact.result_area = Some(s);
    (a.clone(), a, exact)
}

/// The slab read, its front top edge rounded 1. The round is a cylinder along the straight edge
/// between two planes, cut off by the slab's parallel sides at x = 0 and 20, so it takes
/// `(tan(φ/2) − φ/2)·r²` of section along the edge's length `20√1.01`. Each face loses a strip
/// `r·tan(φ/2)` wide along that length, the round's face has width `r·φ`, and each side loses
/// the section seen aslant, `√1.01` times its area.
pub(super) fn slab_rounded(_r: &mut Rng) -> Drawn {
    let (a, v, s, mut exact) = slab_case(BLEND);
    let (_, len, phi) = front_edge();
    let r = 1.0;
    let section = r * r * ((phi / 2.0).tan() - phi / 2.0);
    let strip = r * (phi / 2.0).tan();
    exact.result_volume = Some(v - section * len);
    exact.result_area =
        Some(s - 2.0 * strip * len + r * phi * len - 2.0 * section * 1.01f64.sqrt());
    let fx = exact.fixture.as_mut().unwrap();
    fx.feature = Some(Feature {
        act: Act::Fillet,
        points: vec![[10.0, 0.0, 6.0]],
        size: r,
        pull: None,
        radii: vec![],
        matrix: None,
    });
    let (b, _) = rounded_slab(r);
    (a, b, exact)
}

/// The slab read, its front top edge chamfered 1: a triangle of legs 1 at the angle `π − φ`
/// along the edge, `½·sin φ` of section, its face `2·cos(φ/2)` wide.
pub(super) fn slab_chamfered(_r: &mut Rng) -> Drawn {
    let (a, v, s, mut exact) = slab_case(BLEND);
    let (_, len, phi) = front_edge();
    let section = 0.5 * phi.sin();
    exact.result_volume = Some(v - section * len);
    exact.result_area =
        Some(s - 2.0 * len + 2.0 * (phi / 2.0).cos() * len - 2.0 * section * 1.01f64.sqrt());
    let fx = exact.fixture.as_mut().unwrap();
    fx.feature = Some(Feature {
        act: Act::Chamfer,
        points: vec![[10.0, 0.0, 6.0]],
        size: 1.0,
        pull: None,
        radii: vec![],
        matrix: None,
    });
    let (_, _, keep) = cut_back(1.0);
    (a, Shape::bool(Op::Intersection, slab(), keep), exact)
}

const KINDS: &str = "step/read-each-kind-of-spline-surface";

fn slab_top_as(name: &'static str, text: &'static str) -> Drawn {
    let (v, s) = slab_measures();
    read(name, text, ReadAs::Solid, slab(), v, s, KINDS)
}

/// The slab's top as a Bézier surface of degree 2.
pub(super) fn slab_bezier(_r: &mut Rng) -> Drawn {
    slab_top_as("slab-top-bezier.stp", fixture_text!("slab-top-bezier.stp"))
}

/// The slab's top as a uniform B-spline surface of degree 1, its knots left to the kind.
pub(super) fn slab_uniform(_r: &mut Rng) -> Drawn {
    slab_top_as(
        "slab-top-uniform.stp",
        fixture_text!("slab-top-uniform.stp"),
    )
}

/// The slab's top as a quasi-uniform B-spline surface of degree 2 on four rows each way.
pub(super) fn slab_quasi_uniform(_r: &mut Rng) -> Drawn {
    slab_top_as(
        "slab-top-quasi-uniform.stp",
        fixture_text!("slab-top-quasi-uniform.stp"),
    )
}

/// The slab's top as a clamped B-spline surface whose first two rows of control points are one
/// row, so it stands still along its first edge: the surface is still the whole square of plane.
pub(super) fn slab_still_row(_r: &mut Rng) -> Drawn {
    slab_top_as(
        "slab-top-still-row.stp",
        fixture_text!("slab-top-still-row.stp"),
    )
}

// ---------------------------------------------------------------------------------------------
// An assembly: a 10 × 20 × 30 block, and a post of radius 5 and height 10 stood 40 up and laid
// along −y at x = 50.

fn assembly() -> Shape {
    let block = axis_box([0.0; 3], [10.0, 20.0, 30.0]);
    let stood = Primitive::Cylinder {
        frame: Frame::at([0.0, 0.0, 40.0]),
        radius: 5.0,
        height: 10.0,
    };
    let laid = Primitive::Cylinder {
        frame: Frame {
            origin: [50.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 0.0, 1.0],
            z: [0.0, -1.0, 0.0],
        },
        radius: 5.0,
        height: 10.0,
    };
    Shape::bool(Op::Union, Shape::bool(Op::Union, block, stood), laid)
}

const ASSEMBLY: &str = "step/read-an-assembly";

/// The assembly read as one solid of three pieces: `6000 + 2·250π`, its area `2200 + 2·150π`.
pub(super) fn assembly_read(_r: &mut Rng) -> Drawn {
    let (a, b, mut exact) = read(
        "assembly-block-and-two-posts.stp",
        fixture_text!("assembly-block-and-two-posts.stp"),
        ReadAs::Solid,
        assembly(),
        6000.0 + 500.0 * PI,
        2200.0 + 300.0 * PI,
        ASSEMBLY,
    );
    exact.fixture.as_mut().unwrap().betti = Some([3, 0, 0]);
    (a, b, exact)
}

/// The same assembly, its third instance, the laid post, naming a part the file does not hold:
/// refused, or read as the block and the stood post it holds, `6000 + 250π` with area
/// `2200 + 150π` in two pieces.
pub(super) fn assembly_missing_part(_r: &mut Rng) -> Drawn {
    let held = Shape::bool(
        Op::Union,
        axis_box([0.0; 3], [10.0, 20.0, 30.0]),
        Primitive::Cylinder {
            frame: Frame::at([0.0, 0.0, 40.0]),
            radius: 5.0,
            height: 10.0,
        },
    );
    let (a, b, mut exact) = read(
        "assembly-naming-a-missing-part.stp",
        fixture_text!("assembly-naming-a-missing-part.stp"),
        ReadAs::HeldOrRefused,
        held,
        6000.0 + 250.0 * PI,
        2200.0 + 150.0 * PI,
        ASSEMBLY,
    );
    exact.fixture.as_mut().unwrap().betti = Some([2, 0, 0]);
    (a, b, exact)
}

// ---------------------------------------------------------------------------------------------
// Loose curved faces to sew.

const SEW: &str = "modify/sew-curved-faces";

fn lens(height: f64) -> Primitive {
    Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![vec![
                Seg::Conic {
                    a: [-1.0, 0.0],
                    apex: [0.0, -3.0],
                    b: [1.0, 0.0],
                    w: 1.0,
                },
                Seg::Conic {
                    a: [1.0, 0.0],
                    apex: [0.0, 3.0],
                    b: [-1.0, 0.0],
                    w: 1.0,
                },
            ]],
        },
        height,
    }
}

/// A ball of radius 5 as one rational face closing on its seam and at its poles.
pub(super) fn sew_ball(_r: &mut Rng) -> Drawn {
    read(
        "ball-as-one-face.stp",
        fixture_text!("ball-as-one-face.stp"),
        ReadAs::Sewn(SEW_TOLERANCE),
        sphere([0.0; 3], 5.0).into(),
        500.0 * PI / 3.0,
        100.0 * PI,
        SEW,
    )
}

/// A cone of radius 5 and height 10 as one rational face closing at its apex, and its base.
pub(super) fn sew_cone(_r: &mut Rng) -> Drawn {
    read(
        "cone-as-one-face-and-its-base.stp",
        fixture_text!("cone-as-one-face-and-its-base.stp"),
        ReadAs::Sewn(SEW_TOLERANCE),
        cone(Frame::at([0.0; 3]), 5.0, 0.0, 10.0).into(),
        250.0 * PI / 3.0,
        25.0 * PI + 5.0 * PI * 125f64.sqrt(),
        SEW,
    )
}

/// A prism 1 high on a lens of two parabolic arcs `y = ±1.5(1 − x²)`, which share both ends and
/// must stay two edges: the lens is `4/3·3 = 4`, each arc `(3√10 + asinh 3)/3` long.
pub(super) fn sew_lens(_r: &mut Rng) -> Drawn {
    let arc = (3.0 * 10f64.sqrt() + 3f64.asinh()) / 3.0;
    read(
        "lens-prism-faces.stp",
        fixture_text!("lens-prism-faces.stp"),
        ReadAs::Sewn(SEW_TOLERANCE),
        lens(1.0).into(),
        4.0,
        8.0 + 2.0 * arc,
        SEW,
    )
}

/// Two unit squares 1 apart, facing away from each other: they bound no solid.
pub(super) fn sew_two_squares(_r: &mut Rng) -> Drawn {
    refused(
        "two-squares-apart.stp",
        fixture_text!("two-squares-apart.stp"),
        ReadAs::Unsewn(SEW_TOLERANCE),
        axis_box([0.0; 3], [1.0; 3]).into(),
        SEW,
    )
}

// ---------------------------------------------------------------------------------------------
// Files a reader must take with care.

/// A ball of radius 5 written as one spherical face bounded only by a vertex loop at each pole.
pub(super) fn ball_bounded_at_poles(_r: &mut Rng) -> Drawn {
    read(
        "ball-bounded-at-its-poles.stp",
        fixture_text!("ball-bounded-at-its-poles.stp"),
        ReadAs::Solid,
        sphere([0.0; 3], 5.0).into(),
        500.0 * PI / 3.0,
        100.0 * PI,
        "step/read-a-sphere-bounded-at-its-poles",
    )
}

fn half_ball() -> Shape {
    Shape::bool(
        Op::Intersection,
        sphere([0.0; 3], 5.0),
        axis_box([0.0, -10.0, -10.0], [10.0, 10.0, 10.0]),
    )
}

/// Half a ball of radius 5, its rim a great circle through both of its sphere's poles.
pub(super) fn half_ball_rim_through_poles(_r: &mut Rng) -> Drawn {
    read(
        "half-ball-rim-through-the-poles.stp",
        fixture_text!("half-ball-rim-through-the-poles.stp"),
        ReadAs::Solid,
        half_ball(),
        250.0 * PI / 3.0,
        75.0 * PI,
        "step/read-an-edge-through-a-pole",
    )
}

/// The same half ball, each face's bound flagged false and its edge used the other way round,
/// which says the same.
pub(super) fn half_ball_bounds_flagged(_r: &mut Rng) -> Drawn {
    read(
        "half-ball-bounds-flagged-false.stp",
        fixture_text!("half-ball-bounds-flagged-false.stp"),
        ReadAs::Solid,
        half_ball(),
        250.0 * PI / 3.0,
        75.0 * PI,
        "step/read-face-bounds-flagged-against-their-edges",
    )
}

const CONICS: &str = "step/read-parabola-and-hyperbola-edges";

/// A prism 2 high between the parabola `x = y²/4` and the line x = 4: the section is
/// `32 − 32/3 = 64/3`, the arc `4√5 + 2 asinh 2` long.
pub(super) fn parabola_prism(_r: &mut Rng) -> Drawn {
    let p = Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![vec![
                Seg::Conic {
                    a: [4.0, 4.0],
                    apex: [-4.0, 0.0],
                    b: [4.0, -4.0],
                    w: 1.0,
                },
                Seg::Line {
                    a: [4.0, -4.0],
                    b: [4.0, 4.0],
                },
            ]],
        },
        height: 2.0,
    };
    let section = 64.0 / 3.0;
    let arc = 4.0 * 5f64.sqrt() + 2.0 * 2f64.asinh();
    read(
        "parabola-prism.stp",
        fixture_text!("parabola-prism.stp"),
        ReadAs::Solid,
        p.into(),
        2.0 * section,
        2.0 * section + 2.0 * (8.0 + arc),
        CONICS,
    )
}

/// The hyperbola's parameter at the chord's ends.
const HYPERBOLA_END: f64 = 1.5;

/// A prism 2 high between the hyperbola `(2 cosh t, sinh t)`, |t| ≤ 1.5, and its chord: the
/// section is `ab(sinh T cosh T − T)`, the triangle from the centre less the sector `abT`; the arc's
/// length is the suite's quadrature. As a rational quadratic, its ends' tangents meet at
/// `(a/cosh T, 0)` and its middle weight is `cosh T`.
pub(super) fn hyperbola_prism(_r: &mut Rng) -> Drawn {
    let (a, b, t): (f64, f64, f64) = (2.0, 1.0, HYPERBOLA_END);
    // Portable, as the profile is part of the case's id.
    let (sh, ch) = (
        0.5 * (t.pexp() - (-t).pexp()),
        0.5 * (t.pexp() + (-t).pexp()),
    );
    let p = Primitive::Extrude {
        frame: Frame::at([0.0; 3]),
        profile: Profile {
            loops: vec![vec![
                Seg::Conic {
                    a: [a * ch, b * sh],
                    apex: [a / ch, 0.0],
                    b: [a * ch, -b * sh],
                    w: ch,
                },
                Seg::Line {
                    a: [a * ch, -b * sh],
                    b: [a * ch, b * sh],
                },
            ]],
        },
        height: 2.0,
    };
    let section = a * b * (sh * ch - t);
    let arc = crate::swept::integrate(
        |s: f64| (a * a * s.sinh().powi(2) + b * b * s.cosh().powi(2)).sqrt(),
        -t,
        t,
    );
    read(
        "hyperbola-prism.stp",
        fixture_text!("hyperbola-prism.stp"),
        ReadAs::Solid,
        p.into(),
        2.0 * section,
        2.0 * section + 2.0 * (2.0 * b * sh + arc),
        CONICS,
    )
}

/// A 10 × 20 × 30 box with a zero-length edge between two vertices at one corner.
pub(super) fn box_zero_length_edge(_r: &mut Rng) -> Drawn {
    read(
        "box-zero-length-edge.stp",
        fixture_text!("box-zero-length-edge.stp"),
        ReadAs::Solid,
        axis_box([0.0; 3], [10.0, 20.0, 30.0]).into(),
        6000.0,
        2200.0,
        "step/read-a-zero-length-edge",
    )
}

/// A box whose void, a box of the same size, lies 30 clear of it: its shells bound no solid, so
/// the file must be refused, or read as a solid the kernel's checker finds invalid. A reading as
/// the box alone, the void dropped, is a wrong answer. The measures are the outer shell's, and are
/// not judged.
pub(super) fn void_outside(_r: &mut Rng) -> Drawn {
    read(
        "void-outside-its-shell.stp",
        fixture_text!("void-outside-its-shell.stp"),
        ReadAs::Flagged,
        axis_box([0.0; 3], [10.0, 20.0, 30.0]).into(),
        6000.0,
        2200.0,
        "step/read-a-void-outside-its-shell",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_meets_both_faces_at_its_radius() {
        let (e, _, phi) = front_edge();
        let r = 1.0;
        let (tf, tt, _) = cut_back(r * (phi / 2.0).tan());
        let (_, centre) = rounded_slab(r);
        // The centre lies r inside each face, and the tangent lines lie on the planes.
        let off_top = dot([centre[0], centre[1], centre[2] - 5.0], slab_up());
        assert!((off_top + r).abs() < 1e-12, "{off_top}");
        assert!((centre[1] - r).abs() < 1e-12);
        assert!(dot([tt[0], tt[1], tt[2] - 5.0], slab_up()).abs() < 1e-12);
        assert!(tf[1].abs() < 1e-12);
        assert!(dot(e, [0.0, -1.0, 0.0]).abs() < 1e-15);
    }

    #[test]
    fn the_conic_profiles_hold_their_closed_forms() {
        let mut r = Rng::new(1);
        for draw in [parabola_prism, hyperbola_prism, sew_lens] {
            let (a, _, e) = draw(&mut r);
            let Shape::Prim(p) = a else { unreachable!() };
            let (v, s) = (e.result_volume.unwrap(), e.result_area.unwrap());
            assert!((p.volume() - v).abs() < 1e-9 * v, "{} {v}", p.volume());
            assert!((p.area() - s).abs() < 1e-9 * s, "{} {s}", p.area());
        }
    }

    #[test]
    fn every_fixture_is_in_the_fixture_folder_under_its_name() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/step");
        let mut r = Rng::new(1);
        for f in crate::generate::STEP_FAMILIES {
            let (_, _, e) = (f.draw)(&mut r);
            if let Some(fx) = e.fixture {
                let on_disk = std::fs::read_to_string(dir.join(fx.name)).unwrap();
                assert_eq!(on_disk, fx.text, "{}", fx.name);
            }
        }
    }
}
