<script lang="ts">
  import { tick } from 'svelte';
  import type { AtomCommand } from '../lib/models';
  export let commands: AtomCommand[];
  export let onexecute: (id: string) => void;
  export let onclose: () => void;
  let query = '';
  let selectedIndex = 0;
  let input: HTMLInputElement;
  $: filtered = commands.filter((command) => command.label.toLowerCase().includes(query.toLowerCase()));
  $: query, selectedIndex = 0;
  tick().then(() => input?.focus());
  function keydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') onclose();
    if (event.key === 'ArrowDown') { event.preventDefault(); selectedIndex = Math.min(selectedIndex + 1, filtered.length - 1); }
    if (event.key === 'ArrowUp') { event.preventDefault(); selectedIndex = Math.max(selectedIndex - 1, 0); }
    if (event.key === 'Enter' && filtered[selectedIndex]) onexecute(filtered[selectedIndex].id);
  }
</script>

<div class="backdrop" style="inset:24px 0 0" role="presentation" onclick={(event) => event.currentTarget === event.target && onclose()}>
  <div class="palette" role="dialog" aria-modal="true" aria-label="Command Palette">
    <input bind:this={input} bind:value={query} onkeydown={keydown} aria-label="Search commands" placeholder="Search commands" />
    <div class="results" role="listbox">
      {#each filtered as command, index (command.id)}
        <button class:selected={index === selectedIndex} role="option" aria-selected={index === selectedIndex} onmouseenter={() => selectedIndex = index} onclick={() => onexecute(command.id)}>
          <span>{command.label}</span>{#if command.keybinding}<kbd>{command.keybinding}</kbd>{/if}
        </button>
      {:else}<div class="empty">No matching commands</div>{/each}
    </div>
  </div>
</div>

<style>
  .backdrop{position:fixed;inset:32px 0 0;z-index:20;background:color-mix(in srgb,var(--atom-workspace-background) 75%,transparent)}.palette{position:relative;width:min(600px,calc(100vw - 24px));margin:50px auto 0;padding:6px;background:var(--atom-overlay-background);border-radius:6px;box-shadow:0 6px 12px -2px #0008}input{box-sizing:border-box;width:100%;height:34px;padding:6px 10px;border:1px solid var(--atom-border-color);border-radius:3px;outline:0;background:var(--atom-panel-background);color:var(--atom-text-color);font:14px system-ui;box-shadow:inset 0 1px 1px #0003}input:focus{border-color:var(--atom-accent);box-shadow:0 0 0 1px var(--atom-accent)}.results{margin-top:6px;border:1px solid var(--atom-border-color);background:var(--atom-panel-background);max-height:310px;overflow:auto}.results button{width:100%;height:37px;display:flex;align-items:center;justify-content:space-between;padding:0 10px;border:0;border-bottom:1px solid var(--atom-border-color);background:transparent;color:var(--atom-text-color);font:inherit;text-align:left}.results button:last-child{border-bottom:0}.results button.selected{background:var(--atom-accent-background);color:var(--atom-text-selected)}.results kbd{padding:2px 6px;border:1px solid var(--atom-border-color);border-radius:3px;background:var(--atom-hover-background);color:inherit;font:10px system-ui}.empty{padding:12px;color:var(--atom-text-muted)}
</style>
