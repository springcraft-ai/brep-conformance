import type { CSSProperties } from 'react'
import { gradeLabel } from '@/components/Grade'
import { GRADES, type Grade } from '@/data/results'
import { drawn, passBand, type Counts } from './model'
import './bar.css'

// A share of cases per grade, best first, as one bar of blocks. Blocks are proportional; the label
// carries the counts for anyone not reading colour. Each block's fill starts after the share of
// FILL_MS the blocks before it take up, so a bar that animates fills left to right.
const FILL_MS = 1100

export function TierBar({
  counts,
  label,
  thin,
  href,
  each,
}: {
  counts: Counts
  label: string
  thin?: boolean
  // Makes each segment a link, to that grade's cases; its own card then names it, not a title.
  href?: (grade: Grade) => string
  // A block for every grade, where the leaderboard draws 1e-6 with 1e-5 and 1e-3 with the fails.
  // Either way every pass, by refusal too, is one block in the pass colour.
  each?: boolean
}) {
  counts = each ? passBand(counts) : drawn(counts)
  const total = counts.reduce((a, b) => a + b, 0)
  const before = counts.map((_, i) => counts.slice(0, i).reduce((a, b) => a + b, 0))
  const fill = (i: number) =>
    ({
      flexGrow: counts[i],
      flexBasis: 0,
      '--fill-at': `${Math.round((before[i]! / total) * FILL_MS)}ms`,
    }) as CSSProperties
  return (
    // With links it is a group of them, since an image may not hold controls.
    <span
      className={`hm-bar${thin ? ' hm-bar--thin' : ''}`}
      role={href ? 'group' : 'img'}
      aria-label={label}
    >
      {GRADES.map((g, i) =>
        !counts[i] ? null : href ? (
          <a
            key={g}
            className="hm-bar__seg"
            data-grade={g}
            href={href(g)}
            aria-label={`${gradeLabel(g)}: ${counts[i]!.toLocaleString('en-US')} of ${total.toLocaleString('en-US')} cases, list them`}
            style={fill(i)}
          />
        ) : (
          <span
            key={g}
            className="hm-bar__seg"
            data-grade={g}
            style={fill(i)}
            title={total ? `${gradeLabel(g)}: ${counts[i]} of ${total}` : undefined}
          />
        ),
      )}
    </span>
  )
}
