<script lang="ts">
  import type { ProjectRunner } from '../lib/models';
  export let grammar: string;
  export let issueCount = 0;
  export let onopenissues: () => void;
  export let runner: ProjectRunner | undefined;
  export let projectRunning: boolean;
  export let onrunproject: () => void;
</script>
<footer class="status-bar">
  <div class="left"><button title="Git branch">⑂ master</button><button title="Changes">＋ 1</button><button class="quiet" onclick={onopenissues}>{issueCount === 0 ? 'No Issues' : `${issueCount} Issues`}</button>{#if runner}<button class:missing={!runner.available} title={runner.available ? runner.command : `${runner.name} tool is not installed or not on PATH`} onclick={onrunproject}>{projectRunning ? '■' : '▶'} {runner.name}</button>{/if}</div>
  <div class="right"><button>Ln 4, Col 18</button><button>Spaces: 2</button><button>UTF-8</button><button>LF</button><button>{grammar}</button><button class="bell" aria-label="Notifications">♢</button></div>
</footer>
<style>
  .status-bar{height:24px;flex:0 0 24px;display:flex;align-items:stretch;justify-content:space-between;overflow:hidden;border-top:1px solid var(--atom-border-color);background:var(--atom-status-background);color:var(--atom-text-muted);font-size:11px;user-select:none}.left,.right{display:flex;min-width:0}.right{justify-content:flex-end}.status-bar button,.quiet{height:23px;display:flex;align-items:center;border:0;background:transparent;color:inherit;font:inherit;padding:0 7px;white-space:nowrap}.status-bar button:hover,.status-bar button:focus-visible{background:var(--atom-hover-background);color:var(--atom-text-color);outline:0}.status-bar button.missing{color:#e5c07b}.quiet{color:#707988}.bell{font-size:15px}@media(max-width:1100px){.quiet,.right button:nth-child(2),.right button:nth-child(3){display:none}}
</style>
