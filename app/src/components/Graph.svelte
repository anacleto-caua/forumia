<script lang="ts">
  import { untrack } from "svelte";
  import Graphology from "graphology";
  import Sigma from "sigma";
  import { EdgeArrowProgram } from "sigma/rendering";
  import forceAtlas2 from "graphology-layout-forceatlas2";
  import FA2Layout from "graphology-layout-forceatlas2/worker";
  import { api } from "../lib/api";
  import { app, openEntry, fail } from "../lib/state.svelte";

  /** Reserved labels have their own colour; every other label shares "other". */
  const KINDS = ["task", "decision", "question", "other"];
  const group = (kind: string) => (KINDS.includes(kind) ? kind : "other");
  const LAYOUT_MS = 2500;

  // Filters (reactive) and view state (plain: read by the sigma reducers).
  let kinds = $state<Record<string, boolean>>({ task: true, decision: true, question: true, other: true });
  let showSuperseded = $state(true);
  let tag = $state("all");
  let focus = $state(false);
  let tags = $state<string[]>([]);
  let counts = $state({ nodes: 0, edges: 0, shown: 0 });

  const graph = new Graphology();
  let sigma: Sigma | null = null;
  let layout: FA2Layout | null = null;
  let layoutTimer: ReturnType<typeof setTimeout> | undefined;
  let colors: Record<string, string> = {};
  let hovered: string | null = null;
  let neighbors = new Set<string>();
  let focusSet: Set<string> | null = null;
  let seq = 0;
  let first = true;

  function readColors() {
    const cs = getComputedStyle(document.documentElement);
    const out: Record<string, string> = {};
    for (const n of ["bg", "dim", "red", "orange", "yellow", "fg", "k-task", "k-question", "k-decision", "k-other"]) {
      out[n] = cs.getPropertyValue("--" + n).trim() || "#888888";
    }
    return out;
  }

  function rgb(c: string): [number, number, number] | null {
    const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c);
    if (!m) return null;
    let h = m[1];
    if (h.length === 3) h = h.replace(/./g, (x) => x + x);
    const n = parseInt(h, 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }

  /** Mix colour a toward b by t (0 = a, 1 = b). Non-hex colours pass through. */
  function mix(a: string, b: string, t: number): string {
    const x = rgb(a);
    const y = rgb(b);
    if (!x || !y) return a;
    const v = x.map((c, i) => Math.round(c + (y[i] - c) * t));
    return `rgb(${v[0]},${v[1]},${v[2]})`;
  }

  function nodeColor(kind: string, level: number, waiting: boolean): string {
    let c = colors["k-" + group(kind)] ?? colors.dim;
    if (waiting) c = mix(c, colors.yellow, 0.6);
    if (level === 1) c = mix(c, colors.orange, 0.55);
    if (level >= 2) c = mix(c, colors.bg, 0.72);
    return c;
  }

  function hidden(a: Record<string, any>, key: string): boolean {
    if (!kinds[group(a.kind)]) return true;
    if (a.level >= 2 && !showSuperseded) return true;
    if (tag !== "all" && !a.tags.includes(tag)) return true;
    if (focusSet && !focusSet.has(key)) return true;
    return false;
  }

  function computeFocus() {
    focusSet = null;
    const t = app.entryKey;
    if (!focus || !t) return;
    const start = `${t.forum}:${t.id}`;
    if (!graph.hasNode(start)) return;
    const seen = new Set([start]);
    let frontier = [start];
    for (let d = 0; d < 2; d++) {
      const next: string[] = [];
      for (const n of frontier) {
        graph.forEachNeighbor(n, (m) => {
          if (!seen.has(m)) {
            seen.add(m);
            next.push(m);
          }
        });
      }
      frontier = next;
    }
    focusSet = seen;
  }

  function recompute() {
    computeFocus();
    let shown = 0;
    graph.forEachNode((k, a) => {
      if (!hidden(a, k)) shown++;
    });
    counts = { nodes: graph.order, edges: graph.size, shown };
    sigma?.refresh();
  }

  function stopLayout() {
    clearTimeout(layoutTimer);
    layout?.kill();
    layout = null;
  }

  function runLayout() {
    stopLayout();
    if (graph.order < 2) return;
    const settings = {
      ...forceAtlas2.inferSettings(graph),
      barnesHutOptimize: graph.order > 1500,
      slowDown: 2,
    };
    layout = new FA2Layout(graph, { settings });
    layout.start();
    layoutTimer = setTimeout(() => {
      layout?.stop();
      sigma?.getCamera().animatedReset({ duration: 300 });
    }, LAYOUT_MS);
  }

  async function load() {
    if (!sigma) return;
    const mine = ++seq;
    let g;
    try {
      g = await api.graph();
    } catch (e) {
      fail(e);
      return;
    }
    if (mine !== seq || !sigma) return;
    colors = readColors();

    // Stop the worker while the graph is edited; it is only restarted on the first load.
    stopLayout();

    const keys = new Set(g.nodes.map((n) => n.key));
    for (const k of graph.nodes()) if (!keys.has(k)) graph.dropNode(k);
    graph.clearEdges();

    const tagSet = new Set<string>();
    const fresh: string[] = [];
    const radius = Math.sqrt(g.nodes.length + 1) * 6;
    for (const n of g.nodes) {
      for (const t of n.tags) tagSet.add(t);
      const attrs = {
        label: n.level >= 2 ? "" : n.title,
        title: n.title,
        size: Math.min(16, 4 + 3 * Math.log2(1 + n.comments)) + (n.waiting ? 2 : 0),
        color: nodeColor(n.kind, n.level, n.waiting),
        kind: n.kind,
        waiting: n.waiting,
        level: n.level,
        tags: n.tags,
        forum: n.forum,
        id: n.id,
      };
      if (graph.hasNode(n.key)) graph.mergeNodeAttributes(n.key, attrs);
      else {
        const a = Math.random() * Math.PI * 2;
        const r = radius * Math.sqrt(Math.random());
        graph.addNode(n.key, { ...attrs, x: Math.cos(a) * r, y: Math.sin(a) * r });
        fresh.push(n.key);
      }
    }
    for (const e of g.edges) {
      if (e.from === e.to || !graph.hasNode(e.from) || !graph.hasNode(e.to) || graph.hasEdge(e.from, e.to)) continue;
      graph.addEdge(e.from, e.to, {
        kind: e.kind,
        size: 1,
        type: e.kind === "supersedes" ? "arrow" : "line",
        color: e.kind === "supersedes" ? mix(colors.red, colors.bg, 0.45) : colors.dim,
      });
    }

    // New nodes (not the very first load) start next to a neighbour that already has a position.
    if (!first) {
      const isFresh = new Set(fresh);
      for (const k of fresh) {
        const nb = graph.neighbors(k).find((m) => !isFresh.has(m));
        if (nb) {
          graph.setNodeAttribute(k, "x", graph.getNodeAttribute(nb, "x") + (Math.random() - 0.5) * 4);
          graph.setNodeAttribute(k, "y", graph.getNodeAttribute(nb, "y") + (Math.random() - 0.5) * 4);
        }
      }
    }

    tags = [...tagSet].sort();
    if (tag !== "all" && !tagSet.has(tag)) tag = "all";
    if (hovered && !graph.hasNode(hovered)) hovered = null;
    recompute();
    if (first && graph.order > 0) {
      first = false;
      runLayout();
    }
  }

  function mount(el: HTMLElement) {
    colors = readColors();
    const s = new Sigma(graph, el, {
      renderEdgeLabels: false,
      labelFont: "Inter, Segoe UI, system-ui, sans-serif",
      labelColor: { color: colors.fg },
      labelSize: 12,
      labelRenderedSizeThreshold: 9,
      labelDensity: 0.6,
      zIndex: true,
      edgeProgramClasses: { arrow: EdgeArrowProgram },
      defaultDrawNodeHover: (ctx, d, settings) => {
        const size = settings.labelSize;
        ctx.font = `${settings.labelWeight} ${size}px ${settings.labelFont}`;
        const text = d.label ?? "";
        const w = ctx.measureText(text).width + 10;
        ctx.fillStyle = colors.bg;
        ctx.shadowColor = "rgba(0,0,0,0.5)";
        ctx.shadowBlur = 6;
        ctx.beginPath();
        ctx.roundRect(d.x + d.size + 4, d.y - size / 2 - 4, w, size + 8, 4);
        ctx.fill();
        ctx.shadowBlur = 0;
        ctx.fillStyle = colors.fg;
        ctx.fillText(text, d.x + d.size + 9, d.y + size / 3);
      },
      nodeReducer: (key, a) => {
        const out: Record<string, any> = { ...a };
        if (hidden(a, key)) {
          out.hidden = true;
          return out;
        }
        if (hovered) {
          if (key === hovered) {
            out.label = a.title;
            out.highlighted = true;
            out.zIndex = 2;
          } else if (neighbors.has(key)) {
            out.zIndex = 1;
            if (a.level < 2) out.label = a.title;
          } else {
            out.color = mix(a.color, colors.bg, 0.8);
            out.label = "";
          }
        }
        return out;
      },
      edgeReducer: (edge, a) => {
        const out: Record<string, any> = { ...a };
        const [u, v] = graph.extremities(edge);
        if (hidden(graph.getNodeAttributes(u), u) || hidden(graph.getNodeAttributes(v), v)) {
          out.hidden = true;
          return out;
        }
        if (hovered && u !== hovered && v !== hovered) out.color = mix(a.color, colors.bg, 0.85);
        else if (hovered) out.zIndex = 1;
        return out;
      },
    });
    sigma = s;
    s.on("enterNode", ({ node }) => {
      hovered = node;
      neighbors = new Set(graph.neighbors(node));
      el.style.cursor = "pointer";
      s.refresh();
    });
    s.on("leaveNode", () => {
      hovered = null;
      neighbors = new Set();
      el.style.cursor = "";
      s.refresh();
    });
    s.on("clickNode", ({ node }) => {
      const a = graph.getNodeAttributes(node);
      void openEntry(a.forum, a.id);
    });
    void load();
    return () => {
      seq++;
      stopLayout();
      s.kill();
      sigma = null;
    };
  }

  $effect(() => {
    void app.tick;
    untrack(load);
  });

  $effect(() => {
    void [kinds.task, kinds.question, kinds.decision, kinds.other, showSuperseded, tag, focus, app.entryKey];
    untrack(recompute);
  });
</script>

<div class="graph">
  <div class="canvas" {@attach mount}></div>
  <div class="bar">
    <div class="row">
      {#each KINDS as k}
        <button class={["kind", k, { off: !kinds[k] }]} title={k === "other" ? "entries with any other tag" : k} onclick={() => (kinds[k] = !kinds[k])}>{k}</button>
      {/each}
      <button class={["ghost", { off: !showSuperseded }]} onclick={() => (showSuperseded = !showSuperseded)}>superseded</button>
      <select bind:value={tag} aria-label="Filter by tag">
        <option value="all">all tags</option>
        {#each tags as t}
          <option value={t}>{t}</option>
        {/each}
      </select>
      {#if app.entryKey}
        <button class={["ghost", { on: focus }]} onclick={() => (focus = !focus)}>Focus current entry</button>
      {/if}
    </div>
    <div class="legend mono muted">
      {counts.shown}/{counts.nodes} nodes · {counts.edges} edges ·
      <span class="line">link</span> <span class="arrow">supersedes</span> <span class="wait">yellow: waiting</span>
    </div>
  </div>
</div>

<style>
  .graph {
    position: relative;
    height: 100%;
    min-height: 300px;
    background: var(--bg);
    overflow: hidden;
  }
  .canvas {
    position: absolute;
    inset: 0;
  }
  .bar {
    position: absolute;
    top: 10px;
    left: 10px;
    z-index: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-width: calc(100% - 20px);
    padding: 8px 10px;
    background: color-mix(in srgb, var(--bg-dark) 88%, transparent);
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .kind {
    cursor: pointer;
    border: none;
    font: inherit;
  }
  .kind.off {
    opacity: 0.3;
  }
  button.ghost.off {
    opacity: 0.4;
  }
  button.ghost.on {
    color: var(--cyan);
    background: var(--highlight);
  }
  select {
    background: var(--bg);
    color: var(--fg);
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 2px 6px;
    font: inherit;
  }
  .legend {
    font-size: 11px;
  }
  .line {
    color: var(--dim);
  }
  .arrow {
    color: var(--red);
  }
  .wait {
    color: var(--yellow);
  }
</style>
