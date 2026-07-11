import { derived, writable } from 'svelte/store';
import { atomNative } from '../tauri';
import type { CapabilityDiagnostic, ExtensionManifestDto } from './contracts';

export const installedExtensions = writable<ExtensionManifestDto[]>([]);
export const extensionDiagnostics = writable<CapabilityDiagnostic[]>([]);
export const extensionsLoading = writable(false);

export const contributedThemes = derived(installedExtensions, extensions =>
  extensions.flatMap(extension => extension.themes.map(theme => ({ extension, theme })))
);

export const contributedLanguages = derived(installedExtensions, extensions =>
  extensions.flatMap(extension => extension.languages.map(language => ({ extension, language })))
);

export async function refreshExtensions(): Promise<void> {
  extensionsLoading.set(true);
  try {
    const result = await atomNative.listInstalledExtensions();
    installedExtensions.set(result.extensions);
    extensionDiagnostics.set(result.diagnostics);
  } catch (error) {
    extensionDiagnostics.set([{
      code: 'EXTENSION_INVENTORY_FAILED',
      severity: 'error',
      message: error instanceof Error ? error.message : String(error)
    }]);
  } finally {
    extensionsLoading.set(false);
  }
}

export async function installExtensionPackage(): Promise<string | null> {
  const extensionId = await atomNative.installExtension();
  if (extensionId) await refreshExtensions();
  return extensionId;
}

export async function uninstallExtensionPackage(extensionId: string): Promise<boolean> {
  const removed = await atomNative.uninstallExtension(extensionId);
  if (removed) await refreshExtensions();
  return removed;
}
