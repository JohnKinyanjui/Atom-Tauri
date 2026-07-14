<script lang="ts">
  import type { CapabilityDiagnostic, ExtensionHostStatus, ExtensionManifestDto } from '../lib/extensions/contracts';
  import type { LanguageServer, MarketplaceExtension, MarketplaceSearchResult } from '../lib/models';
  import { commands } from '../lib/commands';
  import {
    atomConfig,
    coreSettingFields,
    editorSettingFields,
    type SettingField,
  } from '../lib/config';
  import {
    extensionHostStatus,
    loadWorkspaceTrustPreference,
    maybeAutostartExtensionHost,
    refreshExtensionHostStatus,
    setWorkspaceTrust,
    startExtensionHost,
    stopExtensionHost,
  } from '../lib/extensions/host';
  import { projectTree } from '../lib/state';
  import { get } from 'svelte/store';

  export let extensions: ExtensionManifestDto[];
  export let diagnostics: CapabilityDiagnostic[];
  export let loading: boolean;
  export let onrefresh: () => void;
  export let onclose: () => void;
  export let languageServers: LanguageServer[];
  export let oninstallpackage: () => Promise<string | null>;
  export let onuninstallpackage: (extensionId: string) => Promise<boolean>;
  export let onapplytheme: (resourceId: string) => Promise<void>;
  export let oninstallserver: (id: string) => Promise<{ installed: boolean; message: string }>;
  export let onsearchmarketplace: (query: string, themes: boolean) => Promise<MarketplaceSearchResult>;
  export let oninstallmarketplace: (extension: MarketplaceExtension) => Promise<string>;
  export let onapplyicontheme: (resourceId: string) => Promise<void>;
  export let initialPanel: NavId | undefined = undefined;

  type NavId = 'core' | 'editor' | 'keybindings' | 'packages' | 'themes' | 'updates' | 'install' | 'servers' | 'extensions-host';

  let activeNav: NavId = initialPanel ?? 'core';
  let query = '';
  let keybindingQuery = '';
  let searchKind: 'packages' | 'themes' = 'packages';
  let installingIds = new Set<string>();
  let installMessage = '';
  let packageActionId = '';
  let checkingUpdates = false;
  let updateMessage = '';
  let marketplaceExtensions: MarketplaceExtension[] = [];
  let marketplaceLoading = false;
  let marketplaceError = '';
  let marketplaceTimer: ReturnType<typeof setTimeout> | undefined;
  let marketplaceSearchKey = '';

  let showBuiltins = false;
  $: if (initialPanel) activeNav = initialPanel;
  $: config = $atomConfig;
  $: normalizedQuery = query.trim().toLowerCase();
  $: scheduleMarketplaceSearch(activeNav, query.trim(), searchKind);
  $: userExtensions = extensions.filter((extension) => extension.source !== 'builtin');
  $: builtinExtensions = extensions.filter((extension) => extension.source === 'builtin');
  $: filteredExtensions = userExtensions.filter(
    (extension) =>
      !normalizedQuery
      || [extension.displayName, extension.id, extension.description ?? '', extension.publisher]
        .some((value) => value.toLowerCase().includes(normalizedQuery)),
  );
  $: filteredBuiltins = builtinExtensions.filter(
    (extension) =>
      !normalizedQuery
      || [extension.displayName, extension.id, extension.description ?? '', extension.publisher]
        .some((value) => value.toLowerCase().includes(normalizedQuery)),
  );
  $: filteredThemes = extensions
    .flatMap((extension) =>
      extension.themes
        .filter((theme) => theme.resourceId)
        .map((theme) => ({ extension, theme })),
    )
    .filter(
      ({ extension, theme }) =>
        !normalizedQuery
        || [theme.label ?? '', theme.id ?? '', extension.displayName]
          .some((value) => value.toLowerCase().includes(normalizedQuery)),
    );
  $: filteredIconThemes = extensions.flatMap((extension) => extension.iconThemes
    .filter((theme) => theme.resourceId)
    .map((theme) => ({ extension, theme })))
    .filter(({ extension, theme }) => !normalizedQuery || [theme.label ?? '', theme.id, extension.displayName]
      .some((value) => value.toLowerCase().includes(normalizedQuery)));
  $: availableServers = languageServers.filter((server) => !server.installed);
  $: installedServers = languageServers.filter((server) => server.installed);
  $: filteredAvailableServers = availableServers.filter(
    (server) =>
      !normalizedQuery
      || [server.name, server.id, server.command, ...server.languageIds]
        .some((value) => value.toLowerCase().includes(normalizedQuery)),
  );
  $: filteredInstalledServers = installedServers.filter(
    (server) =>
      !normalizedQuery
      || [server.name, server.id, server.command, ...server.languageIds]
        .some((value) => value.toLowerCase().includes(normalizedQuery)),
  );
  $: filteredKeybindings = commands.filter((command) => {
    const q = keybindingQuery.trim().toLowerCase();
    if (!q) return true;
    return [command.id, command.label, command.category, command.keybinding ?? '']
      .join(' ')
      .toLowerCase()
      .includes(q);
  });
  $: syntaxThemeOptions = [
    { value: 'one-dark-syntax', label: 'One Dark', resourceId: null as string | null },
    ...extensions.flatMap((extension) =>
      extension.themes
        .filter((theme) => theme.resourceId)
        .map((theme) => ({
          value: theme.resourceId!,
          label: theme.label ?? theme.id ?? extension.displayName,
          resourceId: theme.resourceId ?? null,
        })),
    ),
  ];
  let activeSyntax = localStorage.getItem('atom.activeThemeResource') ?? 'one-dark-syntax';
  let activeIcon = localStorage.getItem('atom.activeIconThemeResource') ?? '';
  let hostTrusted = loadWorkspaceTrustPreference();
  let hostBusy = false;
  $: hostStatus = $extensionHostStatus as ExtensionHostStatus;

  async function refreshHostStatus(): Promise<void> {
    try {
      await refreshExtensionHostStatus();
      hostTrusted = loadWorkspaceTrustPreference();
    } catch (error) {
      installMessage = errorText(error);
    }
  }

  async function onTrustChange(trusted: boolean): Promise<void> {
    hostBusy = true;
    try {
      await setWorkspaceTrust(trusted);
      hostTrusted = trusted;
      installMessage = trusted
        ? 'Workspace trusted. Start the extension host to load Node packages.'
        : 'Workspace restricted. Extension host stopped.';
      if (trusted) {
        const root = get(projectTree)[0]?.path;
        await maybeAutostartExtensionHost(root);
      }
      await refreshHostStatus();
    } catch (error) {
      installMessage = errorText(error);
    } finally {
      hostBusy = false;
    }
  }

  async function onStartHost(): Promise<void> {
    hostBusy = true;
    try {
      const root = get(projectTree)[0]?.path;
      await startExtensionHost(root);
      installMessage = 'Extension host started.';
      await refreshHostStatus();
    } catch (error) {
      installMessage = errorText(error);
    } finally {
      hostBusy = false;
    }
  }

  async function onStopHost(): Promise<void> {
    hostBusy = true;
    try {
      await stopExtensionHost();
      installMessage = 'Extension host stopped.';
      await refreshHostStatus();
    } catch (error) {
      installMessage = errorText(error);
    } finally {
      hostBusy = false;
    }
  }

  async function onActivateExtension(extensionId: string): Promise<void> {
    hostBusy = true;
    try {
      const { atomNative } = await import('../lib/tauri');
      await atomNative.extensionHostActivate(extensionId);
      installMessage = `Activated ${extensionId}.`;
      await refreshHostStatus();
    } catch (error) {
      installMessage = errorText(error);
    } finally {
      hostBusy = false;
    }
  }

  const navItems: { id: NavId; label: string; icon: string }[] = [
    { id: 'core', label: 'Core', icon: '⚙' },
    { id: 'editor', label: 'Editor', icon: '⟨/⟩' },
    { id: 'keybindings', label: 'Keybindings', icon: '⌨' },
    { id: 'packages', label: 'Packages', icon: '▣' },
    { id: 'themes', label: 'Themes', icon: '◐' },
    { id: 'updates', label: 'Updates', icon: '↓' },
    { id: 'install', label: 'Install', icon: '+' },
    { id: 'servers', label: 'Language Servers', icon: '◈' },
    { id: 'extensions-host', label: 'Extension Host', icon: '⬡' },
  ];

  const statusLabel = (status: string): string =>
    status === 'supported' ? 'Supported' : status === 'partial' ? 'Partial' : 'Unsupported';

  function capabilitySummary(extension: ExtensionManifestDto): { supported: number; partial: number; unsupported: number } {
    let supported = 0;
    let partial = 0;
    let unsupported = 0;
    for (const capability of extension.capabilities) {
      if (capability.status === 'supported') supported += 1;
      else if (capability.status === 'partial') partial += 1;
      else unsupported += 1;
    }
    return { supported, partial, unsupported };
  }

  function orderedCapabilities(extension: ExtensionManifestDto) {
    const rank = (status: string): number =>
      status === 'supported' ? 0 : status === 'partial' ? 1 : 2;
    return [...extension.capabilities].sort((left, right) =>
      rank(left.status) - rank(right.status) || left.capability.localeCompare(right.capability));
  }

  const errorText = (error: unknown): string =>
    typeof error === 'object' && error !== null && 'message' in error
      ? String((error as { message: unknown }).message)
      : String(error);

  function scheduleMarketplaceSearch(panel: NavId, value: string, kind: 'packages' | 'themes'): void {
    if (panel !== 'install') return;
    const key = `${kind}:${value}`;
    if (key === marketplaceSearchKey) return;
    marketplaceSearchKey = key;
    if (marketplaceTimer) clearTimeout(marketplaceTimer);
    marketplaceTimer = setTimeout(() => void searchMarketplace(value, kind === 'themes'), value ? 300 : 0);
  }

  async function searchMarketplace(value: string, themes: boolean): Promise<void> {
    marketplaceLoading = true;
    marketplaceError = '';
    try {
      const result = await onsearchmarketplace(value, themes);
      marketplaceExtensions = result.extensions.filter(item => !item.deprecated);
    } catch (error) {
      marketplaceExtensions = [];
      marketplaceError = errorText(error);
    } finally {
      marketplaceLoading = false;
    }
  }

  async function installFromMarketplace(extension: MarketplaceExtension): Promise<void> {
    const action = `marketplace:${extension.id}`;
    if (packageActionId) return;
    packageActionId = action;
    installMessage = `Downloading and installing ${extension.displayName}…`;
    try {
      const id = await oninstallmarketplace(extension);
      installMessage = `Installed ${id}.`;
    } catch (error) {
      installMessage = errorText(error);
    } finally {
      packageActionId = '';
    }
  }

  function authorFromId(id: string, publisher?: string): string {
    if (publisher) return publisher;
    const slash = id.indexOf('.');
    return slash > 0 ? id.slice(0, slash) : 'unknown';
  }
  const marketplaceInstalled = (id: string): boolean => extensions.some(item => item.id.toLowerCase() === id.toLowerCase());

  function selectNav(id: NavId): void {
    activeNav = id;
    query = '';
    installMessage = '';
    updateMessage = '';
  }

  function fieldValue(field: SettingField): string | number | boolean {
    const bag = field.namespace === 'core' ? config.core : config.editor;
    return (bag as unknown as Record<string, string | number | boolean>)[field.key];
  }

  function setField(field: SettingField, raw: string | boolean): void {
    if (field.namespace === 'core') {
      if (field.type === 'boolean') atomConfig.setCore(field.key as keyof typeof config.core, Boolean(raw) as never);
      else if (field.type === 'integer') atomConfig.setCore(field.key as keyof typeof config.core, Number.parseInt(String(raw), 10) as never);
      else if (field.type === 'number') atomConfig.setCore(field.key as keyof typeof config.core, Number(raw) as never);
      else atomConfig.setCore(field.key as keyof typeof config.core, String(raw) as never);
    } else {
      if (field.type === 'boolean') atomConfig.setEditor(field.key as keyof typeof config.editor, Boolean(raw) as never);
      else if (field.type === 'integer') atomConfig.setEditor(field.key as keyof typeof config.editor, Number.parseInt(String(raw), 10) as never);
      else if (field.type === 'number') atomConfig.setEditor(field.key as keyof typeof config.editor, Number(raw) as never);
      else atomConfig.setEditor(field.key as keyof typeof config.editor, String(raw) as never);
    }
  }

  async function onInstallServer(server: LanguageServer): Promise<void> {
    if (installingIds.has(server.id)) return;
    installingIds = new Set(installingIds).add(server.id);
    installMessage = `Installing ${server.name}… Atom is running the installer for you.`;
    try {
      const result = await oninstallserver(server.id);
      installMessage = result.message;
    } catch (error) {
      installMessage = errorText(error);
    } finally {
      const next = new Set(installingIds);
      next.delete(server.id);
      installingIds = next;
    }
  }

  async function installPackage(): Promise<void> {
    if (packageActionId) return;
    packageActionId = 'install';
    installMessage = '';
    try {
      const extensionId = await oninstallpackage();
      installMessage = extensionId ? `Installed ${extensionId}.` : 'Installation cancelled.';
      if (extensionId) activeNav = 'packages';
    } catch (error) {
      installMessage = errorText(error);
    } finally {
      packageActionId = '';
    }
  }

  async function uninstallPackage(extension: ExtensionManifestDto): Promise<void> {
    if (packageActionId || extension.source === 'builtin') return;
    if (!confirm(`Uninstall ${extension.displayName}?`)) return;
    packageActionId = extension.id;
    try {
      const removed = await onuninstallpackage(extension.id);
      installMessage = removed ? `Uninstalled ${extension.displayName}.` : `${extension.displayName} was not removed.`;
    } catch (error) {
      installMessage = errorText(error);
    } finally {
      packageActionId = '';
    }
  }

  async function applyTheme(resourceId: string | null): Promise<void> {
    if (!resourceId || resourceId === 'one-dark-syntax') {
      const { resetToOneDarkTheme } = await import('../lib/extensions/themes');
      resetToOneDarkTheme();
      activeSyntax = 'one-dark-syntax';
      atomConfig.setCore('themes', ['one-dark-ui', 'one-dark-syntax']);
      installMessage = 'Applied One Dark (default).';
      return;
    }
    try {
      await onapplytheme(resourceId);
      activeSyntax = resourceId;
      atomConfig.setCore('themes', ['one-dark-ui', resourceId]);
      installMessage = 'Theme applied.';
    } catch (error) {
      installMessage = errorText(error);
    }
  }

  async function applyIconTheme(resourceId: string | null): Promise<void> {
    try {
      const { resetIconTheme } = await import('../lib/extensions/icons');
      if (!resourceId) {
        resetIconTheme();
        activeIcon = '';
        installMessage = 'Restored default Atom file icons.';
      } else {
        await onapplyicontheme(resourceId);
        activeIcon = resourceId;
        installMessage = 'File icon theme applied.';
      }
    } catch (error) {
      installMessage = errorText(error);
    }
  }

  async function checkUpdates(): Promise<void> {
    checkingUpdates = true;
    updateMessage = '';
    try {
      onrefresh();
      await new Promise((resolve) => setTimeout(resolve, 600));
      updateMessage = 'Packages and language servers refreshed. No Atom core update channel is configured in this build.';
    } finally {
      checkingUpdates = false;
    }
  }

  function copyKeybinding(commandId: string, keybinding: string | undefined): void {
    const selector = 'body';
    const content = `${JSON.stringify(selector)}: {\n  ${JSON.stringify(keybinding ?? '')}: ${JSON.stringify(commandId)}\n}`;
    void navigator.clipboard.writeText(content);
    installMessage = `Copied keymap for ${commandId}`;
  }
</script>

<div class="settings-view" style="inset:24px 0 24px" aria-label="Settings" role="dialog" aria-modal="true">
  <nav class="config-menu" aria-label="Settings menu">
    <ul class="nav">
      {#each navItems as item (item.id)}
        <li class:active={activeNav === item.id}>
          <button type="button" onclick={() => selectNav(item.id)}>
            <span class="nav-icon">{item.icon}</span>
            {item.label}
            {#if item.id === 'packages' && extensions.length > 0}<span class="badge">{extensions.length}</span>{/if}
            {#if item.id === 'servers' && languageServers.length > 0}<span class="badge">{languageServers.length}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
    <div class="button-area">
      <button type="button" class="btn btn-block" onclick={() => void checkUpdates()} disabled={loading || checkingUpdates}>
        {checkingUpdates || loading ? 'Checking…' : 'Check for Updates'}
      </button>
      <button type="button" class="btn btn-block close-btn" onclick={onclose}>Close</button>
    </div>
  </nav>

  <div class="panels">
    <div class="panels-item">
      <!-- CORE -->
      {#if activeNav === 'core'}
        <section class="section">
          <div class="section-container">
            <h1 class="section-heading"><span class="heading-icon">⚙</span> Core Settings</h1>
            <p class="section-help">
              <span class="help-icon">?</span>
              These are Atom’s core settings which affect behavior unrelated to text editing. Individual packages may have their own additional settings found within their package card in the
              <button type="button" class="link" onclick={() => selectNav('packages')}>Packages list</button>.
            </p>
            <div class="settings-panel">
              {#each coreSettingFields as field (field.key)}
                {@const value = fieldValue(field)}
                <div class="control-group">
                  {#if field.type === 'boolean'}
                    <label class="checkbox">
                      <input type="checkbox" checked={Boolean(value)} onchange={(e) => setField(field, (e.currentTarget as HTMLInputElement).checked)} />
                      <div>
                        <div class="setting-title">{field.title}</div>
                        <div class="setting-description">{field.description}</div>
                      </div>
                    </label>
                  {:else if field.type === 'enum'}
                    <div class="control-label">
                      <div class="setting-title">{field.title}</div>
                      <div class="setting-description">{field.description}</div>
                    </div>
                    <select class="form-control" value={String(value)} onchange={(e) => setField(field, (e.currentTarget as HTMLSelectElement).value)}>
                      {#each field.options as option}<option value={option.value}>{option.label}</option>{/each}
                    </select>
                  {:else}
                    <div class="control-label">
                      <div class="setting-title">{field.title}</div>
                      <div class="setting-description">{field.description}</div>
                    </div>
                    <input
                      class="form-control"
                      type={field.type === 'integer' || field.type === 'number' ? 'number' : 'text'}
                      min={field.type === 'integer' || field.type === 'number' ? field.min : undefined}
                      max={field.type === 'integer' || field.type === 'number' ? field.max : undefined}
                      step={field.type === 'number' ? field.step ?? 'any' : field.type === 'integer' ? 1 : undefined}
                      value={String(value)}
                      onchange={(e) => setField(field, (e.currentTarget as HTMLInputElement).value)}
                    />
                  {/if}
                </div>
              {/each}
              <div class="control-group actions-row">
                <button type="button" class="btn" onclick={() => atomConfig.reset()}>Restore Defaults</button>
              </div>
            </div>
          </div>
        </section>

      <!-- EDITOR -->
      {:else if activeNav === 'editor'}
        <section class="section">
          <div class="section-container">
            <h1 class="section-heading"><span class="heading-icon">⟨/⟩</span> Editor Settings</h1>
            <p class="section-help">
              <span class="help-icon">?</span>
              These settings are related to text editing. Some can be overridden on a per-language basis. Check language settings by clicking its package card in the
              <button type="button" class="link" onclick={() => selectNav('packages')}>Packages list</button>.
            </p>
            <div class="settings-panel">
              {#each editorSettingFields as field (field.key)}
                {@const value = fieldValue(field)}
                <div class="control-group">
                  {#if field.type === 'boolean'}
                    <label class="checkbox">
                      <input type="checkbox" checked={Boolean(value)} onchange={(e) => setField(field, (e.currentTarget as HTMLInputElement).checked)} />
                      <div>
                        <div class="setting-title">{field.title}</div>
                        <div class="setting-description">{field.description}</div>
                      </div>
                    </label>
                  {:else if field.type === 'enum'}
                    <div class="control-label">
                      <div class="setting-title">{field.title}</div>
                      <div class="setting-description">{field.description}</div>
                    </div>
                    <select class="form-control" value={String(value)} onchange={(e) => setField(field, (e.currentTarget as HTMLSelectElement).value)}>
                      {#each field.options as option}<option value={option.value}>{option.label}</option>{/each}
                    </select>
                  {:else}
                    <div class="control-label">
                      <div class="setting-title">{field.title}</div>
                      <div class="setting-description">{field.description}</div>
                    </div>
                    <input
                      class="form-control"
                      type={field.type === 'integer' || field.type === 'number' ? 'number' : 'text'}
                      min={field.type === 'integer' || field.type === 'number' ? field.min : undefined}
                      max={field.type === 'integer' || field.type === 'number' ? field.max : undefined}
                      step={field.type === 'number' ? field.step ?? 'any' : field.type === 'integer' ? 1 : undefined}
                      value={String(value)}
                      onchange={(e) => setField(field, (e.currentTarget as HTMLInputElement).value)}
                    />
                  {/if}
                </div>
              {/each}
            </div>
          </div>
        </section>

      <!-- KEYBINDINGS -->
      {:else if activeNav === 'keybindings'}
        <section class="section keybinding-panel">
          <div class="section-container">
            <h1 class="section-heading"><span class="heading-icon">⌨</span> Keybindings</h1>
            <p class="section-help">
              <span class="help-icon">?</span>
              You can override these keybindings by copying
              <span class="copy-hint">📋</span>
              and pasting them into your keymap file.
            </p>
            <div class="search-container">
              <input class="search-input" bind:value={keybindingQuery} type="search" placeholder="Search keybindings" aria-label="Search keybindings" />
            </div>
            <div class="table-wrap">
              <table class="table">
                <thead>
                  <tr>
                    <th class="keystroke">Keystroke</th>
                    <th class="command">Command</th>
                    <th class="source">Source</th>
                    <th class="selector">Selector</th>
                  </tr>
                </thead>
                <tbody>
                  {#each filteredKeybindings as command (command.id)}
                    <tr>
                      <td class="keystroke">
                        <button type="button" class="copy-icon" title="Copy" onclick={() => copyKeybinding(command.id, command.keybinding)}>📋</button>
                        <span>{command.keybinding ?? '—'}</span>
                      </td>
                      <td class="command">{command.id}</td>
                      <td class="source">Core</td>
                      <td class="selector">body · {command.category}</td>
                    </tr>
                  {:else}
                    <tr><td colspan="4" class="empty-row">No keybindings match “{keybindingQuery}”</td></tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </div>
        </section>

      <!-- PACKAGES -->
      {:else if activeNav === 'packages'}
        <section class="section packages">
          <div class="section-container">
            <h1 class="section-heading">
              <span class="heading-icon">▣</span>
              Installed Packages
              <span class="section-heading-count">{filteredExtensions.length}</span>
            </h1>
            <p class="section-help">
              <span class="help-icon">?</span>
              Packages from VSIX or Open VSX. Green badges are declarative features Atom already uses (themes, icons, languages, grammars). Red badges need the future extension host and never run as Node/web code. Built-in language packs are listed separately below.
            </p>
            <div class="search-container">
              <input class="search-input" bind:value={query} type="search" placeholder="Filter packages by name" aria-label="Filter packages" />
            </div>
            {#if installMessage}<div class="alert alert-info" role="status">{installMessage}</div>{/if}
            {#if userExtensions.length === 0}
              <div class="empty-state">
                <span class="empty-icon">▣</span>
                <h2>No community packages installed</h2>
                <p>Install themes, icon packs, or language tools from Install.</p>
                <button type="button" class="btn btn-info" onclick={() => selectNav('install')}><span class="btn-icon">↓</span> Install Packages</button>
              </div>
            {:else if filteredExtensions.length === 0}
              <div class="alert alert-info">No packages match “{query}”</div>
            {:else}
              <div class="package-container">
                {#each filteredExtensions as extension (extension.id)}
                  {@const summary = capabilitySummary(extension)}
                  {@const caps = orderedCapabilities(extension)}
                  <article class="package-card">
                    <div class="stats" title="Declarative features Atom can use from this package">
                      {#if summary.supported > 0}
                        <span class="stats-item"><span class="stats-icon ok">✓</span><span class="value">{summary.supported}</span></span>
                      {/if}
                      {#if summary.partial > 0}
                        <span class="stats-item"><span class="stats-icon partial">~</span><span class="value">{summary.partial}</span></span>
                      {/if}
                      {#if summary.unsupported > 0}
                        <span class="stats-item"><span class="stats-icon bad">✕</span><span class="value">{summary.unsupported}</span></span>
                      {/if}
                    </div>
                    <div class="body">
                      <h4 class="card-name">
                        <span class="package-name">{extension.displayName}</span>
                        <span class="package-version">{extension.version}</span>
                      </h4>
                      <p class="package-description">{extension.description || extension.id}</p>
                      {#if caps.length > 0}
                        <div class="capability-row">
                          {#each caps as capability}
                            <span
                              class="cap"
                              class:supported={capability.status === 'supported'}
                              class:partial={capability.status === 'partial'}
                              class:unsupported={capability.status === 'unsupported'}
                              title={capability.diagnostics.map((d) => d.message).join('\n') || statusLabel(capability.status)}
                            >
                              {capability.capability} · {statusLabel(capability.status)}
                            </span>
                          {/each}
                        </div>
                      {/if}
                    </div>
                    <div class="meta">
                      <div class="meta-user">
                        <span class="avatar" aria-hidden="true">{authorFromId(extension.id, extension.publisher).slice(0, 1).toUpperCase()}</span>
                        <span class="author">{authorFromId(extension.id, extension.publisher)}</span>
                      </div>
                      <div class="meta-controls">
                        <div class="btn-toolbar">
                          <div class="btn-group package-actions">
                            {#if extension.themes.some((theme) => theme.resourceId)}
                              <button
                                type="button"
                                class="btn btn-info"
                                disabled={packageActionId !== ''}
                                onclick={() => {
                                  const resourceId = extension.themes.find((theme) => theme.resourceId)?.resourceId;
                                  if (resourceId) void applyTheme(resourceId);
                                }}
                              >Apply Theme</button>
                            {/if}
                            {#if extension.iconThemes.some((theme) => theme.resourceId)}
                              <button
                                type="button"
                                class="btn btn-info"
                                disabled={packageActionId !== ''}
                                onclick={() => {
                                  const resourceId = extension.iconThemes.find((theme) => theme.resourceId)?.resourceId;
                                  if (resourceId) void applyIconTheme(resourceId);
                                }}
                              >Apply Icons</button>
                            {/if}
                            <button type="button" class="btn" disabled={packageActionId !== ''} onclick={() => void uninstallPackage(extension)}>
                              {packageActionId === extension.id ? 'Uninstalling…' : 'Uninstall'}
                            </button>
                            <span class="status-indicator" title="Installed and scanned"></span>
                          </div>
                        </div>
                      </div>
                    </div>
                  </article>
                {/each}
              </div>
            {/if}

            {#if builtinExtensions.length > 0}
              <h2 class="section-heading featured">
                <span class="heading-icon">▣</span>
                Built-in language packs
                <span class="section-heading-count">{filteredBuiltins.length}</span>
              </h2>
              <p class="section-help">
                These ship with Atom and only provide TextMate syntax grammars / default themes. They are not full VS Code extensions.
              </p>
              <button type="button" class="btn" onclick={() => (showBuiltins = !showBuiltins)}>
                {showBuiltins ? 'Hide language packs' : `Show ${filteredBuiltins.length} language packs`}
              </button>
              {#if showBuiltins}
                <div class="package-container" style="margin-top:12px">
                  {#each filteredBuiltins as extension (extension.id)}
                    <article class="package-card">
                      <div class="body">
                        <h4 class="card-name">
                          <span class="package-name">{extension.displayName}</span>
                          <span class="package-version">{extension.version}</span>
                        </h4>
                        <p class="package-description">
                          {extension.languages.length
                            ? `Languages: ${extension.languages.map((lang) => lang.id).join(', ')}`
                            : extension.themes.length
                              ? `Themes: ${extension.themes.length}`
                              : extension.description || 'Built-in language support'}
                        </p>
                      </div>
                      <div class="meta">
                        <div class="meta-user">
                          <span class="avatar">A</span>
                          <span class="author">atom</span>
                        </div>
                        <div class="meta-controls">
                          <div class="btn-toolbar">
                            <div class="btn-group package-actions">
                              <button type="button" class="btn" disabled title="Shipped with Atom">Built-in</button>
                              <span class="status-indicator" title="Active"></span>
                            </div>
                          </div>
                        </div>
                      </div>
                    </article>
                  {/each}
                </div>
              {/if}
            {/if}

            {#if diagnostics.length > 0}
              <aside class="diagnostics">
                <h2>Diagnostics</h2>
                {#each diagnostics as item}<p><strong>{item.code}</strong> — {item.message}</p>{/each}
              </aside>
            {/if}
          </div>
        </section>

      <!-- THEMES -->
      {:else if activeNav === 'themes'}
        <section class="section packages themes-panel">
          <div class="section-container">
            <div class="themes-heading"><h1 class="section-heading"><span class="heading-icon">◐</span> Choose a Theme</h1><button type="button" class="btn" onclick={() => void applyTheme(null)}>Restore Default</button></div>
            <p class="section-help">
              <span class="help-icon">?</span>
              Applying a VS Code color theme changes both Atom’s UI chrome and editor syntax colors.
            </p>
            {#if installMessage}<div class="alert alert-info" role="status">{installMessage}</div>{/if}
            <div class="themes-picker">
              <div class="themes-picker-item control-group">
                <div class="control-label">
                  <div class="setting-title">UI Theme</div>
                  <div class="setting-description">This styles the tabs, status bar, tree view, and dropdowns</div>
                </div>
                <div class="select-container">
                  <select class="form-control" value={activeSyntax} onchange={(e) => void applyTheme((e.currentTarget as HTMLSelectElement).value === 'one-dark-syntax' ? null : (e.currentTarget as HTMLSelectElement).value)}>
                    {#each syntaxThemeOptions as option}
                      <option value={option.value}>{option.label}</option>
                    {/each}
                  </select>
                </div>
              </div>
              <div class="themes-picker-item control-group">
                <div class="control-label">
                  <div class="setting-title">File Icon Theme</div>
                  <div class="setting-description">Changes file and folder icons in the project tree</div>
                </div>
                <div class="select-container">
                  <select class="form-control" value={activeIcon} onchange={(e) => void applyIconTheme((e.currentTarget as HTMLSelectElement).value || null)}>
                    <option value="">Default Atom icons</option>
                    {#each filteredIconThemes as item}
                      <option value={item.theme.resourceId}>{item.theme.label ?? item.theme.id} — {item.extension.displayName}</option>
                    {/each}
                  </select>
                </div>
              </div>
              <div class="themes-picker-item control-group">
                <div class="control-label">
                  <div class="setting-title">Syntax Theme</div>
                  <div class="setting-description">This styles the text inside the editor</div>
                </div>
                <div class="select-container">
                  <select
                    class="form-control"
                    value={activeSyntax}
                    onchange={(e) => void applyTheme((e.currentTarget as HTMLSelectElement).value === 'one-dark-syntax' ? null : (e.currentTarget as HTMLSelectElement).value)}
                  >
                    {#each syntaxThemeOptions as option}
                      <option value={option.value}>{option.label}</option>
                    {/each}
                  </select>
                </div>
              </div>
            </div>

            <h2 class="section-heading featured"><span class="heading-icon">◐</span> Installed Themes <span class="section-heading-count">{filteredThemes.length}</span></h2>
            <div class="search-container">
              <input class="search-input" bind:value={query} type="search" placeholder="Filter themes by name" aria-label="Filter themes" />
            </div>
            <div class="package-container">
              <article class="package-card">
                <div class="body">
                  <h4 class="card-name"><span class="package-name">One Dark</span><span class="package-version">core</span></h4>
                  <p class="package-description">Default Atom One Dark UI + syntax theme.</p>
                </div>
                <div class="meta">
                  <div class="meta-user"><span class="avatar">A</span><span class="author">atom</span></div>
                  <div class="meta-controls">
                    <div class="btn-toolbar">
                      <div class="btn-group">
                        <button type="button" class="btn btn-info" onclick={() => void applyTheme(null)}>Apply</button>
                      </div>
                    </div>
                  </div>
                </div>
              </article>
              {#each filteredThemes as item (`${item.extension.id}:${item.theme.path}`)}
                <article class="package-card">
                  <div class="body">
                    <h4 class="card-name"><span class="package-name">{item.theme.label ?? item.theme.id ?? 'Color Theme'}</span><span class="package-version">{item.extension.version}</span></h4>
                    <p class="package-description">{item.extension.displayName} · VS Code {item.theme.uiTheme} theme</p>
                  </div>
                  <div class="meta">
                    <div class="meta-user">
                      <span class="avatar">{authorFromId(item.extension.id, item.extension.publisher).slice(0, 1).toUpperCase()}</span>
                      <span class="author">{authorFromId(item.extension.id, item.extension.publisher)}</span>
                    </div>
                    <div class="meta-controls">
                      <div class="btn-toolbar">
                        <div class="btn-group">
                          <button type="button" class="btn btn-info" disabled={!item.theme.resourceId} onclick={() => item.theme.resourceId && void applyTheme(item.theme.resourceId)}>Apply</button>
                        </div>
                      </div>
                    </div>
                  </div>
                </article>
              {/each}
            </div>
            {#if filteredIconThemes.length > 0}
              <h2 class="section-heading featured"><span class="heading-icon">▣</span> File Icon Themes</h2>
              <div class="package-container">
                {#each filteredIconThemes as item (`icon:${item.extension.id}:${item.theme.path}`)}
                  <article class="package-card">
                    <div class="body"><h4 class="card-name"><span class="package-name">{item.theme.label ?? item.theme.id}</span><span class="package-version">{item.extension.version}</span></h4><p class="package-description">{item.extension.displayName} file icons</p></div>
                    <div class="meta"><div class="meta-user"><span class="avatar">I</span><span class="author">{item.extension.publisher}</span></div><div class="meta-controls"><button type="button" class="btn btn-info" onclick={() => item.theme.resourceId && void applyIconTheme(item.theme.resourceId)}>Apply Icons</button></div></div>
                  </article>
                {/each}
              </div>
            {/if}
          </div>
        </section>

      <!-- UPDATES -->
      {:else if activeNav === 'updates'}
        <section class="section">
          <div class="section-container">
            <div class="updates-heading-container">
              <h1 class="section-heading"><span class="heading-icon">↓</span> Available Updates</h1>
              <button type="button" class="btn btn-info" disabled={checkingUpdates || loading} onclick={() => void checkUpdates()}>
                {checkingUpdates || loading ? 'Checking…' : 'Check for Updates'}
              </button>
            </div>
            <p class="section-help">
              <span class="help-icon">?</span>
              Atom checks for package updates and refreshes your local package store. Core application updates use the Tauri updater when configured.
            </p>
            {#if updateMessage || installMessage}
              <div class="alert alert-info" role="status">{updateMessage || installMessage}</div>
            {/if}
            <div class="package-container">
              {#each extensions.filter((e) => e.source === 'user') as extension (extension.id)}
                <article class="package-card">
                  <div class="body">
                    <h4 class="card-name"><span class="package-name">{extension.displayName}</span><span class="package-version">{extension.version}</span></h4>
                    <p class="package-description">Installed · no newer version reported</p>
                  </div>
                  <div class="meta">
                    <div class="meta-user"><span class="avatar">{authorFromId(extension.id, extension.publisher).slice(0, 1).toUpperCase()}</span><span class="author">{authorFromId(extension.id, extension.publisher)}</span></div>
                    <div class="meta-controls">
                      <div class="btn-toolbar">
                        <div class="btn-group"><button type="button" class="btn" disabled>Up to date</button></div>
                      </div>
                    </div>
                  </div>
                </article>
              {:else}
                <div class="alert alert-info">All packages are up to date.</div>
              {/each}
            </div>
          </div>
        </section>

      <!-- INSTALL -->
      {:else if activeNav === 'install'}
        <section class="section packages">
          <div class="section-container">
            <h1 class="section-heading"><span class="heading-icon">+</span> Install Packages</h1>
            <p class="section-help">
              <span class="help-icon">?</span>
              Packages are installed into Atom’s package store. Select a local <code>.vsix</code> or install a language server from PATH.
            </p>
            <div class="local-install">
              <div>
                <strong>Install from a VS Code package</strong>
                <p>Select a local <code>.vsix</code> file. Atom installs it into its own package store.</p>
              </div>
              <button type="button" class="btn btn-info" disabled={packageActionId !== ''} onclick={() => void installPackage()}>
                <span class="btn-icon">↓</span>
                {packageActionId === 'install' ? 'Installing…' : 'Install from VSIX…'}
              </button>
            </div>
            <div class="search-container">
              <input class="search-input" bind:value={query} type="search" placeholder={searchKind === 'packages' ? 'Search packages' : 'Search themes'} aria-label="Search packages" />
              <div class="btn-group">
                <button type="button" class="btn" class:selected={searchKind === 'packages'} onclick={() => (searchKind = 'packages')}>Packages</button>
                <button type="button" class="btn" class:selected={searchKind === 'themes'} onclick={() => (searchKind = 'themes')}>Themes</button>
              </div>
            </div>
            {#if installMessage}<div class="alert alert-info" role="status">{installMessage}</div>{/if}

            <h2 class="section-heading featured"><span class="heading-icon">☁</span> Open VSX Registry</h2>
            {#if marketplaceLoading}
              <div class="alert alert-info">Searching the extension registry…</div>
            {:else if marketplaceError}
              <div class="alert alert-error">{marketplaceError}</div>
            {:else}
              <div class="package-container">
                {#each marketplaceExtensions as extension (`${extension.id}:${extension.version}`)}
                  <article class="package-card">
                    <div class="stats">
                      <span class="stats-item"><span class="stats-icon">↓</span><span class="value">{extension.downloadCount.toLocaleString()}</span></span>
                    </div>
                    <div class="body">
                      <h4 class="card-name">
                        <span class="package-name">{extension.displayName}</span>
                        <span class="package-version">{extension.version}</span>
                        {#if extension.verified}<span class="verified" title="Verified publisher">✓</span>{/if}
                      </h4>
                      <p class="package-description">{extension.description || extension.id}</p>
                    </div>
                    <div class="meta">
                      <div class="meta-user"><span class="avatar">{extension.namespace.slice(0, 1).toUpperCase()}</span><span class="author">{extension.namespace}</span></div>
                      <div class="meta-controls">
                        <button type="button" class="btn btn-info install-button" disabled={marketplaceInstalled(extension.id) || packageActionId !== ''} onclick={() => void installFromMarketplace(extension)}>
                          <span class="btn-icon">↓</span>
                          {marketplaceInstalled(extension.id) ? 'Installed' : packageActionId === `marketplace:${extension.id}` ? 'Installing…' : 'Install'}
                        </button>
                      </div>
                    </div>
                  </article>
                {:else}
                  <div class="alert alert-info">No registry packages match this search.</div>
                {/each}
              </div>
            {/if}

            {#if searchKind === 'themes'}
              <h2 class="section-heading featured"><span class="heading-icon">◐</span> Installed Themes</h2>
              <div class="package-container">
                {#each filteredThemes as item (`${item.extension.id}:${item.theme.path}`)}
                  <article class="package-card">
                    <div class="body">
                      <h4 class="card-name"><span class="package-name">{item.theme.label ?? item.theme.id ?? 'Color Theme'}</span></h4>
                      <p class="package-description">{item.extension.displayName} · VS Code {item.theme.uiTheme} theme</p>
                    </div>
                    <div class="meta">
                      <div class="meta-user"><span class="avatar">{authorFromId(item.extension.id, item.extension.publisher).slice(0, 1).toUpperCase()}</span><span class="author">{authorFromId(item.extension.id, item.extension.publisher)}</span></div>
                      <div class="meta-controls">
                        <div class="btn-toolbar">
                          <div class="btn-group">
                            <button type="button" class="btn btn-info install-button" disabled={!item.theme.resourceId} onclick={() => item.theme.resourceId && void applyTheme(item.theme.resourceId)}>
                              <span class="btn-icon">↓</span> Apply
                            </button>
                          </div>
                        </div>
                      </div>
                    </div>
                  </article>
                {:else}
                  <div class="alert alert-info">No themes match. Install a theme package from VSIX first.</div>
                {/each}
              </div>
            {:else}
              {#if loading}
                <div class="alert alert-info">Loading packages…</div>
              {:else if filteredAvailableServers.length === 0 && !normalizedQuery}
                <div class="alert alert-info">All detected language servers are installed. Use Install from VSIX for packages.</div>
              {/if}
              <div class="package-container">
                {#each filteredAvailableServers as server (server.id)}
                  <article class="package-card">
                    <div class="stats"><span class="stats-item"><span class="stats-icon">☁</span><span class="value">{server.languageIds.join(', ')}</span></span></div>
                    <div class="body">
                      <h4 class="card-name"><span class="package-name">{server.name}</span><span class="package-version">{server.id}</span></h4>
                      <p class="package-description">Provides language intelligence for {server.languageIds.join(', ')} via <code>{server.command}</code></p>
                    </div>
                    <div class="meta">
                      <div class="meta-user"><span class="avatar">{server.name.slice(0, 1).toUpperCase()}</span><span class="author">language-server</span></div>
                      <div class="meta-controls">
                        <div class="btn-toolbar">
                          <div class="btn-group">
                            <button type="button" class="btn btn-info install-button" class:is-installing={installingIds.has(server.id)} disabled={installingIds.has(server.id)} onclick={() => onInstallServer(server)}>
                              <span class="btn-icon">↓</span>
                              {installingIds.has(server.id) ? 'Installing…' : 'Install'}
                            </button>
                          </div>
                        </div>
                      </div>
                    </div>
                  </article>
                {/each}
              </div>
              {#if filteredInstalledServers.length > 0 && !normalizedQuery}
                <h2 class="section-heading featured"><span class="heading-icon">★</span> Already Installed</h2>
                <div class="package-container">
                  {#each filteredInstalledServers as server (server.id)}
                    <article class="package-card">
                      <div class="stats"><span class="stats-item"><span class="stats-icon ok">✓</span><span class="value">{server.version ?? 'installed'}</span></span></div>
                      <div class="body">
                        <h4 class="card-name"><span class="package-name">{server.name}</span><span class="package-version">{server.version ?? server.id}</span></h4>
                        <p class="package-description">{server.languageIds.join(', ')} · <code>{server.command}</code></p>
                      </div>
                      <div class="meta">
                        <div class="meta-user"><span class="avatar">{server.name.slice(0, 1).toUpperCase()}</span><span class="author">language-server</span></div>
                        <div class="meta-controls">
                          <div class="btn-toolbar">
                            <div class="btn-group package-actions">
                              <button type="button" class="btn" disabled>Settings</button>
                              <span class="status-indicator" title="Enabled"></span>
                            </div>
                          </div>
                        </div>
                      </div>
                    </article>
                  {/each}
                </div>
              {/if}
            {/if}
          </div>
        </section>

      <!-- EXTENSION HOST -->
      {:else if activeNav === 'extensions-host'}
        <section class="section">
          <div class="section-container">
            <h1 class="section-heading"><span class="heading-icon">⬡</span> Extension Host</h1>
            <p class="section-help">
              <span class="help-icon">?</span>
              Node extensions run in an isolated process (never in the webview). Workspace trust is required. Only a small
              <code>vscode</code> API subset is available: commands, window messages, workspace folders/configuration, Uri, EventEmitter, Disposable.
            </p>
            {#if installMessage}<div class="alert alert-info" role="status">{installMessage}</div>{/if}
            <div class="control-group">
              <div class="setting-title">Workspace trust</div>
              <div class="setting-description">
                When trusted, Atom may start the Node extension host and load package <code>main</code> entry points for the current folder.
              </div>
              <label class="checkbox-row">
                <input type="checkbox" checked={hostTrusted} onchange={(event) => void onTrustChange((event.currentTarget as HTMLInputElement).checked)} />
                Trust this workspace for extension execution
              </label>
            </div>
            <div class="control-group">
              <div class="setting-title">Host status</div>
              <p class="package-description">
                Running: <strong>{hostStatus.running ? 'yes' : 'no'}</strong>
                · Trusted: <strong>{hostStatus.trusted ? 'yes' : 'no'}</strong>
                {#if hostStatus.pid}· PID: <strong>{hostStatus.pid}</strong>{/if}
                {#if hostStatus.nodePath}<br />Node: <code>{hostStatus.nodePath}</code>{/if}
                {#if hostStatus.hostScript}<br />Script: <code>{hostStatus.hostScript}</code>{/if}
                {#if hostStatus.lastError}<br /><span class="error-text">{hostStatus.lastError}</span>{/if}
              </p>
              {#if hostStatus.activated.length}
                <p class="package-description">Activated: {hostStatus.activated.join(', ')}</p>
              {/if}
              <div class="btn-group" style="margin-top:10px">
                <button type="button" class="btn btn-info" disabled={hostBusy || !hostTrusted} onclick={() => void onStartHost()}>
                  {hostBusy ? 'Working…' : 'Start / Restart Host'}
                </button>
                <button type="button" class="btn" disabled={hostBusy || !hostStatus.running} onclick={() => void onStopHost()}>Stop Host</button>
                <button type="button" class="btn" disabled={hostBusy} onclick={() => void refreshHostStatus()}>Refresh</button>
              </div>
            </div>
            <div class="control-group">
              <div class="setting-title">Executable packages</div>
              <p class="setting-description">Installed packages that declare a Node <code>main</code> entry.</p>
              <div class="package-container">
                {#each extensions.filter((extension) => extension.main && extension.extensionPath) as extension (extension.id)}
                  <article class="package-card">
                    <div class="body">
                      <h4 class="card-name">
                        <span class="package-name">{extension.displayName}</span>
                        <span class="package-version">{extension.version}</span>
                      </h4>
                      <p class="package-description"><code>{extension.main}</code> · {extension.extensionPath}</p>
                    </div>
                    <div class="meta">
                      <div class="meta-controls">
                        <button
                          type="button"
                          class="btn btn-info"
                          disabled={hostBusy || !hostStatus.running}
                          onclick={() => void onActivateExtension(extension.id)}
                        >Activate</button>
                      </div>
                    </div>
                  </article>
                {:else}
                  <div class="alert alert-info">No installed packages declare a Node main entry. Install a VSIX with <code>main</code> or use the fixture under tests/fixtures/extensions.</div>
                {/each}
              </div>
            </div>
          </div>
        </section>

      <!-- LANGUAGE SERVERS -->
      {:else if activeNav === 'servers'}
        <section class="section packages">
          <div class="section-container">
            <h1 class="section-heading"><span class="heading-icon">◈</span> Language Servers <span class="section-heading-count">{languageServers.length}</span></h1>
            <div class="search-container">
              <input class="search-input" bind:value={query} type="search" placeholder="Filter language servers" aria-label="Filter language servers" />
            </div>
            {#if installMessage}<div class="alert alert-info" role="status">{installMessage}</div>{/if}
            <div class="package-container">
              {#each languageServers.filter((s) => !normalizedQuery || [s.name, s.id, ...s.languageIds].some((v) => v.toLowerCase().includes(normalizedQuery))) as server (server.id)}
                <article class="package-card" class:disabled={!server.installed}>
                  <div class="stats">
                    <span class="stats-item">
                      <span class="stats-icon" class:ok={server.installed}>{server.installed ? '✓' : '↓'}</span>
                      <span class="value">{server.installed ? (server.version ?? 'ready') : 'missing'}</span>
                    </span>
                  </div>
                  <div class="body">
                    <h4 class="card-name"><span class="package-name">{server.name}</span><span class="package-version">{server.id}</span></h4>
                    <p class="package-description">
                      {server.languageIds.join(', ')} · <code>{server.command}</code>
                      {#if !server.installed && server.installHint} — {server.installHint}{/if}
                    </p>
                  </div>
                  <div class="meta">
                    <div class="meta-user"><span class="avatar">{server.name.slice(0, 1).toUpperCase()}</span><span class="author">language-server</span></div>
                    <div class="meta-controls">
                      <div class="btn-toolbar">
                        {#if server.installed}
                          <div class="btn-group package-actions">
                            <button type="button" class="btn" disabled>Settings</button>
                            <span class="status-indicator" title="Installed"></span>
                          </div>
                        {:else}
                          <div class="btn-group">
                            <button type="button" class="btn btn-info install-button" class:is-installing={installingIds.has(server.id)} disabled={installingIds.has(server.id)} onclick={() => onInstallServer(server)}>
                              <span class="btn-icon">↓</span>
                              {installingIds.has(server.id) ? 'Installing…' : 'Install'}
                            </button>
                          </div>
                        {/if}
                      </div>
                    </div>
                  </div>
                </article>
              {/each}
            </div>
          </div>
        </section>
      {/if}
    </div>
  </div>
</div>

<style>
  .settings-view {
    position: fixed;
    z-index: 15;
    display: flex;
    background: #282c34;
    color: #abb2bf;
    font: 12px/1.5 system-ui, -apple-system, 'Segoe UI', sans-serif;
  }
  .config-menu {
    flex: 1.6 0 0;
    display: flex;
    flex-direction: column;
    min-width: 180px;
    max-width: 240px;
    padding-top: 10px;
    border-right: 1px solid #181a1f;
    background: #21252b;
    user-select: none;
  }
  .nav { flex: 1; margin: 0; padding: 0; list-style: none; overflow: auto; }
  .nav li button {
    width: 100%; display: flex; align-items: center; gap: 10px;
    padding: 11px 14px; border: 0; border-radius: 0; background: transparent;
    color: #abb2bf; font: inherit; font-weight: 600; text-align: left; opacity: 0.88; cursor: default;
  }
  .nav li button:hover { opacity: 1; color: #d7dae0; background: #2c313a; }
  .nav li.active button { opacity: 1; color: #fff; background: #3f74c5; }
  .nav-icon { width: 18px; text-align: center; color: #7f848e; font-size: 12px; }
  .nav li.active .nav-icon { color: #fff; }
  .badge {
    margin-left: auto; min-width: 18px; padding: 0 6px; border-radius: 9px;
    background: rgba(0, 0, 0, 0.25); color: inherit; font-size: 10px; font-weight: 600; line-height: 18px; text-align: center;
  }
  .button-area { margin: 12px; display: flex; flex-direction: column; gap: 6px; }
  .btn-block { width: 100%; }
  .close-btn { margin-top: 2px; }

  .panels { flex: 8.4 1 0; min-width: 0; display: flex; flex-direction: column; background: #282c34; }
  .panels-item { flex: 1; min-width: 372px; overflow: auto; }
  .section { display: flex; justify-content: center; padding: 28px 32px 48px; box-sizing: border-box; }
  .section-container { width: 100%; max-width: 800px; margin: 0 auto; }
  .section-heading {
    margin: 0 0 16px; color: #d7dae0; font-size: 1.75em; font-weight: 700; line-height: 1.15;
    display: flex; align-items: center; gap: 10px;
  }
  .section-heading.featured { margin-top: 32px; font-size: 1.35em; }
  .section-heading-count { margin-left: 0.25em; color: #7f848e; font-weight: 500; font-size: 0.65em; }
  .heading-icon { color: #7f848e; font-size: 0.85em; font-weight: 500; }
  .section-help { margin: 0 0 18px; color: #7f848e; font-size: 12px; line-height: 1.5; }
  .section-help code { padding: 0 4px; border-radius: 2px; background: #1b1d23; color: #56b6c2; }
  .help-icon { display: inline-block; width: 1.1em; margin-right: 4px; color: #61afef; font-weight: 700; }
  .link {
    display: inline; padding: 0; border: 0; background: none; color: #61afef; font: inherit;
    text-decoration: underline; cursor: pointer;
  }
  .link:hover { color: #7ab8f5; }
  .copy-hint { margin: 0 3px; }

  .settings-panel .control-group { margin-top: 1.5em; }
  .settings-panel .control-group:first-child { margin-top: 0; }
  .control-label { display: block; cursor: default; user-select: none; }
  .setting-title { font-size: 1.15em; color: #d7dae0; user-select: none; }
  .setting-description { margin-top: 4px; color: #7f848e; user-select: none; }
  .checkbox {
    display: grid; grid-template-columns: 20px 1fr; gap: 12px; align-items: start; cursor: pointer; user-select: none;
  }
  .checkbox input { margin-top: 3px; accent-color: #3f74c5; }
  .form-control {
    display: block; width: 100%; max-width: 420px; height: 34px; margin-top: 8px; padding: 0 10px;
    border: 1px solid #181a1f; border-radius: 3px; outline: 0; background: #1b1d23; color: #abb2bf; font: inherit;
  }
  .form-control:focus { border-color: #528bff; box-shadow: 0 0 0 1px #528bff; }
  .select-container { display: flex; align-items: stretch; gap: 6px; margin-top: 8px; }
  .select-container .form-control { margin-top: 0; max-width: none; flex: 1; }
  .actions-row { display: flex; gap: 8px; }
  .themes-heading{display:flex;align-items:center;justify-content:space-between;gap:12px}.themes-picker { display: flex; flex-wrap: wrap; gap: 20px; margin: 8px 0 24px; }
  .themes-picker-item { flex: 1; min-width: 280px; }
  .updates-heading-container { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 12px; }
  .updates-heading-container .section-heading { margin-bottom: 0; }

  .search-container { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 18px; }
  .search-input {
    flex: 1; min-width: 160px; height: 34px; padding: 0 11px; border: 1px solid #181a1f; border-radius: 3px;
    outline: 0; background: #1b1d23; color: #abb2bf; font: inherit;
  }
  .search-input:focus { border-color: #528bff; box-shadow: 0 0 0 1px #528bff; }
  .local-install {
    display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px;
    margin-bottom: 18px; padding: 12px 14px; border: 1px solid #181a1f; border-radius: 4px; background: #21252b;
  }
  .local-install p { margin: 4px 0 0; color: #7f848e; font-size: 11px; }
  .local-install code { color: #56b6c2; }

  .btn-group { display: inline-flex; }
  .btn-group > .btn { margin-left: -1px; border-radius: 0; }
  .btn-group > .btn:first-child { margin-left: 0; border-radius: 3px 0 0 3px; }
  .btn-group > .btn:last-child { border-radius: 0 3px 3px 0; }
  .btn {
    height: 28px; padding: 0 10px; border: 1px solid #181a1f; border-radius: 3px;
    background: #353b45; background-image: linear-gradient(#3a404b, #353b45);
    color: #abb2bf; font: 12px/26px system-ui, sans-serif; white-space: nowrap; cursor: default;
  }
  .btn:hover:not(:disabled) { color: #d7dae0; background: #3e4451; background-image: linear-gradient(#434a58, #3e4451); }
  .btn:disabled { opacity: 0.55; cursor: not-allowed; }
  .btn.selected { color: #fff; background: #3f74c5; background-image: none; border-color: #3f74c5; z-index: 1; }
  .btn.btn-info, .btn.install-button {
    color: #fff; border-color: #3f74c5; background: #3f74c5; background-image: linear-gradient(#4a80cc, #3f74c5);
  }
  .btn.btn-info:hover:not(:disabled), .btn.install-button:hover:not(:disabled) {
    color: #fff; background: #4a80cc; background-image: linear-gradient(#5590d8, #4a80cc);
  }
  .btn.install-button.is-installing {
    opacity: 1;
    background-image: linear-gradient(to right, transparent 50%, rgba(0, 0, 0, 0.15) 50%);
    background-size: 10px 100%;
    animation: installing 0.5s linear infinite;
  }
  .btn-icon { margin-right: 4px; font-size: 11px; }
  @keyframes installing { 100% { background-position: -10px 0; } }

  .alert { margin: 0 0 14px; padding: 10px 12px; border: 1px solid; border-radius: 3px; font-size: 12px; }
  .alert-info { color: #9ec5e8; border-color: #2a4058; background: #243040; }

  .table-wrap { overflow: auto; border: 1px solid #181a1f; border-radius: 3px; }
  .table { width: 100%; border-collapse: collapse; font-size: 12px; }
  .table th, .table td {
    padding: 8px 10px; border-bottom: 1px solid #181a1f; text-align: left; white-space: nowrap;
  }
  .table th { color: #d7dae0; background: #21252b; font-weight: 600; }
  .table td.command { color: #61afef; }
  .table td.source { color: #7f848e; }
  .table td.selector { color: #98c379; max-width: 220px; overflow: hidden; text-overflow: ellipsis; }
  .table .keystroke { min-width: 140px; }
  .copy-icon {
    margin-right: 6px; padding: 0 4px; border: 0; border-radius: 2px; background: transparent; color: #7f848e; cursor: pointer;
  }
  .copy-icon:hover { color: #61afef; background: #2c313a; }
  .empty-row { color: #7f848e; text-align: center !important; }

  .package-container { display: flex; flex-direction: column; gap: 10px; }
  .package-card {
    position: relative; padding: 14px 16px; border: 1px solid #181a1f; border-radius: 6px;
    background: #21252b; overflow: hidden; cursor: default; user-select: none;
  }
  .package-card:hover { background: #1e2229; }
  .package-card.disabled .body, .package-card.disabled .avatar, .package-card.disabled .author, .package-card.disabled .stats { opacity: 0.55; }
  .package-card .stats { float: right; margin-left: 12px; }
  .stats-item { display: inline-flex; align-items: center; gap: 4px; margin-left: 10px; height: 24px; color: #d7dae0; font-size: 11px; }
  .stats-icon { color: #7f848e; font-weight: 700; }
  .stats-icon.ok { color: #98c379; }
  .stats-icon.partial { color: #e5c07b; }
  .stats-icon.bad { color: #e06c75; }
  .package-card .body { min-height: 52px; padding-right: 8px; }
  .card-name { margin: 0 0 0.2em; font-size: 1.15em; font-weight: 300; line-height: 1.4; }
  .package-name { margin-right: 0.45em; font-weight: 700; color: #d7dae0; }
  .package-version { font-size: 0.8em; color: #7f848e; font-weight: 400; }
  .package-description {
    margin: 0; color: #abb2bf; line-height: 1.45; overflow: hidden;
    display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical;
  }
  .package-description code { padding: 0 4px; border-radius: 2px; background: #1b1d23; color: #56b6c2; font: 11px/1.4 Menlo, Consolas, monospace; }
  .capability-row { display: flex; flex-wrap: wrap; gap: 5px; margin-top: 8px; }
  .cap { padding: 2px 6px; border-radius: 3px; background: #2a2f38; color: #abb2bf; font-size: 10px; }
  .cap.supported { background: #274b34; color: #98c379; }
  .cap.partial { background: #554526; color: #e5c07b; }
  .cap.unsupported { background: #4b2c32; color: #e06c75; }
  .package-actions .btn { margin-left: 0; }
  .package-actions .btn + .btn { margin-left: -1px; }
  .checkbox-row { display: flex; align-items: center; gap: 8px; margin-top: 8px; color: var(--atom-text-color); font-size: 12px; }
  .error-text { color: #e06c75; }
  .meta { display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: flex-end; width: 100%; margin-top: 4px; clear: both; }
  .meta-user { flex: 1 0 auto; display: flex; align-items: center; margin-top: 10px; margin-right: 10px; }
  .avatar {
    width: 24px; height: 24px; display: inline-flex; align-items: center; justify-content: center;
    border-radius: 3px; background: rgba(0, 0, 0, 0.25); color: #7f848e; font-size: 11px; font-weight: 700;
  }
  .author { margin-left: 10px; color: #7f848e; }
  .meta-controls { margin-top: 6px; }
  .btn-toolbar { display: flex; flex-wrap: wrap; justify-content: flex-end; }
  .meta-controls .btn-group { margin: 4px 0 0 6px; }
  .status-indicator {
    display: inline-block; width: 5px; min-width: 4px; height: 28px; margin-left: -1px; border: 0;
    border-radius: 0 3px 3px 0; background: #98c379; vertical-align: top; pointer-events: none;
  }
  .empty-state {
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    min-height: 220px; color: #7f848e; text-align: center;
  }
  .empty-state h2 { margin: 12px 0 6px; color: #d7dae0; font-size: 16px; font-weight: 500; }
  .empty-state p { margin: 0 0 16px; }
  .empty-icon { color: #61afef; font-size: 28px; }
  .diagnostics { margin-top: 22px; padding: 12px; border: 1px solid #5a4530; border-radius: 3px; background: #332d25; }
  .diagnostics h2 { margin: 0 0 8px; font-size: 13px; color: #e5c07b; }
  .diagnostics p { margin: 0; padding: 3px 0; color: #d7ba7d; font-size: 11px; }

  @media (max-width: 720px) {
    .config-menu { flex: 0 0 150px; min-width: 130px; }
    .section { padding: 18px 16px 28px; }
  }
  /* Settings uses the same workbench surfaces as the editor after a VS Code theme is applied. */
  .settings-view,.panels{background:var(--atom-workspace-background)!important;color:var(--atom-text-color)!important}.config-menu{background:var(--atom-panel-background)!important;border-color:var(--atom-border-color)!important}.nav li button{color:var(--atom-text-color)!important}.nav li button:hover{background:var(--atom-hover-background)!important;color:var(--atom-text-highlight)!important}.nav li.active button,.btn.selected{background:var(--atom-accent-background)!important;border-color:var(--atom-accent)!important}.section-heading,.setting-title,.package-name{color:var(--atom-text-highlight)!important}.section-help,.setting-description,.package-version,.author{color:var(--atom-text-muted)!important}.search-input,.form-control{background:var(--atom-overlay-background)!important;color:var(--atom-text-color)!important;border-color:var(--atom-border-color)!important}.package-card,.local-install,.table th{background:var(--atom-panel-background)!important;border-color:var(--atom-border-color)!important}.package-card:hover,.btn:hover:not(:disabled){background:var(--atom-hover-background)!important}.btn{background:var(--atom-panel-background)!important;color:var(--atom-text-color)!important;border-color:var(--atom-border-color)!important}.btn.btn-info{background:var(--atom-accent-background)!important;border-color:var(--atom-accent)!important;color:var(--atom-text-selected)!important}
</style>
