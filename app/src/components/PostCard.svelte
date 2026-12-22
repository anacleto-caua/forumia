<script lang="ts">
  import PostCard from "./PostCard.svelte";
  import { labelClass, type EntryOut } from "../lib/api";
  import { app, openEntry, toggleTerm, relTime } from "../lib/state.svelte";

  let {
    p,
    isRoot = false,
    depth = 0,
    focus = "",
    onreply,
  }: { p: EntryOut; isRoot?: boolean; depth?: number; focus?: string; onreply?: (p: EntryOut) => void } = $props();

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
    if (d.kind === "post") void openEntry(d.forum!, d.id!);
    else if (d.kind === "file") {
      const lines = d.lines ? (d.lines.split("-").map(Number) as [number, number]) : null;
      app.side = { type: "file", forum: d.forum!, path: d.path!, sha: d.sha || undefined, lines };
    } else if (d.kind === "commit") app.side = { type: "commit", forum: d.forum!, sha: d.sha! };
  }

  const hasChips = $derived(p.tags.length > 0 || p.fields.length > 0 || !!p.to || p.files.length > 0 || p.links.length > 0);
  const hasFoot = $derived(p.commit_list.length > 0 || p.incoming.length > 0 || p.supersedes.length > 0 || !!p.excerpt);
</script>

<div class="wrap">
  <div class={["card", { root: isRoot, focused: p.id === focus }]} id="post-{p.id}">
    <div class="head">
      {#if !isRoot}<span class="kind {labelClass(p.label)}">{p.label}</span>{/if}
      <span class={["who", { agent: p.author_kind === "agent" }]}>
        {#if p.author_kind === "agent"}◆ {p.model}{#if p.role} <span class="muted">({p.role})</span>{/if}{:else}{p.author}{/if}
      </span>
      <span class="muted" title={p.created}>{relTime(p.created)}</span>
      <span class="mono muted">{p.id}</span>
      {#if !isRoot && p.status}<span class="status {p.status}">{p.status}</span>{/if}
      {#if p.waiting}<span class="flag waiting">waiting on {p.to}</span>{/if}
      {#if p.gone}<span class="flag gone">gone</span>{:else if p.level === 1}<span class="flag stale">stale</span>{:else if p.level === 2}<span class="flag superseded">superseded</span>{/if}
      <span class="grow"></span>
      {#if onreply}<button class="ghost" title="Comment on this one" onclick={() => onreply(p)}>Reply</button>{/if}
    </div>

    {#if hasChips}
      <div class="chips">
        {#if p.to}<span class="chip to" title="addressed to">to: {p.to}</span>{/if}
        {#each p.tags as t (t)}
          <button class="tag ghost" onclick={() => toggleTerm(`tag:${t}`)}>#{t}</button>
        {/each}
        {#each p.fields as [k, v] (k)}
          <span class="chip field" title="{k}: {v}"><span class="muted">{k}:</span> {v}</span>
        {/each}
        {#each p.files as a, i (i)}
          <button
            class={["chip file", a.state === "stale" || a.state === "gone" ? a.state : ""]}
            title={a.state === "stale" ? "the code changed since this was written" : a.state === "gone" ? "the file is gone" : a.sha}
            onclick={() => (app.side = { type: "file", forum: a.forum, path: a.path, sha: a.sha, lines: a.lines })}
          >
            {a.path}{a.lines ? `#L${a.lines[0]}-${a.lines[1]}` : ""}{a.state === "stale" ? " changed" : a.state === "gone" ? " gone" : ""}{a.moved_to ? ` → ${a.moved_to}` : ""}
          </button>
        {/each}
        {#each p.links as l, i (i)}
          {#if l.kind === "post"}
            <button class={["chip post", { superseded: l.level === 2, stale: l.level === 1, missing: l.missing }]} onclick={() => openEntry(l.forum, l.id)}>{l.text}</button>
          {:else}
            <button class="chip commit" onclick={() => (app.side = { type: "commit", forum: l.forum, sha: l.id })}>{l.text}</button>
          {/if}
        {/each}
      </div>
    {/if}

    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="prose" onclick={onBodyClick}>{@html p.html}</div>

    {#if hasFoot}
      <div class="foot">
        {#if p.commit_list.length}
          <div class="commits">
            {#each p.commit_list as c (c.sha)}
              <button class="commit" onclick={() => (app.side = { type: "commit", forum: p.forum, sha: c.sha })}>
                <span class="mono">{c.sha.slice(0, 8)}</span> {c.summary}
              </button>
            {/each}
          </div>
        {/if}
        {#if p.supersedes.length}
          <div class="muted small">
            replaces {#each p.supersedes as s (s.id)}<button class="chip post superseded" onclick={() => openEntry(s.forum, s.id)}>{s.headline}</button>{/each}
          </div>
        {/if}
        {#if p.incoming.length}
          <div class="muted small">
            linked from {#each p.incoming as s (s.id)}<button class="chip post" onclick={() => openEntry(s.forum, s.id)}>{s.is_comment ? s.root_headline : s.headline}</button>{/each}
          </div>
        {/if}
        {#if p.excerpt}
          <button class="ghost small" onclick={() => (showExcerpt = !showExcerpt)}>{showExcerpt ? "▾" : "▸"} source excerpt</button>
          {#if showExcerpt}<pre class="excerpt">{p.excerpt}</pre>{/if}
        {/if}
      </div>
    {/if}
  </div>

  {#if p.children.length}
    <div class="children">
      {#each p.children as c (c.id)}
        <PostCard p={c} depth={depth + 1} {focus} {onreply} />
      {/each}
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
  .card.focused {
    box-shadow: 0 0 0 1px var(--blue);
  }
  /* Each level of comments is indented under a thin rule. */
  .children {
    margin-left: 14px;
    padding-left: 12px;
    border-left: 1px solid var(--line);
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
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    margin-bottom: 10px;
  }
  .chips .tag {
    padding: 0 2px;
  }
  .chip.to {
    color: var(--yellow);
    cursor: default;
  }
  .chip.field {
    color: var(--fg-dim);
    cursor: default;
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
