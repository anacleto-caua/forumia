<script lang="ts">
  import { api, type CommitOut, type FileOut } from "../lib/api";
  import { app } from "../lib/state.svelte";

  let file = $state<FileOut | null>(null);
  let commit = $state<CommitOut | null>(null);
  let error = $state<string | null>(null);
  let tab = $state<"then" | "now" | "diff">("then");

  $effect(() => {
    const s = app.side;
    void app.tick;
    file = null;
    commit = null;
    error = null;
    if (!s) return;
    if (s.type === "file") {
      api.fileView(s.forum, s.path, s.sha).then(
        (f) => {
          file = f;
          tab = "then";
          requestAnimationFrame(() => document.querySelector(".code .hl")?.scrollIntoView({ block: "center" }));
        },
        (e) => (error = String(e)),
      );
    } else {
      api.commitView(s.forum, s.sha).then((c) => (commit = c), (e) => (error = String(e)));
    }
  });

  const lines = $derived(app.side?.type === "file" ? app.side.lines ?? null : null);
  const shown = $derived(file ? (tab === "now" ? file.head_text : file.text) : null);

  // Drawing tens of thousands of lines at once freezes the panel; show the
  // first few thousand until asked for the rest.
  const LIMIT = 3000;
  let all = $state(false);
  $effect(() => {
    void app.side;
    all = false;
  });
  function cap(text: string): string[] {
    const ls = text.split("\n");
    return all || ls.length <= LIMIT ? ls : ls.slice(0, LIMIT);
  }
  function longer(text: string | null | undefined) {
    return !all && !!text && text.split("\n").length > LIMIT;
  }

  function diffClass(l: string) {
    if (l.startsWith("+++") || l.startsWith("---")) return "meta";
    if (l.startsWith("+")) return "add";
    if (l.startsWith("-")) return "del";
    if (l.startsWith("@@")) return "hunk";
    if (l.startsWith("diff ") || l.startsWith("index ")) return "meta";
    return "";
  }
</script>

<aside class="side">
  <div class="top">
    {#if app.side?.type === "file"}
      <span class="mono path">{app.side.path}{lines ? `#L${lines[0]}-${lines[1]}` : ""}</span>
    {:else if app.side?.type === "commit"}
      <span class="mono path">commit {app.side.sha.slice(0, 10)}</span>
    {/if}
    <button class="ghost" title="Close (Esc)" onclick={() => (app.side = null)}>×</button>
  </div>

  {#if error}
    <div class="err">{error}</div>
  {:else if file}
    <div class="tabs">
      <button class={[{ on: tab === "then" }]} onclick={() => (tab = "then")}>at {file.sha}</button>
      {#if file.head_text}<button class={[{ on: tab === "now" }]} onclick={() => (tab = "now")}>now (HEAD)</button>{/if}
      {#if file.diff}<button class={[{ on: tab === "diff" }]} onclick={() => (tab = "diff")}>what changed</button>{/if}
      {#if file.gone}<span class="flag gone">deleted at HEAD</span>{/if}
      {#if file.moved_to}<span class="flag stale">now {file.moved_to}</span>{/if}
      {#if !file.head_text && !file.gone && !file.diff}<span class="muted small">unchanged at HEAD</span>{/if}
    </div>
    {#if tab === "diff" && file.diff}
      <pre class="code diff">{#each cap(file.diff) as l}<div class={diffClass(l)}>{l || " "}</div>{/each}</pre>
    {:else if shown != null}
      <pre class="code">{#each cap(shown) as l, i}<div class={[{ hl: tab === "then" && lines && i + 1 >= lines[0] && i + 1 <= lines[1] }]}><span class="ln">{i + 1}</span>{l || " "}</div>{/each}</pre>
    {:else}
      <div class="muted pad">The file isn't in that commit.</div>
    {/if}
    {#if longer(tab === "diff" ? file.diff : shown)}
      <button class="ghost more" onclick={() => (all = true)}>show all lines</button>
    {/if}
  {:else if commit}
    <div class="commit-head">
      <div class="summary">{commit.summary}</div>
      <div class="muted small">{commit.author} · {new Date(commit.time * 1000).toLocaleString()} · <span class="mono">{commit.sha.slice(0, 12)}</span></div>
      {#if commit.body}<pre class="body">{commit.body}</pre>{/if}
    </div>
    <pre class="code diff">{#each cap(commit.patch) as l}<div class={diffClass(l)}>{l || " "}</div>{/each}</pre>
    {#if longer(commit.patch)}<button class="ghost more" onclick={() => (all = true)}>show all lines</button>{/if}
    {#if commit.truncated}<div class="muted pad">(patch truncated at 400 KB)</div>{/if}
  {:else}
    <div class="muted pad">Loading…</div>
  {/if}
</aside>

<style>
  .side {
    background: var(--bg-deep);
    border-left: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px 8px 14px;
    border-bottom: 1px solid var(--line);
  }
  .path {
    flex: 1;
    color: var(--cyan);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tabs {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 8px 12px;
    border-bottom: 1px solid var(--line);
    flex-wrap: wrap;
  }
  .tabs button {
    font: 12px var(--mono);
    padding: 2px 9px;
    background: none;
    color: var(--muted);
  }
  .tabs button.on {
    color: var(--fg);
    border-color: var(--blue);
  }
  .code {
    flex: 1;
    margin: 0;
    overflow: auto;
    font: 12.5px/1.55 var(--mono);
    padding: 8px 0 30px;
    tab-size: 4;
  }
  .code > div {
    padding: 0 12px 0 0;
    white-space: pre;
  }
  .ln {
    display: inline-block;
    width: 48px;
    padding-right: 12px;
    text-align: right;
    color: var(--dim);
    user-select: none;
  }
  .hl {
    background: #7aa2f71f;
    box-shadow: inset 3px 0 var(--blue);
  }
  .diff > div {
    padding-left: 12px;
  }
  .add {
    color: var(--green);
    background: #9ece6a12;
  }
  .del {
    color: var(--red);
    background: #f7768e12;
  }
  .hunk {
    color: var(--magenta);
  }
  .meta {
    color: var(--muted);
  }
  .commit-head {
    padding: 12px 14px;
    border-bottom: 1px solid var(--line);
  }
  .summary {
    font-weight: 600;
    margin-bottom: 4px;
  }
  .body {
    white-space: pre-wrap;
    font: 12.5px var(--mono);
    color: var(--fg-dim);
    margin: 8px 0 0;
  }
  .small {
    font-size: 12px;
  }
  .pad {
    padding: 16px;
  }
  .more {
    margin: 6px 12px 12px;
    align-self: flex-start;
  }
  .err {
    padding: 16px;
    color: var(--red);
  }
</style>
