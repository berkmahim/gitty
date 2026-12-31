import type { Commit } from './types'

/** A line between one row and the next. Lane `a` is on this row, `b` on the following one. */
export type Segment = { a: number; b: number; color: number; dashed: boolean }
export type Row = { lane: number; color: number; segments: Segment[] }
export type Layout = { rows: Row[]; lanes: number }

type Lane = { wants: string; color: number; ghost: boolean; dashed: boolean } | null

export const COLORS = 8

/**
 * Assigns each commit a lane. Lane 0 (colour 0) is held for the current branch,
 * so "where am I" is always the leftmost line; it stays invisible above HEAD.
 */
export function layout(commits: Commit[], head: string | null): Layout {
  const lanes: Lane[] = []
  const rows: Row[] = []
  let next = 0
  let max = 0
  const color = () => 1 + (next++ % (COLORS - 1))
  const free = () => {
    const i = lanes.indexOf(null)
    return i < 0 ? lanes.length : i
  }

  if (head && commits.some((c) => c.sha === head)) lanes[0] = { wants: head, color: 0, ghost: true, dashed: false }

  for (const c of commits) {
    let lane = lanes.findIndex((l) => l?.wants === c.sha)
    // A visible line reaching this commit beats the reserved one only off lane 0.
    if (lane < 0) lane = free()
    const own = lanes[lane]
    const col = own?.color ?? color()

    // Finish the gap above: lines waiting for this commit bend into it.
    const above = rows[rows.length - 1]
    if (above) {
      for (const s of above.segments) if (lanes[s.b]?.wants === c.sha) s.b = lane
    }
    lanes.forEach((l, i) => {
      if (l?.wants === c.sha) lanes[i] = null
    })

    const row: Row = { lane, color: col, segments: [] }
    const dashed = c.stash !== undefined || c.sha === 'wip'
    const started = new Map<number, number>()
    c.parents.forEach((p, i) => {
      if (i === 0) {
        lanes[lane] = { wants: p, color: col, ghost: false, dashed }
        started.set(lane, lane)
        return
      }
      const there = lanes.findIndex((l, j) => l?.wants === p && !l.ghost && j !== lane)
      if (there >= 0) row.segments.push({ a: lane, b: there, color: lanes[there]!.color, dashed: false })
      else {
        const n = free()
        lanes[n] = { wants: p, color: color(), ghost: false, dashed: false }
        started.set(n, lane)
      }
    })
    lanes.forEach((l, i) => {
      if (l && !l.ghost) row.segments.push({ a: started.get(i) ?? i, b: i, color: l.color, dashed: l.dashed })
    })
    while (lanes.length && !lanes[lanes.length - 1]) lanes.pop()
    max = Math.max(max, lane + 1, lanes.length)
    rows.push(row)
  }
  return { rows, lanes: max }
}

/** Right-angle track with a rounded corner, leaving merges sideways and joining parents sideways. */
export function track(xa: number, ya: number, xb: number, yb: number, opens: boolean): string {
  if (xa === xb) return `M${xa} ${ya}V${yb}`
  const r = Math.min(10, Math.abs(xb - xa), (yb - ya) / 2)
  const d = xb > xa ? r : -r
  return opens ? `M${xa} ${ya}H${xb - d}Q${xb} ${ya} ${xb} ${ya + r}V${yb}` : `M${xa} ${ya}V${yb - r}Q${xa} ${yb} ${xa + d} ${yb}H${xb}`
}
