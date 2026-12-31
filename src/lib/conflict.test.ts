import { expect, it } from 'vitest'
import { parse } from './conflict'

it('splits conflicts and keeps everything else', () => {
  const p = parse('a\n<<<<<<< HEAD\nours\n||||||| base\nold\n=======\ntheirs\n>>>>>>> topic\nz\n')
  expect(p).toEqual([{ kind: 'text', lines: ['a'] }, { kind: 'clash', ours: ['ours'], base: ['old'], theirs: ['theirs'], a: 'HEAD', b: 'topic' }, { kind: 'text', lines: ['z', ''] }])
})
it('leaves broken markers alone', () => {
  const s = 'x\n<<<<<<< HEAD\nours\n=======\n'
  expect(parse(s)).toEqual([{ kind: 'text', lines: s.split('\n') }])
})
