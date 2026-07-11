import { get, writable } from 'svelte/store';
import { atomNative } from '../tauri';

type IconDefinition = { iconPath?: string; fontCharacter?: string; fontColor?: string };
type IconThemeDocument = {
  iconDefinitions?: Record<string, IconDefinition>;
  file?: string;
  folder?: string;
  folderExpanded?: string;
  rootFolder?: string;
  rootFolderExpanded?: string;
  fileExtensions?: Record<string, string>;
  fileNames?: Record<string, string>;
  folderNames?: Record<string, string>;
  folderNamesExpanded?: Record<string, string>;
  languageIds?: Record<string, string>;
};

export type ResolvedIcon = { key: string; assetPath?: string };
export type ActiveIconTheme = { resourceId: string; config: IconThemeDocument } | null;

export const activeIconTheme = writable<ActiveIconTheme>(null);
/** data-URL cache: `${resourceId}:${assetPath}` → data URL */
export const iconAssets = writable<Record<string, string>>({});
export const iconThemeRevision = writable(0);

const inFlight = new Map<string, Promise<string | null>>();
const failedAssets = new Set<string>();

function cacheKey(resourceId: string, assetPath: string): string {
  return `${resourceId}:${assetPath}`;
}

export async function applyIconTheme(resourceId: string): Promise<void> {
  const config = (await atomNative.loadExtensionTheme(resourceId)) as IconThemeDocument;
  activeIconTheme.set({ resourceId, config });
  iconAssets.set({});
  inFlight.clear();
  failedAssets.clear();
  localStorage.setItem('atom.activeIconThemeResource', resourceId);

  // Eagerly load default folder/file icons into state so the tree never waits on a click.
  await preloadDefaultIcons(resourceId, config);
  iconThemeRevision.update((value) => value + 1);
}

export function resetIconTheme(): void {
  activeIconTheme.set(null);
  iconAssets.set({});
  inFlight.clear();
  failedAssets.clear();
  localStorage.removeItem('atom.activeIconThemeResource');
  iconThemeRevision.update((value) => value + 1);
}

export async function restoreIconTheme(): Promise<void> {
  const resourceId = localStorage.getItem('atom.activeIconThemeResource');
  if (resourceId) await applyIconTheme(resourceId);
}

export function resolveIcon(
  theme: ActiveIconTheme,
  name: string,
  directory: boolean,
  expanded = false,
  isRoot = false,
): ResolvedIcon | null {
  if (!theme) return null;
  const lower = name.toLowerCase();
  const extension = lower.includes('.') ? lower.split('.').pop() ?? '' : '';
  const config = theme.config;
  let key: string | undefined;
  if (directory) {
    if (isRoot) {
      key = expanded
        ? config.rootFolderExpanded ?? config.folderNamesExpanded?.[lower] ?? config.folderExpanded ?? config.folder
        : config.rootFolder ?? config.folderNames?.[lower] ?? config.folder;
    } else {
      key = expanded
        ? config.folderNamesExpanded?.[lower] ?? config.folderExpanded ?? config.folder
        : config.folderNames?.[lower] ?? config.folder;
    }
  } else {
    key = config.fileNames?.[lower] ?? config.fileExtensions?.[extension] ?? config.file;
  }
  if (!key) return null;
  return { key, assetPath: config.iconDefinitions?.[key]?.iconPath };
}

async function fetchAsset(resourceId: string, assetPath: string): Promise<string | null> {
  const key = cacheKey(resourceId, assetPath);
  const cached = get(iconAssets)[key];
  if (cached) return cached;
  if (failedAssets.has(key)) return null;

  const existing = inFlight.get(key);
  if (existing) return existing;

  const promise = atomNative
    .readExtensionAsset(resourceId, assetPath)
    .then((asset) => {
      iconAssets.update((items) => ({ ...items, [key]: asset }));
      inFlight.delete(key);
      return asset;
    })
    .catch(() => {
      failedAssets.add(key);
      inFlight.delete(key);
      return null;
    });
  inFlight.set(key, promise);
  return promise;
}

/** Load a single icon asset into the store (idempotent). */
export function requestIconAsset(resourceId: string, icon: ResolvedIcon | null): void {
  if (!icon?.assetPath) return;
  void fetchAsset(resourceId, icon.assetPath);
}

/** Await load of one icon into state. */
export async function ensureIconAsset(resourceId: string, icon: ResolvedIcon | null): Promise<string | undefined> {
  if (!icon?.assetPath) return undefined;
  const asset = await fetchAsset(resourceId, icon.assetPath);
  return asset ?? undefined;
}

function iconKeyPaths(config: IconThemeDocument, keys: Array<string | undefined>): string[] {
  const paths: string[] = [];
  for (const key of keys) {
    if (!key) continue;
    const path = config.iconDefinitions?.[key]?.iconPath;
    if (path) paths.push(path);
  }
  return paths;
}

async function preloadDefaultIcons(resourceId: string, config: IconThemeDocument): Promise<void> {
  const keys = [
    config.folder,
    config.folderExpanded,
    config.rootFolder,
    config.rootFolderExpanded,
    config.file,
    ...Object.values(config.folderNames ?? {}),
    ...Object.values(config.folderNamesExpanded ?? {}),
  ];
  // Also warm common file extension icons used in source trees.
  const commonExt = ['ts', 'js', 'tsx', 'jsx', 'json', 'md', 'rs', 'go', 'py', 'svelte', 'css', 'html', 'toml', 'yml', 'yaml'];
  for (const ext of commonExt) {
    keys.push(config.fileExtensions?.[ext]);
  }
  const paths = [...new Set(iconKeyPaths(config, keys))];
  await Promise.all(paths.map((path) => fetchAsset(resourceId, path)));
}

export type TreeIconEntry = { name: string; kind: 'file' | 'directory'; expanded?: boolean; isRoot?: boolean };

/** Resolve + preload icons for the currently visible tree into state. */
export async function preloadIconsForTree(entries: TreeIconEntry[]): Promise<void> {
  const theme = get(activeIconTheme);
  if (!theme) return;
  const paths = new Set<string>();
  for (const entry of entries) {
    const icon = resolveIcon(theme, entry.name, entry.kind === 'directory', Boolean(entry.expanded), Boolean(entry.isRoot));
    if (icon?.assetPath) paths.add(icon.assetPath);
    // Always warm both folder states so expand doesn't flash defaults.
    if (entry.kind === 'directory') {
      const closed = resolveIcon(theme, entry.name, true, false, Boolean(entry.isRoot));
      const open = resolveIcon(theme, entry.name, true, true, Boolean(entry.isRoot));
      if (closed?.assetPath) paths.add(closed.assetPath);
      if (open?.assetPath) paths.add(open.assetPath);
    }
  }
  await Promise.all([...paths].map((path) => fetchAsset(theme.resourceId, path)));
}

export function getCachedIconUrl(resourceId: string, icon: ResolvedIcon | null): string | undefined {
  if (!icon?.assetPath) return undefined;
  return get(iconAssets)[cacheKey(resourceId, icon.assetPath)];
}
