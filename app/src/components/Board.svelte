<script lang="ts">
  import { api, sortTags, type Status, type Summary } from "../lib/api";
  import { app, openEntry, refresh, fail, relTime } from "../lib/state.svelte";

  const COLS: Status[] = ["todo", "doing", "blocked", "done"];
  const DONE_LIMIT = 30;

  let hits = $state<Summary[]>([]);
  let depth = $state(0);
  let forumF = $state("");
  let tagF = $state("");
  let showAllDone = $state(false);
  let dragging = $state<Summary | null>(null);
  let over = $state<Status | null>(null);
  let seq = 0;

  const many = $derived(app.forums.length > 1);
  const tagOptions = $derived(
    sortTags([...new Set(app.forums.filter((f) => !forumF || f.name === forumF).flatMap((f) => f.tags))]).filter((t) => t !== "task"),
  );

  const query = $derived(
    ["tag:task", "sort:active", forumF && `forum:${forumF}`, tagF && `tag:${tagF}`].filter(Boolean).join(" "),
  );

  $effect(() => {
    void app.tick;
    const q = query;
    const d = depth;
    const my = ++seq;
    api
      .search(q, d, 2000)
      .then((r) => {
        if (my === seq) hits = r.hits;
      })
      .catch(fail);
  });

  function col(s: Status): Summary[] {
    const list = hits.filter((h) => (h.status ?? "todo") === s);
    if (s === "done" && !showAllDone) {
      return [...list].sort((a, b) => b.last_active.localeCompare(a.last_active)).slice(0, DONE_LIMIT);
    }
    return list;
  }
  const count = (s: Status) => hits.filter((h) => (h.status ?? "todo") === s).length;

  async function drop(s: Status) {
    const c = dragging;
    dragging = null;
    over = null;
    if (!c || (c.status ?? "todo") === s) return;
    try {
      await api.update(c.forum, c.id, { type: "status", status: s });
      await refresh();
    } catch (e) {
      fail(e);
    }
  }
</script>

<div class="board">
  <header>
    <h1>Tasks</h1>
    {#if many}
      <select bind:value={forumF} aria-label="Forum filter">
        <option value="">all forums</option>
        {#each app.forums as f (f.name)}<option value={f.name}>{f.name}</option>{/each}
      </select>
    {/if}
    <select bind:value={tagF} aria-label="Tag filter">
      <option value="">all tags</option>
      {#each tagOptions as t (t)}<option value={t}>#{t}</option>{/each}
    </select>
    <span class="grow"></span>
    <div class="seg">
      <button type="button" class={{ on: depth === 0 }} onclick={() => (depth = 0)}>current</button>
      <button type="button" class={{ on: depth === 1 }} onclick={() => (depth = 1)}>+ stale</button>
    </div>
  </header>

  <div class="cols">
    {#each COLS as s (s)}
      <section
        class={["col", { over: over === s }]}
        aria-label={s}
        ondragover={(e) => (e.preventDefault(), (over = s))}
        ondragleave={() => over === s && (over = null)}
        ondrop={(e) => (e.preventDefault(), void drop(s))}
      >
        <div class="head">
          <span class="status {s}">{s}</span>
          <span class="muted mono">{count(s)}</span>
          {#if s === "done" && count(s) > DONE_LIMIT}
            <button type="button" class="ghost small" onclick={() => (showAllDone = !showAllDone)}>
              {showAllDone ? "show recent" : "show all"}
            </button>
          {/if}
        </div>
        <div class="cards">
          {#each col(s) as c (c.forum + c.id)}
            <button
              type="button"
              class={["card", { stale: c.level === 1 }]}
              draggable="true"
              ondragstart={(e) => {
                dragging = c;
                e.dataTransfer?.setData("text/plain", `${c.forum}:${c.id}`);
              }}
              ondragend={() => ((dragging = null), (over = null))}
              onclick={() => openEntry(c.forum, c.id)}
            >
              <span class="title">{c.headline}</span>
              <span class="meta">
                <span class="mono muted">{c.forum}:{c.id}</span>
                {#if c.level === 1}<span class="flag stale">stale</span>{/if}
                {#if c.commits}<span class="muted mono" title="commits">⎇ {c.commits}</span>{/if}
                {#if c.waiting}<span class="flag waiting">waiting</span>{/if}
                {#if c.comments}<span class="muted mono" title="comments">↩ {c.comments}</span>{/if}
                <span class="muted mono">{relTime(c.last_active)}</span>
              </span>
              {#if c.tags.length}
                <span class="meta">
                  {#each c.tags.filter((t) => t !== "task") as t (t)}<span class="tag">#{t}</span>{/each}
                </span>
              {/if}
            </button>
          {/each}
        </div>
      </section>
    {/each}
  </div>
</div>

<style>
  .board {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--line);
  }
  h1 {
    font-size: 16px;
    font-weight: 600;
    margin: 0 8px 0 0;
  }
  .grow {
    flex: 1;
  }
  .seg {
    display: flex;
    gap: 4px;
  }
  .seg button {
    opacity: 0.6;
  }
  .seg button.on {
    opacity: 1;
    border-color: var(--blue);
  }
  .cols {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
    padding: 12px 16px;
  }
  .col {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--bg-dark);
    border: 1px solid transparent;
    border-radius: var(--radius);
  }
  .col.over {
    border-color: var(--blue);
    background: var(--highlight);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
  }
  .small {
    margin-left: auto;
    font-size: 12px;
  }
  .cards {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0 8px 10px;
  }
  .card {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    text-align: left;
    padding: 8px 10px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    cursor: grab;
    flex-shrink: 0;
  }
  .card:hover {
    border-color: var(--blue);
  }
  .card.stale {
    opacity: 0.6;
  }
  .title {
    color: var(--fg);
    white-space: normal;
    line-height: 1.35;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    font-size: 12px;
  }
</style>
