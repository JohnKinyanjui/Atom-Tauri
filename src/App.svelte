<script lang="ts">
  import { get } from 'svelte/store';
  import { onDestroy, onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import TitleBar from './components/TitleBar.svelte';
  import Workspace from './components/Workspace.svelte';
  import StatusBar from './components/StatusBar.svelte';
  import CommandPalette from './components/CommandPalette.svelte';
  import SettingsView from './components/SettingsView.svelte';
  import { commands, dispatchCommand, registerCommand } from './lib/commands';
  import { activeDocument, activateDocument, closeTab, documents, paletteOpen, pane, projectTree, selectedTreePath, sidebarWidth, updateDocument } from './lib/state';
  import { atomNative } from './lib/tauri';
  import { extensionDiagnostics, extensionsLoading, installExtensionPackage, installedExtensions, refreshExtensions, uninstallExtensionPackage } from './lib/extensions/registry';
  import type { DirectoryEntryDto, EditorDocument, EditorIssue, Grammar, LanguageServer, LspDiagnostic, MarketplaceExtension, NavigationTarget, ProjectTreeEntry, RecentProject } from './lib/models';
  import { hoverResultToMarkdown } from './lib/hover-markdown';
  import { applyExtensionTheme, restoreExtensionTheme } from './lib/extensions/themes';
  import { applyIconTheme, restoreIconTheme } from './lib/extensions/icons';
  import { preloadEditorRuntime } from './lib/extensions/preload';

  let disposers: (() => void)[] = [];
  let notification = '';
  let settingsOpen = false;
  let settingsPanel: 'core' | 'editor' | 'keybindings' | 'packages' | 'themes' | 'updates' | 'install' | 'servers' | undefined = undefined;

  function openSettings(panel?: typeof settingsPanel): void {
    settingsPanel = panel;
    settingsOpen = true;
    void refreshExtensions();
    void refreshLanguageServers();
  }
  let recentProjects: RecentProject[] = [];
  let languageServers: LanguageServer[] = [];
  let issueCount = 0;
  let diagnosticsByPath = new Map<string, { path: string; diagnostics: LspDiagnostic[] }>();
  let navigationTarget: NavigationTarget | undefined;
  let issuesOpen = false;
  let appliedLanguageFingerprint = '';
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
  const normalizedPath = (path: string): string => path.replaceAll('/', '\\').toLowerCase();
  $: activeDiagnostics = $activeDocument ? diagnosticsByPath.get(normalizedPath($activeDocument.path))?.diagnostics ?? [] : [];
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
    children: entry.children.map((child) => toTree(child, depth + 1)),
  });

  function toggleTree(id: string): void {
    const toggle = (entries: ProjectTreeEntry[]): ProjectTreeEntry[] => entries.map((entry) => entry.id === id ? { ...entry, expanded: !entry.expanded } : { ...entry, children: entry.children ? toggle(entry.children) : undefined });
    projectTree.update(toggle);
  }

  async function selectTreeEntry(entry: ProjectTreeEntry): Promise<void> {
    selectedTreePath.set(entry.path);
    await openDocumentPath(entry.path, entry.name);
  }

  async function openDocumentPath(path: string, name = path.split(/[\\/]/).pop() ?? path): Promise<void> {
    const existing = get(documents).find((document) => document.path.toLowerCase() === path.toLowerCase());
    if (existing) { activateDocument(existing.id); return; }
    try {
      const content = await atomNative.readTextFile(path);
      const document: EditorDocument = { id: crypto.randomUUID(), title: name, path, content, grammar: grammarFor(path, content), modified: false };
      documents.update((items) => [...items, document]);
      pane.update((current) => ({ ...current, tabs: [...current.tabs, { id: `tab-${document.id}`, documentId: document.id }], activeTabId: `tab-${document.id}` }));
      lspVersions.set(document.path, 1);
      attachLsp(document, content);
    } catch (error) { notification = error instanceof Error ? error.message : String(error); }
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

  async function openFolder(): Promise<void> {
    try {
      const root = await atomNative.selectFolder();
      if (root) { projectTree.set([toTree(root)]); selectedTreePath.set(''); await refreshRecentProjects(); }
    } catch (error) { notification = error instanceof Error ? error.message : String(error); }
  }

  async function refreshRecentProjects(): Promise<void> {
    if (!('__TAURI_INTERNALS__' in globalThis)) return;
    try { recentProjects = await atomNative.listRecentProjects(); }
    catch { recentProjects = []; }
  }

  async function openRecentProject(path: string): Promise<void> {
    try {
      const root = await atomNative.openRecentProject(path);
      projectTree.set([toTree(root)]);
      selectedTreePath.set('');
      await refreshRecentProjects();
    } catch (error) { notification = error instanceof Error ? error.message : String(error); }
  }

  async function refreshLanguageServers(): Promise<void> {
    if (!('__TAURI_INTERNALS__' in globalThis)) return;
    try { languageServers = await atomNative.listLanguageServers(); }
    catch { languageServers = []; }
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
  async function saveActiveDocument(): Promise<void> {
    const document = get(activeDocument);
    if (!document || !document.modified) return;
    try {
      const languageId = languageIdFor(document.grammar);
      const formatted = languageId
        ? applyLspEdits(document.content, await atomNative.lspFormatDocument(document.path, languageId).catch(() => null))
        : document.content;
      await atomNative.writeTextFile(document.path, formatted);
      documents.update((items) => items.map((item) => item.id === document.id ? { ...item, content: formatted, modified: false } : item));
      if (languageId) void atomNative.lspSaveDocument(document.path, languageId).catch(() => undefined);
    } catch (error) { notification = error instanceof Error ? error.message : String(error); }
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
  function closeDocument(tabId: string): void {
    const currentPane = get(pane);
    const tab = currentPane.tabs.find((item) => item.id === tabId);
    const document = get(documents).find((item) => item.id === tab?.documentId);
    if (document) {
      const languageId = languageIdFor(document.grammar);
      if (languageId) void atomNative.lspCloseDocument(document.path, languageId).catch(() => undefined);
      lspVersions.delete(document.path);
      diagnosticsByPath = new Map(diagnosticsByPath);
      diagnosticsByPath.delete(normalizedPath(document.path));
      issueCount = [...diagnosticsByPath.values()].reduce((total, entry) => total + entry.diagnostics.length, 0);
    }
    closeTab(tabId);
  }
  function closeTabs(tabIds: string[]): void { for (const tabId of tabIds) closeDocument(tabId); }
  function closeAllDocuments(): void { closeTabs(get(pane).tabs.map((tab) => tab.id)); }
  function closeOtherDocuments(tabId: string): void { closeTabs(get(pane).tabs.filter((tab) => tab.id !== tabId).map((tab) => tab.id)); }
  function closeDocumentsLeft(tabId: string): void { const index = get(pane).tabs.findIndex((tab) => tab.id === tabId); if (index > 0) closeTabs(get(pane).tabs.slice(0, index).map((tab) => tab.id)); }
  function closeDocumentsRight(tabId: string): void { const index = get(pane).tabs.findIndex((tab) => tab.id === tabId); if (index >= 0) closeTabs(get(pane).tabs.slice(index + 1).map((tab) => tab.id)); }
  async function selectIssue(issue: EditorIssue): Promise<void> {
    await openDocumentPath(issue.path);
    navigationTarget = { line: issue.diagnostic.range.start.line, character: issue.diagnostic.range.start.character, nonce: Date.now() };
  }
  function keyboard(event: KeyboardEvent): void {
    const commandKey = event.ctrlKey || event.metaKey;
    if (commandKey && event.shiftKey && event.key.toLowerCase() === 'p') { event.preventDefault(); paletteOpen.update((open) => !open); }
    if (commandKey && event.shiftKey && event.key.toLowerCase() === 'o') { event.preventDefault(); void openFolder(); }
    if (commandKey && !event.shiftKey && event.key.toLowerCase() === 's') { event.preventDefault(); void saveActiveDocument(); }
    if (commandKey && !event.shiftKey && event.key === ',') { event.preventDefault(); openSettings('core'); }
    if (event.key === 'Escape') {
      paletteOpen.set(false);
      if (settingsOpen) { settingsOpen = false; settingsPanel = undefined; }
    }
  }

  onMount(() => {
    window.addEventListener('keydown', keyboard);
    if ('__TAURI_INTERNALS__' in globalThis) {
      void refreshExtensions()
        .then(async () => {
          // Restore themes/icons, then warm grammars so the first open file is fast.
          await Promise.all([restoreExtensionTheme(), restoreIconTheme()]);
          void preloadEditorRuntime();
        })
        .catch(() => undefined);
    }
    void refreshRecentProjects();
    if ('__TAURI_INTERNALS__' in globalThis) {
      void listen<{ message: { method?: string; params?: { uri?: string; diagnostics?: LspDiagnostic[] } } }>('lsp-message', (event) => {
        if (event.payload.message.method === 'textDocument/publishDiagnostics') {
          const uri = event.payload.message.params?.uri;
          const diagnostics = event.payload.message.params?.diagnostics ?? [];
          if (uri) { const path = pathFromUri(uri); diagnosticsByPath = new Map(diagnosticsByPath).set(normalizedPath(path), { path, diagnostics }); }
          issueCount = [...diagnosticsByPath.values()].reduce((total, entry) => total + entry.diagnostics.length, 0);
        }
      }).then((unlisten) => disposers.push(unlisten));
    }
    disposers = [
      registerCommand('application:open-folder', openFolder),
      registerCommand('command-palette:toggle', () => paletteOpen.update((open) => !open)),
      registerCommand('core:save', saveActiveDocument),
      registerCommand('pane:close', () => closeDocument(get(pane).activeTabId)),
      registerCommand('tree-view:toggle', () => sidebarWidth.update((width) => width > 150 ? 150 : 250)),
      registerCommand('window:reload', () => location.reload()),
      registerCommand('settings-view:open', () => openSettings('core')),
      registerCommand('settings-view:show-keybindings', () => openSettings('keybindings')),
      registerCommand('settings-view:install-packages-and-themes', () => openSettings('install')),
      registerCommand('settings-view:view-installed-packages', () => openSettings('packages')),
      registerCommand('settings-view:view-installed-themes', () => openSettings('themes')),
      registerCommand('settings-view:check-for-package-updates', () => openSettings('updates')),
    ];
  });
  onDestroy(() => { window.removeEventListener('keydown', keyboard); disposers.forEach((dispose) => dispose()); });
</script>

<div class="application-shell">
  <TitleBar projectName={projectName} documentTitle={$activeDocument?.title ?? 'Welcome'} {recentProjects} onopenrecent={(path) => void openRecentProject(path)} onopenfolder={() => void openFolder()} onpackages={() => openSettings('packages')} oninstall={() => openSettings('install')} onsettings={() => openSettings('core')} />
  <Workspace documents={$documents} pane={$pane} activeDocument={$activeDocument} tree={$projectTree} selectedPath={$selectedTreePath} sidebarWidth={$sidebarWidth}
    onactivate={activateDocument} onclose={closeDocument} oncloseall={closeAllDocuments} oncloseothers={closeOtherDocuments} oncloseleft={closeDocumentsLeft} oncloseright={closeDocumentsRight} onselecttree={selectTreeEntry} ontoggletree={toggleTree} onresize={(width) => sidebarWidth.set(width)} onedit={editActiveDocument} diagnostics={activeDiagnostics} {navigationTarget} issues={allIssues} {issuesOpen} onselectissue={(issue) => void selectIssue(issue)} oncloseissues={() => issuesOpen = false} ondefinition={(line, character) => void goToDefinition(line, character)} onhover={showHover} />
  <StatusBar grammar={$activeDocument?.grammar ?? 'Plain Text'} {issueCount} onopenissues={() => issuesOpen = !issuesOpen} />
  {#if $paletteOpen}<CommandPalette {commands} onexecute={execute} onclose={() => paletteOpen.set(false)} />{/if}
  {#if settingsOpen}<SettingsView extensions={$installedExtensions} diagnostics={$extensionDiagnostics} loading={$extensionsLoading} {languageServers} initialPanel={settingsPanel} oninstallpackage={installExtensionPackage} onuninstallpackage={uninstallExtensionPackage} onapplytheme={applyExtensionTheme} onapplyicontheme={applyIconTheme} oninstallserver={installLanguageServer} onsearchmarketplace={(query, themes) => atomNative.searchExtensionMarketplace(query, themes)} oninstallmarketplace={installMarketplaceExtension} onrefresh={() => { void refreshExtensions(); void refreshLanguageServers(); }} onclose={() => { settingsOpen = false; settingsPanel = undefined; }} />{/if}
  {#if notification}<button class="notification" onclick={() => notification = ''}>{notification}<span>×</span></button>{/if}
</div>

<style>
  .application-shell{width:100%;height:100%;display:flex;flex-direction:column;overflow:hidden}.notification{position:fixed;right:12px;bottom:36px;max-width:420px;padding:10px 12px;border:1px solid #713b3b;border-radius:3px;background:#4b2525;color:#f3c4c4;font:12px system-ui;text-align:left;box-shadow:0 3px 12px #0008}.notification span{margin-left:12px;color:white}
</style>
