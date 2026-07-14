<script lang="ts">
  import { get } from 'svelte/store';
  import { onDestroy, onMount, tick } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import TitleBar from './components/TitleBar.svelte';
  import Workspace from './components/Workspace.svelte';
  import StatusBar from './components/StatusBar.svelte';
  import CommandPalette from './components/CommandPalette.svelte';
  import QuickOpen from './components/QuickOpen.svelte';
  import SettingsView from './components/SettingsView.svelte';
  import { commands, dispatchCommand, registerCommand } from './lib/commands';
  import { activeDocument, activePane, activePaneId, activateDocument, addDocumentToActivePane, closeTab, cycleActiveTab, documents, issuesPanelHeight, issuesOpenStore, moveTab, outputOpenStore, outputPanelHeight, paletteOpen, panesIn, paneTree, popClosedTab, projectTree, quickOpenOpen, removePane, resizePaneAxis, selectedTreePath, setActivePane, sidebarWidth, splitPane, updateDocument } from './lib/state';
  import { atomNative } from './lib/tauri';
  import { extensionDiagnostics, extensionsLoading, installExtensionPackage, installedExtensions, refreshExtensions, uninstallExtensionPackage } from './lib/extensions/registry';
  import type { DirectoryEntryDto, EditorDocument, EditorIssue, Grammar, LanguageServer, LspDiagnostic, MarketplaceExtension, NavigationTarget, PaneNode, ProjectRunEvent, ProjectRunner, ProjectTreeEntry, RecentProject } from './lib/models';
  import { hoverResultToMarkdown } from './lib/hover-markdown';
  import { applyExtensionTheme, restoreExtensionTheme } from './lib/extensions/themes';
  import { applyIconTheme, preloadIconsForTree, restoreIconTheme } from './lib/extensions/icons';
  import { preloadEditorRuntime } from './lib/extensions/preload';
  import { createWorkspaceSession, loadWorkspaceSession, saveWorkspaceSession, type DocumentViewState, type SessionPaneNode } from './lib/session';
  import {
    ensureExtensionHostListeners,
    extensionHostMessages,
    maybeAutostartExtensionHost,
  } from './lib/extensions/host';

  let disposers: (() => void)[] = [];
  let notification = '';
  let settingsOpen = false;
  let pendingDiscard: { tabIds: string[]; title: string; message: string; after?: () => void } | null = null;
  let discardDialog: HTMLDivElement;
  let settingsPanel: 'core' | 'editor' | 'keybindings' | 'packages' | 'themes' | 'updates' | 'install' | 'servers' | undefined = undefined;

  function openSettings(panel?: typeof settingsPanel): void {
    settingsPanel = panel;
    settingsOpen = true;
    void refreshExtensions();
    void refreshLanguageServers();
  }
  let recentProjects: RecentProject[] = [];
  let languageServers: LanguageServer[] = [];
  let projectRunners: ProjectRunner[] = [];
  let runningRunnerId = '';
  let outputLines: ProjectRunEvent[] = [];
  let issueCount = 0;
  let diagnosticsByPath = new Map<string, { path: string; diagnostics: LspDiagnostic[] }>();
  let navigationTarget: NavigationTarget | undefined;
  let appliedLanguageFingerprint = '';
  let sessionReady = false;
  let sessionSaveTimer: ReturnType<typeof setTimeout> | undefined;
  let keyChordTimer: ReturnType<typeof setTimeout> | undefined;
  let pendingKeyChord = '';
  let sessionSizeWarningShown = false;
  let documentViews = new Map<string, DocumentViewState>();
  let initialCursors: Record<string, { line: number; character: number }> = {};
  let quickOpenFiles: Array<{ path: string; name: string; relative: string }> = [];
  let quickOpenLoading = false;
  let quickOpenRoot = '';
  const diskStats = new Map<string, { modifiedMs: number; size: number }>();
  let externalConflict: { path: string; title: string; diskContent: string } | null = null;
  const lspVersions = new Map<string, number>();
  const languageIdFor = (grammar: Grammar): string | null => {
    const value = String(grammar);
    if (value === 'Go') return 'go';
    if (value === 'Rust') return 'rust';
    if (value === 'Python') return 'python';
    if (value === 'C') return 'c';
    if (value === 'C++') return 'cpp';
    if (value === 'TypeScript') return 'typescript';
    if (value === 'JavaScript') return 'javascript';
    if (value === 'Svelte' || value.toLowerCase() === 'svelte') return 'svelte';
    if (value === 'Vue' || value.toLowerCase() === 'vue') return 'vue';
    // Extension-provided grammar aliases (e.g. "Svelte") already handled above; pass through known ids.
    const lower = value.toLowerCase();
    if (['go', 'rust', 'python', 'c', 'cpp', 'typescript', 'javascript', 'svelte', 'vue'].includes(lower)) return lower;
    return null;
  };

  function workspaceRootFor(path: string): string {
    return get(projectTree)[0]?.path ?? path.split(/[\\/]/).slice(0, -1).join('\\');
  }

  function attachLsp(document: EditorDocument, content?: string): void {
    const languageId = languageIdFor(document.grammar);
    const root = workspaceRootFor(document.path);
    if (!languageId || !root) return;
    const text = content ?? document.content;
    lspVersions.set(document.path, lspVersions.get(document.path) ?? 1);
    void atomNative.lspOpenDocument(document.path, root, languageId, text).catch((error) => {
      notification = error instanceof Error ? error.message : String(error);
    });
  }
  $: projectName = $projectTree[0]?.name ?? 'No Folder';
  $: primaryRunner = projectRunners[0];
  $: outputTitle = projectRunners.find((runner) => runner.id === runningRunnerId)?.name ?? primaryRunner?.name ?? 'Project';
  const normalizedPath = (path: string): string => path.replaceAll('/', '\\').toLowerCase();
  const diagnosticsForDocument = (document: EditorDocument): LspDiagnostic[] =>
    diagnosticsByPath.get(normalizedPath(document.path))?.diagnostics ?? [];
  $: allIssues = [...diagnosticsByPath.values()].flatMap((entry) => entry.diagnostics.map((diagnostic) => ({ path: entry.path, diagnostic } satisfies EditorIssue)));
  function grammarFor(path: string, content = ''): Grammar {
    const normalized = path.replaceAll('\\', '/').toLowerCase();
    const filename = normalized.split('/').pop() ?? normalized;
    const firstLine = content.split(/\r?\n/, 1)[0] ?? '';
    for (const extension of get(installedExtensions)) {
      if (!extension.enabled) continue;
      for (const language of extension.languages) {
        const extensionMatch = language.extensions.some((suffix) => normalized.endsWith(suffix.toLowerCase()));
        const filenameMatch = language.filenames.some((name) => filename === name.toLowerCase());
        let firstLineMatch = false;
        if (language.firstLine && firstLine) {
          try { firstLineMatch = new RegExp(language.firstLine).test(firstLine); } catch { firstLineMatch = false; }
        }
        if (extensionMatch || filenameMatch || firstLineMatch) return language.aliases[0] ?? language.id;
      }
    }
    return normalized.endsWith('.go') ? 'Go' : normalized.endsWith('.rs') ? 'Rust' : normalized.endsWith('.svelte') ? 'Svelte' : normalized.endsWith('.py') ? 'Python' : normalized.endsWith('.c') || normalized.endsWith('.h') ? 'C' : normalized.endsWith('.cpp') || normalized.endsWith('.cc') || normalized.endsWith('.cxx') || normalized.endsWith('.hpp') ? 'C++' : normalized.endsWith('.js') || normalized.endsWith('.jsx') ? 'JavaScript' : normalized.endsWith('.ts') || normalized.endsWith('.tsx') ? 'TypeScript' : normalized.endsWith('.json') ? 'JSON' : normalized.endsWith('.md') ? 'Markdown' : normalized.endsWith('.html') || normalized.endsWith('.htm') ? 'HTML' : normalized.endsWith('.css') || normalized.endsWith('.scss') || normalized.endsWith('.less') ? 'CSS' : normalized.endsWith('.java') ? 'Java' : normalized.endsWith('.php') ? 'PHP' : normalized.endsWith('.sql') ? 'SQL' : normalized.endsWith('.xml') || normalized.endsWith('.svg') ? 'XML' : normalized.endsWith('.yaml') || normalized.endsWith('.yml') ? 'YAML' : normalized.endsWith('.sh') || normalized.endsWith('.bash') || normalized.endsWith('.zsh') || normalized.endsWith('.ps1') ? 'Shell' : 'Plain Text';
  }
  $: {
    const fingerprint = $installedExtensions.flatMap(extension => extension.languages.map(language => `${extension.id}:${language.id}:${language.extensions.join(',')}`)).join('|');
    if (fingerprint !== appliedLanguageFingerprint) {
      appliedLanguageFingerprint = fingerprint;
      documents.update(items => items.map(document => {
        const grammar = grammarFor(document.path, document.content);
        return grammar === document.grammar ? document : { ...document, grammar };
      }));
    }
  }
  // Only expand the project root by default; nested folders stay closed until the user opens them.
  const toTree = (entry: DirectoryEntryDto, depth = 0): ProjectTreeEntry => ({
    ...entry,
    id: entry.path,
    expanded: entry.kind === 'directory' && depth === 0,
    childrenLoaded: entry.kind === 'file' || depth === 0,
    children: entry.children.map((child) => toTree(child, depth + 1)),
  });

  function updateTreeEntry(
    entries: ProjectTreeEntry[],
    id: string,
    update: (entry: ProjectTreeEntry) => ProjectTreeEntry,
  ): ProjectTreeEntry[] {
    return entries.map((entry) => entry.id === id
      ? update(entry)
      : { ...entry, children: entry.children ? updateTreeEntry(entry.children, id, update) : undefined });
  }

  async function toggleTree(id: string): Promise<void> {
    const entry = findTreeEntry(id);
    if (!entry || entry.kind !== 'directory' || entry.loading) return;
    if (entry.expanded) {
      projectTree.update((items) => updateTreeEntry(items, id, (item) => ({ ...item, expanded: false })));
      return;
    }
    if (entry.childrenLoaded) {
      projectTree.update((items) => updateTreeEntry(items, id, (item) => ({ ...item, expanded: true })));
      // Warm icons for already-known children immediately (no wait for click re-render).
      const children = entry.children ?? [];
      void preloadIconsForTree(children.map((child) => ({
        name: child.name,
        kind: child.kind,
        expanded: false,
        isRoot: false,
      })));
      return;
    }

    projectTree.update((items) => updateTreeEntry(items, id, (item) => ({ ...item, loading: true })));
    try {
      const listing = await atomNative.readDirectory(entry.path);
      const children = listing.children.map((child) => toTree(child, 1));
      // Start icon fetch before/while the tree re-renders so icons are ready on first paint.
      void preloadIconsForTree(children.map((child) => ({
        name: child.name,
        kind: child.kind,
        expanded: false,
        isRoot: false,
      })));
      projectTree.update((items) => updateTreeEntry(items, id, (item) => ({
        ...item,
        expanded: true,
        loading: false,
        childrenLoaded: true,
        children,
      })));
    } catch (error) {
      projectTree.update((items) => updateTreeEntry(items, id, (item) => ({ ...item, loading: false })));
      notification = error instanceof Error ? error.message : String(error);
    }
  }

  async function selectTreeEntry(entry: ProjectTreeEntry): Promise<void> {
    selectedTreePath.set(entry.path);
    await openDocumentPath(entry.path, entry.name);
  }

  async function rememberDiskStat(path: string): Promise<void> {
    if (!('__TAURI_INTERNALS__' in globalThis)) return;
    try {
      const stat = await atomNative.statTextFile(path);
      if (stat.exists) diskStats.set(normalizedPath(path), { modifiedMs: stat.modifiedMs, size: stat.size });
      else diskStats.delete(normalizedPath(path));
    } catch {
      // Stat failures should not block editing.
    }
  }

  async function openDocumentPath(path: string, name = path.split(/[\\/]/).pop() ?? path): Promise<void> {
    const existing = get(documents).find((document) => document.path.toLowerCase() === path.toLowerCase());
    if (existing) {
      if (get(activePane)?.tabs.some((tab) => tab.documentId === existing.id)) activateDocument(existing.id, get(activePaneId));
      else addDocumentToActivePane(existing.id);
      return;
    }
    try {
      const content = await atomNative.readTextFile(path);
      const document: EditorDocument = { id: crypto.randomUUID(), title: name, path, content, grammar: grammarFor(path, content), modified: false };
      documents.update((items) => [...items, document]);
      addDocumentToActivePane(document.id);
      lspVersions.set(document.path, 1);
      attachLsp(document, content);
      await rememberDiskStat(path);
    } catch (error) { notification = error instanceof Error ? error.message : String(error); }
  }

  async function checkExternalDocumentChanges(): Promise<void> {
    if (!('__TAURI_INTERNALS__' in globalThis) || externalConflict) return;
    for (const document of get(documents)) {
      const key = normalizedPath(document.path);
      try {
        const stat = await atomNative.statTextFile(document.path);
        const previous = diskStats.get(key);
        if (!stat.exists) {
          if (previous) {
            notification = `${document.title} was deleted on disk. Keep editing to restore it on save.`;
            diskStats.delete(key);
          }
          continue;
        }
        const changed = !previous || previous.modifiedMs !== stat.modifiedMs || previous.size !== stat.size;
        diskStats.set(key, { modifiedMs: stat.modifiedMs, size: stat.size });
        if (!changed || !previous) continue;
        const diskContent = await atomNative.readTextFile(document.path);
        if (diskContent === document.content) continue;
        if (document.modified) {
          externalConflict = { path: document.path, title: document.title, diskContent };
          return;
        }
        documents.update((items) => items.map((item) => item.id === document.id
          ? { ...item, content: diskContent, modified: false, grammar: grammarFor(item.path, diskContent) }
          : item));
        const languageId = languageIdFor(document.grammar);
        if (languageId) {
          const version = (lspVersions.get(document.path) ?? 1) + 1;
          lspVersions.set(document.path, version);
          void atomNative.lspChangeDocument(document.path, languageId, version, diskContent).catch(() => undefined);
        }
        notification = `Reloaded ${document.title} because it changed on disk.`;
      } catch {
        // Ignore individual file failures while scanning.
      }
    }
  }

  function keepLocalExternalChange(): void {
    externalConflict = null;
  }

  async function reloadExternalChange(): Promise<void> {
    const conflict = externalConflict;
    externalConflict = null;
    if (!conflict) return;
    const document = get(documents).find((item) => item.path.toLowerCase() === conflict.path.toLowerCase());
    if (!document) return;
    documents.update((items) => items.map((item) => item.id === document.id
      ? { ...item, content: conflict.diskContent, modified: false, grammar: grammarFor(item.path, conflict.diskContent) }
      : item));
    const languageId = languageIdFor(document.grammar);
    if (languageId) {
      const version = (lspVersions.get(document.path) ?? 1) + 1;
      lspVersions.set(document.path, version);
      void atomNative.lspChangeDocument(document.path, languageId, version, conflict.diskContent).catch(() => undefined);
    }
    await rememberDiskStat(document.path);
  }

  function findTreeEntry(path: string, entries = get(projectTree)): ProjectTreeEntry | undefined {
    for (const entry of entries) {
      if (entry.path.toLowerCase() === path.toLowerCase()) return entry;
      const child = entry.children && findTreeEntry(path, entry.children);
      if (child) return child;
    }
  }

  function pathFromUri(uri: string): string {
    try {
      // Prefer URL parsing so file:///C:/... becomes C:\...
      const parsed = new URL(uri);
      if (parsed.protocol === 'file:') {
        let path = decodeURIComponent(parsed.pathname);
        // Windows: /C:/Users/... → C:\Users\...
        if (/^\/[A-Za-z]:/.test(path)) path = path.slice(1);
        // file://server/share → \\server\share
        if (parsed.hostname) path = `\\\\${parsed.hostname}${path}`;
        return path.replaceAll('/', '\\');
      }
    } catch {
      // fall through
    }
    return uri.replace(/^file:\/\//i, '').replaceAll('/', '\\');
  }

  async function goToDefinition(line: number, character: number): Promise<void> {
    const document = get(activeDocument);
    if (!document) return;
    const languageId = languageIdFor(document.grammar);
    if (!languageId) return;
    try {
      const result = await atomNative.lspDefinition(document.path, languageId, line, character) as Record<string, unknown> | Record<string, unknown>[] | null;
      const location = Array.isArray(result) ? result[0] : result;
      if (!location) return;
      const uri = String(location.uri ?? location.targetUri ?? '');
      const range = (location.range ?? location.targetSelectionRange) as { start?: { line?: number; character?: number } } | undefined;
      const targetPath = pathFromUri(uri);
      const entry = findTreeEntry(targetPath);
      if (entry) await selectTreeEntry(entry); else await openDocumentPath(targetPath);
      navigationTarget = { line: range?.start?.line ?? 0, character: range?.start?.character ?? 0, nonce: Date.now() };
    } catch (error) { notification = error instanceof Error ? error.message : String(error); }
  }

  async function showHover(line: number, character: number): Promise<string | null> {
    const document = get(activeDocument);
    if (!document) return null;
    const languageId = languageIdFor(document.grammar);
    if (!languageId) return null;
    try {
      return hoverResultToMarkdown(await atomNative.lspHover(document.path, languageId, line, character));
    } catch {
      return null;
    }
  }

  async function completeAt(line: number, character: number): Promise<Array<{ label: string; detail?: string; type?: string; apply?: string; info?: string }>> {
    const document = get(activeDocument);
    if (!document) return [];
    const languageId = languageIdFor(document.grammar);
    if (!languageId) return [];
    try {
      const raw = await atomNative.lspCompletion(document.path, languageId, line, character) as
        | { items?: unknown[] }
        | unknown[]
        | null;
      const items = Array.isArray(raw) ? raw : Array.isArray(raw?.items) ? raw.items : [];
      return items.flatMap((item) => {
        const entry = item as {
          label?: unknown;
          detail?: unknown;
          documentation?: unknown;
          insertText?: unknown;
          kind?: unknown;
          textEdit?: { newText?: unknown };
        };
        const label = typeof entry.label === 'string' ? entry.label : '';
        if (!label) return [];
        const apply = typeof entry.insertText === 'string'
          ? entry.insertText
          : typeof entry.textEdit?.newText === 'string'
            ? entry.textEdit.newText
            : label;
        const documentation = entry.documentation;
        const info = typeof documentation === 'string'
          ? documentation
          : documentation && typeof documentation === 'object' && 'value' in documentation
            ? String((documentation as { value: unknown }).value)
            : undefined;
        const kind = typeof entry.kind === 'number' ? entry.kind : undefined;
        const type = kind === 2 || kind === 3 ? 'function'
          : kind === 5 || kind === 10 ? 'property'
            : kind === 6 ? 'variable'
              : kind === 7 ? 'class'
                : kind === 8 ? 'interface'
                  : kind === 9 ? 'namespace'
                    : kind === 14 ? 'keyword'
                      : kind === 15 ? 'text'
                        : 'variable';
        return [{
          label,
          detail: typeof entry.detail === 'string' ? entry.detail : undefined,
          type,
          apply,
          info,
        }];
      }).slice(0, 100);
    } catch {
      return [];
    }
  }

  async function applyWorkspaceEdit(edit: unknown): Promise<number> {
    if (!edit || typeof edit !== 'object') return 0;
    const value = edit as {
      changes?: Record<string, Array<{ range?: { start?: { line?: number; character?: number }; end?: { line?: number; character?: number } }; newText?: string }>>;
      documentChanges?: Array<{ textDocument?: { uri?: string }; edits?: Array<{ range?: { start?: { line?: number; character?: number }; end?: { line?: number; character?: number } }; newText?: string }> }>;
    };
    const byPath = new Map<string, Array<{ range?: { start?: { line?: number; character?: number }; end?: { line?: number; character?: number } }; newText?: string }>>();
    if (value.changes) {
      for (const [uri, edits] of Object.entries(value.changes)) {
        byPath.set(pathFromUri(uri), edits);
      }
    }
    for (const change of value.documentChanges ?? []) {
      const uri = change.textDocument?.uri;
      if (!uri || !change.edits) continue;
      byPath.set(pathFromUri(uri), change.edits);
    }
    let files = 0;
    for (const [targetPath, edits] of byPath) {
      let document = get(documents).find((item) => item.path.toLowerCase() === targetPath.toLowerCase());
      if (!document) {
        try {
          const content = await atomNative.readTextFile(targetPath);
          document = {
            id: crypto.randomUUID(),
            title: targetPath.split(/[\\/]/).pop() || targetPath,
            path: targetPath,
            content,
            grammar: grammarFor(targetPath, content),
            modified: false,
          };
          documents.update((items) => [...items, document!]);
          addDocumentToActivePane(document.id);
          attachLsp(document, content);
        } catch (error) {
          notification = error instanceof Error ? error.message : String(error);
          continue;
        }
      }
      const next = applyLspEdits(document.content, edits);
      if (next === document.content) continue;
      documents.update((items) => items.map((item) => item.id === document!.id ? { ...item, content: next, modified: true } : item));
      const languageId = languageIdFor(document.grammar);
      if (languageId) {
        const version = (lspVersions.get(document.path) ?? 1) + 1;
        lspVersions.set(document.path, version);
        void atomNative.lspChangeDocument(document.path, languageId, version, next).catch(() => undefined);
      }
      files += 1;
    }
    return files;
  }

  async function renameAtCursor(): Promise<void> {
    const document = get(activeDocument);
    if (!document) return;
    const languageId = languageIdFor(document.grammar);
    if (!languageId) {
      notification = 'No language server is available for rename in this file.';
      return;
    }
    const view = documentViews.get(normalizedPath(document.path));
    const line = view?.cursorLine ?? 0;
    const character = view?.cursorCharacter ?? 0;
    const lines = document.content.split(/\r?\n/);
    const lineText = lines[line] ?? '';
    const before = lineText.slice(0, character);
    const after = lineText.slice(character);
    const prefix = before.match(/[\w$]+$/)?.[0] ?? '';
    const suffix = after.match(/^[\w$]+/)?.[0] ?? '';
    const current = `${prefix}${suffix}` || 'symbol';
    const nextName = window.prompt('Rename symbol to:', current);
    if (!nextName || nextName === current) return;
    try {
      const edit = await atomNative.lspRename(document.path, languageId, line, character, nextName);
      const count = await applyWorkspaceEdit(edit);
      notification = count > 0
        ? `Renamed across ${count} open buffer${count === 1 ? '' : 's'}. Save to write files.`
        : 'Rename returned no applicable edits.';
    } catch (error) {
      notification = error instanceof Error ? error.message : String(error);
    }
  }

  async function findReferencesAtCursor(): Promise<void> {
    const document = get(activeDocument);
    if (!document) return;
    const languageId = languageIdFor(document.grammar);
    if (!languageId) {
      notification = 'No language server is available for references in this file.';
      return;
    }
    const view = documentViews.get(normalizedPath(document.path));
    const line = view?.cursorLine ?? 0;
    const character = view?.cursorCharacter ?? 0;
    try {
      const result = await atomNative.lspReferences(document.path, languageId, line, character);
      const locations = Array.isArray(result) ? result : result ? [result] : [];
      if (!locations.length) {
        notification = 'No references found.';
        return;
      }
      const first = locations[0] as Record<string, unknown>;
      const uri = String(first.uri ?? first.targetUri ?? '');
      const range = (first.range ?? first.targetSelectionRange) as { start?: { line?: number; character?: number } } | undefined;
      const targetPath = pathFromUri(uri);
      await openDocumentPath(targetPath);
      navigationTarget = { line: range?.start?.line ?? 0, character: range?.start?.character ?? 0, nonce: Date.now() };
      if (locations.length > 1) {
        notification = `Found ${locations.length} references. Opened the first match.`;
      }
    } catch (error) {
      notification = error instanceof Error ? error.message : String(error);
    }
  }

  async function openFolder(): Promise<void> {
    try {
      const root = await atomNative.selectFolder();
      if (root) {
        if (runningRunnerId) await stopProject();
        projectTree.set([toTree(root)]);
        selectedTreePath.set('');
        quickOpenFiles = [];
        quickOpenRoot = '';
        await Promise.all([refreshRecentProjects(), refreshProjectRunners(root.path)]);
        void maybeAutostartExtensionHost(root.path);
      }
    } catch (error) { notification = error instanceof Error ? error.message : String(error); }
  }

  async function ensureQuickOpenIndex(): Promise<void> {
    const root = get(projectTree)[0]?.path;
    if (!root || !('__TAURI_INTERNALS__' in globalThis)) {
      quickOpenFiles = [];
      return;
    }
    if (quickOpenRoot === root && quickOpenFiles.length > 0) return;
    quickOpenLoading = true;
    try {
      quickOpenFiles = await atomNative.searchProjectFiles(root);
      quickOpenRoot = root;
    } catch (error) {
      notification = error instanceof Error ? error.message : String(error);
      quickOpenFiles = [];
    } finally {
      quickOpenLoading = false;
    }
  }

  async function openQuickOpen(): Promise<void> {
    paletteOpen.set(false);
    quickOpenOpen.set(true);
    await ensureQuickOpenIndex();
  }

  function recordCursor(documentId: string, line: number, character: number, scrollTop: number): void {
    const document = get(documents).find((item) => item.id === documentId);
    if (!document) return;
    documentViews.set(normalizedPath(document.path), {
      path: document.path,
      cursorLine: line,
      cursorCharacter: character,
      scrollTop,
    });
    scheduleSessionSave();
  }

  async function expandTreeToPath(path: string): Promise<void> {
    const root = get(projectTree)[0];
    if (!root) return;
    const rootPath = root.path.replaceAll('/', '\\').toLowerCase();
    const target = path.replaceAll('/', '\\');
    const targetLower = target.toLowerCase();
    if (!targetLower.startsWith(rootPath)) {
      selectedTreePath.set(path);
      return;
    }
    const relative = target.slice(root.path.length).replace(/^[/\\]+/, '');
    const parts = relative.split(/[/\\]/).filter(Boolean);
    let current = root.path;
    for (let index = 0; index < parts.length - 1; index += 1) {
      current = `${current}\\${parts[index]}`.replace(/\\+/g, '\\');
      const entry = findTreeEntry(current);
      if (!entry) break;
      if (entry.kind === 'directory' && !entry.expanded) await toggleTree(entry.id);
    }
    selectedTreePath.set(path);
  }

  async function revealTabInTree(tabId: string): Promise<void> {
    const tab = panesIn(get(paneTree)).flatMap((pane) => pane.tabs).find((item) => item.id === tabId);
    const document = get(documents).find((item) => item.id === tab?.documentId) ?? get(activeDocument);
    if (!document) return;
    await expandTreeToPath(document.path);
  }

  async function copyTabPath(tabId: string): Promise<void> {
    const tab = panesIn(get(paneTree)).flatMap((pane) => pane.tabs).find((item) => item.id === tabId);
    const document = get(documents).find((item) => item.id === tab?.documentId);
    if (!document) return;
    try {
      await navigator.clipboard.writeText(document.path);
      notification = `Copied path: ${document.path}`;
    } catch {
      notification = `Unable to copy path: ${document.path}`;
    }
  }

  async function reopenClosedTab(): Promise<void> {
    const entry = popClosedTab();
    if (!entry) {
      notification = 'No recently closed tabs';
      return;
    }
    if (entry.modified && typeof entry.content === 'string') {
      const existing = get(documents).find((document) => document.path.toLowerCase() === entry.path.toLowerCase());
      if (existing) {
        addDocumentToActivePane(existing.id);
        return;
      }
      const document: EditorDocument = {
        id: crypto.randomUUID(),
        title: entry.title,
        path: entry.path,
        content: entry.content,
        grammar: entry.grammar,
        modified: true,
      };
      documents.update((items) => [...items, document]);
      addDocumentToActivePane(document.id);
      attachLsp(document, entry.content);
      return;
    }
    await openDocumentPath(entry.path, entry.title);
  }

  async function refreshRecentProjects(): Promise<void> {
    if (!('__TAURI_INTERNALS__' in globalThis)) return;
    try { recentProjects = await atomNative.listRecentProjects(); }
    catch { recentProjects = []; }
  }

  async function openRecentProject(path: string): Promise<void> {
    try {
      const root = await atomNative.openRecentProject(path);
      if (runningRunnerId) await stopProject();
      projectTree.set([toTree(root)]);
      selectedTreePath.set('');
      quickOpenFiles = [];
      quickOpenRoot = '';
      await Promise.all([refreshRecentProjects(), refreshProjectRunners(root.path)]);
      void maybeAutostartExtensionHost(root.path);
    } catch (error) { notification = error instanceof Error ? error.message : String(error); }
  }

  function restorePaneNode(node: SessionPaneNode, documentIds: Map<string, string>): PaneNode {
    if (node.kind === 'axis') {
      return {
        kind: 'axis',
        id: node.id,
        orientation: node.orientation,
        children: node.children.map((child) => restorePaneNode(child, documentIds)),
        sizes: node.sizes?.length === node.children.length
          ? node.sizes
          : node.children.map(() => 1 / Math.max(1, node.children.length)),
      };
    }
    const tabs = node.paths.flatMap((path) => {
      const documentId = documentIds.get(normalizedPath(path));
      return documentId ? [{ id: `tab-${crypto.randomUUID()}`, documentId }] : [];
    });
    const activeDocumentId = node.activePath ? documentIds.get(normalizedPath(node.activePath)) : undefined;
    return {
      kind: 'pane',
      id: node.id,
      tabs,
      activeTabId: tabs.find((tab) => tab.documentId === activeDocumentId)?.id ?? tabs[0]?.id ?? '',
    };
  }

  async function restoreWorkspaceSession(): Promise<void> {
    const session = loadWorkspaceSession();
    if (!session || !('__TAURI_INTERNALS__' in globalThis)) {
      sessionReady = true;
      return;
    }
    try {
      const root = await atomNative.openRecentProject(session.rootPath);
      projectTree.set([toTree(root)]);
      selectedTreePath.set('');
      sidebarWidth.set(Math.max(150, Math.min(480, session.sidebarWidth || 250)));
      issuesOpenStore.set(Boolean(session.issuesOpen));
      outputOpenStore.set(Boolean(session.outputOpen));
      if (session.issuesPanelHeight) issuesPanelHeight.set(Math.max(80, Math.min(520, session.issuesPanelHeight)));
      if (session.outputPanelHeight) outputPanelHeight.set(Math.max(90, Math.min(600, session.outputPanelHeight)));

      const restoredDocuments: EditorDocument[] = [];
      const documentIds = new Map<string, string>();
      const cursors: Record<string, { line: number; character: number }> = {};
      for (const saved of session.documents) {
        try {
          const diskContent = await atomNative.readTextFile(saved.path);
          const content = saved.modified && typeof saved.content === 'string' ? saved.content : diskContent;
          const document: EditorDocument = {
            id: crypto.randomUUID(),
            title: saved.title || saved.path.split(/[\\/]/).pop() || saved.path,
            path: saved.path,
            content,
            grammar: grammarFor(saved.path, content),
            modified: saved.modified,
          };
          restoredDocuments.push(document);
          documentIds.set(normalizedPath(document.path), document.id);
        } catch {
          // Missing files are omitted while the rest of the workspace is restored.
        }
      }
      for (const view of session.documentViews ?? []) {
        const key = normalizedPath(view.path);
        documentViews.set(key, view);
        cursors[view.path] = { line: view.cursorLine, character: view.cursorCharacter };
        // Also key by normalized path variants used when opening.
        cursors[key] = { line: view.cursorLine, character: view.cursorCharacter };
      }
      initialCursors = cursors;
      documents.set(restoredDocuments);
      paneTree.set(restorePaneNode(session.paneTree, documentIds));
      const restoredPanes = panesIn(get(paneTree));
      activePaneId.set(restoredPanes.some((pane) => pane.id === session.activePaneId) ? session.activePaneId : restoredPanes[0]?.id ?? 'main-pane');
      for (const document of restoredDocuments) {
        attachLsp(document);
        await rememberDiskStat(document.path);
      }
      await Promise.all([refreshRecentProjects(), refreshProjectRunners(root.path)]);
    } catch {
      // A removed/inaccessible project should not prevent Atom from starting.
    } finally {
      sessionReady = true;
    }
  }

  function persistWorkspaceSession(): void {
    if (!sessionReady) return;
    const rootPath = get(projectTree)[0]?.path;
    if (!rootPath) return;
    const openPaths = new Set(get(documents).map((document) => normalizedPath(document.path)));
    const views = [...documentViews.values()].filter((view) => openPaths.has(normalizedPath(view.path)));
    const saved = saveWorkspaceSession(createWorkspaceSession(
      rootPath,
      get(documents),
      get(paneTree),
      get(activePaneId),
      get(sidebarWidth),
      {
        issuesOpen: get(issuesOpenStore),
        outputOpen: get(outputOpenStore),
        issuesPanelHeight: get(issuesPanelHeight),
        outputPanelHeight: get(outputPanelHeight),
        documentViews: views,
      },
    ));
    if (!saved && !sessionSizeWarningShown) {
      sessionSizeWarningShown = true;
      notification = 'Workspace session is larger than 4 MB. Save large modified files to include them in restart restoration.';
    }
  }

  function scheduleSessionSave(): void {
    if (!sessionReady) return;
    if (sessionSaveTimer) clearTimeout(sessionSaveTimer);
    sessionSaveTimer = setTimeout(persistWorkspaceSession, 600);
  }

  async function refreshLanguageServers(): Promise<void> {
    if (!('__TAURI_INTERNALS__' in globalThis)) return;
    try { languageServers = await atomNative.listLanguageServers(); }
    catch { languageServers = []; }
  }

  async function refreshProjectRunners(root = get(projectTree)[0]?.path): Promise<void> {
    if (!root || !('__TAURI_INTERNALS__' in globalThis)) {
      projectRunners = [];
      return;
    }
    try { projectRunners = await atomNative.listProjectRunners(root); }
    catch { projectRunners = []; }
  }

  async function runProject(): Promise<void> {
    if (runningRunnerId) {
      await stopProject();
      return;
    }
    const root = get(projectTree)[0]?.path;
    const runner = primaryRunner;
    if (!root || !runner) {
      notification = 'No runnable Flutter, Dart, Rust, Go, or npm project was detected in this folder.';
      return;
    }
    outputOpenStore.set(true);
    outputLines = [];
    try {
      const started = await atomNative.startProjectRunner(root, runner.id);
      runningRunnerId = started.id;
    } catch (error) {
      notification = error instanceof Error ? error.message : String(error);
      outputLines = [...outputLines, {
        runnerId: runner.id,
        kind: 'stderr',
        text: notification,
      }];
    }
  }

  async function stopProject(): Promise<void> {
    try { await atomNative.stopProjectRunner(); }
    catch (error) { notification = error instanceof Error ? error.message : String(error); }
    finally { runningRunnerId = ''; }
  }

  async function installLanguageServer(id: string) {
    const result = await atomNative.installLanguageServer(id);
    await refreshLanguageServers();
    // Immediately attach newly installed LSPs to every open editor tab.
    if (result.installed) {
      for (const document of get(documents)) {
        attachLsp(document);
      }
    }
    return result;
  }
  async function installMarketplaceExtension(extension: MarketplaceExtension) {
    const id = await atomNative.installMarketplaceExtension(extension);
    await refreshExtensions();
    return id;
  }

  function execute(id: string): void { paletteOpen.set(false); void dispatchCommand(id); }
  function applyLspEdits(text: string, raw: unknown): string {
    if (!Array.isArray(raw)) return text;
    const offset = (line: number, character: number): number => {
      const lines = text.split('\n');
      const safeLine = Math.max(0, Math.min(line, lines.length - 1));
      return lines.slice(0, safeLine).reduce((total, value) => total + value.length + 1, 0) + Math.min(Math.max(character, 0), lines[safeLine].length);
    };
    const edits = raw.flatMap((value) => {
      const edit = value as { range?: { start?: { line?: number; character?: number }; end?: { line?: number; character?: number } }; newText?: unknown };
      if (!edit.range?.start || !edit.range.end || typeof edit.newText !== 'string') return [];
      return [{ from: offset(edit.range.start.line ?? 0, edit.range.start.character ?? 0), to: offset(edit.range.end.line ?? 0, edit.range.end.character ?? 0), text: edit.newText }];
    }).sort((left, right) => right.from - left.from);
    return edits.reduce((current, edit) => current.slice(0, edit.from) + edit.text + current.slice(edit.to), text);
  }
  async function saveDocument(document: EditorDocument): Promise<boolean> {
    if (!document.modified) return true;
    try {
      const languageId = languageIdFor(document.grammar);
      const formatted = languageId
        ? applyLspEdits(document.content, await atomNative.lspFormatDocument(document.path, languageId).catch(() => null))
        : document.content;
      await atomNative.writeTextFile(document.path, formatted);
      documents.update((items) => items.map((item) => item.id === document.id ? { ...item, content: formatted, modified: false } : item));
      await rememberDiskStat(document.path);
      if (languageId) void atomNative.lspSaveDocument(document.path, languageId).catch(() => undefined);
      return true;
    } catch (error) {
      notification = error instanceof Error ? error.message : String(error);
      return false;
    }
  }
  async function saveActiveDocument(): Promise<void> {
    const document = get(activeDocument);
    if (document) await saveDocument(document);
  }
  function editActiveDocument(content: string): void {
    const document = get(activeDocument);
    if (!document) return;
    updateDocument(document.id, content);
    const languageId = languageIdFor(document.grammar);
    if (!languageId) return;
    const version = (lspVersions.get(document.path) ?? 1) + 1;
    lspVersions.set(document.path, version);
    void atomNative.lspChangeDocument(document.path, languageId, version, content).catch(() => undefined);
  }
  function closeDocumentNow(tabId: string): void {
    const openPanes = panesIn(get(paneTree));
    const tab = openPanes.flatMap((pane) => pane.tabs).find((item) => item.id === tabId);
    const document = get(documents).find((item) => item.id === tab?.documentId);
    const referenceCount = document
      ? openPanes.flatMap((pane) => pane.tabs).filter((item) => item.documentId === document.id).length
      : 0;
    if (document && referenceCount <= 1) {
      const languageId = languageIdFor(document.grammar);
      if (languageId) void atomNative.lspCloseDocument(document.path, languageId).catch(() => undefined);
      lspVersions.delete(document.path);
      diagnosticsByPath = new Map(diagnosticsByPath);
      diagnosticsByPath.delete(normalizedPath(document.path));
      issueCount = [...diagnosticsByPath.values()].reduce((total, entry) => total + entry.diagnostics.length, 0);
    }
    closeTab(tabId);
  }
  function requestCloseTabs(tabIds: string[], after?: () => void): void {
    const currentPanes = panesIn(get(paneTree));
    const allTabs = currentPanes.flatMap((pane) => pane.tabs);
    const currentDocuments = get(documents);
    const uniqueIds = [...new Set(tabIds)].filter((id) => allTabs.some((tab) => tab.id === id));
    if (!uniqueIds.length) { after?.(); return; }
    const modified = uniqueIds.flatMap((id) => {
      const documentId = allTabs.find((tab) => tab.id === id)?.documentId;
      const document = currentDocuments.find((item) => item.id === documentId);
      return document?.modified ? [document] : [];
    });
    if (modified.length) {
      const names = modified.slice(0, 3).map((document) => document.title).join(', ');
      const remaining = modified.length > 3 ? ` and ${modified.length - 3} more` : '';
      pendingDiscard = {
        tabIds: uniqueIds,
        title: modified.length === 1 ? `Save changes to ${modified[0].title}?` : `Save changes to ${modified.length} files?`,
        message: `Your unsaved changes in ${names}${remaining} will be lost if you discard them.`,
        after,
      };
      void tick().then(() => discardDialog?.focus());
      return;
    }
    for (const tabId of uniqueIds) closeDocumentNow(tabId);
  }
  function confirmDiscard(): void {
    const pending = pendingDiscard;
    const tabIds = pending?.tabIds ?? [];
    pendingDiscard = null;
    for (const tabId of tabIds) closeDocumentNow(tabId);
    pending?.after?.();
  }
  async function saveAndClose(): Promise<void> {
    const pending = pendingDiscard;
    const tabIds = pending?.tabIds ?? [];
    pendingDiscard = null;
    const allTabs = panesIn(get(paneTree)).flatMap((pane) => pane.tabs);
    const currentDocuments = get(documents);
    for (const tabId of tabIds) {
      const documentId = allTabs.find((tab) => tab.id === tabId)?.documentId;
      const document = currentDocuments.find((item) => item.id === documentId);
      if (document?.modified && !(await saveDocument(document))) return;
    }
    for (const tabId of tabIds) closeDocumentNow(tabId);
    pending?.after?.();
  }
  function closeDocument(tabId: string): void { requestCloseTabs([tabId]); }
  function paneOwningTab(tabId: string) { return panesIn(get(paneTree)).find((pane) => pane.tabs.some((tab) => tab.id === tabId)); }
  function closeAllDocuments(paneId = get(activePaneId)): void { requestCloseTabs(panesIn(get(paneTree)).find((pane) => pane.id === paneId)?.tabs.map((tab) => tab.id) ?? []); }
  function closeOtherDocuments(tabId: string): void { const owner = paneOwningTab(tabId); if (owner) requestCloseTabs(owner.tabs.filter((tab) => tab.id !== tabId).map((tab) => tab.id)); }
  function closeDocumentsLeft(tabId: string): void { const owner = paneOwningTab(tabId); const index = owner?.tabs.findIndex((tab) => tab.id === tabId) ?? -1; if (owner && index > 0) requestCloseTabs(owner.tabs.slice(0, index).map((tab) => tab.id)); }
  function closeDocumentsRight(tabId: string): void { const owner = paneOwningTab(tabId); const index = owner?.tabs.findIndex((tab) => tab.id === tabId) ?? -1; if (owner && index >= 0) requestCloseTabs(owner.tabs.slice(index + 1).map((tab) => tab.id)); }
  function closeSavedDocuments(paneId = get(activePaneId)): void {
    const pane = panesIn(get(paneTree)).find((candidate) => candidate.id === paneId);
    if (!pane) return;
    const docs = get(documents);
    const saved = pane.tabs.filter((tab) => {
      const document = docs.find((item) => item.id === tab.documentId);
      return document && !document.modified;
    }).map((tab) => tab.id);
    requestCloseTabs(saved);
  }
  function closePane(paneId = get(activePaneId)): void {
    const pane = panesIn(get(paneTree)).find((candidate) => candidate.id === paneId);
    if (!pane || panesIn(get(paneTree)).length <= 1) return;
    requestCloseTabs(pane.tabs.map((tab) => tab.id), () => { removePane(paneId); });
  }
  async function selectIssue(issue: EditorIssue): Promise<void> {
    await openDocumentPath(issue.path);
    navigationTarget = { line: issue.diagnostic.range.start.line, character: issue.diagnostic.range.start.character, nonce: Date.now() };
  }
  async function goToDefinitionAtCursor(): Promise<void> {
    const document = get(activeDocument);
    if (!document) return;
    const view = documentViews.get(normalizedPath(document.path));
    await goToDefinition(view?.cursorLine ?? 0, view?.cursorCharacter ?? 0);
  }
  function keyboard(event: KeyboardEvent): void {
    const commandKey = event.ctrlKey || event.metaKey;
    const target = event.target as HTMLElement | null;
    const typing = Boolean(target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable));
    if (pendingKeyChord === 'ctrl+k' && (event.key === 'ArrowRight' || event.key === 'ArrowDown')) {
      event.preventDefault();
      event.stopPropagation();
      if (keyChordTimer) clearTimeout(keyChordTimer);
      pendingKeyChord = '';
      splitPane(get(activePaneId), event.key === 'ArrowRight' ? 'horizontal' : 'vertical');
      return;
    }
    if (commandKey && !event.shiftKey && event.key.toLowerCase() === 'k' && !typing) {
      event.preventDefault();
      event.stopPropagation();
      pendingKeyChord = 'ctrl+k';
      if (keyChordTimer) clearTimeout(keyChordTimer);
      keyChordTimer = setTimeout(() => { pendingKeyChord = ''; }, 1500);
      return;
    }
    if (commandKey && event.shiftKey && event.key.toLowerCase() === 'p' && !event.repeat) { event.preventDefault(); event.stopPropagation(); quickOpenOpen.set(false); paletteOpen.update((open) => !open); }
    if (commandKey && !event.shiftKey && event.key.toLowerCase() === 'p' && !event.repeat) { event.preventDefault(); event.stopPropagation(); void openQuickOpen(); }
    if (commandKey && event.shiftKey && event.key.toLowerCase() === 'o') { event.preventDefault(); void openFolder(); }
    if (commandKey && !event.shiftKey && event.key.toLowerCase() === 's') { event.preventDefault(); void saveActiveDocument(); }
    if (commandKey && !event.shiftKey && event.key.toLowerCase() === 'w') { event.preventDefault(); closeDocument(get(activePane)?.activeTabId ?? ''); }
    if (commandKey && event.shiftKey && event.key.toLowerCase() === 't') { event.preventDefault(); void reopenClosedTab(); }
    if (commandKey && event.key === 'Tab') { event.preventDefault(); cycleActiveTab(event.shiftKey ? -1 : 1); }
    if (!commandKey && !event.shiftKey && event.key === 'F12') { event.preventDefault(); void goToDefinitionAtCursor(); }
    if (!commandKey && event.shiftKey && event.key === 'F12') { event.preventDefault(); void findReferencesAtCursor(); }
    if (!commandKey && !event.shiftKey && event.key === 'F2') { event.preventDefault(); void renameAtCursor(); }
    if (commandKey && !event.shiftKey && event.key === 'F5') { event.preventDefault(); void runProject(); }
    if (event.shiftKey && !commandKey && event.key === 'F5') { event.preventDefault(); void stopProject(); }
    if (commandKey && !event.shiftKey && event.key === ',') { event.preventDefault(); openSettings('core'); }
    if (event.key === 'Escape') {
      if (pendingDiscard) { pendingDiscard = null; return; }
      if (externalConflict) { externalConflict = null; return; }
      if (get(quickOpenOpen)) { quickOpenOpen.set(false); return; }
      if (get(paletteOpen)) { paletteOpen.set(false); return; }
      if (settingsOpen) { settingsOpen = false; settingsPanel = undefined; }
    }
  }

  onMount(() => {
    window.addEventListener('keydown', keyboard, true);
    const onWindowFocus = (): void => { void checkExternalDocumentChanges(); };
    window.addEventListener('focus', onWindowFocus);
    const protectUnsavedDocuments = (event: BeforeUnloadEvent): void => {
      if (!get(documents).some((document) => document.modified)) return;
      event.preventDefault();
      event.returnValue = '';
    };
    window.addEventListener('beforeunload', protectUnsavedDocuments);
    if ('__TAURI_INTERNALS__' in globalThis) {
      void ensureExtensionHostListeners().catch(() => undefined);
      void refreshExtensions()
        .then(async () => {
          // Restore themes/icons, then warm grammars so the first open file is fast.
          await Promise.all([restoreExtensionTheme(), restoreIconTheme()]);
          void preloadEditorRuntime();
          const root = get(projectTree)[0]?.path;
          void maybeAutostartExtensionHost(root);
        })
        .catch(() => undefined);
    }
    void restoreWorkspaceSession().then(() => {
      if ('__TAURI_INTERNALS__' in globalThis) {
        const root = get(projectTree)[0]?.path;
        void maybeAutostartExtensionHost(root);
      }
    });
    if ('__TAURI_INTERNALS__' in globalThis) {
      void listen<{ message: { method?: string; params?: { uri?: string; diagnostics?: LspDiagnostic[] } } }>('lsp-message', (event) => {
        if (event.payload.message.method === 'textDocument/publishDiagnostics') {
          const uri = event.payload.message.params?.uri;
          const diagnostics = event.payload.message.params?.diagnostics ?? [];
          if (uri) { const path = pathFromUri(uri); diagnosticsByPath = new Map(diagnosticsByPath).set(normalizedPath(path), { path, diagnostics }); }
          issueCount = [...diagnosticsByPath.values()].reduce((total, entry) => total + entry.diagnostics.length, 0);
        }
      }).then((unlisten) => disposers.push(unlisten));
      void listen<ProjectRunEvent>('project-run-output', (event) => {
        const item = event.payload;
        outputOpenStore.set(true);
        outputLines = [...outputLines.slice(-1999), item];
        if (item.kind === 'exit' || item.kind === 'stopped') runningRunnerId = '';
      }).then((unlisten) => disposers.push(unlisten));
    }
    disposers.push(
      registerCommand('application:open-folder', openFolder),
      registerCommand('command-palette:toggle', () => { quickOpenOpen.set(false); paletteOpen.update((open) => !open); }),
      registerCommand('fuzzy-finder:toggle-file-finder', () => { void openQuickOpen(); }),
      registerCommand('core:save', saveActiveDocument),
      registerCommand('pane:close', () => closeDocument(get(activePane)?.activeTabId ?? '')),
      registerCommand('pane:show-next-item', () => cycleActiveTab(1)),
      registerCommand('pane:show-previous-item', () => cycleActiveTab(-1)),
      registerCommand('pane:split-right', () => { splitPane(get(activePaneId), 'horizontal'); }),
      registerCommand('pane:split-down', () => { splitPane(get(activePaneId), 'vertical'); }),
      registerCommand('pane:close-pane', () => closePane()),
      registerCommand('pane:reopen-closed-item', () => { void reopenClosedTab(); }),
      registerCommand('symbols-view:go-to-declaration', () => { void goToDefinitionAtCursor(); }),
      registerCommand('symbols-view:find-references', () => { void findReferencesAtCursor(); }),
      registerCommand('symbols-view:rename', () => { void renameAtCursor(); }),
      registerCommand('tree-view:toggle', () => sidebarWidth.update((width) => width > 150 ? 150 : 250)),
      registerCommand('tree-view:reveal-active-file', () => { void revealTabInTree(get(activePane)?.activeTabId ?? ''); }),
      registerCommand('window:reload', () => location.reload()),
      registerCommand('project:run', runProject),
      registerCommand('project:stop', stopProject),
      registerCommand('settings-view:open', () => openSettings('core')),
      registerCommand('settings-view:show-keybindings', () => openSettings('keybindings')),
      registerCommand('settings-view:install-packages-and-themes', () => openSettings('install')),
      registerCommand('settings-view:view-installed-packages', () => openSettings('packages')),
      registerCommand('settings-view:view-installed-themes', () => openSettings('themes')),
      registerCommand('settings-view:check-for-package-updates', () => openSettings('updates')),
      () => window.removeEventListener('beforeunload', protectUnsavedDocuments),
      () => window.removeEventListener('focus', onWindowFocus),
      documents.subscribe(scheduleSessionSave),
      paneTree.subscribe(scheduleSessionSave),
      activePaneId.subscribe(scheduleSessionSave),
      projectTree.subscribe(scheduleSessionSave),
      sidebarWidth.subscribe(scheduleSessionSave),
      issuesOpenStore.subscribe(scheduleSessionSave),
      outputOpenStore.subscribe(scheduleSessionSave),
      issuesPanelHeight.subscribe(scheduleSessionSave),
      outputPanelHeight.subscribe(scheduleSessionSave),
      () => { if (sessionSaveTimer) clearTimeout(sessionSaveTimer); persistWorkspaceSession(); },
      () => { if (keyChordTimer) clearTimeout(keyChordTimer); },
    );
  });
  onDestroy(() => { window.removeEventListener('keydown', keyboard, true); disposers.forEach((dispose) => dispose()); });
</script>

<div class="application-shell">
  <TitleBar projectName={projectName} documentTitle={$activeDocument?.title ?? 'Welcome'} {recentProjects} onopenrecent={(path) => void openRecentProject(path)} onopenfolder={() => void openFolder()} onpackages={() => openSettings('packages')} oninstall={() => openSettings('install')} onsettings={() => openSettings('core')} oncommandpalette={() => paletteOpen.update((open) => !open)} ontoggletree={() => void dispatchCommand('tree-view:toggle')} />
  <Workspace documents={$documents} paneTree={$paneTree} activePaneId={$activePaneId} tree={$projectTree} selectedPath={$selectedTreePath} sidebarWidth={$sidebarWidth}
    onactivate={(paneId, documentId) => activateDocument(documentId, paneId)} onfocuspane={setActivePane} onclose={closeDocument} oncloseall={closeAllDocuments} oncloseothers={closeOtherDocuments} oncloseleft={closeDocumentsLeft} oncloseright={closeDocumentsRight} onclosesaved={closeSavedDocuments} onsplitpane={(paneId, orientation) => { splitPane(paneId, orientation); }} onresizeaxis={resizePaneAxis} onmovetab={(tabId, paneId, beforeTabId) => { moveTab(tabId, paneId, beforeTabId); }} onclosepane={closePane} onreveal={(tabId) => void revealTabInTree(tabId)} oncopypath={(tabId) => void copyTabPath(tabId)} onreopen={() => void reopenClosedTab()} onselecttree={selectTreeEntry} ontoggletree={toggleTree} onresize={(width) => sidebarWidth.set(width)} onedit={editActiveDocument} oncursor={recordCursor} diagnosticsFor={diagnosticsForDocument} {navigationTarget} {initialCursors} issues={allIssues} issuesOpen={$issuesOpenStore} issuesHeight={$issuesPanelHeight} onselectissue={(issue) => void selectIssue(issue)} oncloseissues={() => issuesOpenStore.set(false)} onissuesheight={(height) => issuesPanelHeight.set(height)} ondefinition={(line, character) => void goToDefinition(line, character)} onhover={showHover} oncomplete={completeAt} outputOpen={$outputOpenStore} {outputTitle} {outputLines} outputHeight={$outputPanelHeight} projectRunning={Boolean(runningRunnerId)} onstopproject={() => void stopProject()} onclearoutput={() => outputLines = []} oncloseoutput={() => outputOpenStore.set(false)} onoutputheight={(height) => outputPanelHeight.set(height)} />
  <StatusBar grammar={$activeDocument?.grammar ?? 'Plain Text'} {issueCount} onopenissues={() => issuesOpenStore.update((open) => !open)} runner={primaryRunner} projectRunning={Boolean(runningRunnerId)} onrunproject={() => void runProject()} />
  {#if $paletteOpen}<CommandPalette {commands} onexecute={execute} onclose={() => paletteOpen.set(false)} />{/if}
  {#if $quickOpenOpen}<QuickOpen files={quickOpenFiles} loading={quickOpenLoading} onopen={(path) => { quickOpenOpen.set(false); void openDocumentPath(path); }} onclose={() => quickOpenOpen.set(false)} onquery={() => undefined} />{/if}
  {#if settingsOpen}<SettingsView extensions={$installedExtensions} diagnostics={$extensionDiagnostics} loading={$extensionsLoading} {languageServers} initialPanel={settingsPanel} oninstallpackage={installExtensionPackage} onuninstallpackage={uninstallExtensionPackage} onapplytheme={applyExtensionTheme} onapplyicontheme={applyIconTheme} oninstallserver={installLanguageServer} onsearchmarketplace={(query, themes) => atomNative.searchExtensionMarketplace(query, themes)} oninstallmarketplace={installMarketplaceExtension} onrefresh={() => { void refreshExtensions(); void refreshLanguageServers(); }} onclose={() => { settingsOpen = false; settingsPanel = undefined; }} />{/if}
  {#if pendingDiscard}
    <button class="discard-backdrop" aria-label="Cancel closing unsaved files" onclick={() => pendingDiscard = null}></button>
    <div bind:this={discardDialog} class="discard-dialog" role="alertdialog" aria-modal="true" aria-labelledby="discard-title" aria-describedby="discard-message" tabindex="-1">
      <h2 id="discard-title">{pendingDiscard.title}</h2>
      <p id="discard-message">{pendingDiscard.message}</p>
      <div class="discard-actions">
        <button onclick={() => pendingDiscard = null}>Cancel</button>
        <button class="danger" onclick={confirmDiscard}>Discard Changes</button>
        <button class="primary" onclick={() => void saveAndClose()}>Save Changes</button>
      </div>
    </div>
  {/if}
  {#if externalConflict}
    <button class="discard-backdrop" aria-label="Dismiss external change dialog" onclick={keepLocalExternalChange}></button>
    <div class="discard-dialog" role="alertdialog" aria-modal="true" aria-labelledby="external-title" aria-describedby="external-message" tabindex="-1">
      <h2 id="external-title">{externalConflict.title} changed on disk</h2>
      <p id="external-message">This file has unsaved local edits and also changed outside Atom. Reload to take the disk version, or keep your local edits and overwrite the disk file on save.</p>
      <div class="discard-actions">
        <button onclick={keepLocalExternalChange}>Keep Local Edits</button>
        <button class="danger" onclick={() => void reloadExternalChange()}>Reload From Disk</button>
      </div>
    </div>
  {/if}
  {#if $extensionHostMessages[0]}
    <button
      class="notification"
      class:host-info={$extensionHostMessages[0].type === 'info'}
      class:host-warning={$extensionHostMessages[0].type === 'warning'}
      onclick={() => extensionHostMessages.update((items) => items.slice(1))}
    >
      {$extensionHostMessages[0].message}
      <span>×</span>
    </button>
  {:else if notification}
    <button class="notification" onclick={() => notification = ''}>{notification}<span>×</span></button>
  {/if}
</div>

<style>
  .application-shell{width:100%;height:100%;display:flex;flex-direction:column;overflow:hidden}.notification{position:fixed;right:12px;bottom:36px;max-width:420px;padding:10px 12px;border:1px solid #713b3b;border-radius:3px;background:#4b2525;color:#f3c4c4;font:12px system-ui;text-align:left;box-shadow:0 3px 12px #0008;z-index:100}.notification.host-info{border-color:#3a5f7a;background:#243b4a;color:#c8e1f0}.notification.host-warning{border-color:#7a6a3a;background:#4a4024;color:#f0e3c8}.notification span{margin-left:12px;color:white}.discard-backdrop{position:fixed;inset:0;z-index:90;border:0;background:#0008}.discard-dialog{position:fixed;z-index:91;top:18%;left:50%;width:min(500px,calc(100vw - 32px));box-sizing:border-box;transform:translateX(-50%);padding:18px;border:1px solid var(--atom-border-color);border-radius:4px;background:var(--atom-overlay-background);color:var(--atom-text-color);box-shadow:0 12px 32px #000a}.discard-dialog h2{margin:0 0 9px;color:var(--atom-text-highlight);font:600 15px system-ui}.discard-dialog p{margin:0;color:var(--atom-text-muted);font:12px/1.55 system-ui}.discard-actions{display:flex;justify-content:flex-end;gap:8px;margin-top:18px}.discard-actions button{height:30px;padding:0 13px;border:1px solid var(--atom-border-color);border-radius:3px;background:var(--atom-panel-background);color:var(--atom-text-color);font:12px system-ui}.discard-actions button:hover,.discard-actions button:focus-visible{border-color:var(--atom-accent);outline:0}.discard-actions .danger{border-color:#9b4242;background:#7a3030;color:#fff}.discard-actions .danger:hover,.discard-actions .danger:focus-visible{background:#943c3c}.discard-actions .primary{border-color:var(--atom-accent);background:var(--atom-accent-background);color:var(--atom-text-selected)}
</style>
