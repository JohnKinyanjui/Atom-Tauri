<script lang="ts">
  import { tick } from 'svelte';

  export let files: Array<{ path: string; name: string; relative: string }>;
  export let loading: boolean;
  export let onopen: (path: string) => void;
  export let onclose: () => void;
  export let onquery: (query: string) => void;

  let query = '';
  let selectedIndex = 0;
  let input: HTMLInputElement;

  $: filtered = rankFiles(files, query).slice(0, 80);
  $: query, selectedIndex = 0;
  tick().then(() => input?.focus());

  function rankFiles(
    items: Array<{ path: string; name: string; relative: string }>,
    text: string,
  ): Array<{ path: string; name: string; relative: string }> {
    const needle = text.trim().toLowerCase().replaceAll('\\', '/');
    if (!needle) return items.slice(0, 80);
    const parts = needle.split(/[\s/]+/).filter(Boolean);
    return items
      .map((item) => {
        const hay = `${item.relative} ${item.name}`.toLowerCase().replaceAll('\\', '/');
        if (!parts.every((part) => hay.includes(part))) return null;
        const nameHit = item.name.toLowerCase().includes(parts[parts.length - 1] ?? needle);
        const score = (nameHit ? 0 : 100) + hay.indexOf(parts[0] ?? needle);
        return { item, score };
      })
      .filter((entry): entry is { item: typeof items[number]; score: number } => entry !== null)
      .sort((left, right) => left.score - right.score || left.item.relative.length - right.item.relative.length)
      .map((entry) => entry.item);
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') { event.preventDefault(); onclose(); }
    if (event.key === 'ArrowDown') { event.preventDefault(); selectedIndex = Math.min(selectedIndex + 1, Math.max(0, filtered.length - 1)); }
    if (event.key === 'ArrowUp') { event.preventDefault(); selectedIndex = Math.max(selectedIndex - 1, 0); }
    if (event.key === 'Enter' && filtered[selectedIndex]) {
      event.preventDefault();
      onopen(filtered[selectedIndex].path);
    }
  }
</script>

<div class="backdrop" role="presentation" onclick={(event) => event.currentTarget === event.target && onclose()}>
  <div class="palette" role="dialog" aria-modal="true" aria-label="Quick Open">
    <input
      bind:this={input}
      bind:value={query}
      oninput={() => onquery(query)}
      onkeydown={keydown}
      aria-label="Search project files"
      placeholder="Go to file"
    />
    <div class="results" role="listbox">
      {#if loading && filtered.length === 0}
        <div class="empty">Indexing project files…</div>
      {:else}
        {#each filtered as file, index (file.path)}
          <button
            class:selected={index === selectedIndex}
            role="option"
            aria-selected={index === selectedIndex}
            onmouseenter={() => selectedIndex = index}
            onclick={() => onopen(file.path)}
          >
            <span class="name">{file.name}</span>
            <span class="path">{file.relative}</span>
          </button>
        {:else}
          <div class="empty">{query.trim() ? 'No matching files' : 'Type to filter project files'}</div>
        {/each}
      {/if}
    </div>
  </div>
</div>

<style>
  .backdrop{position:fixed;inset:24px 0 0;z-index:20;background:color-mix(in srgb,var(--atom-workspace-background) 75%,transparent)}
  .palette{position:relative;width:min(640px,calc(100vw - 24px));margin:50px auto 0;padding:6px;background:var(--atom-overlay-background);border-radius:6px;box-shadow:0 6px 12px -2px #0008}
  input{box-sizing:border-box;width:100%;height:34px;padding:6px 10px;border:1px solid var(--atom-border-color);border-radius:3px;outline:0;background:var(--atom-panel-background);color:var(--atom-text-color);font:14px system-ui;box-shadow:inset 0 1px 1px #0003}
  input:focus{border-color:var(--atom-accent);box-shadow:0 0 0 1px var(--atom-accent)}
  .results{margin-top:6px;border:1px solid var(--atom-border-color);background:var(--atom-panel-background);max-height:360px;overflow:auto}
  .results button{width:100%;min-height:34px;display:flex;align-items:center;justify-content:space-between;gap:12px;padding:4px 10px;border:0;border-bottom:1px solid var(--atom-border-color);background:transparent;color:var(--atom-text-color);font:inherit;text-align:left}
  .results button:last-child{border-bottom:0}
  .results button.selected{background:var(--atom-accent-background);color:var(--atom-text-selected)}
  .name{flex:0 1 auto;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .path{flex:1 1 auto;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:var(--atom-text-muted);font-size:11px;text-align:right}
  .results button.selected .path{color:inherit;opacity:.85}
  .empty{padding:12px;color:var(--atom-text-muted)}
</style>
