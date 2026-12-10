import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { CaseChecks } from './CaseChecks'
import type { CheckView } from './index.data'

const check = (clause: string, ran: boolean, detail: string): CheckView => ({
  clause,
  ran,
  tier: ran ? 'fail' : 'not run',
  detail,
  promise: '',
  measures: [],
  counts: [],
  points: [],
  normals: [],
})

describe('CaseChecks', () => {
  it('lists a check not run apart from the failed ones, as not run with why', () => {
    const html = renderToStaticMarkup(
      <CaseChecks
        kernel="k"
        checks={[
          check('Q11', false, 'not run: the kernel has no raycast'),
          check('B2', true, 'volume off by 3'),
        ]}
      />,
    )
    expect(html.indexOf('failed on this case')).toBeLessThan(html.indexOf('B2'))
    expect(html.indexOf('B2')).toBeLessThan(html.indexOf('Checks not run'))
    expect(html.indexOf('Checks not run')).toBeLessThan(html.indexOf('Q11'))
    expect(html).toContain('data-ran="false"')
    expect(html).toContain('not run: the kernel has no raycast')
  })

  it('says nothing of checks failed where every check listed was not run', () => {
    const html = renderToStaticMarkup(
      <CaseChecks kernel="k" checks={[check('Q12', false, 'not run: the kernel has no normal')]} />,
    )
    expect(html).not.toContain('failed on this case')
    expect(html).toContain('not run: the kernel has no normal')
  })
})
