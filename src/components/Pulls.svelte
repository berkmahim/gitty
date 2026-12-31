<script lang="ts">
  import { api } from '../lib/api'
  import { app, ask, fail, refresh, t, toast, withBusy } from '../lib/store.svelte'
  import { createPull, loadPulls, openPull, openUrl, pullAction } from '../lib/actions'
  import { ago, iso, short } from '../lib/util'
  import { markdown } from '../lib/markdown'
  import { languageOf, paint } from '../lib/highlight'
  import Avatar from './Avatar.svelte'
  import { CircleCheck, CircleDot, CircleX, GitMerge, GitPullRequest, GitPullRequestClosed, GitPullRequestDraft, RefreshCw } from '@lucide/svelte'
  import type { Check, FileDiff, Pull } from '../lib/types'

  const p = $derived(app.pull)
  let part = $state<'talk' | 'commits' | 'files'>('talk')
  let files = $state.raw<FileDiff[] | null>(null)
  let reply = $state('')
  let number = $derived(p?.number)
  $effect(() => { void number; files = null; reply = '' })
  $effect(() => {
    if (part === 'files' && number && !files) {
      const n = number
      api<FileDiff[]>('pr', { path: app.snap!.path, action: { do: 'diff', number: n } }).then((f) => { if (n === number) files = f }, fail)
    }
  })

  const result = (c: Check) => {
    const v = (c.conclusion || c.state || c.status || '').toUpperCase()
    return ['SUCCESS', 'NEUTRAL', 'SKIPPED'].includes(v) ? 'ok' : ['FAILURE', 'ERROR', 'CANCELLED', 'TIMED_OUT', 'ACTION_REQUIRED', 'STARTUP_FAILURE'].includes(v) ? 'bad' : 'wait'
  }
  const overall = (x: Pull) => {
    const r = (x.statusCheckRollup ?? []).map(result)
    return !r.length ? null : r.includes('bad') ? 'bad' : r.includes('wait') ? 'wait' : 'ok'
  }
  const talk = $derived(
    p ? [...p.comments.map((c) => ({ who: c.author?.login ?? 'ghost', body: c.body, at: c.createdAt, state: '' })), ...p.reviews.filter((r) => r.body || r.state !== 'COMMENTED').map((r) => ({ who: r.author?.login ?? 'ghost', body: r.body, at: r.submittedAt, state: r.state }))].sort((a, b) => iso(a.at) - iso(b.at)) : [],
  )
  const verdict = (s: string) => ({ APPROVED: t('onayladı', 'approved'), CHANGES_REQUESTED: t('değişiklik istedi', 'requested changes'), DISMISSED: t('incelemesi geçersiz sayıldı', 'review dismissed') })[s] ?? t('yorum yaptı', 'commented')

  async function merge() {
    const v = await ask({
      title: t(`#${p!.number} birleştirilsin mi?`, `Merge #${p!.number}?`),
      body: t(`${p!.headRefName}, ${p!.baseRefName} dalına birleşecek. İşlem GitHub üzerinde yapılır.`, `${p!.headRefName} goes into ${p!.baseRefName}. This happens on GitHub.`),
      fields: [
        { key: 'method', label: t('Yöntem', 'Method'), type: 'select', value: 'merge', options: [{ value: 'merge', label: t('Merge commit’i', 'Merge commit') }, { value: 'squash', label: t('Tek commit’te topla (squash)', 'Squash into one commit') }, { value: 'rebase', label: t('Commit’leri üstüne ekle (rebase)', 'Rebase commits on top') }] },
        { key: 'del', label: t('Birleşince uzak dalı sil', 'Delete the remote branch afterwards'), type: 'check', value: false, when: () => !p!.isCrossRepository },
      ],
      confirm: t('Birleştir', 'Merge'),
    })
    if (v && (await pullAction({ do: 'merge', number: p!.number, method: v.method, deleteBranch: !!v.del }, t('Birleştiriliyor', 'Merging'), t(`#${p!.number} birleştirildi`, `Merged #${p!.number}`)))) await refresh()
  }
  async function checkout() {
    try {
      await withBusy(t('Pull request dalı alınıyor', 'Checking out pull request'), true, (op) => api('pr', { path: app.snap!.path, op, action: { do: 'checkout', number: p!.number } }))
      toast('ok', t(`${p!.headRefName} üzerindesin`, `Now on ${p!.headRefName}`))
    } catch (e) {
      fail(e)
    }
    await refresh()
  }
  async function review(v: 'approve' | 'request-changes' | 'comment') {
    const ok = await pullAction(v === 'comment' ? { do: 'comment', number: p!.number, body: reply } : { do: 'review', number: p!.number, verdict: v, body: reply }, t('Gönderiliyor', 'Sending'), v === 'approve' ? t('Onaylandı', 'Approved') : v === 'comment' ? t('Yorum gönderildi', 'Comment sent') : t('Değişiklik istendi', 'Changes requested'))
    if (ok) reply = ''
  }
  async function edit() {
    const v = await ask({ title: t(`#${p!.number} düzenle`, `Edit #${p!.number}`), fields: [{ key: 'title', label: t('Başlık', 'Title'), value: p!.title }, { key: 'body', label: t('Açıklama', 'Description'), type: 'area', value: p!.body, optional: true }], confirm: t('Kaydet', 'Save') })
    if (v) await pullAction({ do: 'edit', number: p!.number, title: v.title, body: v.body ?? '' }, t('Kaydediliyor', 'Saving'), t('Kaydedildi', 'Saved'))
  }
  function links(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest('a')
    if (!a) return
    e.preventDefault()
    if (/^https?:/.test(a.href)) void openUrl(a.href)
  }
  const states = $derived([['open', t('Açık', 'Open')], ['merged', t('Birleşen', 'Merged')], ['closed', t('Kapalı', 'Closed')], ['all', t('Tümü', 'All')]] as const)
</script>

{#snippet icon(x: Pull, size: number)}
  {#if x.state === 'MERGED'}<span class="merged"><GitMerge {size} /></span>{:else if x.state === 'CLOSED'}<span class="closed"><GitPullRequestClosed {size} /></span>{:else if x.isDraft}<span class="faint"><GitPullRequestDraft {size} /></span>{:else}<span class="open"><GitPullRequest {size} /></span>{/if}
{/snippet}
{#snippet check(r: string | null)}
  {#if r === 'ok'}<span class="open" title={t('Kontroller geçti', 'Checks passed')}><CircleCheck size={14} /></span>{:else if r === 'bad'}<span class="closed" title={t('Kontroller başarısız', 'Checks failed')}><CircleX size={14} /></span>{:else if r === 'wait'}<span class="wait" title={t('Kontroller sürüyor', 'Checks running')}><CircleDot size={14} /></span>{/if}
{/snippet}

<div class="list">
  <div class="top">
    <select class="input" aria-label={t('Durum', 'State')} value={app.pullState} onchange={(e) => { app.pullState = e.currentTarget.value as typeof app.pullState; app.pulls = null; void loadPulls() }}>{#each states as [v, n] (v)}<option value={v}>{n}</option>{/each}</select>
    <button class="icon" title={t('Yenile', 'Refresh')} onclick={() => loadPulls()}><RefreshCw size={14} /></button>
    <button class="btn small primary" onclick={() => createPull()} disabled={!app.snap?.status.head.branch || !!app.pullError}>{t('Yeni', 'New')}</button>
  </div>
  {#if app.pullError}
    <div class="empty">
      {#if app.pullError.kind === 'no-gh'}<h2>{t('GitHub CLI gerekli', 'GitHub CLI needed')}</h2><p>{t('Pull request’ler gh aracıyla çalışır. Kur, terminalde “gh auth login” ile giriş yap, sonra yenile.', 'Pull requests use the gh tool. Install it, sign in with “gh auth login” in a terminal, then refresh.')}</p><button class="btn" onclick={() => openUrl('https://cli.github.com')}>{t('gh’yi indir', 'Get gh')}</button>
      {:else if app.pullError.kind === 'gh-auth'}<h2>{t('GitHub’a giriş yap', 'Sign in to GitHub')}</h2><p>{t('Terminalde “gh auth login” çalıştır, sonra yenile.', 'Run “gh auth login” in a terminal, then refresh.')}</p>
      {:else if app.pullError.kind === 'no-remote'}<h2>{t('GitHub deposu yok', 'No GitHub remote')}</h2><p>{t('Pull request için deponun GitHub’da olması gerekir. Push ile yayınlayabilirsin.', 'Pull requests need the repository on GitHub. Press Push to publish it.')}</p>
      {:else}<h2>{t('Liste alınamadı', 'Could not load the list')}</h2><p class="sel">{app.pullError.message}</p>{/if}
    </div>
  {:else if app.pulls === null}<div class="empty"><p>{t('Yükleniyor', 'Loading')}</p></div>
  {:else}
    <div class="scroll">
      {#each app.pulls as x (x.number)}
        <button class="pr" class:on={p?.number === x.number} onclick={() => openPull(x.number)}>
          {@render icon(x, 16)}
          <span class="grow"><span class="ttl">{x.title}</span><small class="mute">#{x.number}, {x.author?.login}, {ago(iso(x.updatedAt))}</small>
            {#if x.labels.length}<span class="labels">{#each x.labels as l (l.name)}<small style:--c="#{l.color}">{l.name}</small>{/each}</span>{/if}</span>
          {@render check(overall(x))}
        </button>
      {:else}<div class="empty"><p>{t('Bu durumda pull request yok.', 'No pull requests in this state.')}</p></div>{/each}
    </div>
  {/if}
</div>

<div class="detail">
  {#if p}
    <header>
      <h2 class="sel">{p.title} <span class="faint">#{p.number}</span></h2>
      <p class="mute meta">{@render icon(p, 15)}<span>{p.author?.login}: <b>{p.headRefName}</b> → <b>{p.baseRefName}</b></span><span class="plus">+{p.additions}</span><span class="minus">−{p.deletions}</span>
        {#if p.reviewDecision === 'APPROVED'}<span class="open">{t('Onaylandı', 'Approved')}</span>{:else if p.reviewDecision === 'CHANGES_REQUESTED'}<span class="closed">{t('Değişiklik istendi', 'Changes requested')}</span>{:else if p.reviewDecision === 'REVIEW_REQUIRED'}<span>{t('İnceleme bekliyor', 'Review required')}</span>{/if}</p>
      <div class="acts">
        <button class="btn" onclick={checkout}>{t('Dalı aç', 'Check out')}</button>
        {#if p.state === 'OPEN'}
          <button class="btn primary" disabled={p.isDraft || p.mergeable === 'CONFLICTING'} onclick={merge}>{t('Birleştir…', 'Merge…')}</button>
          <button class="btn" onclick={() => pullAction({ do: 'ready', number: p!.number, draft: !p!.isDraft }, t('Güncelleniyor', 'Updating'), t('Güncellendi', 'Updated'))}>{p.isDraft ? t('İncelemeye hazır', 'Ready for review') : t('Taslağa çevir', 'Convert to draft')}</button>
          <button class="btn" onclick={() => pullAction({ do: 'close', number: p!.number }, t('Kapatılıyor', 'Closing'), t('Kapatıldı', 'Closed'))}>{t('Kapat', 'Close')}</button>
        {:else if p.state === 'CLOSED'}<button class="btn" onclick={() => pullAction({ do: 'reopen', number: p!.number }, t('Açılıyor', 'Reopening'), t('Yeniden açıldı', 'Reopened'))}>{t('Yeniden aç', 'Reopen')}</button>{/if}
        <button class="btn" onclick={edit}>{t('Düzenle…', 'Edit…')}</button>
        <button class="btn" onclick={() => openUrl(p!.url)}>{t('Tarayıcıda aç', 'Open in browser')}</button>
      </div>
      {#if p.state === 'OPEN' && p.mergeable === 'CONFLICTING'}<p class="warn">{t(`${p.baseRefName} ile çakışıyor. Dalı açıp ${p.baseRefName} dalını birleştirerek çöz, sonra push et.`, `Conflicts with ${p.baseRefName}. Check out the branch, merge ${p.baseRefName} into it, resolve, then push.`)}</p>{/if}
      <div class="tabs">
        <button class:on={part === 'talk'} onclick={() => (part = 'talk')}>{t('Konuşma', 'Conversation')} <span class="faint">{talk.length || ''}</span></button>
        <button class:on={part === 'commits'} onclick={() => (part = 'commits')}>{t('Commit’ler', 'Commits')} <span class="faint">{p.commits.length}</span></button>
        <button class:on={part === 'files'} onclick={() => (part = 'files')}>{t('Dosyalar', 'Files')} <span class="faint">{p.changedFiles}</span></button>
      </div>
    </header>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="scroll body" onclick={links}>
      {#if part === 'talk'}
        <div class="md sel first">{#if p.body.trim()}{@html markdown(p.body)}{:else}<p class="faint">{t('Açıklama yazılmamış.', 'No description.')}</p>{/if}</div>
        {#if p.statusCheckRollup?.length}
          <h3>{t('Kontroller', 'Checks')}</h3>
          {#each p.statusCheckRollup as c, i (i)}<button class="check" onclick={() => (c.detailsUrl || c.targetUrl) && openUrl((c.detailsUrl || c.targetUrl)!)}>{@render check(result(c))}<span>{c.name ?? c.context}</span></button>{/each}
        {/if}
        {#each talk as c, i (i)}
          <article><p><Avatar name={c.who} size={22} /><strong>{c.who}</strong> <span class="mute">{verdict(c.state)}, {ago(iso(c.at))}</span></p>{#if c.body}<div class="md sel">{@html markdown(c.body)}</div>{/if}</article>
        {/each}
        <textarea class="input" rows="3" bind:value={reply} placeholder={t('Yorum yaz', 'Write a comment')} aria-label={t('Yorum', 'Comment')}></textarea>
        <div class="acts"><button class="btn" disabled={!reply.trim()} onclick={() => review('comment')}>{t('Yorum yap', 'Comment')}</button>
          {#if p.state === 'OPEN'}<button class="btn" onclick={() => review('approve')}>{t('Onayla', 'Approve')}</button><button class="btn" disabled={!reply.trim()} onclick={() => review('request-changes')}>{t('Değişiklik iste', 'Request changes')}</button>{/if}</div>
      {:else if part === 'commits'}
        {#each p.commits as c (c.oid)}<div class="commit"><Avatar name={c.authors[0]?.name || c.authors[0]?.login || '?'} size={22} /><span class="grow cut">{c.messageHeadline}</span><span class="faint">{ago(iso(c.authoredDate))}</span><span class="mono faint">{short(c.oid)}</span></div>{/each}
      {:else if !files}<p class="faint">{t('Yükleniyor', 'Loading')}</p>
      {:else}
        {#each files as f (f.path)}
          {@const lang = languageOf(f.path)}
          <details open={files.length < 12}><summary>{f.path}</summary>
            {#if f.binary}<p class="faint">{t('İkili dosya', 'Binary file')}</p>{/if}
            <div class="code">{#each f.hunks as h, i (i)}<span class="hh">{h.header}</span>{#each h.lines as l, k (k)}<span class="n">{l.new ?? l.old}</span><code class={l.t === '+' ? 'add' : l.t === '-' ? 'del' : ''}>{l.t}{@html paint(l.text, lang)}</code>{/each}{/each}</div>
          </details>
        {/each}
      {/if}
    </div>
  {:else if !app.pullError}
    <div class="empty"><p>{t('Ayrıntılarını görmek için bir pull request seç.', 'Select a pull request to see its details.')}</p></div>
  {/if}
</div>

<style>
  .list { width: 340px; flex: none; display: flex; flex-direction: column; border-right: 1px solid var(--line); background: var(--bg1); min-height: 0; }
  .top { display: flex; align-items: center; gap: 6px; padding: 10px; }
  .top select { height: 26px; font-size: 12px; flex: 1; }
  .scroll { flex: 1; overflow: auto; }
  .pr { display: flex; gap: 9px; width: 100%; padding: 9px 12px; border-bottom: 1px solid var(--line); }
  .pr:hover { background: var(--bg3); }
  .pr.on { background: var(--bg4); }
  .pr > :global(span:first-child) { padding-top: 2px; }
  .ttl { display: block; font-weight: 550; overflow-wrap: anywhere; }
  .labels { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; }
  .labels small { padding: 0 7px; border-radius: 9px; background: color-mix(in srgb, var(--c) 28%, var(--bg1)); line-height: 18px; font-size: 11px; }
  .open { color: var(--add); } .closed { color: var(--del); } .merged { color: var(--ren); } .wait { color: var(--l6); }
  .detail { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  header { padding: 14px 20px 0; border-bottom: 1px solid var(--line); flex: none; }
  h2 { font-size: 18px; font-weight: 650; overflow-wrap: anywhere; }
  h3 { font-weight: 650; margin: 18px 0 6px; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 10px; margin: 6px 0 12px; }
  .meta b { font-weight: 600; color: var(--text); }
  .acts { display: flex; flex-wrap: wrap; gap: 6px; margin: 8px 0; }
  .warn { padding: 8px 12px; border-radius: 6px; background: color-mix(in srgb, var(--l6) 20%, var(--bg2)); }
  .tabs { display: flex; gap: 4px; margin-top: 8px; }
  .tabs button { height: 30px; padding: 0 10px; color: var(--mute); border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .tabs .on { color: var(--text); font-weight: 650; border-color: var(--signal); }
  .body { padding: 16px 20px 28px; }
  .first { max-width: 90ch; }
  .check { display: flex; align-items: center; gap: 8px; padding: 4px 8px; border-radius: 5px; }
  .check:hover { background: var(--bg3); }
  article { max-width: 90ch; margin-top: 16px; padding-top: 12px; border-top: 1px solid var(--line); }
  article > p { display: flex; align-items: center; gap: 7px; margin-bottom: 6px; }
  .body > textarea { max-width: 90ch; margin-top: 18px; display: block; }
  .commit { display: flex; align-items: center; gap: 10px; height: 34px; border-bottom: 1px solid var(--line); }
  details { margin-bottom: 12px; border: 1px solid var(--line); border-radius: 6px; overflow: hidden; }
  summary { padding: 7px 12px; background: var(--bg1); font-weight: 600; }
  .code { display: grid; grid-template-columns: 48px 1fr; overflow-x: auto; font: 400 12px/19px var(--mono); tab-size: 4; }
  .hh { grid-column: 1 / -1; padding: 2px 12px; color: var(--faint); background: var(--bg3); }
  .n { padding-right: 8px; text-align: right; color: var(--faint); }
  code { font: inherit; white-space: pre; padding-right: 10px; -webkit-user-select: text; user-select: text; }
  code.add { background: var(--add-bg); } code.del { background: var(--del-bg); }
</style>
