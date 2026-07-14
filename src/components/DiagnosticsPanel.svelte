<script lang="ts">
  import type { EditorIssue } from '../lib/models';
  export let issues: EditorIssue[];
  export let height = 180;
  export let onselect: (issue: EditorIssue) => void;
  export let onclose: () => void;
  export let onheight: (height: number) => void = () => undefined;
  const severity = (value?: number): string => value === 1 ? 'error' : value === 2 ? 'warning' : 'info';
  const fileName = (path: string): string => path.split(/[\\/]/).pop() ?? path;
  let panelHeight = height;
  let resizeStartY = 0;
  let resizeStartHeight = height;
  $: if (height !== panelHeight && resizeStartY === 0) panelHeight = height;
  function beginResize(event: PointerEvent): void {
    resizeStartY = event.clientY;
    resizeStartHeight = panelHeight;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }
  function resize(event: PointerEvent): void {
    if (!(event.currentTarget as HTMLElement).hasPointerCapture(event.pointerId)) return;
    panelHeight = Math.max(80, Math.min(520, resizeStartHeight + resizeStartY - event.clientY));
    onheight(panelHeight);
  }
  function endResize(event?: PointerEvent): void {
    if (event) {
      const element = event.currentTarget as HTMLElement;
      if (element.hasPointerCapture?.(event.pointerId)) {
        try { element.releasePointerCapture(event.pointerId); } catch { /* already released */ }
      }
    }
    resizeStartY = 0;
    onheight(panelHeight);
  }
</script>
<section class="diagnostics-dock" style={`height:${panelHeight}px;flex-basis:${panelHeight}px`} aria-label="Diagnostics">
  <button type="button" class="resize-handle" aria-label="Resize diagnostics panel" onpointerdown={beginResize} onpointermove={resize} onpointerup={endResize} onpointercancel={endResize} onlostpointercapture={endResize}></button>
  <header><strong>Diagnostics</strong><span>{issues.length} {issues.length === 1 ? 'issue' : 'issues'}</span><button onclick={onclose} aria-label="Close diagnostics">×</button></header>
  <div class="issue-list">
    {#each issues as issue, index (`${issue.path}:${issue.diagnostic.range.start.line}:${issue.diagnostic.range.start.character}:${index}`)}
      <button onclick={() => onselect(issue)}>
        <span class={`severity ${severity(issue.diagnostic.severity)}`}></span>
        <span class="message">{issue.diagnostic.message}</span>
        <span class="source">{issue.diagnostic.source ?? 'LSP'}</span>
        <span class="location">{fileName(issue.path)}:{issue.diagnostic.range.start.line + 1}:{issue.diagnostic.range.start.character + 1}</span>
      </button>
    {:else}<div class="empty">No diagnostics</div>{/each}
  </div>
</section>
<style>
  .diagnostics-dock{position:relative;flex-shrink:0;border-top:1px solid var(--atom-border-color);background:var(--atom-panel-background);color:var(--atom-text-color)}.resize-handle{position:absolute;top:-4px;left:0;right:0;z-index:4;width:100%;height:8px;padding:0;border:0;background:transparent;cursor:row-resize}.resize-handle:hover,.resize-handle:focus-visible{background:var(--atom-accent);outline:0}header{height:30px;display:flex;align-items:center;gap:10px;padding:0 8px;border-bottom:1px solid var(--atom-border-color)}header strong{font-size:11px}header span{color:var(--atom-text-muted);font-size:10px}header button{margin-left:auto;width:26px;height:24px;border:0;background:transparent;color:var(--atom-text-muted);font-size:16px}header button:hover{background:var(--atom-hover-background);color:var(--atom-text-highlight)}.issue-list{height:calc(100% - 31px);overflow:auto}.issue-list>button{width:100%;height:28px;display:grid;grid-template-columns:10px minmax(200px,1fr) 90px 190px;align-items:center;gap:8px;padding:0 10px;border:0;border-bottom:1px solid var(--atom-border-color);background:transparent;color:var(--atom-text-color);text-align:left}.issue-list>button:hover{background:var(--atom-hover-background)}.severity{width:6px;height:6px;border-radius:50%}.severity.error{background:#e05252}.severity.warning{background:#e5c07b}.severity.info{background:#61afef}.message,.source,.location{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.source,.location{color:var(--atom-text-muted);font-size:10px}.empty{padding:14px;color:var(--atom-text-muted);font-size:11px}
</style>
