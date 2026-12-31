import { describe, expect, it } from 'vitest'
import { layout } from './graph'
import type { Commit } from './types'

const c = (sha: string, ...parents: string[]) => ({ sha, parents }) as Commit

describe('layout', () => {
  it('keeps a straight history on one line', () => {
    const l = layout([c('c', 'b'), c('b', 'a'), c('a')], 'c')
    expect(l.rows.map((r) => r.lane)).toEqual([0, 0, 0])
    expect(l.lanes).toBe(1)
    expect(l.rows[2].segments).toEqual([])
  })
  it('holds lane 0 for HEAD even when another branch is newer', () => {
    const l = layout([c('x', 'a'), c('h', 'a'), c('a')], 'h')
    expect(l.rows.map((r) => r.lane)).toEqual([1, 0, 0])
    expect(l.rows[1].color).toBe(0)
    // Nothing is drawn above HEAD on its lane.
    expect(l.rows[0].segments).toEqual([expect.objectContaining({ a: 1, b: 1 })])
    // The side branch bends into the shared parent.
    expect(l.rows[1].segments).toContainEqual(expect.objectContaining({ a: 1, b: 0 }))
  })
  it('opens a lane for a merged branch and closes it at the fork', () => {
    const l = layout([c('m', 'b', 'f'), c('f', 'a'), c('b', 'a'), c('a')], 'm')
    expect(l.rows.map((r) => r.lane)).toEqual([0, 1, 0, 0])
    expect(l.rows[0].segments).toContainEqual(expect.objectContaining({ a: 0, b: 1 }))
    expect(l.lanes).toBe(2)
  })
  it('reuses freed lanes', () => {
    const l = layout([c('m2', 'm1', 'y'), c('y', 'm1'), c('m1', 'a', 'x'), c('x', 'a'), c('a')], 'm2')
    expect(l.lanes).toBe(2)
  })
  it('every segment ends where the next row picks it up', () => {
    const l = layout([c('t', 's'), c('m', 'b', 'f', 's'), c('f', 'a'), c('b', 'a'), c('s', 'a'), c('a')], 'm')
    for (let i = 0; i + 1 < l.rows.length; i++) {
      const starts = new Set([l.rows[i + 1].lane, ...l.rows[i + 1].segments.map((s) => s.a)])
      for (const s of l.rows[i].segments) expect(starts.has(s.b)).toBe(true)
    }
  })
})
