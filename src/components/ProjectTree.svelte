<script lang="ts">
  import type { ProjectTreeEntry } from '../lib/models';
  import {
    activeIconTheme,
    iconAssets,
    iconThemeRevision,
    preloadIconsForTree,
    resolveIcon,
    themeNeedsPathAssets,
    type ResolvedIcon,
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
  $: assets = $iconAssets;
  $: revision = $iconThemeRevision;

  let preloadTimer: ReturnType<typeof setTimeout> | undefined;
  let lastPreloadKey = '';

  // Immediately warm path icons for every visible row (and closed/open folder states).
  $: {
    const key = `${theme?.resourceId ?? ''}|${revision}|${rows.map((row) => `${row.entry.id}:${row.entry.expanded ? 1 : 0}`).join(',')}`;
    if (theme && themeNeedsPathAssets(theme) && key !== lastPreloadKey) {
      lastPreloadKey = key;
      if (preloadTimer) clearTimeout(preloadTimer);
      // Short debounce coalesces rapid expand/collapse without delaying first paint much.
      preloadTimer = setTimeout(() => {
        void preloadIconsForTree(
          rows.map((row) => ({
            name: row.entry.name,
            kind: row.entry.kind,
            expanded: row.entry.expanded,
            isRoot: row.depth === 0,
          })),
        );
      }, 16);
    }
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

  function resolvedFor(entry: ProjectTreeEntry, depth: number): ResolvedIcon | null {
    void revision;
    void assets;
    if (!theme) return null;
    return resolveIcon(theme, entry.name, entry.kind === 'directory', Boolean(entry.expanded), depth === 0);
  }

  function themeIconUrl(icon: ResolvedIcon | null): string | undefined {
    void assets;
    void revision;
    if (!theme || !icon?.assetPath) return undefined;
    return assets[`${theme.resourceId}:${icon.assetPath}`];
  }

  function onRowActivate(entry: ProjectTreeEntry): void {
    if (entry.kind === 'directory') ontoggle(entry.id);
    else onselect(entry);
  }
</script>

<nav class="tree-view" aria-label="Project tree">
  {#if entries.length === 0}
    <div class="empty-project"><strong>No folder open</strong><span>Use File → Open Folder…</span></div>
  {/if}
  {#each rows as row (row.entry.id)}
    {@const icon = resolvedFor(row.entry, row.depth)}
    {@const iconUrl = themeIconUrl(icon)}
    <button
      type="button"
      class:selected={selectedPath === row.entry.path}
      class:root={row.depth === 0}
      class="tree-row"
      style={`padding-left:${5 + row.depth * 17}px`}
      onclick={() => onRowActivate(row.entry)}
    >
      {#if row.entry.kind === 'directory'}
        <span class:expanded={row.entry.expanded} class:loading={row.entry.loading} class="arrow" aria-hidden="true">›</span>
        {#if iconUrl}
          <img class="theme-icon" src={iconUrl} alt="" draggable="false" loading="eager" decoding="async" />
        {:else if icon?.fontCharacter && icon.fontFamily}
          <span
            class="theme-font-icon"
            style={`font-family:"${icon.fontFamily}";color:${icon.fontColor || 'var(--atom-syntax-orange)'};font-size:${icon.fontSize || '15px'}`}
            aria-hidden="true"
          >{icon.fontCharacter}</span>
        {:else}
          <span class="folder-icon" aria-hidden="true"></span>
        {/if}
      {:else}
        <span class="arrow spacer" aria-hidden="true"></span>
        {#if iconUrl}
          <img class="theme-icon" src={iconUrl} alt="" draggable="false" loading="eager" decoding="async" />
        {:else if icon?.fontCharacter && icon.fontFamily}
          <span
            class="theme-font-icon"
            style={`font-family:"${icon.fontFamily}";color:${icon.fontColor || 'var(--atom-syntax-yellow)'};font-size:${icon.fontSize || '15px'}`}
            aria-hidden="true"
          >{icon.fontCharacter}</span>
        {:else}
          <span class="file-icon" aria-hidden="true">{iconFor(row.entry.name)}</span>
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
    pointer-events: auto;
    transform: translateZ(0);
    contain: layout style paint;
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
    pointer-events: auto;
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
    pointer-events: none;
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
    pointer-events: none;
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
  .arrow.loading {
    animation: tree-loading 0.7s linear infinite;
  }
  @keyframes tree-loading {
    to { transform: rotate(360deg); }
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
    /* Avoid flash while decoding */
    content-visibility: auto;
  }
  .theme-font-icon {
    width: 15px;
    height: 15px;
    flex: 0 0 15px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    line-height: 1;
    font-style: normal;
    font-weight: normal;
    -webkit-font-smoothing: antialiased;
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
