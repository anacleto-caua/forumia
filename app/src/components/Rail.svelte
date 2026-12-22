<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api } from "../lib/api";
  import { app, go, setQuery, toggleTerm, fail, toast, refreshForums } from "../lib/state.svelte";
  import { saved, removeSaved } from "../lib/saved.svelte";

  /** Everything in the review queue: drafts to approve, agent posts to verify. */
  const waiting = $derived(app.forums.reduce((n, f) => n + f.drafts + f.unverified, 0));
  const tags = $derived([...new Set(app.forums.flatMap((f) => f.tags))].sort());

  const nav = [
    { view: "search", label: "Search", key: "/" },
    { view: "board", label: "Board", key: "b" },
    { view: "graph", label: "Graph", key: "g" },
    { view: "tracker", label: "Tracker", key: "t" },
    { view: "review", label: "Review", key: "R" },
  ] as const;

  async function removeForum(name: string) {
    if (!confirm(`Remove ${name} from the workspace? Its .forum folder is not touched.`)) return;
    try {
      await api.workspaceRemove(name);
      await refreshForums();
    } catch (e) {
      fail(e);
    }
  }

  async function addForum() {
    const dir = await open({ directory: true, title: "Folder with a .forum, or one to start a forum in" });
    if (typeof dir !== "string") return;
    try {
      await api.workspaceAdd(dir);
    } catch (e) {
      if (!String(e).includes("no .forum")) return fail(e);
      const guess = dir.split(/[\\/]/).pop()?.toLowerCase().replace(/[^a-z0-9_-]/g, "-") ?? "forum";
      const name = prompt(`No forum in ${dir} yet. Start one named:`, guess);
      if (!name) return;
      try {
        await api.workspaceAdd(dir, name);
      } catch (e2) {
        return fail(e2);
      }
    }
    await refreshForums();
    toast("forum added");
  }
</script>

<nav class="rail">
  <div class="brand">forum<span>ia</span></div>

  <div class="group">
    {#each nav as n}
      <button class={["item", { on: app.view === n.view || (n.view === "search" && app.view === "thread") }]} onclick={() => go(n.view)}>
        <span>{n.label}</span>
        {#if n.view === "review" && waiting > 0}<span class="count" title="{waiting} waiting for review">{waiting}</span>{/if}
        <kbd>{n.key}</kbd>
      </button>
    {/each}
    <button class="item new" onclick={() => { app.compose = null; go("compose"); }}>
      <span>New post</span><kbd>n</kbd>
    </button>
  </div>

  <div class="head">Forums <button class="ghost mini" title="Add a forum" onclick={addForum}>+</button></div>
  <div class="group">
    {#each app.forums as f}
      <div class="forum">
        <button class="item" title={f.root} onclick={() => toggleTerm(`forum:${f.name}`)}>
          <span class="name">{f.name}</span>
          <span class="muted mono">{f.posts}</span>
        </button>
        <button class="ghost mini drop" title="Remove from the workspace (the forum's files stay)" onclick={() => removeForum(f.name)}>×</button>
      </div>
      {#if f.errors.length}
        <div class="err" title={f.errors.map((e) => e.join(": ")).join("\n")}>{f.errors.length} broken post files</div>
      {/if}
    {/each}
  </div>

  {#if saved.list.length}
    <div class="head">Saved</div>
    <div class="group">
      {#each saved.list as s}
        <div class="saved">
          <button class="item" title={s.query} onclick={() => setQuery(s.query)}><span class="name">{s.name}</span></button>
          <button class="ghost mini" title="Forget" onclick={() => removeSaved(s.name)}>×</button>
        </div>
      {/each}
    </div>
  {/if}

  {#if tags.length}
    <div class="head">Tags</div>
    <div class="tags">
      {#each tags as t}
        <button class={["tagbtn", { on: app.query.split(/\s+/).includes(`tag:${t}`) }]} onclick={() => toggleTerm(`tag:${t}`)}>{t}</button>
      {/each}
    </div>
  {/if}

  <div class="foot muted">
    <kbd>Ctrl K</kbd> open · <kbd>Esc</kbd> back
  </div>
</nav>

<style>
  .rail {
    background: var(--bg-dark);
    border-right: 1px solid var(--line);
    overflow-y: auto;
    padding: 12px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .brand {
    font: 700 18px var(--mono);
    color: var(--blue);
    padding: 2px 8px 10px;
    letter-spacing: -0.5px;
  }
  .brand span {
    color: var(--magenta);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font: 600 11px var(--mono);
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--muted);
    padding: 12px 8px 4px;
  }
  .group {
    display: flex;
    flex-direction: column;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    background: none;
    border: none;
    border-radius: var(--radius);
    padding: 5px 8px;
    text-align: left;
    color: var(--fg-dim);
  }
  .item:hover {
    background: var(--highlight);
    color: var(--fg);
  }
  .item.on {
    background: var(--highlight);
    color: var(--fg);
    box-shadow: inset 2px 0 var(--blue);
  }
  .item span:first-child,
  .item .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item kbd {
    opacity: 0.6;
  }
  .new {
    color: var(--blue);
  }
  .count {
    flex: 0 !important;
    font: 11px var(--mono);
    background: var(--yellow);
    color: var(--bg-deep);
    border-radius: 8px;
    padding: 0 6px;
  }
  .mini {
    padding: 0 6px;
    line-height: 18px;
  }
  .forum {
    display: flex;
    align-items: center;
  }
  .drop {
    visibility: hidden;
    color: var(--muted);
  }
  .forum:hover .drop {
    visibility: visible;
  }
  .saved {
    display: flex;
    align-items: center;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 0 6px;
  }
  .tagbtn {
    font: 11.5px var(--mono);
    padding: 1px 7px;
    border-radius: 10px;
    background: var(--bg);
    color: var(--teal);
    border-color: transparent;
  }
  .tagbtn.on {
    border-color: var(--teal);
  }
  .err {
    font-size: 11px;
    color: var(--red);
    padding: 0 8px 4px;
  }
  .foot {
    margin-top: auto;
    padding: 14px 8px 0;
    font-size: 11px;
  }
</style>
