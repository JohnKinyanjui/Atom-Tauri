<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import type { RecentProject } from '../lib/models';

  export let onopenfolder: () => void;
  export let onpackages: () => void;
  export let oninstall: () => void;
  export let onsettings: () => void;
  export let oncommandpalette: () => void;
  export let ontoggletree: () => void;
  export let projectName: string;
  export let documentTitle: string;
  export let recentProjects: RecentProject[];
  export let onopenrecent: (path: string) => void;

  let openMenu: 'file' | 'edit' | 'view' | 'packages' | null = null;
  $: nativeTitle = `${documentTitle} — ${projectName} — Atom`;
  $: if ('__TAURI_INTERNALS__' in globalThis) void getCurrentWindow().setTitle(nativeTitle).catch(() => undefined);

  function toggle(menu: typeof openMenu): void {
    openMenu = openMenu === menu ? null : menu;
  }
  function closeMenus(): void {
    openMenu = null;
  }
</script>

<header class="title-bar">
  <nav class="menu" aria-label="Application menu">
    <div class="menu-item">
      <button type="button" onclick={() => toggle('file')}>File</button>
      {#if openMenu === 'file'}
        <div class="dropdown">
          <button type="button" onclick={() => { closeMenus(); onopenfolder(); }}>
            <span>Open Folder…</span><kbd>Ctrl+Shift+O</kbd>
          </button>
          <div class="separator"></div>
          <button type="button" onclick={() => { closeMenus(); onsettings(); }}>
            <span>Settings…</span><kbd>Ctrl+,</kbd>
          </button>
          {#if recentProjects.length}
            <div class="separator"></div>
            <div class="menu-label">Recent Projects</div>
            {#each recentProjects as project (project.path)}
              <button type="button" class="recent" title={project.path} onclick={() => { closeMenus(); onopenrecent(project.path); }}>
                <span>{project.name}</span><small>{project.path}</small>
              </button>
            {/each}
          {/if}
        </div>
      {/if}
    </div>
    <div class="menu-item">
      <button type="button" onclick={() => toggle('edit')}>Edit</button>
      {#if openMenu === 'edit'}
        <div class="dropdown narrow">
          <button type="button" onclick={() => { closeMenus(); onsettings(); }}>
            <span>Preferences…</span><kbd>Ctrl+,</kbd>
          </button>
        </div>
      {/if}
    </div>
    <div class="menu-item">
      <button type="button" onclick={() => toggle('view')}>View</button>
      {#if openMenu === 'view'}
        <div class="dropdown narrow">
          <button type="button" onclick={() => { closeMenus(); oncommandpalette(); }}>
            <span>Toggle Command Palette</span><kbd>Ctrl+Shift+P</kbd>
          </button>
          <button type="button" onclick={() => { closeMenus(); ontoggletree(); }}>
            <span>Toggle Tree View</span><kbd>Ctrl+\</kbd>
          </button>
        </div>
      {/if}
    </div>
    <button type="button">Selection</button>
    <button type="button">Find</button>
    <div class="menu-item">
      <button type="button" onclick={() => toggle('packages')}>Packages</button>
      {#if openMenu === 'packages'}
        <div class="dropdown narrow">
          <div class="menu-label">Settings View</div>
          <button type="button" onclick={() => { closeMenus(); onsettings(); }}><span>Open</span><kbd>Ctrl+,</kbd></button>
          <button type="button" onclick={() => { closeMenus(); onpackages(); }}><span>Manage Packages</span></button>
          <button type="button" onclick={() => { closeMenus(); oninstall(); }}><span>Install Packages / Themes</span></button>
        </div>
      {/if}
    </div>
    <button type="button">Help</button>
  </nav>
</header>

{#if openMenu}
  <button type="button" class="menu-backdrop" aria-label="Close menu" onclick={closeMenus}></button>
{/if}

<style>
  .title-bar {
    height: 24px;
    flex: 0 0 24px;
    display: flex;
    align-items: stretch;
    background: var(--atom-panel-background);
    border-bottom: 1px solid var(--atom-border-color);
    color: var(--atom-text-color);
    user-select: none;
    position: relative;
    z-index: 40;
  }
  .menu {
    display: flex;
    align-items: stretch;
    padding-left: 4px;
    min-width: 0;
  }
  .menu button {
    border: 0;
    background: transparent;
    color: inherit;
    font: 12px 'Segoe UI', sans-serif;
    padding: 0 7px;
  }
  .menu > button:hover,
  .menu > button:focus-visible,
  .menu-item > button:hover,
  .menu-item > button:focus-visible {
    background: var(--atom-hover-background);
    color: var(--atom-text-highlight);
    outline: 0;
  }
  .menu-item {
    position: relative;
    display: flex;
  }
  .dropdown {
    position: absolute;
    top: 24px;
    left: 0;
    z-index: 50;
    width: 330px;
    padding: 5px;
    border: 1px solid var(--atom-border-color);
    background: var(--atom-overlay-background);
    color: var(--atom-text-color);
    box-shadow: 0 5px 14px #0009;
  }
  .dropdown.narrow {
    width: 260px;
  }
  .dropdown button {
    width: 100%;
    height: 27px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    text-align: left;
    color: inherit;
  }
  .dropdown button:hover {
    background: var(--atom-accent-background);
    color: white;
  }
  .dropdown kbd {
    color: inherit;
    font: 10px system-ui;
  }
  .separator {
    height: 1px;
    margin: 5px -5px;
    background: var(--atom-border-color);
  }
  .menu-label {
    padding: 4px 8px;
    color: var(--atom-text-muted);
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .dropdown .recent {
    height: 39px;
    display: grid;
    grid-template-columns: 105px 1fr;
    gap: 8px;
  }
  .recent span,
  .recent small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .recent small {
    color: #7f848e;
    font-size: 9px;
  }
  .recent:hover small {
    color: #d7dae0;
  }
  .menu-backdrop {
    position: fixed;
    inset: 0;
    z-index: 30;
    border: 0;
    background: transparent;
    padding: 0;
  }
</style>
