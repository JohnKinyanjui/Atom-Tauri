<script lang="ts">
  import type { EditorDocument, Pane } from '../lib/models';
  export let pane: Pane;
  export let documents: EditorDocument[];
  export let canClosePane = false;
  export let onactivate: (id: string) => void;
  export let onclose: (id: string) => void;
  export let oncloseall: () => void;
  export let oncloseothers: (id: string) => void;
  export let oncloseleft: (id: string) => void;
  export let oncloseright: (id: string) => void;
  export let onclosesaved: () => void;
  export let onsplitright: () => void;
  export let onsplitdown: () => void;
  export let onmovetab: (tabId: string, beforeTabId?: string) => void;
  export let onclosepane: () => void;
  export let onreveal: (tabId: string) => void;
  export let oncopypath: (tabId: string) => void;
  export let onreopen: () => void;
  const getDocument = (id: string) => documents.find((document) => document.id === id);
  const iconFor = (grammar: string): string => grammar === 'Go' ? 'GO' : grammar === 'Rust' ? 'RS' : grammar === 'Python' ? 'PY' : grammar === 'C++' ? 'C+' : grammar === 'C' ? 'C' : grammar === 'TypeScript' ? 'TS' : grammar === 'JSON' ? '{}' : grammar === 'Markdown' ? 'M↓' : grammar === 'JavaScript' ? 'JS' : grammar.toLowerCase() === 'svelte' ? 'S' : grammar.slice(0, 2).toUpperCase();
  let contextTabId: string | null = null;
  let contextX = 0;
  let contextY = 0;
  let dragOverTabId: string | null = null;
  function openContext(event: MouseEvent, tabId: string): void { event.preventDefault(); contextTabId = tabId; contextX = event.clientX; contextY = event.clientY; }
  function run(action: (id: string) => void): void { if (contextTabId) action(contextTabId); contextTabId = null; }
  function dragStart(event: DragEvent, tabId: string): void {
    event.dataTransfer?.setData('application/x-atom-tab', tabId);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
  }
  function dropOnBar(event: DragEvent): void {
    event.preventDefault();
    dragOverTabId = null;
    const tabId = event.dataTransfer?.getData('application/x-atom-tab');
    if (tabId) onmovetab(tabId);
  }
  function dropOnTab(event: DragEvent, beforeTabId: string): void {
    event.preventDefault();
    event.stopPropagation();
    dragOverTabId = null;
    const tabId = event.dataTransfer?.getData('application/x-atom-tab');
    if (tabId && tabId !== beforeTabId) onmovetab(tabId, beforeTabId);
  }
</script>

<div class="tab-bar" role="tablist" aria-label="Open files" tabindex="0" ondragover={(event) => { event.preventDefault(); if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'; }} ondrop={dropOnBar}>
  {#each pane.tabs as tab (tab.id)}
    {@const document = getDocument(tab.documentId)}
    {#if document}
      <button
        draggable="true"
        class:active={pane.activeTabId === tab.id}
        class:modified={document.modified}
        class:drop-target={dragOverTabId === tab.id}
        class="tab"
        role="tab"
        aria-selected={pane.activeTabId === tab.id}
        title={document.path}
        onclick={() => onactivate(document.id)}
        ondragstart={(event) => dragStart(event, tab.id)}
        ondragover={(event) => { event.preventDefault(); event.stopPropagation(); dragOverTabId = tab.id; if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'; }}
        ondragleave={() => { if (dragOverTabId === tab.id) dragOverTabId = null; }}
        ondrop={(event) => dropOnTab(event, tab.id)}
        oncontextmenu={(event) => openContext(event, tab.id)}
      >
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
    <button role="menuitem" onclick={() => { onclosesaved(); contextTabId = null; }}>Close Saved Tabs</button>
    <button role="menuitem" onclick={() => run(oncloseleft)}>Close Tabs to the Left</button>
    <button role="menuitem" onclick={() => run(oncloseright)}>Close Tabs to the Right</button>
    <button role="menuitem" onclick={() => { oncloseall(); contextTabId = null; }}>Close All Tabs</button>
    <div></div>
    <button role="menuitem" onclick={() => { onsplitright(); contextTabId = null; }}>Split Right</button>
    <button role="menuitem" onclick={() => { onsplitdown(); contextTabId = null; }}>Split Down</button>
    {#if canClosePane}<button role="menuitem" onclick={() => { onclosepane(); contextTabId = null; }}>Close Pane</button>{/if}
    <div></div>
    <button role="menuitem" onclick={() => run(onreveal)}>Reveal in Tree View</button>
    <button role="menuitem" onclick={() => run(oncopypath)}>Copy Path</button>
    <button role="menuitem" onclick={() => { onreopen(); contextTabId = null; }}>Reopen Closed Tab</button>
  </div>
{/if}

<style>
  .tab-bar{height:30px;display:flex;flex:0 0 30px;overflow-x:auto;overflow-y:hidden;background:var(--atom-tab-bar-background);box-shadow:inset 0 -1px var(--atom-border-color);scrollbar-width:none}.tab-bar::-webkit-scrollbar{display:none}
  .tab{position:relative;height:30px;min-width:112px;max-width:264px;flex:1 1 0;display:flex;align-items:center;justify-content:center;gap:5px;padding:0 25px 0 10px;border:0;border-left:1px solid var(--atom-border-color);border-radius:0;background:var(--atom-tab-background);color:var(--atom-text-muted);font:inherit;white-space:nowrap;cursor:default}.tab:first-child{border-left-color:transparent}.tab.active{color:var(--atom-text-highlight);background:var(--atom-editor-background)}.tab.active::before{content:'';position:absolute;inset:0 auto 0 -1px;width:2px;background:var(--atom-accent)}.tab.drop-target{box-shadow:inset 2px 0 0 var(--atom-accent)}
  .title{overflow:hidden;text-overflow:ellipsis}.file-icon{color:var(--atom-syntax-yellow);font-size:9px}.close-icon{position:absolute;right:6px;width:18px;height:18px;line-height:17px;border-radius:3px;transform:scale(0);font-size:14px}.tab:hover .close-icon,.tab.modified .close-icon{transform:scale(1)}.tab.modified .close-icon{color:var(--atom-accent);font-size:10px}.tab.modified:hover .close-icon{font-size:14px}.tab.modified:hover .close-icon::first-letter{font-size:0}.close-icon:hover{background:var(--atom-accent);color:var(--atom-text-selected)!important}.tab:focus-visible{outline:1px solid var(--atom-accent);outline-offset:-2px}
  .context-backdrop{position:fixed;inset:0;z-index:60;border:0;background:transparent}.tab-context{position:fixed;z-index:61;min-width:190px;padding:4px;border:1px solid var(--atom-border-color);border-radius:3px;background:var(--atom-overlay-background);box-shadow:0 5px 14px #0008}.tab-context button{display:block;width:100%;height:27px;padding:0 9px;border:0;background:transparent;color:var(--atom-text-color);font:12px system-ui;text-align:left}.tab-context button:hover{background:var(--atom-accent-background);color:var(--atom-text-selected)}.tab-context div{height:1px;margin:4px 0;background:var(--atom-border-color)}
</style>
