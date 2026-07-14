export const EXTENSION_SCHEMA_VERSION = 1 as const;

export type CapabilityStatus = 'supported' | 'partial' | 'unsupported';

export interface CapabilityDiagnostic {
  code: string;
  severity: 'info' | 'warning' | 'error';
  message: string;
  resource?: string;
}

export interface CapabilityReport {
  capability: string;
  status: CapabilityStatus;
  diagnostics: CapabilityDiagnostic[];
}

export interface ThemeContribution {
  id?: string;
  label?: string;
  uiTheme: string;
  path: string;
  resourceId?: string;
}
export interface IconThemeContribution {
  id: string;
  label?: string;
  path: string;
  resourceId?: string;
}

export interface LanguageContribution {
  id: string;
  aliases: string[];
  extensions: string[];
  filenames: string[];
  firstLine?: string;
  configuration?: string;
}

export interface GrammarContribution {
  language?: string;
  scopeName: string;
  path: string;
  resourceId?: string;
  injectTo: string[];
  embeddedLanguages: Record<string, string>;
  tokenTypes: Record<string, string>;
}

export interface CommandContribution {
  command: string;
  title: string;
  category?: string;
}

export interface ExtensionManifestDto {
  schemaVersion: typeof EXTENSION_SCHEMA_VERSION;
  id: string;
  name: string;
  publisher: string;
  displayName: string;
  description?: string;
  version: string;
  source: 'user' | 'builtin';
  enabled: boolean;
  vscodeEngine?: string;
  main?: string;
  browser?: string;
  /** Absolute path to the unpacked extension folder (Rust scanner). */
  extensionPath?: string;
  activationEvents: string[];
  themes: ThemeContribution[];
  iconThemes: IconThemeContribution[];
  languages: LanguageContribution[];
  grammars: GrammarContribution[];
  commands?: CommandContribution[];
  capabilities: CapabilityReport[];
}

export interface ExtensionHostStatus {
  running: boolean;
  trusted: boolean;
  nodePath?: string;
  hostScript?: string;
  pid?: number;
  activated: string[];
  lastError?: string;
  protocolVersion: number;
}

export interface ExtensionScanResult {
  schemaVersion: typeof EXTENSION_SCHEMA_VERSION;
  extensions: ExtensionManifestDto[];
  diagnostics: CapabilityDiagnostic[];
}
