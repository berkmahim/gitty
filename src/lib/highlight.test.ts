import { expect, it } from 'vitest'
import { mark, paint, wordRange } from './highlight'

it('escapes markup from files', () => {
  expect(paint('<img onerror=x>', null)).not.toContain('<img')
  expect(paint('<img src=x onerror=alert(1)>', 'xml')).not.toContain('<img')
  expect(paint('const a = "<script>"', 'typescript')).not.toContain('<script>')
})
it('marks only the changed part, across tags and entities', () => {
  expect(wordRange('let a = 1;', 'let a = 22;')).toEqual([8, 9, 10])
  expect(wordRange('abc', 'xyz')).toBeNull()
  expect(mark('a&lt;<b>cd</b>e', 1, 3)).toBe('a<mark>&lt;</mark><b><mark>c</mark>d</b>e')
})
