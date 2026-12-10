import { describe, expect, it } from 'vitest'
import { flawsOf, flawWords } from './flaws'
import type { Shape } from './glb'

type P = [number, number, number]

// Triangles each with vertices of their own, as a drawing gives each face its own, and the face
// each lies on.
function shape(tris: [P, P, P][], faceOf: (i: number) => number = i => i): Shape {
  const positions = Float32Array.from(tris.flat(2))
  return {
    positions,
    normals: new Float32Array(positions.length),
    triangles: Uint32Array.from(tris.flatMap((_, i) => [i * 3, i * 3 + 1, i * 3 + 2])),
    edges: new Float32Array(0),
    faces: Uint32Array.from(tris.flatMap((_, i) => [faceOf(i), faceOf(i), faceOf(i)])),
  }
}

const [o, x, y, z]: P[] = [
  [0, 0, 0],
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
]
// A closed tetrahedron, wound outward.
const TETRA: [P, P, P][] = [
  [o, y, x],
  [o, x, z],
  [o, z, y],
  [x, y, z],
]

describe('flawsOf', () => {
  it('finds nothing on a closed surface once each face’s own vertices are welded', () => {
    const f = flawsOf(shape(TETRA))
    expect([f.open, f.overused, f.folded]).toEqual([0, 0, 0])
    expect(f.segments.length).toBe(0)
  })

  it('finds the open edges round a missing face, and an edge three faces use', () => {
    const open = flawsOf(shape(TETRA.slice(0, 3)))
    expect(open.open).toBe(3)
    expect(open.segments.length).toBe(18)
    const fin: [P, P, P] = [o, x, [0.5, -1, 0.5]]
    expect(flawsOf(shape([...TETRA, fin])).overused).toBe(1)
  })

  it('finds a face folded back on itself, and leaves a sharp edge between faces alone', () => {
    // Two triangles of one face sharing o–x, turned 150° apart.
    const a = Math.PI / 6
    const folded: [P, P, P][] = [
      [o, x, [0, 1, 0]],
      [x, o, [0, Math.cos(a), Math.sin(a)]],
    ]
    expect(flawsOf(shape(folded, () => 0)).folded).toBe(1)
    expect(flawsOf(shape(folded)).folded).toBe(0)
  })
})

describe('flawWords', () => {
  it('names each kind there is', () => {
    expect(flawWords({ open: 3, overused: 0, folded: 2, segments: new Float32Array(0) })).toBe(
      '3 open, 2 folded edges',
    )
    expect(flawWords({ open: 0, overused: 0, folded: 0, segments: new Float32Array(0) })).toBe('')
  })
})
