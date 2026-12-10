import { describe, expect, it } from 'vitest'
import { boxOf, framing, HOME, sectionPlane, sectionQuad } from './scan'
import { sectionFor, sectionOf } from './section'
import type { Vec3 } from './vec'

const FRAME = { lo: [0, 0, 0] as Vec3, hi: [10, 8, 6] as Vec3 }
const kept = (plane: number[], p: Vec3) =>
  plane[0]! * p[0] + plane[1]! * p[1] + plane[2]! * p[2] >= plane[3]!

describe('sectionPlane', () => {
  it('cuts through the frame’s centre', () => {
    for (const axis of [0, 1, 2] as const) {
      const centre: Vec3 = [5, 4, 3]
      expect(kept(sectionPlane(axis, FRAME), centre)).toBe(true)
      const off = [...centre] as Vec3
      off[axis] += 1e-6
      const back = [...centre] as Vec3
      back[axis] -= 1e-6
      expect(kept(sectionPlane(axis, FRAME), off)).not.toBe(kept(sectionPlane(axis, FRAME), back))
    }
  })

  it('keeps the half away from where the view opens', () => {
    const cp = Math.cos(HOME.pitch)
    const toward: Vec3 = [cp * Math.cos(HOME.yaw), cp * Math.sin(HOME.yaw), Math.sin(HOME.pitch)]
    for (const axis of [0, 1, 2] as const) {
      const near: Vec3 = [5, 4, 3]
      near[axis] += Math.sign(toward[axis]) * 2
      expect(kept(sectionPlane(axis, FRAME), near)).toBe(false)
    }
  })
})

describe('a section across a plane the case gives', () => {
  const plane = { origin: [2, 3, 1] as Vec3, normal: [0, 0, 2] as Vec3 }
  it('cuts at the plane, not through the frame’s centre', () => {
    const p = sectionPlane(plane, FRAME)
    expect(Math.hypot(p[0]!, p[1]!, p[2]!)).toBeCloseTo(1)
    expect(kept(p, [5, 4, 1 + 1e-6])).not.toBe(kept(p, [5, 4, 1 - 1e-6]))
  })

  it('lays the cut face on the plane, reaching past the frame', () => {
    const q = sectionQuad(plane, FRAME)
    for (let i = 2; i < q.length; i += 3) expect(q[i]).toBeCloseTo(1)
    const xs = Array.from(q).filter((_, i) => i % 3 === 0)
    expect(Math.min(...xs)).toBeLessThan(0)
    expect(Math.max(...xs)).toBeGreaterThan(10)
  })

  it('is taken before the test’s axis', () => {
    expect(sectionFor('modify/shell', plane)).toBe(plane)
    expect(sectionFor('modify/shell', null)).toBe(1)
    expect(sectionFor('booleans/touching/void-touching-the-skin', null)).toBe(1)
  })
})

describe('framing', () => {
  it('centres the view on a box and zooms in on a small one', () => {
    const b = boxOf([1, 1, 1, 2, 2, 2])!
    const v = framing(HOME, FRAME, b)
    expect(v.zoom).toBeGreaterThan(1)
    expect(v.yaw).toBe(HOME.yaw)
    expect(boxOf([])).toBeNull()
  })
})

describe('sectionOf', () => {
  it('cuts a shell and leaves a test with nothing hidden whole', () => {
    expect(sectionOf('modify/shell')).toBe(1)
    expect(sectionOf('modify/shell-l-prism-open-at-its-step')).toBe(2)
    expect(sectionOf('booleans/overlap/cone-and-box')).toBeNull()
  })
})
