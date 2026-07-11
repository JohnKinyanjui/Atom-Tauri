<script lang="ts">
  import type { ProjectTreeEntry } from '../lib/models';
  import {
    activeIconTheme,
    iconAssets,
    iconThemeRevision,
    preloadIconsForTree,
    resolveIcon,
  } from '../lib/extensions/icons';

  export let entries: ProjectTreeEntry[];
  export let selectedPath: string;
  export let onselect: (entry: ProjectTreeEntry) => void;
  export let ontoggle: (id: string) => void;

  interface Row {
    entry: ProjectTreeEntry;
    depth: number;
  }

  function flatten(items: ProjectTreeEntry[], depth = 0): Row[] {
    return items.flatMap((entry) => [
      { entry, depth },
      ...(entry.kind === 'directory' && entry.expanded ? flatten(entry.children ?? [], depth + 1) : []),
    ]);
  }

  $: rows = flatten(entries);
  $: theme = $activeIconTheme;
  // Re-read when assets land so icons appear without needing a click.
  $: assets = $iconAssets;
  $: revision = $iconThemeRevision;

  // Keep icon state warm for everything currently visible (+ both folder open/closed states).
  $: if (theme && rows) {
    void preloadIconsForTree(
      rows.map((row) => ({
        name: row.entry.name,
        kind: row.entry.kind,
        expanded: row.entry.expanded,
        isRoot: row.depth === 0,
      })),
    );
  }

  const iconFor = (name: string): string =>
    name.endsWith('.go')
      ? 'GO'
      : name.endsWith('.rs')
        ? 'RS'
        : name.endsWith('.py')
          ? 'PY'
          : name.endsWith('.cpp') || name.endsWith('.hpp')
            ? 'C+'
            : name.endsWith('.c') || name.endsWith('.h')
              ? 'C'
              : name.endsWith('.ts') || name.endsWith('.tsx')
                ? 'TS'
                : name.endsWith('.js') || name.endsWith('.jsx')
                  ? 'JS'
                  : name.endsWith('.json')
                    ? '{}'
                    : name.endsWith('.md')
                      ? 'M↓'
                      : name.endsWith('.svelte')
                        ? 'S'
                        : '·';

  function themeIconUrl(entry: ProjectTreeEntry, depth: number): string | undefined {
    // Touch revision/assets so Svelte tracks them.
    void revision;
    void assets;
    if (!theme) return undefined;
    const icon = resolveIcon(theme, entry.name, entry.kind === 'directory', Boolean(entry.expanded), depth === 0);
    if (!icon?.assetPath) return undefined;
    return assets[`${theme.resourceId}:${icon.assetPath}`];
  }
</script>

<nav class="tree-view" aria-label="Project tree">
  {#if entries.length === 0}
    <div class="empty-project"><strong>No folder open</strong><span>Use File → Open Folder…</span></div>
  {/if}
  {#each rows as row (row.entry.id)}
    {@const iconUrl = themeIconUrl(row.entry, row.depth)}
    <button
      class:selected={selectedPath === row.entry.path}
      class:root={row.depth === 0}
      class="tree-row"
      style={`padding-left:${5 + row.depth * 17}px`}
      onclick={() => (row.entry.kind === 'directory' ? ontoggle(row.entry.id) : onselect(row.entry))}
    >
      {#if row.entry.kind === 'directory'}
        <span class:expanded={row.entry.expanded} class="arrow">›</span>
        {#if iconUrl}
          <img class="theme-icon" src={iconUrl} alt="" />
        {:else}
          <span class="folder-icon"></span>
        {/if}
      {:else}
        <span class="arrow spacer"></span>
        {#if iconUrl}
          <img class="theme-icon" src={iconUrl} alt="" />
        {:else}
          <span class="file-icon">{iconFor(row.entry.name)}</span>
        {/if}
      {/if}
      <span class="name">{row.entry.name}</span>
    </button>
  {/each}
</nav>

<style>
  .tree-view {
    height: 100%;
    overflow: auto;
    background: var(--atom-tree-background);
    padding: 0 5px 10px;
    color: var(--atom-text-color);
    outline: 0;
    user-select: none;
    scrollbar-width: none;
    -ms-overflow-style: none;
  }
  .tree-view::-webkit-scrollbar {
    display: none;
    width: 0;
    height: 0;
  }
  .tree-row {
    position: relative;
    width: 100%;
    height: 24px;
    display: flex;
    align-items: center;
    gap: 5px;
    padding-right: 8px;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    white-space: nowrap;
    cursor: default;
  }
  .tree-row.root {
    height: 30px;
    font-weight: 600;
  }
  .tree-row::before {
    content: '';
    position: absolute;
    inset: 0 -5px;
    z-index: 0;
  }
  .tree-row:hover::before {
    background: var(--atom-hover-background);
  }
  .tree-row.selected::before {
    background: var(--atom-tree-selected-background);
  }
  .tree-view:focus-within .tree-row.selected::before {
    background: var(--atom-accent-background);
  }
  .tree-row > * {
    position: relative;
    z-index: 1;
  }
  .arrow {
    width: 10px;
    text-align: center;
    font-size: 18px;
    line-height: 1;
    transform: rotate(0);
    transition: transform 0.08s;
  }
  .arrow.expanded {
    transform: rotate(90deg);
  }
  .spacer {
    font-size: 0;
  }
  .folder-icon {
    width: 14px;
    height: 10px;
    border-radius: 1px;
    background: var(--atom-syntax-orange);
    position: relative;
  }
  .folder-icon::before {
    content: '';
    position: absolute;
    left: 1px;
    top: -3px;
    width: 6px;
    height: 3px;
    background: var(--atom-syntax-orange);
    border-radius: 1px 1px 0 0;
  }
  .file-icon {
    width: 14px;
    color: var(--atom-syntax-yellow);
    font-size: 8px;
    text-align: center;
  }
  .theme-icon {
    width: 15px;
    height: 15px;
    object-fit: contain;
    flex: 0 0 15px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty-project {
    height: 140px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    color: var(--atom-text-muted);
    font-size: 11px;
    text-align: center;
  }
  .empty-project strong {
    color: var(--atom-text-color);
    font-size: 12px;
  }
</style>
