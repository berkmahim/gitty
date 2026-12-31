export type Part = { kind: 'text'; lines: string[] } | { kind: 'clash'; ours: string[]; base: string[] | null; theirs: string[]; a: string; b: string }

/** Splits a file with conflict markers into plain text and conflicts. */
export function parse(text: string): Part[] {
  const out: Part[] = []
  let plain: string[] = []
  const lines = text.split('\n')
  for (let i = 0; i < lines.length; i++) {
    if (!/^<{7}( |\r?$)/.test(lines[i])) {
      plain.push(lines[i])
      continue
    }
    const part = { kind: 'clash' as const, ours: [] as string[], base: null as string[] | null, theirs: [] as string[], a: lines[i].slice(8).trim(), b: '' }
    let into: string[] = part.ours
    let j = i + 1
    for (; j < lines.length; j++) {
      const l = lines[j]
      if (/^\|{7}( |\r?$)/.test(l) && into === part.ours) into = part.base = []
      else if (/^={7}\r?$/.test(l) && into !== part.theirs) into = part.theirs
      else if (/^>{7}( |\r?$)/.test(l) && into === part.theirs) break
      else into.push(l)
    }
    if (j === lines.length) {
      // Unterminated: leave the text exactly as it was.
      plain.push(lines[i])
      continue
    }
    part.b = lines[j].slice(8).trim()
    if (plain.length) out.push({ kind: 'text', lines: plain })
    plain = []
    out.push(part)
    i = j
  }
  if (plain.length) out.push({ kind: 'text', lines: plain })
  return out
}
