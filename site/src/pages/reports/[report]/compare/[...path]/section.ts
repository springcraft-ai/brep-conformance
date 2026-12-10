import type { Plane } from '@/data/results'

export type Axis = 0 | 1 | 2

// A cut across one of the world's axes through the middle of the drawing, or across a plane the
// case itself gives.
export type Section = Axis | Plane

// The tests whose results hold walls, voids or parts that their outside hides, each with the axis
// its section is cut across: y through a turned part's axis or down a box's walls, z across an L
// drawn in x and y and pushed along z. A turned boolean's case gives its own plane, taken first.
export const SECTIONS: Record<string, Axis> = {
  'booleans/overlap/solid-inside-solid': 1,
  'booleans/overlap/solid-with-a-void': 1,
  'booleans/touching/ball-in-a-ring-tube-along-a-meridian': 1,
  'booleans/touching/sphere-in-a-cone': 1,
  'booleans/touching/sphere-in-a-cylinder': 1,
  'booleans/touching/void-touching-the-skin': 1,
  'modify/shell': 1,
  'modify/shell-after-fillet': 1,
  'modify/shell-at-its-limit': 1,
  'modify/shell-ball-or-cone': 1,
  'modify/shell-frustum': 1,
  'modify/shell-l-prism-open-at-its-step': 2,
  'modify/shell-open-at-two-faces': 1,
  'modify/shell-rounded-box': 1,
  'modify/shell-rounded-puck': 1,
  'modify/thicken-faces': 1,
  'parts/housings/enclosure': 1,
}

export function sectionOf(test: string): Axis | null {
  return SECTIONS[test] ?? null
}

// The cut a case's drawing offers: the case's own plane where it gives one, else its test's axis.
export function sectionFor(test: string, plane: Plane | null): Section | null {
  return plane ?? sectionOf(test)
}
