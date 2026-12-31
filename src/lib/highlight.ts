import hljs from 'highlight.js/lib/common'
import dockerfile from 'highlight.js/lib/languages/dockerfile'
import dart from 'highlight.js/lib/languages/dart'

hljs.registerLanguage('dockerfile', dockerfile)
hljs.registerLanguage('dart', dart)
const ext: Record<string, string> = {
  ts: 'typescript', tsx: 'typescript', mts: 'typescript', js: 'javascript', jsx: 'javascript', mjs: 'javascript', cjs: 'javascript', rs: 'rust', py: 'python', rb: 'ruby',
  kt: 'kotlin', cs: 'csharp', h: 'c', hpp: 'cpp', cc: 'cpp', m: 'objectivec', yml: 'yaml', md: 'markdown', sh: 'bash', zsh: 'bash', toml: 'ini', html: 'xml', svelte: 'xml', vue: 'xml', svg: 'xml', plist: 'xml',
}
export function languageOf(path: string): string | null {
  const name = path.split('/').pop()!.toLowerCase()
  if (name === 'dockerfile') return 'dockerfile'
  if (name === 'makefile') return 'makefile'
  const e = name.split('.').pop()!
  const l = ext[e] ?? e
  return name.includes('.') && hljs.getLanguage(l) ? l : null
}
export const escape = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!)

/** Safe HTML for one line: highlight.js escapes its input. */
export function paint(text: string, lang: string | null): string {
  if (!lang || text.length > 600) return escape(text)
  return hljs.highlight(text, { language: lang, ignoreIllegals: true }).value
}

/** Where two versions of a line differ, as [start, endA, endB]; null when nearly everything does. */
export function wordRange(a: string, b: string): [number, number, number] | null {
  let s = 0
  const n = Math.min(a.length, b.length)
  while (s < n && a[s] === b[s]) s++
  let e = 0
  while (e < n - s && a[a.length - 1 - e] === b[b.length - 1 - e]) e++
  const same = s + e
  if (same < 3 || same < Math.max(a.length, b.length) * 0.25) return null
  return [s, a.length - e, b.length - e]
}

/** Wraps characters start..end of already highlighted HTML in <mark>, keeping tags balanced. */
export function mark(html: string, start: number, end: number): string {
  if (start >= end) return html
  let out = ''
  let pos = 0
  let on = false
  for (let i = 0; i < html.length; ) {
    if (html[i] === '<') {
      const j = html.indexOf('>', i) + 1
      if (on) out += '</mark>'
      out += html.slice(i, j)
      if (on) out += '<mark>'
      i = j
      continue
    }
    if (pos === start && !on) {
      out += '<mark>'
      on = true
    }
    if (pos === end && on) {
      out += '</mark>'
      on = false
    }
    const j = html[i] === '&' ? html.indexOf(';', i) + 1 : i + 1
    out += html.slice(i, j)
    i = j
    pos++
  }
  return on ? out + '</mark>' : out
}
