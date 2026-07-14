import { get, writable } from 'svelte/store';
import { listen } from '@tauri-apps/api/event';
import { atomNative } from '../tauri';
import type { ExtensionHostStatus, ExtensionManifestDto } from './contracts';
import { installedExtensions } from './registry';
import { registerCommand } from '../commands';
import { commands as commandList } from '../commands';

export const extensionHostStatus = writable<ExtensionHostStatus>({
  running: false,
  trusted: false,
  activated: [],
  protocolVersion: 1,
});

export const extensionHostMessages = writable<Array<{ type: string; message: string; extensionId?: string; at: number }>>([]);
export const extensionHostLogs = writable<Array<{ level: string; message: string; at: number }>>([]);

const registeredHostCommands = new Set<string>();
let listenersReady = false;

const TRUST_KEY = 'atom.workspaceTrust.v1';

export function loadWorkspaceTrustPreference(): boolean {
  return localStorage.getItem(TRUST_KEY) === 'trusted';
}

export function persistWorkspaceTrustPreference(trusted: boolean): void {
  localStorage.setItem(TRUST_KEY, trusted ? 'trusted' : 'restricted');
}

function executableExtensions(extensions: ExtensionManifestDto[]): ExtensionManifestDto[] {
  return extensions.filter(
    (extension) =>
      extension.enabled !== false &&
      extension.source !== 'builtin' &&
      Boolean(extension.main) &&
      Boolean(extension.extensionPath),
  );
}

function ensureCommandListed(commandId: string, title?: string): void {
  if (commandList.some((item) => item.id === commandId)) return;
  commandList.push({
    id: commandId,
    label: title || commandId,
    category: 'Extension',
  });
}

function registerHostCommand(commandId: string, title?: string): void {
  ensureCommandListed(commandId, title);
  if (registeredHostCommands.has(commandId)) return;
  registeredHostCommands.add(commandId);
  registerCommand(commandId, async () => {
    try {
      await atomNative.extensionHostExecuteCommand(commandId);
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      extensionHostMessages.update((items) => [
        { type: 'error', message, at: Date.now() },
        ...items,
      ].slice(0, 50));
      throw error;
    }
  });
}

export async function ensureExtensionHostListeners(): Promise<void> {
  if (listenersReady || !('__TAURI_INTERNALS__' in globalThis)) return;
  listenersReady = true;

  await listen<Record<string, unknown>>('extension-host-command-registered', (event) => {
    const command = String(event.payload.command ?? '');
    const title = event.payload.title ? String(event.payload.title) : command;
    if (command) registerHostCommand(command, title);
  });

  await listen<Record<string, unknown>>('extension-host-message', (event) => {
    extensionHostMessages.update((items) => [
      {
        type: String(event.payload.type ?? 'info'),
        message: String(event.payload.message ?? ''),
        extensionId: event.payload.extensionId ? String(event.payload.extensionId) : undefined,
        at: Date.now(),
      },
      ...items,
    ].slice(0, 50));
  });

  await listen<Record<string, unknown>>('extension-host-log', (event) => {
    extensionHostLogs.update((items) => [
      {
        level: String(event.payload.level ?? 'info'),
        message: String(event.payload.message ?? ''),
        at: Date.now(),
      },
      ...items,
    ].slice(0, 200));
  });

  await listen<Record<string, unknown>>('extension-host-activated', (event) => {
    const id = String(event.payload.extensionId ?? '');
    if (!id) return;
    extensionHostStatus.update((status) => ({
      ...status,
      activated: status.activated.includes(id) ? status.activated : [...status.activated, id],
    }));
  });

  await listen<Record<string, unknown>>('extension-host-error', (event) => {
    extensionHostMessages.update((items) => [
      {
        type: 'error',
        message: String(event.payload.message ?? 'Extension host error'),
        extensionId: event.payload.extensionId ? String(event.payload.extensionId) : undefined,
        at: Date.now(),
      },
      ...items,
    ].slice(0, 50));
  });
}

export async function refreshExtensionHostStatus(): Promise<ExtensionHostStatus> {
  if (!('__TAURI_INTERNALS__' in globalThis)) {
    return get(extensionHostStatus);
  }
  const status = await atomNative.extensionHostStatus();
  extensionHostStatus.set(status);
  return status;
}

export async function setWorkspaceTrust(trusted: boolean): Promise<ExtensionHostStatus> {
  persistWorkspaceTrustPreference(trusted);
  if (!('__TAURI_INTERNALS__' in globalThis)) {
    const status = { ...get(extensionHostStatus), trusted };
    extensionHostStatus.set(status);
    return status;
  }
  const status = await atomNative.setWorkspaceTrust(trusted);
  extensionHostStatus.set(status);
  if (!trusted) {
    registeredHostCommands.clear();
  }
  return status;
}

export async function startExtensionHost(workspaceFolder?: string): Promise<ExtensionHostStatus> {
  await ensureExtensionHostListeners();
  if (!loadWorkspaceTrustPreference()) {
    throw new Error('Workspace trust is required before starting the Node extension host.');
  }
  await setWorkspaceTrust(true);
  const extensions = executableExtensions(get(installedExtensions)).map((extension) => ({
    id: extension.id,
    displayName: extension.displayName,
    version: extension.version,
    extensionPath: extension.extensionPath || '',
    main: extension.main || '',
    activationEvents: extension.activationEvents || [],
    enabled: extension.enabled !== false,
  }));

  // Pre-list contributed commands so the palette shows them before activation.
  for (const extension of get(installedExtensions)) {
    for (const command of extension.commands ?? []) {
      if (command.command) {
        registerHostCommand(
          command.command,
          command.category ? `${command.category}: ${command.title}` : command.title,
        );
      }
    }
  }

  const status = await atomNative.startExtensionHost(workspaceFolder, extensions);
  extensionHostStatus.set(status);
  if (status.lastError) {
    throw new Error(status.lastError);
  }
  return status;
}

export async function stopExtensionHost(): Promise<void> {
  if (!('__TAURI_INTERNALS__' in globalThis)) return;
  await atomNative.stopExtensionHost();
  await refreshExtensionHostStatus();
}

export async function maybeAutostartExtensionHost(workspaceFolder?: string): Promise<void> {
  if (!('__TAURI_INTERNALS__' in globalThis)) return;
  if (!loadWorkspaceTrustPreference()) {
    await setWorkspaceTrust(false);
    await refreshExtensionHostStatus();
    return;
  }
  const extensions = executableExtensions(get(installedExtensions));
  if (!extensions.length) {
    await setWorkspaceTrust(true);
    await refreshExtensionHostStatus();
    return;
  }
  try {
    await startExtensionHost(workspaceFolder);
  } catch (error) {
    extensionHostMessages.update((items) => [
      {
        type: 'error',
        message: error instanceof Error ? error.message : String(error),
        at: Date.now(),
      },
      ...items,
    ].slice(0, 50));
  }
}
