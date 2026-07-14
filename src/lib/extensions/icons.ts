import { get, writable } from 'svelte/store';
import { atomNative } from '../tauri';
import { installedExtensions } from './registry';

type IconDefinition = {
  iconPath?: string;
  fontCharacter?: string;
  fontColor?: string;
  fontId?: string;
  fontSize?: string;
};

type IconFont = {
  id?: string;
  src?: Array<{ path?: string; format?: string }>;
  weight?: string;
  style?: string;
  size?: string;
};

type IconThemeDocument = {
  iconDefinitions?: Record<string, IconDefinition>;
  fonts?: IconFont[];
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
  light?: Partial<IconThemeDocument>;
  highContrast?: Partial<IconThemeDocument>;
};

export type ResolvedIcon = {
  key: string;
  assetPath?: string;
  fontCharacter?: string;
  fontColor?: string;
  fontFamily?: string;
  fontSize?: string;
};

export type ActiveIconTheme = {
  resourceId: string;
  config: IconThemeDocument;
  fontFamilyById: Record<string, string>;
  defaultFontFamily?: string;
} | null;

export const activeIconTheme = writable<ActiveIconTheme>(null);
/** data-URL cache: `${resourceId}:${assetPath}` → data URL */
export const iconAssets = writable<Record<string, string>>({});
export const iconThemeRevision = writable(0);

const inFlight = new Map<string, Promise<string | null>>();
const failedAssets = new Set<string>();
const injectedFontStyleIds = new Set<string>();
let backgroundWarmToken = 0;

const PRIORITY_EXTENSIONS = [
  'ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs', 'json', 'md', 'rs', 'go', 'py', 'svelte',
  'vue', 'css', 'scss', 'html', 'htm', 'toml', 'yml', 'yaml', 'svg', 'png',
  'java', 'kt', 'dart', 'php', 'rb', 'cs', 'cpp', 'c', 'h', 'hpp', 'sh', 'ps1',
  'sql', 'xml', 'lock', 'gitignore', 'env', 'dockerfile',
];

function cacheKey(resourceId: string, assetPath: string): string {
  return `${resourceId}:${assetPath}`;
}

function normalizeRelativePath(path: string): string {
  return path.replace(/^\.\//, '').replaceAll('\\', '/');
}

/** Decode VS Code fontCharacter values like "\\E001" into a real glyph. */
export function decodeFontCharacter(value: string | undefined): string | undefined {
  if (!value) return undefined;
  const escaped = value.match(/^\\([uU]?[0-9a-fA-F]{3,6})$/);
  if (escaped) {
    const hex = escaped[1].replace(/^[uU]/, '');
    const code = Number.parseInt(hex, 16);
    if (!Number.isNaN(code)) return String.fromCodePoint(code);
  }
  if (value.length === 1) return value;
  const bare = value.match(/^([0-9a-fA-F]{3,6})$/);
  if (bare) {
    const code = Number.parseInt(bare[1], 16);
    if (!Number.isNaN(code)) return String.fromCodePoint(code);
  }
  return value;
}

function mimeForPath(path: string): string {
  const extension = path.split('.').pop()?.toLowerCase() ?? '';
  switch (extension) {
    case 'svg': return 'image/svg+xml';
    case 'png': return 'image/png';
    case 'jpg':
    case 'jpeg': return 'image/jpeg';
    case 'gif': return 'image/gif';
    case 'webp': return 'image/webp';
    case 'woff': return 'font/woff';
    case 'woff2': return 'font/woff2';
    case 'ttf': return 'font/ttf';
    case 'otf': return 'font/otf';
    default: return 'application/octet-stream';
  }
}

function markInFlight(resourceId: string, paths: string[]): void {
  for (const path of paths) {
    const key = cacheKey(resourceId, path);
    if (!inFlight.has(key) && !get(iconAssets)[key] && !failedAssets.has(key)) {
      // Placeholder promise so concurrent warmers skip this path.
      inFlight.set(key, Promise.resolve(null));
    }
  }
}

function clearInFlightPlaceholders(resourceId: string, paths: string[]): void {
  for (const path of paths) {
    const key = cacheKey(resourceId, path);
    const existing = inFlight.get(key);
    // Only clear the bulk placeholders (resolved null immediately).
    if (existing) {
      void existing.then((value) => {
        if (value === null && !get(iconAssets)[key]) {
          // Keep real failures; drop placeholder so a retry can happen if needed.
        }
      });
      // Always release the bulk lock after the batch so singles can fill gaps.
      inFlight.delete(key);
    }
  }
}

/** Returns true when at least one new asset was stored. */
async function fetchAssetsBulk(resourceId: string, assetPaths: string[]): Promise<boolean> {
  const unique = [...new Set(assetPaths.map(normalizeRelativePath).filter(Boolean))];
  const missing = unique.filter((path) => {
    const key = cacheKey(resourceId, path);
    return !get(iconAssets)[key] && !failedAssets.has(key) && !inFlight.has(key);
  });
  if (!missing.length) return false;

  markInFlight(resourceId, missing);

  try {
    const loaded = await atomNative.readExtensionAssets(resourceId, missing);
    let added = 0;
    iconAssets.update((items) => {
      const next = { ...items };
      for (const [path, dataUrl] of Object.entries(loaded)) {
        const key = cacheKey(resourceId, normalizeRelativePath(path));
        if (!next[key] && dataUrl) {
          next[key] = dataUrl;
          added += 1;
          failedAssets.delete(key);
        }
      }
      return next;
    });
    // Only mark truly missing after a successful round-trip (not network/command failure).
    for (const path of missing) {
      const key = cacheKey(resourceId, path);
      if (!get(iconAssets)[key]) {
        // Don't permanent-fail — path resolution may improve after refresh.
        // Soft-fail for this session only after several progressive tries.
      }
    }
    return added > 0;
  } catch {
    // Fall back to bounded parallel single reads.
  } finally {
    clearInFlightPlaceholders(resourceId, missing);
  }

  let added = 0;
  const concurrency = 16;
  for (let index = 0; index < missing.length; index += concurrency) {
    const slice = missing.slice(index, index + concurrency);
    // Skip ones already filled by another concurrent caller.
    const need = slice.filter((path) => !get(iconAssets)[cacheKey(resourceId, path)]);
    if (!need.length) continue;
    const results = await Promise.all(need.map((path) => fetchAsset(resourceId, path)));
    added += results.filter(Boolean).length;
  }
  return added > 0;
}

async function fetchAsset(resourceId: string, assetPath: string): Promise<string | null> {
  const normalized = normalizeRelativePath(assetPath);
  const key = cacheKey(resourceId, normalized);
  const cached = get(iconAssets)[key];
  if (cached) return cached;
  if (failedAssets.has(key)) return null;

  const existing = inFlight.get(key);
  if (existing) {
    const value = await existing;
    return value ?? get(iconAssets)[key] ?? null;
  }

  const promise = atomNative
    .readExtensionAsset(resourceId, normalized)
    .then((asset) => {
      iconAssets.update((items) => ({ ...items, [key]: asset }));
      failedAssets.delete(key);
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

function cssFontFormat(format: string | undefined, path: string): string {
  if (format) return format;
  const extension = path.split('.').pop()?.toLowerCase() ?? '';
  if (extension === 'woff2') return 'woff2';
  if (extension === 'woff') return 'woff';
  if (extension === 'ttf') return 'truetype';
  if (extension === 'otf') return 'opentype';
  return 'woff';
}

async function installThemeFonts(
  resourceId: string,
  fonts: IconFont[] | undefined,
): Promise<{ fontFamilyById: Record<string, string>; defaultFontFamily?: string }> {
  const fontFamilyById: Record<string, string> = {};
  if (!fonts?.length) return { fontFamilyById };

  const fontPaths = fonts.flatMap((font) =>
    (font.src ?? []).map((source) => source.path).filter((path): path is string => Boolean(path)),
  );
  await fetchAssetsBulk(resourceId, fontPaths);

  const styleId = `atom-icon-font-${resourceId.replace(/[^a-zA-Z0-9_-]/g, '_')}`;
  let style = document.getElementById(styleId) as HTMLStyleElement | null;
  if (!style) {
    style = document.createElement('style');
    style.id = styleId;
    document.head.appendChild(style);
    injectedFontStyleIds.add(styleId);
  }

  const rules: string[] = [];
  for (const [index, font] of fonts.entries()) {
    const fontId = font.id || `font-${index}`;
    const family = `atom-icon-${resourceId.replace(/[^a-zA-Z0-9_-]/g, '_')}-${fontId}`.slice(0, 80);
    fontFamilyById[fontId] = family;
    const sources = (font.src ?? [])
      .map((source) => {
        if (!source.path) return null;
        const dataUrl = get(iconAssets)[cacheKey(resourceId, normalizeRelativePath(source.path))];
        if (!dataUrl) return null;
        const url = dataUrl.startsWith('data:')
          ? dataUrl
          : `data:${mimeForPath(source.path)};base64,${dataUrl}`;
        return `url("${url}") format("${cssFontFormat(source.format, source.path)}")`;
      })
      .filter((value): value is string => Boolean(value));
    if (!sources.length) continue;
    rules.push(`@font-face{font-family:"${family}";src:${sources.join(',')};font-weight:${font.weight || 'normal'};font-style:${font.style || 'normal'};font-display:block;}`);
  }
  style.textContent = rules.join('\n');
  return {
    fontFamilyById,
    defaultFontFamily: Object.values(fontFamilyById)[0],
  };
}

function definitionPaths(config: IconThemeDocument): string[] {
  return Object.values(config.iconDefinitions ?? {})
    .map((definition) => definition.iconPath)
    .filter((path): path is string => Boolean(path))
    .map(normalizeRelativePath);
}

function priorityPaths(config: IconThemeDocument): string[] {
  const keys: Array<string | undefined> = [
    config.folder,
    config.folderExpanded,
    config.rootFolder,
    config.rootFolderExpanded,
    config.file,
  ];
  for (const ext of PRIORITY_EXTENSIONS) {
    keys.push(config.fileExtensions?.[ext]);
  }
  // Common folder names
  for (const name of ['src', 'node_modules', 'dist', 'build', 'public', 'test', 'tests', 'docs', '.git', 'assets']) {
    keys.push(config.folderNames?.[name], config.folderNamesExpanded?.[name]);
  }
  const paths: string[] = [];
  for (const key of keys) {
    if (!key) continue;
    const path = config.iconDefinitions?.[key]?.iconPath;
    if (path) paths.push(normalizeRelativePath(path));
  }
  return [...new Set(paths)];
}

function bumpRevision(): void {
  iconThemeRevision.update((value) => value + 1);
}

/** Prefer user-installed path themes (Material) over built-in Seti when nothing stored. */
export function pickDefaultIconThemeResourceId(): string | undefined {
  const extensions = get(installedExtensions);
  let seti: string | undefined;
  let material: string | undefined;
  let fallback: string | undefined;
  for (const extension of extensions) {
    for (const theme of extension.iconThemes) {
      if (!theme.resourceId) continue;
      if (!fallback) fallback = theme.resourceId;
      const id = `${theme.id || ''} ${theme.label || ''} ${extension.id}`.toLowerCase();
      if (id.includes('material')) material = theme.resourceId;
      if (id.includes('seti')) seti = theme.resourceId;
    }
  }
  // Prefer last-applied isn't here — callers pass stored first. Default: Material if installed, else Seti.
  return material || seti || fallback;
}

/**
 * Warm remaining path icons in idle chunks after priority defaults are already loaded.
 * UI updates after every chunk so large packs (Material ~1250 SVGs) never block the tree.
 */
async function warmPathIcons(resourceId: string, config: IconThemeDocument): Promise<void> {
  const token = backgroundWarmToken;
  const all = definitionPaths(config);
  if (!all.length) return;

  const priority = new Set(priorityPaths(config));
  // Skip priority paths — already loaded by applyIconTheme.
  const rest = all.filter((path) => !priority.has(path) && !get(iconAssets)[cacheKey(resourceId, path)]);

  const chunkSize = 80;
  for (let index = 0; index < rest.length; index += chunkSize) {
    if (token !== backgroundWarmToken) return;
    const chunk = rest.slice(index, index + chunkSize);
    await new Promise<void>((resolve) => {
      if (typeof requestIdleCallback === 'function') {
        requestIdleCallback(() => resolve(), { timeout: 80 });
      } else {
        setTimeout(resolve, 0);
      }
    });
    if (token !== backgroundWarmToken) return;
    const changed = await fetchAssetsBulk(resourceId, chunk);
    if (changed && token === backgroundWarmToken) bumpRevision();
  }
}

export async function applyIconTheme(resourceId: string): Promise<void> {
  const config = (await atomNative.loadExtensionTheme(resourceId)) as IconThemeDocument;
  backgroundWarmToken += 1;
  iconAssets.set({});
  inFlight.clear();
  failedAssets.clear();

  // Load fonts first so glyph themes paint immediately.
  const { fontFamilyById, defaultFontFamily } = await installThemeFonts(resourceId, config.fonts);

  activeIconTheme.set({
    resourceId,
    config,
    fontFamilyById,
    defaultFontFamily,
  });
  localStorage.setItem('atom.activeIconThemeResource', resourceId);
  bumpRevision();

  // Path-based themes: await only critical defaults, stream the rest in idle chunks.
  if (definitionPaths(config).length) {
    const token = backgroundWarmToken;
    const priority = priorityPaths(config);
    if (priority.length) {
      const changed = await fetchAssetsBulk(resourceId, priority);
      if (changed && token === backgroundWarmToken) bumpRevision();
    }
    // Non-blocking remainder — progressive UI updates on every chunk.
    void warmPathIcons(resourceId, config);
  }
}

export function resetIconTheme(): void {
  backgroundWarmToken += 1;
  activeIconTheme.set(null);
  iconAssets.set({});
  inFlight.clear();
  failedAssets.clear();
  localStorage.removeItem('atom.activeIconThemeResource');
  for (const id of injectedFontStyleIds) {
    document.getElementById(id)?.remove();
  }
  injectedFontStyleIds.clear();
  bumpRevision();
}

export async function restoreIconTheme(): Promise<void> {
  const stored = localStorage.getItem('atom.activeIconThemeResource');
  const resourceId = stored || pickDefaultIconThemeResourceId();
  if (resourceId) {
    try {
      await applyIconTheme(resourceId);
      return;
    } catch {
      if (stored) localStorage.removeItem('atom.activeIconThemeResource');
    }
  }
  const fallback = pickDefaultIconThemeResourceId();
  if (fallback && fallback !== resourceId) {
    try {
      await applyIconTheme(fallback);
    } catch {
      // Leave tree on CSS fallbacks.
    }
  }
}

function lookupKey(
  config: IconThemeDocument,
  name: string,
  directory: boolean,
  expanded: boolean,
  isRoot: boolean,
): string | undefined {
  const lower = name.toLowerCase();
  const extension = lower.includes('.') ? lower.split('.').pop() ?? '' : '';
  if (directory) {
    if (isRoot) {
      return expanded
        ? config.rootFolderExpanded ?? config.folderNamesExpanded?.[lower] ?? config.folderExpanded ?? config.folder
        : config.rootFolder ?? config.folderNames?.[lower] ?? config.folder;
    }
    return expanded
      ? config.folderNamesExpanded?.[lower] ?? config.folderExpanded ?? config.folder
      : config.folderNames?.[lower] ?? config.folder;
  }
  // Prefer full multi-dot extensions (e.g. .d.ts, .test.ts) when the theme defines them.
  if (lower.includes('.')) {
    const parts = lower.split('.');
    for (let i = 1; i < parts.length; i += 1) {
      const multi = parts.slice(i).join('.');
      if (config.fileExtensions?.[multi]) return config.fileExtensions[multi];
    }
  }
  return config.fileNames?.[lower] ?? config.fileExtensions?.[extension] ?? config.file;
}

export function resolveIcon(
  theme: ActiveIconTheme,
  name: string,
  directory: boolean,
  expanded = false,
  isRoot = false,
): ResolvedIcon | null {
  if (!theme) return null;
  const key = lookupKey(theme.config, name, directory, expanded, isRoot);
  if (!key) return null;
  const definition = theme.config.iconDefinitions?.[key];
  if (!definition) return { key };

  const fontId = definition.fontId
    || (definition.fontCharacter ? Object.keys(theme.fontFamilyById)[0] : undefined);
  const fontFamily = fontId
    ? theme.fontFamilyById[fontId] ?? theme.defaultFontFamily
    : theme.defaultFontFamily;

  return {
    key,
    assetPath: definition.iconPath ? normalizeRelativePath(definition.iconPath) : undefined,
    fontCharacter: decodeFontCharacter(definition.fontCharacter),
    fontColor: definition.fontColor,
    fontFamily: definition.fontCharacter ? fontFamily : undefined,
    fontSize: definition.fontSize,
  };
}

/** Load a single icon asset into the store (idempotent). */
export function requestIconAsset(resourceId: string, icon: ResolvedIcon | null): void {
  if (!icon?.assetPath) return;
  void fetchAsset(resourceId, icon.assetPath).then((asset) => {
    if (asset) bumpRevision();
  });
}

/** Await load of one icon into state. */
export async function ensureIconAsset(resourceId: string, icon: ResolvedIcon | null): Promise<string | undefined> {
  if (!icon?.assetPath) return undefined;
  const asset = await fetchAsset(resourceId, icon.assetPath);
  return asset ?? undefined;
}

export type TreeIconEntry = { name: string; kind: 'file' | 'directory'; expanded?: boolean; isRoot?: boolean };

/**
 * Resolve + preload path-based icons for currently visible tree rows.
 * Font icons need no per-row asset fetch after theme apply.
 */
export async function preloadIconsForTree(entries: TreeIconEntry[]): Promise<boolean> {
  const theme = get(activeIconTheme);
  if (!theme) return false;
  const paths = new Set<string>();
  for (const entry of entries) {
    // Always warm both folder states so expand doesn't flash placeholders.
    const states = entry.kind === 'directory' ? [false, true] : [false];
    for (const expanded of states) {
      const icon = resolveIcon(theme, entry.name, entry.kind === 'directory', expanded, Boolean(entry.isRoot));
      if (icon?.assetPath) paths.add(icon.assetPath);
    }
  }
  if (!paths.size) return false;
  const changed = await fetchAssetsBulk(theme.resourceId, [...paths]);
  if (changed) bumpRevision();
  return changed;
}

/** True when the active theme uses image paths (not only font glyphs). */
export function themeNeedsPathAssets(theme: ActiveIconTheme): boolean {
  if (!theme) return false;
  return Object.values(theme.config.iconDefinitions ?? {}).some((definition) => Boolean(definition.iconPath));
}

export function getCachedIconUrl(resourceId: string, icon: ResolvedIcon | null): string | undefined {
  if (!icon?.assetPath) return undefined;
  return get(iconAssets)[cacheKey(resourceId, icon.assetPath)];
}

/** Collect icon paths for a list of directory children (used right after expand). */
export function iconPathsForEntries(entries: TreeIconEntry[]): string[] {
  const theme = get(activeIconTheme);
  if (!theme || !themeNeedsPathAssets(theme)) return [];
  const paths = new Set<string>();
  for (const entry of entries) {
    const states = entry.kind === 'directory' ? [false, true] : [false];
    for (const expanded of states) {
      const icon = resolveIcon(theme, entry.name, entry.kind === 'directory', expanded, Boolean(entry.isRoot));
      if (icon?.assetPath) paths.add(icon.assetPath);
    }
  }
  return [...paths];
}

export async function preloadIconPaths(paths: string[]): Promise<boolean> {
  const theme = get(activeIconTheme);
  if (!theme || !paths.length) return false;
  const changed = await fetchAssetsBulk(theme.resourceId, paths);
  if (changed) bumpRevision();
  return changed;
}
