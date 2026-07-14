<script lang="ts">
  import type { EditorDocument, EditorIssue, LspDiagnostic, NavigationTarget, PaneNode, ProjectRunEvent, ProjectTreeEntry } from '../lib/models';
  import ProjectTree from './ProjectTree.svelte';
  import TabBar from './TabBar.svelte';
  import CodeEditor from './CodeEditor.svelte';
  import DiagnosticsPanel from './DiagnosticsPanel.svelte';
  import OutputPanel from './OutputPanel.svelte';
  export let documents: EditorDocument[];
  export let paneTree: PaneNode;
  export let activePaneId: string;
  export let tree: ProjectTreeEntry[];
  export let selectedPath: string;
  export let sidebarWidth: number;
  export let onactivate: (paneId: string, documentId: string) => void;
  export let onfocuspane: (paneId: string) => void;
  export let onclose: (id: string) => void;
  export let oncloseall: (paneId: string) => void;
  export let oncloseothers: (id: string) => void;
  export let oncloseleft: (id: string) => void;
  export let oncloseright: (id: string) => void;
  export let onclosesaved: (paneId: string) => void;
  export let onsplitpane: (paneId: string, orientation: 'horizontal' | 'vertical') => void;
  export let onresizeaxis: (axisId: string, index: number, first: number, second: number) => void;
  export let onmovetab: (tabId: string, targetPaneId: string, beforeTabId?: string) => void;
  export let onclosepane: (paneId: string) => void;
  export let onreveal: (tabId: string) => void;
  export let oncopypath: (tabId: string) => void;
  export let onreopen: () => void;
  export let onselecttree: (entry: ProjectTreeEntry) => void;
  export let ontoggletree: (id: string) => void;
  export let onresize: (width: number) => void;
  export let onedit: (content: string) => void;
  export let oncursor: (documentId: string, line: number, character: number, scrollTop: number) => void;
  export let diagnosticsFor: (document: EditorDocument) => LspDiagnostic[];
  export let navigationTarget: NavigationTarget | undefined;
  export let initialCursors: Record<string, { line: number; character: number }>;
  export let ondefinition: (line: number, character: number) => void;
  export let onhover: (line: number, character: number) => Promise<string | null>;
  export let oncomplete: (line: number, character: number) => Promise<Array<{ label: string; detail?: string; type?: string; apply?: string; info?: string }>>;
  export let issues: EditorIssue[];
  export let issuesOpen: boolean;
  export let issuesHeight: number;
  export let onselectissue: (issue: EditorIssue) => void;
  export let oncloseissues: () => void;
  export let onissuesheight: (height: number) => void;
  export let outputOpen: boolean;
  export let outputTitle: string;
  export let outputLines: ProjectRunEvent[];
  export let outputHeight: number;
  export let projectRunning: boolean;
  export let onstopproject: () => void;
  export let onclearoutput: () => void;
  export let oncloseoutput: () => void;
  export let onoutputheight: (height: number) => void;
  let dragging = false;
  let paneResize: {
    axisId: string;
    index: number;
    orientation: 'horizontal' | 'vertical';
    start: number;
    firstPixels: number;
    secondPixels: number;
    firstWeight: number;
    secondWeight: number;
  } | undefined;

  function releasePointer(target: EventTarget | null, pointerId: number): void {
    const element = target as HTMLElement | null;
    if (!element?.hasPointerCapture?.(pointerId)) return;
    try { element.releasePointerCapture(pointerId); } catch { /* already released */ }
  }

  function beginResize(event: PointerEvent): void {
    dragging = true;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }
  function resize(event: PointerEvent): void {
    if (dragging) onresize(Math.max(150, Math.min(480, event.clientX)));
  }
  function endResize(event?: PointerEvent): void {
    if (event) releasePointer(event.currentTarget, event.pointerId);
    dragging = false;
  }

  function beginPaneResize(event: PointerEvent, node: Extract<PaneNode, { kind: 'axis' }>, index: number): void {
    const divider = event.currentTarget as HTMLElement;
    const first = divider.previousElementSibling as HTMLElement | null;
    const second = divider.nextElementSibling as HTMLElement | null;
    if (!first || !second) return;
    const firstRect = first.getBoundingClientRect();
    const secondRect = second.getBoundingClientRect();
    paneResize = {
      axisId: node.id,
      index,
      orientation: node.orientation,
      start: node.orientation === 'horizontal' ? event.clientX : event.clientY,
      firstPixels: node.orientation === 'horizontal' ? firstRect.width : firstRect.height,
      secondPixels: node.orientation === 'horizontal' ? secondRect.width : secondRect.height,
      firstWeight: node.sizes[index] ?? 0.5,
      secondWeight: node.sizes[index + 1] ?? 0.5,
    };
    divider.setPointerCapture(event.pointerId);
  }

  function resizePanes(event: PointerEvent): void {
    if (!paneResize) return;
    const coordinate = paneResize.orientation === 'horizontal' ? event.clientX : event.clientY;
    const totalPixels = paneResize.firstPixels + paneResize.secondPixels;
    const desiredMinimum = paneResize.orientation === 'horizontal' ? 120 : 90;
    const minimum = Math.min(desiredMinimum, Math.max(20, totalPixels / 2 - 2));
    const firstPixels = Math.max(minimum, Math.min(totalPixels - minimum, paneResize.firstPixels + coordinate - paneResize.start));
    const pairWeight = paneResize.firstWeight + paneResize.secondWeight;
    const firstWeight = pairWeight * (firstPixels / totalPixels);
    onresizeaxis(paneResize.axisId, paneResize.index, firstWeight, pairWeight - firstWeight);
  }

  function endPaneResize(event?: PointerEvent): void {
    if (event) releasePointer(event.currentTarget, event.pointerId);
    paneResize = undefined;
  }

  const documentForPane = (node: PaneNode): EditorDocument | undefined => {
    if (node.kind !== 'pane') return undefined;
    const tab = node.tabs.find((candidate) => candidate.id === node.activeTabId);
    return documents.find((document) => document.id === tab?.documentId);
  };

  function countPanes(node: PaneNode): number {
    return node.kind === 'pane' ? 1 : node.children.reduce((total, child) => total + countPanes(child), 0);
  }
  $: paneCount = countPanes(paneTree);
</script>

{#snippet renderPaneNode(node: PaneNode)}
  {#if node.kind === 'axis'}
    <div class:horizontal={node.orientation === 'horizontal'} class:vertical={node.orientation === 'vertical'} class="pane-axis">
      {#each node.children as child, index (child.id)}
        <div class="axis-child" style={`flex:${node.sizes[index] ?? 1} 1 0`}>
          {@render renderPaneNode(child)}
        </div>
        {#if index < node.children.length - 1}<button type="button" class="pane-divider" aria-label="Resize editor panes" onpointerdown={(event) => beginPaneResize(event, node, index)} onpointermove={resizePanes} onpointerup={endPaneResize} onpointercancel={endPaneResize} onlostpointercapture={endPaneResize}></button>{/if}
      {/each}
    </div>
  {:else}
    {@const paneDocument = documentForPane(node)}
    <section class:active-pane={node.id === activePaneId} class="editor-pane" aria-label="Editor pane" onfocusin={() => onfocuspane(node.id)}>
      <TabBar
        pane={node}
        {documents}
        canClosePane={paneCount > 1}
        onactivate={(documentId) => onactivate(node.id, documentId)}
        {onclose}
        oncloseall={() => oncloseall(node.id)}
        {oncloseothers}
        {oncloseleft}
        {oncloseright}
        onclosesaved={() => onclosesaved(node.id)}
        onsplitright={() => onsplitpane(node.id, 'horizontal')}
        onsplitdown={() => onsplitpane(node.id, 'vertical')}
        onmovetab={(tabId, beforeTabId) => onmovetab(tabId, node.id, beforeTabId)}
        onclosepane={() => onclosepane(node.id)}
        {onreveal}
        {oncopypath}
        {onreopen}
      />
      {#if paneDocument}
        <CodeEditor
          document={paneDocument}
          onchange={onedit}
          diagnostics={diagnosticsFor(paneDocument)}
          navigationTarget={node.id === activePaneId ? navigationTarget : undefined}
          initialCursor={initialCursors[paneDocument.path] ?? initialCursors[paneDocument.path.replaceAll('/', '\\').toLowerCase()]}
          oncursor={(line, character, scrollTop) => oncursor(paneDocument.id, line, character, scrollTop)}
          {ondefinition}
          {onhover}
          {oncomplete}
        />
      {:else}
        <div class="empty-pane">
          <span>Empty Pane</span>
          <small>Open a file from the project tree</small>
          {#if paneCount > 1}<button onclick={() => onclosepane(node.id)}>Close Pane</button>{/if}
        </div>
      {/if}
    </section>
  {/if}
{/snippet}

<main class:dragging class="workspace">
  <section class="sidebar" style={`width:${sidebarWidth}px`}>
    <ProjectTree entries={tree} {selectedPath} onselect={onselecttree} ontoggle={ontoggletree} />
  </section>
  <button type="button" class="resize-handle" aria-label="Resize project tree" onpointerdown={beginResize} onpointermove={resize} onpointerup={endResize} onpointercancel={endResize} onlostpointercapture={endResize}></button>
  <section class="workbench">
    <div class="pane-area">
      {@render renderPaneNode(paneTree)}
    </div>
    {#if issuesOpen}<DiagnosticsPanel {issues} height={issuesHeight} onselect={onselectissue} onclose={oncloseissues} onheight={onissuesheight} />{/if}
    {#if outputOpen}<OutputPanel title={outputTitle} lines={outputLines} running={projectRunning} height={outputHeight} onstop={onstopproject} onclear={onclearoutput} onclose={oncloseoutput} onheight={onoutputheight} />{/if}
  </section>
</main>

<style>
  .workspace{display:flex;flex:1;min-height:0;min-width:0;background:var(--atom-workspace-background)}.workspace.dragging{cursor:col-resize;user-select:none}.sidebar{flex:0 0 auto;min-width:150px;max-width:480px;min-height:0;border-right:1px solid var(--atom-border-color);background:var(--atom-tree-background)}.resize-handle{display:block;width:8px;min-width:8px;margin-left:-4px;margin-right:-4px;padding:0;border:0;background:transparent;z-index:4;cursor:col-resize;outline:0}.resize-handle:focus-visible{background:var(--atom-accent-background)}.workbench{display:flex;flex:1;min-width:180px;min-height:0;flex-direction:column;background:var(--atom-editor-background)}.pane-area{display:flex;flex:1;min-width:0;min-height:0}.pane-axis{display:flex;flex:1;min-width:0;min-height:0}.pane-axis.horizontal{flex-direction:row}.pane-axis.vertical{flex-direction:column}.axis-child{display:flex;min-width:0;min-height:0;overflow:hidden}.pane-axis.horizontal>.axis-child{min-width:120px}.pane-axis.vertical>.axis-child{min-height:90px}.pane-divider{z-index:3;flex:0 0 5px;padding:0;border:0;background:var(--atom-border-color);outline:0}.pane-axis.horizontal>.pane-divider{cursor:col-resize}.pane-axis.vertical>.pane-divider{cursor:row-resize}.pane-divider:hover,.pane-divider:focus-visible{background:var(--atom-accent)}.editor-pane{position:relative;display:flex;flex:1;min-width:120px;min-height:90px;flex-direction:column;overflow:hidden;border:1px solid transparent;background:var(--atom-editor-background)}.editor-pane.active-pane{border-color:color-mix(in srgb,var(--atom-accent) 52%,transparent)}.empty-pane{display:flex;flex:1;flex-direction:column;align-items:center;justify-content:center;gap:5px;border:0;background:var(--atom-editor-background);color:var(--atom-text-muted)}.empty-pane span{color:var(--atom-text-color);font-size:13px}.empty-pane small{font-size:10px}.empty-pane button{height:26px;margin-top:5px;padding:0 9px;border:1px solid var(--atom-border-color);border-radius:3px;background:var(--atom-panel-background);color:var(--atom-text-color);font:11px system-ui}.empty-pane button:hover{border-color:var(--atom-accent)}
</style>
