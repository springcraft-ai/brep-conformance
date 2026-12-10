import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { GRADES } from '@/data/results'
import { GradeLegend, gradeLabel, groupLabel, markGroups } from './Grade'

describe('grade labels', () => {
  it('names a pass by refusal in words, every other grade as it is written', () => {
    expect(gradeLabel('refused-as-required')).toBe('refused, as required')
    expect(gradeLabel('refused-as-allowed')).toBe('refused, as allowed')
    for (const g of GRADES.filter(g => !g.startsWith('refused-as-'))) expect(gradeLabel(g)).toBe(g)
  })

  it('gives both passes by refusal one mark, right after 1e-7', () => {
    const groups = markGroups()
    expect(groups[0]).toEqual(['1e-7'])
    expect(groups[1]).toEqual(['refused-as-required', 'refused-as-allowed'])
    expect(groupLabel(groups[1]!)).toBe('refused, as required or refused, as allowed')
  })

  it('keys a legend of the grades a 3.0.0 report has as before', () => {
    const html = renderToStaticMarkup(
      <GradeLegend grades={['1e-7', '1e-5', 'refused', 'timeout', 'fail']} />,
    )
    expect(html).not.toContain('as required')
    expect(html.match(/data-grade="[^"]+"/g)).toEqual([
      'data-grade="1e-7"',
      'data-grade="1e-7"',
      'data-grade="1e-5"',
      'data-grade="1e-5"',
      'data-grade="refused"',
      'data-grade="refused"',
      'data-grade="fail"',
      'data-grade="fail"',
    ])
  })
})
