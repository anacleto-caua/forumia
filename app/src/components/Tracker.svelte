<script lang="ts">
  import { api } from "../lib/api";
  import { app, fail } from "../lib/state.svelte";

  let forum = $state(app.current);
  let html = $state("");

  $effect(() => {
    void app.tick;
    if (forum) api.tracker(forum).then((h) => (html = h), fail);
  });
</script>

<div class="wrap">
  {#if app.forums.length > 1}
    <select bind:value={forum}>
      {#each app.forums as f}<option value={f.name}>{f.name}</option>{/each}
    </select>
  {/if}
  <div class="prose">{@html html}</div>
</div>

<style>
  .wrap {
    max-width: 980px;
    margin: 0 auto;
    padding: 20px 28px 60px;
  }
  select {
    margin-bottom: 12px;
  }
</style>
