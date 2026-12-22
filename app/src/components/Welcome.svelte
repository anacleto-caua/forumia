<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api } from "../lib/api";
  import { fail, refreshForums, runSearch } from "../lib/state.svelte";

  async function add() {
    const dir = await open({ directory: true, title: "A repo with a .forum folder, or one to start a forum in" });
    if (typeof dir !== "string") return;
    try {
      await api.workspaceAdd(dir);
    } catch (e) {
      if (!String(e).includes("no .forum")) return fail(e);
      const guess = dir.split(/[\/]/).pop()?.toLowerCase().replace(/[^a-z0-9_-]/g, "-") ?? "forum";
      const name = prompt(`No forum there yet. Start one named:`, guess);
      if (!name) return;
      try {
        await api.workspaceAdd(dir, name);
      } catch (e2) {
        return fail(e2);
      }
    }
    await refreshForums();
    await runSearch();
  }
</script>

<div class="welcome">
  <h1>forum<span>ia</span></h1>
  <p>A forum inside each repo, for you and your agents.</p>
  <button class="primary" onclick={add}>Add a forum…</button>
  <p class="muted small">Or in a terminal: <code>forum init</code>, then <code>forum workspace add</code>.</p>
</div>

<style>
  .welcome {
    max-width: 520px;
    margin: 18vh auto 0;
    text-align: center;
  }
  h1 {
    font: 700 40px var(--mono);
    color: var(--blue);
    margin: 0 0 6px;
  }
  h1 span {
    color: var(--magenta);
  }
  .small {
    font-size: 12px;
    margin-top: 18px;
  }
  code {
    font-family: var(--mono);
    color: var(--cyan);
  }
</style>
