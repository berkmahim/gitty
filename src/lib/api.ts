import { invoke, isTauri } from '@tauri-apps/api/core'

export class GitError extends Error {
  kind: string
  constructor(message: string, kind = 'error') {
    super(message)
    this.kind = kind
  }
}

let workspace = ''
/** Every call carries the workspace, so its identity and GitHub account apply. */
export const setWorkspace = (id: string) => (workspace = id)

export async function api<T = unknown>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const full = { ws: workspace, ...args }
  if (isTauri()) {
    try {
      return await invoke<T>('call', { cmd, args: full })
    } catch (e) {
      const x = e as { message?: string; kind?: string }
      throw new GitError(x?.message ?? String(e), x?.kind)
    }
  }
  const r = await fetch('/call', { method: 'POST', headers: { 'X-Gitty': '1' }, body: JSON.stringify({ cmd, args: full }) })
  const body = await r.json().catch(() => ({ message: 'Bridge is not running (npm run bridge).' }))
  if (!r.ok) throw new GitError(body.message, body.kind)
  return body as T
}

export async function pickFolder(title: string): Promise<string | null> {
  if (!isTauri()) return prompt(title)
  const { open } = await import('@tauri-apps/plugin-dialog')
  return (await open({ directory: true, title })) as string | null
}
export async function pickFile(title: string): Promise<string | null> {
  if (!isTauri()) return prompt(title)
  const { open } = await import('@tauri-apps/plugin-dialog')
  return (await open({ title })) as string | null
}
export async function pickSave(title: string, name: string): Promise<string | null> {
  if (!isTauri()) return prompt(title, name)
  const { save } = await import('@tauri-apps/plugin-dialog')
  return await save({ title, defaultPath: name })
}
