<script lang="ts">
  import type { EditorDocument, EditorIssue, LspDiagnostic, NavigationTarget, Pane, ProjectTreeEntry } from '../lib/models';
  import ProjectTree from './ProjectTree.svelte';
  import TabBar from './TabBar.svelte';
  import CodeEditor from './CodeEditor.svelte';
  import DiagnosticsPanel from './DiagnosticsPanel.svelte';
  export let documents: EditorDocument[];
  export let pane: Pane;
  export let activeDocument: EditorDocument | undefined;
  export let tree: ProjectTreeEntry[];
  export let selectedPath: string;
  export let sidebarWidth: number;
  export let onactivate: (id: string) => void;
  export let onclose: (id: string) => void;
  export let oncloseall: () => void;
  export let oncloseothers: (id: string) => void;
  export let oncloseleft: (id: string) => void;
  export let oncloseright: (id: string) => void;
  export let onselecttree: (entry: ProjectTreeEntry) => void;
  export let ontoggletree: (id: string) => void;
  export let onresize: (width: number) => void;
  export let onedit: (content: string) => void;
  export let diagnostics: LspDiagnostic[];
  export let navigationTarget: NavigationTarget | undefined;
  export let ondefinition: (line: number, character: number) => void;
  export let onhover: (line: number, character: number) => Promise<string | null>;
  export let issues: EditorIssue[];
  export let issuesOpen: boolean;
  export let onselectissue: (issue: EditorIssue) => void;
  export let oncloseissues: () => void;
  let dragging = false;
  function beginResize(event: PointerEvent): void {
    dragging = true; (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }
  function resize(event: PointerEvent): void { if (dragging) onresize(Math.max(150, Math.min(480, event.clientX))); }
  function endResize(): void { dragging = false; }
</script>

<main class:dragging class="workspace">
  <section class="sidebar" style={`width:${sidebarWidth}px`}>
    <ProjectTree entries={tree} {selectedPath} onselect={onselecttree} ontoggle={ontoggletree} />
  </section>
  <button class="resize-handle" aria-label="Resize project tree" onpointerdown={beginResize} onpointermove={resize} onpointerup={endResize} onpointercancel={endResize}></button>
  <section class="pane">
    <TabBar {pane} {documents} {onactivate} {onclose} {oncloseall} {oncloseothers} {oncloseleft} {oncloseright} />
    {#if activeDocument}
      <CodeEditor document={activeDocument} onchange={onedit} {diagnostics} {navigationTarget} {ondefinition} {onhover} />
    {:else}
      <div class="empty-editor">
        <div class="atom-mark">A</div>
        <h1>Atom</h1>
        <p>Open a folder or file to start editing.</p>
        <kbd>Ctrl+Shift+O</kbd>
      </div>
    {/if}
    {#if issuesOpen}<DiagnosticsPanel {issues} onselect={onselectissue} onclose={oncloseissues} />{/if}
  </section>
</main>

<style>
  .workspace{display:flex;flex:1;min-height:0;min-width:0;background:var(--atom-workspace-background)}.workspace.dragging{cursor:col-resize;user-select:none}.sidebar{flex:0 0 auto;min-width:150px;max-width:480px;min-height:0;border-right:1px solid var(--atom-border-color);background:var(--atom-tree-background)}.resize-handle{display:block;width:8px;min-width:8px;margin-left:-4px;margin-right:-4px;padding:0;border:0;background:transparent;z-index:4;cursor:col-resize;outline:0}.resize-handle:focus-visible{background:var(--atom-accent-background)}.pane{display:flex;flex-direction:column;flex:1;min-width:180px;min-height:0;background:var(--atom-editor-background)}
  .empty-editor{flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;color:var(--atom-text-muted);user-select:none}.empty-editor .atom-mark{width:64px;height:64px;display:grid;place-items:center;border:2px solid var(--atom-accent);border-radius:50%;color:var(--atom-accent);font:300 34px system-ui}.empty-editor h1{margin:14px 0 3px;color:var(--atom-text-highlight);font:300 22px system-ui}.empty-editor p{margin:0 0 14px;font-size:12px}.empty-editor kbd{padding:4px 8px;border:1px solid var(--atom-border-color);border-radius:3px;background:var(--atom-panel-background);color:var(--atom-text-muted);font:10px system-ui}
</style>
