import { app, t } from './store.svelte'

export const base = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p
export const dirOf = (p: string) => p.slice(0, Math.max(0, p.lastIndexOf('/')))
export const sep = (root: string) => (root.includes('\\') && !root.includes('/') ? '\\' : '/')
export const join = (a: string, b: string) => (a.endsWith('/') || a.endsWith('\\') ? a : a + sep(a)) + b
export const relative = (root: string, p: string) => p.slice(root.length).replace(/^[\\/]+/, '').replaceAll('\\', '/')
export const short = (sha: string) => sha.slice(0, 7)

export function ago(unix: number): string {
  const s = Date.now() / 1000 - unix
  const rtf = new Intl.RelativeTimeFormat(app.lang, { numeric: 'auto', style: 'short' })
  if (s < 45) return t('az önce', 'just now')
  if (s < 3600) return rtf.format(-Math.round(s / 60), 'minute')
  if (s < 86400) return rtf.format(-Math.round(s / 3600), 'hour')
  if (s < 86400 * 7) return rtf.format(-Math.round(s / 86400), 'day')
  const d = new Date(unix * 1000)
  return d.toLocaleDateString(app.lang, { day: 'numeric', month: 'short', year: d.getFullYear() === new Date().getFullYear() ? undefined : 'numeric' })
}
export const full = (unix: number) => new Date(unix * 1000).toLocaleString(app.lang, { dateStyle: 'medium', timeStyle: 'short' })
export const iso = (s: string) => Date.parse(s) / 1000

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`
  const u = ['KB', 'MB', 'GB']
  let i = -1
  do n /= 1024
  while (n >= 1024 && ++i < 2)
  return `${n.toFixed(n < 10 ? 1 : 0)} ${u[Math.max(0, i === -1 ? 0 : i)]}`
}

export function hue(s: string): number {
  let h = 0
  for (const c of s.toLowerCase()) h = (h * 31 + c.charCodeAt(0)) >>> 0
  return h % 360
}
export const initials = (name: string) =>
  name.replace(/[^\p{L}\p{N}\s._-]/gu, "").split(/[\s._-]+/).filter(Boolean).slice(0, 2).map((w) => [...w][0]).join('').toLocaleUpperCase(app.lang) || '?'

export const copy = (text: string) => navigator.clipboard.writeText(text)

/** Letter and colour class for a file state. */
export const stateClass = (s: string) => ({ A: 'add', '?': 'add', D: 'del', R: 'ren', C: 'ren', '!': 'bad' })[s] ?? 'mod'
export function stateName(s: string): string {
  switch (s) {
    case 'A': return t('Eklendi', 'Added')
    case '?': return t('Yeni dosya', 'New file')
    case 'D': return t('Silindi', 'Deleted')
    case 'R': return t('Yeniden adlandırıldı', 'Renamed')
    case 'C': return t('Kopyalandı', 'Copied')
    case 'T': return t('Türü değişti', 'Type changed')
    case '!': return t('Çakışma', 'Conflict')
    default: return t('Değiştirildi', 'Modified')
  }
}

/** Git prefixes stash messages with the branch; the note alone reads better. */
export const stashName = (s: { message: string }) => s.message.replace(/^On [^:]+: /, '')
