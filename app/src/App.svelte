<script lang="ts">
  import { onMount } from "svelte";
  import { app, start, go, goBack, openThread } from "./lib/state.svelte";
  import Rail from "./components/Rail.svelte";
  import SearchBar from "./components/SearchBar.svelte";
  import Results from "./components/Results.svelte";
  import Thread from "./components/Thread.svelte";
  import SidePanel from "./components/SidePanel.svelte";
  import QuickOpen from "./components/QuickOpen.svelte";
  import Board from "./components/Board.svelte";
  import Graph from "./components/Graph.svelte";
  import Review from "./components/Review.svelte";
  import Compose from "./components/Compose.svelte";
  import Tracker from "./components/Tracker.svelte";
  import Welcome from "./components/Welcome.svelte";

  onMount(() => {
    void start();
  });

  function typing(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
  }

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      app.quickOpen = !app.quickOpen;
      return;
    }
    if (e.key === "Escape") {
      if (app.quickOpen) app.quickOpen = false;
      else if (typing(e)) (e.target as HTMLElement).blur();
      else goBack();
      return;
    }
    if (typing(e) || e.ctrlKey || e.metaKey || e.altKey || app.quickOpen) return;
    const hits = app.results?.hits ?? [];
    switch (e.key) {
      case "/":
        e.preventDefault();
        go("search");
        setTimeout(() => document.getElementById("search-input")?.focus());
        break;
      case "j":
        if (app.view === "search") app.sel = Math.min(app.sel + 1, hits.length - 1);
        break;
      case "k":
        if (app.view === "search") app.sel = Math.max(app.sel - 1, 0);
        break;
      case "Enter":
        if (app.view === "search" && hits[app.sel]) void openThread(hits[app.sel].forum, hits[app.sel].id);
        break;
      case "b":
        go("board");
        break;
      case "g":
        go("graph");
        break;
      case "n":
        app.compose = null;
        go("compose");
        break;
      case "t":
        go("tracker");
        break;
      case "R":
        go("review");
        break;
      default:
        return;
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class={["shell", { "with-side": !!app.side }]}>
  <Rail />
  <main>
    {#if app.forums.length === 0}
      <Welcome />
    {:else}
      {#if app.view === "search" || app.view === "thread"}
        <SearchBar />
      {/if}
      <div class="view">
        {#if app.view === "search"}
          <Results />
        {:else if app.view === "thread"}
          <Thread />
        {:else if app.view === "board"}
          <Board />
        {:else if app.view === "graph"}
          <Graph />
        {:else if app.view === "review"}
          <Review />
        {:else if app.view === "compose"}
          <Compose />
        {:else if app.view === "tracker"}
          <Tracker />
        {/if}
      </div>
    {/if}
  </main>
  {#if app.side}
    <SidePanel />
  {/if}
</div>

{#if app.quickOpen}
  <QuickOpen />
{/if}

{#if app.toast}
  <div class={["toast", { error: app.toast.error }]}>{app.toast.text}</div>
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    height: 100%;
  }
  .shell.with-side {
    grid-template-columns: 220px minmax(0, 1fr) minmax(360px, 44%);
  }
  main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--bg);
  }
  .view {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .toast {
    position: fixed;
    bottom: 16px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--highlight);
    border: 1px solid var(--blue);
    padding: 8px 14px;
    border-radius: var(--radius);
    max-width: 70%;
    z-index: 50;
    white-space: pre-wrap;
  }
  .toast.error {
    border-color: var(--red);
    color: var(--red);
  }
</style>
