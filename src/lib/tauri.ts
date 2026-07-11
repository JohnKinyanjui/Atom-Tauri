import { invoke } from '@tauri-apps/api/core';
import type { AppError, DirectoryEntryDto, LanguageServer, LanguageServerInstallResult, MarketplaceExtension, MarketplaceSearchResult, RecentProject } from './models';
import type { ExtensionScanResult } from './extensions/contracts';

function normalizeError(error: unknown): AppError {
  if (typeof error === 'object' && error !== null && 'code' in error && 'message' in error) {
    return error as AppError;
  }
  return { code: 'UNKNOWN', message: String(error) };
}

export const atomNative = {
  async selectFolder(): Promise<DirectoryEntryDto | null> {
    try { return await invoke<DirectoryEntryDto | null>('select_folder'); }
    catch (error) { throw normalizeError(error); }
  },
  async readDirectory(path: string): Promise<DirectoryEntryDto> {
    try { return await invoke<DirectoryEntryDto>('read_directory', { path }); }
    catch (error) { throw normalizeError(error); }
  },
  async readTextFile(path: string): Promise<string> {
    try { return await invoke<string>('read_text_file', { path }); }
    catch (error) { throw normalizeError(error); }
  },
  async writeTextFile(path: string, text: string): Promise<void> {
    try { await invoke('write_text_file', { path, text }); }
    catch (error) { throw normalizeError(error); }
  },
  async listInstalledExtensions(): Promise<ExtensionScanResult> {
    try { return await invoke<ExtensionScanResult>('list_installed_extensions'); }
    catch (error) { throw normalizeError(error); }
  },
  async readExtensionResource(resourceId: string): Promise<string> {
    try { return await invoke<string>('read_extension_resource', { resourceId }); }
    catch (error) { throw normalizeError(error); }
  },
  async loadExtensionTheme(resourceId: string): Promise<Record<string, unknown>> {
    try { return await invoke<Record<string, unknown>>('load_extension_theme', { resourceId }); }
    catch (error) { throw normalizeError(error); }
  },
  async readExtensionAsset(resourceId: string, relativePath: string): Promise<string> {
    try { return await invoke<string>('read_extension_asset', { resourceId, relativePath }); }
    catch (error) { throw normalizeError(error); }
  },
  async installExtension(): Promise<string | null> {
    try { return await invoke<string | null>('install_extension'); }
    catch (error) { throw normalizeError(error); }
  },
  async uninstallExtension(extensionId: string): Promise<boolean> {
    try { return await invoke<boolean>('uninstall_extension', { extensionId }); }
    catch (error) { throw normalizeError(error); }
  },
  async listRecentProjects(): Promise<RecentProject[]> {
    try { return await invoke<RecentProject[]>('list_recent_projects'); }
    catch (error) { throw normalizeError(error); }
  },
  async openRecentProject(path: string): Promise<DirectoryEntryDto> {
    try { return await invoke<DirectoryEntryDto>('open_recent_project', { path }); }
    catch (error) { throw normalizeError(error); }
  },
  async listLanguageServers(): Promise<LanguageServer[]> {
    try { return await invoke<LanguageServer[]>('list_language_servers'); }
    catch (error) { throw normalizeError(error); }
  },
  async installLanguageServer(id: string): Promise<LanguageServerInstallResult> {
    try { return await invoke<LanguageServerInstallResult>('install_language_server', { id }); }
    catch (error) { throw normalizeError(error); }
  },
  async searchExtensionMarketplace(query: string, themes: boolean): Promise<MarketplaceSearchResult> {
    try { return await invoke<MarketplaceSearchResult>('search_extension_marketplace', { query, themes }); }
    catch (error) { throw normalizeError(error); }
  },
  async installMarketplaceExtension(extension: MarketplaceExtension): Promise<string> {
    try { return await invoke<string>('install_marketplace_extension', { namespace: extension.namespace, name: extension.name, version: extension.version }); }
    catch (error) { throw normalizeError(error); }
  },
  async lspOpenDocument(path: string, root: string, languageId: string, text: string): Promise<void> {
    try { await invoke('lsp_open_document', { path, root, languageId, text }); }
    catch (error) { throw normalizeError(error); }
  },
  async lspChangeDocument(path: string, languageId: string, version: number, text: string): Promise<void> {
    try { await invoke('lsp_change_document', { path, languageId, version, text }); }
    catch (error) { throw normalizeError(error); }
  },
  async lspCloseDocument(path: string, languageId: string): Promise<void> {
    try { await invoke('lsp_close_document', { path, languageId }); }
    catch (error) { throw normalizeError(error); }
  },
  async lspSaveDocument(path: string, languageId: string): Promise<void> {
    try { await invoke('lsp_save_document', { path, languageId }); }
    catch (error) { throw normalizeError(error); }
  },
  async lspFormatDocument(path: string, languageId: string): Promise<unknown> {
    try { return await invoke('lsp_format_document', { path, languageId }); }
    catch (error) { throw normalizeError(error); }
  },
  async lspDefinition(path: string, languageId: string, line: number, character: number): Promise<unknown> {
    try { return await invoke('lsp_definition', { path, languageId, line, character }); }
    catch (error) { throw normalizeError(error); }
  },
  async lspHover(path: string, languageId: string, line: number, character: number): Promise<unknown> {
    try { return await invoke('lsp_hover', { path, languageId, line, character }); }
    catch (error) { throw normalizeError(error); }
  }
};
