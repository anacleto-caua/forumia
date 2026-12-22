<script lang="ts">
  import { api, type PostOut } from "../lib/api";
  import { app, openThread, refresh, fail, relTime } from "../lib/state.svelte";

  let {
    p,
    isRoot = false,
    accepted = null,
    rootKind,
    focused = false,
  }: { p: PostOut; isRoot?: boolean; accepted?: string | null; rootKind: string; focused?: boolean } = $props();

  let showExcerpt = $state(false);

  /** Chips in rendered bodies carry data-* attributes; act on a click. */
  function onBodyClick(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a") as HTMLAnchorElement | null;
    if (!a) return;
    const d = a.dataset;
    if (!d.kind) {
      // A plain web link: let the opener plugin handle it.
      e.preventDefault();
      if (a.href.startsWith("http")) void import("@tauri-apps/plugin-opener").then((o) => o.openUrl(a.href));
      return;
    }
    e.preventDefault();
    if (d.kind === "post") void openThread(d.forum!, d.id!);
    else if (d.kind === "file") {
      const lines = d.lines ? (d.lines.split("-").map(Number) as [number, number]) : null;
      app.side = { type: "file", forum: d.forum!, path: d.path!, sha: d.sha || undefined, lines };
    } else if (d.kind === "commit") app.side = { type: "commit", forum: d.forum!, sha: d.sha! };
  }

  async function act(change: Parameters<typeof api.update>[2]) {
    try {
      await api.update(p.forum, p.id, change);
      await refresh();
    } catch (e) {
      fail(e);
    }
  }

  async function accept() {
    try {
      await api.update(p.forum, p.thread, { type: "accept", answer: p.id });
      await refresh();
    } catch (e) {
      fail(e);
    }
  }

  async function discard() {
    if (!confirm("Delete this draft?")) return;
    try {
      await api.discard(p.forum, p.id);
      await refresh();
    } catch (e) {
      fail(e);
    }
  }
</script>

<div class={["card", { root: isRoot, accepted: accepted === p.id, focused: focused, draft: p.draft }]} id="post-{p.id}">
  <div class="head">
    {#if !isRoot}<span class="kind {p.kind}">{p.kind}</span>{/if}
    <span class={["who", { agent: p.author_kind === "agent" }]}>
      {#if p.author_kind === "agent"}◆ {p.model}{#if p.role} <span class="muted">({p.role})</span>{/if}{:else}{p.author_name}{/if}
    </span>
    <span class="muted" title={p.created}>{relTime(p.created)}</span>
    {#if !isRoot}<span class="mono muted">{p.id}</span>{/if}
    {#if accepted === p.id}<span class="flag verified">accepted</span>{/if}
    {#if p.draft}<span class="flag draft">draft</span>{/if}
    {#if p.verified}<span class="flag verified">✓ verified by {p.verified_by}</span>{/if}
    {#if p.gone}<span class="flag gone">gone</span>{:else if p.level === 1}<span class="flag stale">stale</span>{/if}
    <span class="grow"></span>
    {#if p.draft}
      <button onclick={() => act({ type: "approve" })}>Approve</button>
      <button class="ghost" onclick={discard}>Discard</button>
    {:else if p.author_kind === "agent"}
      {#if p.verified}
        <button class="ghost" title="Take your verification back" onclick={() => act({ type: "unverify" })}>Unverify</button>
      {:else}
        <button class="primary verify" title="You checked this agent post and it holds up" onclick={() => act({ type: "verify" })}>✓ Verify</button>
      {/if}
    {/if}
    {#if p.kind === "answer" && rootKind === "question" && accepted !== p.id}
      <button class="ghost" title="Accept this answer and resolve the question" onclick={() => accept()}>Accept</button>
    {/if}
  </div>

  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="prose" onclick={onBodyClick}>{@html p.html}</div>

  {#if p.anchors.some((a) => a.state !== "fresh") || p.commit_list.length || p.linked_from.length || p.supersedes.length || p.excerpt}
    <div class="foot">
      {#each p.anchors.filter((a) => a.state !== "fresh") as a}
        <button class="chip file {a.state}" onclick={() => (app.side = { type: "file", forum: p.forum, path: a.path, sha: a.sha, lines: a.lines })}>
          {a.path}{a.lines ? `#L${a.lines[0]}-${a.lines[1]}` : ""} {a.state === "stale" ? "changed" : a.state}{a.moved_to ? ` → ${a.moved_to}` : ""}
        </button>
      {/each}
      {#if p.commit_list.length}
        <div class="commits">
          {#each p.commit_list as c}
            <button class="commit" onclick={() => (app.side = { type: "commit", forum: p.forum, sha: c.sha })}>
              <span class="mono">{c.sha.slice(0, 8)}</span> {c.summary}
            </button>
          {/each}
        </div>
      {/if}
      {#if p.supersedes.length}
        <div class="muted small">
          replaces {#each p.supersedes as s}<button class="chip post superseded" onclick={() => openThread(s.forum, s.id)}>{s.title}</button>{/each}
        </div>
      {/if}
      {#if p.linked_from.length}
        <div class="muted small">
          linked from {#each p.linked_from as s}<button class="chip post" onclick={() => openThread(s.forum, s.id)}>{s.is_root ? s.title : s.thread_title}</button>{/each}
        </div>
      {/if}
      {#if p.excerpt}
        <button class="ghost small" onclick={() => (showExcerpt = !showExcerpt)}>{showExcerpt ? "▾" : "▸"} source excerpt</button>
        {#if showExcerpt}<pre class="excerpt">{p.excerpt}</pre>{/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .card {
    background: var(--bg-dark);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 12px 16px 14px;
    margin-bottom: 10px;
  }
  .card.accepted {
    border-color: var(--green);
  }
  .card.focused {
    box-shadow: 0 0 0 1px var(--blue);
  }
  .card.draft {
    border-style: dashed;
    border-color: var(--yellow);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
    font-size: 13px;
    flex-wrap: wrap;
  }
  .head button {
    font-size: 12px;
    padding: 1px 8px;
  }
  .head button.verify {
    background: var(--green);
    border-color: var(--green);
    padding: 2px 12px;
  }
  .who {
    font-weight: 600;
  }
  .who.agent {
    color: var(--cyan);
    font-family: var(--mono);
    font-size: 12.5px;
  }
  .grow {
    flex: 1;
  }
  .foot {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: flex-start;
  }
  .commits {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .commit {
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    color: var(--yellow);
    font-size: 12.5px;
  }
  .commit:hover {
    text-decoration: underline;
  }
  .small {
    font-size: 12px;
  }
  .excerpt {
    margin: 0;
    white-space: pre-wrap;
    font: 12px var(--mono);
    color: var(--fg-dim);
    background: var(--bg-deep);
    padding: 8px 10px;
    border-left: 3px solid var(--cyan);
    border-radius: 4px;
    width: 100%;
  }
</style>
