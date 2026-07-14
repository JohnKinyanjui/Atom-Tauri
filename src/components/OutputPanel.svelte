<script lang="ts">
  import type { ProjectRunEvent } from '../lib/models';

  export let title: string;
  export let lines: ProjectRunEvent[];
  export let running: boolean;
  export let height = 190;
  export let onstop: () => void;
  export let onclear: () => void;
  export let onclose: () => void;
  export let onheight: (height: number) => void = () => undefined;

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
    panelHeight = Math.max(90, Math.min(600, resizeStartHeight + resizeStartY - event.clientY));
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

<section class="output-dock" style={`height:${panelHeight}px;flex-basis:${panelHeight}px`} aria-label="Project output">
  <button type="button" class="resize-handle" aria-label="Resize output panel" onpointerdown={beginResize} onpointermove={resize} onpointerup={endResize} onpointercancel={endResize} onlostpointercapture={endResize}></button>
  <header>
    <strong>Output</strong>
    <span>{title}</span>
    <div class="actions">
      {#if running}<button title="Stop project" onclick={onstop}>■</button>{/if}
      <button title="Clear output" onclick={onclear}>Clear</button>
      <button title="Close output" aria-label="Close output" onclick={onclose}>×</button>
    </div>
  </header>
  <div class="output-lines" role="log" aria-live="polite">
    {#if lines.length === 0}<p>Run the project to see its output.</p>{/if}
    {#each lines as line}
      <div class:stderr={line.kind === 'stderr'} class:system={line.kind === 'system' || line.kind === 'exit' || line.kind === 'stopped'}>{line.text}</div>
    {/each}
  </div>
</section>

<style>
  .output-dock{position:relative;flex-shrink:0;min-height:90px;border-top:1px solid var(--atom-border-color);background:var(--atom-panel-background);color:var(--atom-text-color)}.resize-handle{position:absolute;top:-4px;left:0;right:0;z-index:4;width:100%;height:8px;padding:0;border:0;background:transparent;cursor:row-resize}.resize-handle:hover,.resize-handle:focus-visible{background:var(--atom-accent);outline:0}header{height:30px;display:flex;align-items:center;gap:9px;padding:0 8px;border-bottom:1px solid var(--atom-border-color)}header strong{font-size:11px}header span{color:var(--atom-text-muted);font-size:10px}.actions{display:flex;align-items:center;margin-left:auto}.actions button{height:24px;padding:0 7px;border:0;background:transparent;color:var(--atom-text-muted);font:11px system-ui}.actions button:hover{background:var(--atom-hover-background);color:var(--atom-text-highlight)}.output-lines{height:calc(100% - 31px);box-sizing:border-box;overflow:auto;padding:7px 10px;font:11px/1.5 Menlo,Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere}.output-lines div{min-height:17px}.output-lines .stderr{color:#e06c75}.output-lines .system{color:#61afef}.output-lines p{margin:0;color:var(--atom-text-muted)}
</style>
