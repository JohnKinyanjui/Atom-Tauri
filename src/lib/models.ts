/** Display name / contributed VS Code language id for the active document. */
export type Grammar = string;

export interface EditorDocument {
  id: string;
  title: string;
  path: string;
  content: string;
  grammar: Grammar;
  modified: boolean;
}

export interface Tab {
  id: string;
  documentId: string;
}

export interface Pane {
  kind: 'pane';
  id: string;
  tabs: Tab[];
  activeTabId: string;
}

export interface PaneAxis {
  kind: 'axis';
  id: string;
  orientation: 'horizontal' | 'vertical';
  children: PaneNode[];
  sizes: number[];
}

export type PaneNode = Pane | PaneAxis;

export interface ProjectTreeEntry {
  id: string;
  name: string;
  path: string;
  kind: 'file' | 'directory';
  expanded?: boolean;
  childrenLoaded?: boolean;
  loading?: boolean;
  children?: ProjectTreeEntry[];
}

export interface WorkspaceItem {
  id: string;
  type: 'editor';
  documentId: string;
}

export interface ApplicationTheme {
  id: 'one-dark';
  uiTheme: 'One Dark';
  syntaxTheme: 'One Dark';
}

export interface AtomCommand {
  id: string;
  label: string;
  category: string;
  keybinding?: string;
}

export interface DirectoryEntryDto {
  name: string;
  path: string;
  kind: 'file' | 'directory';
  children: DirectoryEntryDto[];
}

export interface AppError {
  code: string;
  message: string;
}

export interface RecentProject {
  name: string;
  path: string;
  lastOpened: number;
}

export interface LanguageServer {
  id: string;
  name: string;
  languageIds: string[];
  command: string;
  arguments: string[];
  installed: boolean;
  version?: string;
  installHint: string;
  binaryPath?: string;
}
export interface LanguageServerInstallResult { id: string; installed: boolean; message: string }

export interface MarketplaceExtension {
  id: string; namespace: string; name: string; version: string; displayName: string;
  description: string; verified: boolean; downloadCount: number; averageRating?: number;
  deprecated: boolean; iconUrl?: string;
}
export interface MarketplaceSearchResult { totalSize: number; extensions: MarketplaceExtension[] }

export interface LspDiagnostic {
  range: { start: { line: number; character: number }; end: { line: number; character: number } };
  severity?: number;
  message: string;
  source?: string;
}

export interface NavigationTarget { line: number; character: number; nonce: number }
export interface EditorIssue { path: string; diagnostic: LspDiagnostic }

export interface ProjectRunner {
  id: string;
  name: string;
  command: string;
  available: boolean;
  toolPath?: string;
}

export interface ProjectRunEvent {
  runnerId: string;
  kind: 'system' | 'stdout' | 'stderr' | 'exit' | 'stopped';
  text: string;
}
