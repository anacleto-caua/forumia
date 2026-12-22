<script lang="ts">
  import { api, sortTags } from "../lib/api";
  import { app, runSearch, setQuery, openEntry, toast } from "../lib/state.svelte";
  import { addSaved } from "../lib/saved.svelte";

  const KEYS: [string, string][] = [
    ["tag:", "a tag (task, decision, question or your own)"],
    ["status:", "todo doing done blocked open resolved"],
    ["to:", "entries addressed to someone: user, a name"],
    ["on:", "comments on an entry id"],
    ["is:", "waiting open stale gone superseded root comment"],
    ["has:", "comments links file commit commits, or a field name"],
    ["file:", "entries citing a file (#L50 for a line, globs)"],
    ["created:", "2026-11, a..b, >date, <30d"],
    ["active:", "entries with a comment in a period: <7d"],
    ["author:", "agent, human, or a name"],
    ["model:", "part of an agent's model"],
    ["commit:", "entries linking to a commit, and its task"],
    ["links:", "entries linking to an id"],
    ["linked:", "entries an id links to"],
    ["forum:", "one forum"],
    ["sort:", "relevance new old active"],
  ];
  const VALUES: Record<string, string[]> = {
    status: ["todo", "doing", "done", "blocked", "open", "resolved"],
    to: ["user"],
    is: ["waiting", "open", "stale", "gone", "superseded", "root", "comment"],
    has: ["comments", "links", "file", "commit", "commits"],
    sort: ["relevance", "new", "old", "active"],
    author: ["agent", "human"],
    created: ["<1d", "<7d", "<30d", ">30d"],
    active: ["<1d", "<7d", "<30d"],
  };

  let input: HTMLInputElement;
  let caret = $state(0);
  let open = $state(false);
  let pick = $state(0);
  let fileSugs = $state<string[]>([]);
  let valueSugs = $state<string[]>([]);

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    // Rerun whenever the query or depth changes.
    void app.query;
    void app.depth;
    clearTimeout(timer);
    timer = setTimeout(() => void runSearch(), 70);
  });

  /** The token under the caret: [start, end, text]. */
  function current(): [number, number, string] {
    const q = app.query;
    let s = caret;
    while (s > 0 && !/\s/.test(q[s - 1])) s--;
    let e = caret;
    while (e < q.length && !/\s/.test(q[e])) e++;
    return [s, e, q.slice(s, caret)];
  }

  const sugs = $derived.by(() => {
    void app.query;
    void caret;
    if (!open) return [] as { text: string; hint: string }[];
    const [, , tok] = current();
    const t = tok.replace(/^-/, "");
    if (!t) return [];
    const colon = t.indexOf(":");
    if (colon < 0) {
      const low = t.toLowerCase();
      const keys = KEYS.filter(([k]) => k.startsWith(low) && k !== t).map(([k, h]) => ({ text: k, hint: h }));
      // The repo's own fields filter as `name:value`.
      const own = fieldNames()
        .filter((n) => n.startsWith(low) && !KEYS.some(([k]) => k === n + ":"))
        .map((n) => ({ text: n + ":", hint: "a field of your own" }));
      return [...keys, ...own];
    }
    const key = t.slice(0, colon);
    const val = t.slice(colon + 1).split(",").pop() ?? "";
    let pool: string[] = [];
    if (key === "tag") pool = sortTags([...new Set(app.forums.flatMap((f) => f.tags))]);
    else if (key === "on" || key === "to") pool = key === "to" ? ["user"] : [];
    else if (key === "has") pool = [...(VALUES.has ?? []), ...fieldNames()];
    else if (fieldNames().includes(key)) pool = valueSugs;
    else if (key === "forum") pool = app.forums.map((f) => f.name);
    else if (key === "file") pool = fileSugs;
    else pool = VALUES[key] ?? [];
    if (key === "to") pool = [...new Set(["user", ...pool])];
    return pool
      .filter((v) => v.toLowerCase().includes(val.toLowerCase()) && v !== val)
      .slice(0, 12)
      .map((v) => ({ text: v, hint: "" }));
  });

  function fieldNames(): string[] {
    return [...new Set(app.forums.flatMap((f) => f.fields))].sort();
  }

  // Values in use for the field being typed (`priority:`).
  $effect(() => {
    const [, , tok] = current();
    const m = /^-?([a-z][a-z0-9_-]*):(?:.*,)?(.*)$/.exec(tok);
    if (!m || !app.current || !fieldNames().includes(m[1])) return;
    void api.complete(app.current, "value", `${m[1]}:${m[2]}`).then((c) => (valueSugs = c.map((x) => x.insert)));
  });

  $effect(() => {
    const [, , tok] = current();
    const m = /^-?file:(.*)$/.exec(tok);
    if (!m || !app.current) return;
    void api.complete(app.current, "file", m[1]).then((c) => (fileSugs = c.map((x) => x.insert)));
  });

  function accept(text: string) {
    const [s, e, tok] = current();
    const neg = tok.startsWith("-") ? "-" : "";
    const t = tok.replace(/^-/, "");
    let next: string;
    if (text.endsWith(":")) next = neg + text;
    else {
      const colon = t.indexOf(":");
      const key = t.slice(0, colon + 1);
      const vals = t.slice(colon + 1).split(",");
      vals[vals.length - 1] = text;
      next = neg + key + vals.join(",");
    }
    const q = app.query.slice(0, s) + next + (text.endsWith(":") ? "" : " ") + app.query.slice(e).trimStart();
    setQuery(q);
    const pos = s + next.length + (text.endsWith(":") ? 0 : 1);
    caret = pos;
    pick = 0;
    requestAnimationFrame(() => input.setSelectionRange(pos, pos));
  }

  function onKey(e: KeyboardEvent) {
    if (sugs.length && open) {
      if (e.key === "ArrowDown") return (e.preventDefault(), (pick = (pick + 1) % sugs.length));
      if (e.key === "ArrowUp") return (e.preventDefault(), (pick = (pick - 1 + sugs.length) % sugs.length));
      if (e.key === "Tab") return (e.preventDefault(), accept(sugs[pick].text));
    }
    if (e.key === "ArrowDown") {
      e.preventDefault();
      app.sel = Math.min(app.sel + 1, (app.results?.hits.length ?? 1) - 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      app.sel = Math.max(app.sel - 1, 0);
    } else if (e.key === "Enter") {
      if (sugs.length && open && pick > 0) return accept(sugs[pick].text);
      const h = app.results?.hits[app.sel];
      if (h) void openEntry(h.forum, h.id);
    }
  }

  const terms = $derived(app.query.split(/\s+/).filter((t) => /^-?[a-z]+:./.test(t)));

  function removeTerm(t: string) {
    setQuery(app.query.split(/\s+/).filter((x) => x && x !== t).join(" "));
  }

  function save() {
    if (!app.query.trim()) return;
    const name = prompt("Name this search:", app.query.slice(0, 30));
    if (name) {
      addSaved(name, app.query);
      toast("saved");
    }
  }

  const r = $derived(app.results);
</script>

<div class="bar">
  <div class="row">
    <div class="field">
      <svg viewBox="0 0 16 16" width="14" height="14"><circle cx="7" cy="7" r="5" fill="none" stroke="currentColor" stroke-width="1.6" /><path d="M11 11l4 4" stroke="currentColor" stroke-width="1.6" /></svg>
      <input
        id="search-input"
        bind:this={input}
        value={app.query}
        placeholder="Search: words, tag:sync tag:decision, file:src/x.rs, created:<30d …   (Tab completes)"
        spellcheck="false"
        autocomplete="off"
        oninput={(e) => {
          setQuery(e.currentTarget.value);
          caret = e.currentTarget.selectionStart ?? 0;
          open = true;
          pick = 0;
        }}
        onkeyup={(e) => (caret = e.currentTarget.selectionStart ?? 0)}
        onclick={(e) => (caret = e.currentTarget.selectionStart ?? 0)}
        onfocus={() => (open = true)}
        onblur={() => setTimeout(() => (open = false), 120)}
        onkeydown={onKey}
      />
      {#if app.searching}<span class="spin"></span>{/if}
      <button class="ghost mini" title="Save this search" onclick={save}>☆</button>
    </div>
    <div class="depth" title="Depth: what older material to include">
      <button class={[{ on: (r?.depth ?? app.depth) === 0 }]} onclick={() => (app.depth = 0)}>current</button>
      <button class={[{ on: (r?.depth ?? app.depth) === 1 }]} onclick={() => (app.depth = 1)}>
        +stale{#if r && r.hidden_stale && r.depth < 1}<span class="n">{r.hidden_stale}</span>{/if}
      </button>
      <button class={[{ on: (r?.depth ?? app.depth) === 2 }]} onclick={() => (app.depth = 2)}>
        all{#if r && r.hidden_superseded && r.depth < 2}<span class="n">{r.hidden_superseded}</span>{/if}
      </button>
    </div>
  </div>
  {#if open && sugs.length}
    <ul class="sugs">
      {#each sugs as s, i}
        <li class={[{ on: i === pick }]}>
          <button class="ghost" onmousedown={(e) => (e.preventDefault(), accept(s.text))}>
            <span class="mono">{s.text}</span>{#if s.hint}<span class="muted">{s.hint}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if terms.length || r?.error}
    <div class="terms">
      {#each terms as t}
        <span class={["term", { neg: t.startsWith("-") }]}>{t}<button class="x" onclick={() => removeTerm(t)}>×</button></span>
      {/each}
      {#if r?.error}<span class="qerr">{r.error}</span>{/if}
    </div>
  {/if}
</div>

<style>
  .bar {
    position: relative;
    padding: 10px 16px 8px;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  .row {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .field {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--bg-deep);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 0 6px 0 10px;
    color: var(--muted);
  }
  .field:focus-within {
    border-color: var(--blue);
  }
  input {
    flex: 1;
    border: none;
    background: none;
    padding: 8px 0;
    font: 13.5px var(--mono);
  }
  .mini {
    padding: 0 6px;
  }
  .spin {
    width: 10px;
    height: 10px;
    border: 2px solid var(--dim);
    border-top-color: var(--blue);
    border-radius: 50%;
    animation: s 0.6s linear infinite;
  }
  @keyframes s {
    to {
      transform: rotate(360deg);
    }
  }
  .depth {
    display: flex;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    overflow: hidden;
  }
  .depth button {
    border: none;
    border-radius: 0;
    background: var(--bg-deep);
    font: 12px var(--mono);
    color: var(--muted);
    padding: 7px 10px;
  }
  .depth button.on {
    background: var(--highlight);
    color: var(--fg);
  }
  .n {
    margin-left: 5px;
    color: var(--orange);
  }
  .sugs {
    position: absolute;
    left: 16px;
    top: 46px;
    z-index: 20;
    list-style: none;
    margin: 0;
    padding: 4px;
    min-width: 360px;
    max-height: 320px;
    overflow: auto;
    background: var(--bg-dark);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    box-shadow: 0 8px 24px #0008;
  }
  .sugs button {
    display: flex;
    gap: 12px;
    width: 100%;
    text-align: left;
    padding: 4px 8px;
  }
  .sugs li.on button {
    background: var(--highlight);
  }
  .terms {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  .term {
    font: 12px var(--mono);
    background: var(--highlight);
    color: var(--cyan);
    border-radius: 4px;
    padding: 1px 2px 1px 7px;
  }
  .term.neg {
    color: var(--red);
  }
  .x {
    background: none;
    border: none;
    padding: 0 5px;
    color: var(--muted);
  }
  .x:hover {
    color: var(--fg);
  }
  .qerr {
    font-size: 12px;
    color: var(--red);
  }
</style>
