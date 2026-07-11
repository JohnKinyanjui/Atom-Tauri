<script lang="ts">
  import type { EditorDocument, Pane } from '../lib/models';
  export let pane: Pane;
  export let documents: EditorDocument[];
  export let onactivate: (id: string) => void;
  export let onclose: (id: string) => void;
  export let oncloseall: () => void;
  export let oncloseothers: (id: string) => void;
  export let oncloseleft: (id: string) => void;
  export let oncloseright: (id: string) => void;
  const getDocument = (id: string) => documents.find((document) => document.id === id);
  const iconFor = (grammar: string): string => grammar === 'Go' ? 'GO' : grammar === 'Rust' ? 'RS' : grammar === 'Python' ? 'PY' : grammar === 'C++' ? 'C+' : grammar === 'C' ? 'C' : grammar === 'TypeScript' ? 'TS' : grammar === 'JSON' ? '{}' : grammar === 'Markdown' ? 'M↓' : grammar === 'JavaScript' ? 'JS' : grammar.toLowerCase() === 'svelte' ? 'S' : grammar.slice(0, 2).toUpperCase();
  let contextTabId: string | null = null;
  let contextX = 0;
  let contextY = 0;
  function openContext(event: MouseEvent, tabId: string): void { event.preventDefault(); contextTabId = tabId; contextX = event.clientX; contextY = event.clientY; }
  function run(action: (id: string) => void): void { if (contextTabId) action(contextTabId); contextTabId = null; }
</script>

<div class="tab-bar" role="tablist" aria-label="Open files">
  {#each pane.tabs as tab (tab.id)}
    {@const document = getDocument(tab.documentId)}
    {#if document}
      <button class:active={pane.activeTabId === tab.id} class:modified={document.modified} class="tab" role="tab" aria-selected={pane.activeTabId === tab.id} onclick={() => onactivate(document.id)} oncontextmenu={(event) => openContext(event, tab.id)}>
        <span class="file-icon">{iconFor(document.grammar)}</span><span class="title">{document.title}</span>
        <span class="close-icon" role="button" aria-label={`Close ${document.title}`} tabindex="0" onclick={(event) => { event.stopPropagation(); onclose(tab.id); }} onkeydown={(event) => { if (event.key === 'Enter') onclose(tab.id); }}>{document.modified ? '●' : '×'}</span>
      </button>
    {/if}
  {/each}
</div>
{#if contextTabId}
  <button class="context-backdrop" aria-label="Close tab menu" onclick={() => contextTabId = null}></button>
  <div class="tab-context" style={`left:${contextX}px;top:${contextY}px`} role="menu">
    <button role="menuitem" onclick={() => run(onclose)}>Close</button>
    <button role="menuitem" onclick={() => run(oncloseothers)}>Close Other Tabs</button>
    <button role="menuitem" onclick={() => run(oncloseleft)}>Close Tabs to the Left</button>
    <button role="menuitem" onclick={() => run(oncloseright)}>Close Tabs to the Right</button>
    <div></div>
    <button role="menuitem" onclick={() => { oncloseall(); contextTabId = null; }}>Close All Tabs</button>
  </div>
{/if}

<style>
  .tab-bar{height:30px;display:flex;flex:0 0 30px;overflow-x:auto;overflow-y:hidden;background:var(--atom-tab-bar-background);box-shadow:inset 0 -1px var(--atom-border-color);scrollbar-width:none}.tab-bar::-webkit-scrollbar{display:none}
  .tab{position:relative;height:30px;min-width:112px;max-width:264px;flex:1 1 0;display:flex;align-items:center;justify-content:center;gap:5px;padding:0 25px 0 10px;border:0;border-left:1px solid var(--atom-border-color);border-radius:0;background:var(--atom-tab-background);color:var(--atom-text-muted);font:inherit;white-space:nowrap;cursor:default}.tab:first-child{border-left-color:transparent}.tab.active{color:var(--atom-text-highlight);background:var(--atom-editor-background)}.tab.active::before{content:'';position:absolute;inset:0 auto 0 -1px;width:2px;background:var(--atom-accent)}
  .title{overflow:hidden;text-overflow:ellipsis}.file-icon{color:var(--atom-syntax-yellow);font-size:9px}.close-icon{position:absolute;right:6px;width:18px;height:18px;line-height:17px;border-radius:3px;transform:scale(0);font-size:14px}.tab:hover .close-icon,.tab.modified .close-icon{transform:scale(1)}.tab.modified .close-icon{color:var(--atom-accent);font-size:10px}.tab.modified:hover .close-icon{font-size:14px}.tab.modified:hover .close-icon::first-letter{font-size:0}.close-icon:hover{background:var(--atom-accent);color:var(--atom-text-selected)!important}.tab:focus-visible{outline:1px solid var(--atom-accent);outline-offset:-2px}
  .context-backdrop{position:fixed;inset:0;z-index:60;border:0;background:transparent}.tab-context{position:fixed;z-index:61;min-width:190px;padding:4px;border:1px solid var(--atom-border-color);border-radius:3px;background:var(--atom-overlay-background);box-shadow:0 5px 14px #0008}.tab-context button{display:block;width:100%;height:27px;padding:0 9px;border:0;background:transparent;color:var(--atom-text-color);font:12px system-ui;text-align:left}.tab-context button:hover{background:var(--atom-accent-background);color:var(--atom-text-selected)}.tab-context div{height:1px;margin:4px 0;background:var(--atom-border-color)}
</style>
