import { derived, writable, type Readable } from 'svelte/store';

/** Atom-like core + editor config (subset of config-schema.js with working controls). */
export interface CoreConfig {
  excludeVcsIgnoredPaths: boolean;
  followSymlinks: boolean;
  openEmptyEditorOnStart: boolean;
  restorePreviousWindowsOnStart: 'no' | 'yes' | 'always';
  audioBeep: boolean;
  destroyEmptyPanes: boolean;
  closeDeletedFileTabs: boolean;
  allowPendingPaneItems: boolean;
  telemetryConsent: 'limited' | 'no' | 'undecided';
  titleBar: 'native' | 'hidden';
  colorProfile: 'default' | 'srgb';
  themes: [string, string]; // [uiTheme, syntaxTheme]
}

export interface EditorConfig {
  fontFamily: string;
  fontSize: number;
  lineHeight: number;
  showInvisibles: boolean;
  showIndentGuide: boolean;
  showLineNumbers: boolean;
  showCursorOnSelection: boolean;
  atomicSoftTabs: boolean;
  autoIndent: boolean;
  autoIndentOnPaste: boolean;
  preferredLineLength: number;
  tabLength: number;
  softWrap: boolean;
  softTabs: boolean;
  tabType: 'auto' | 'soft' | 'hard';
  softWrapAtPreferredLineLength: boolean;
  scrollPastEnd: boolean;
  scrollSensitivity: number;
  undoGroupingInterval: number;
  confirmCheckoutHeadRevision: boolean;
}

export interface AtomConfig {
  core: CoreConfig;
  editor: EditorConfig;
}

const STORAGE_KEY = 'atom.config.v1';

export const defaultConfig: AtomConfig = {
  core: {
    excludeVcsIgnoredPaths: true,
    followSymlinks: true,
    openEmptyEditorOnStart: true,
    restorePreviousWindowsOnStart: 'yes',
    audioBeep: true,
    destroyEmptyPanes: true,
    closeDeletedFileTabs: true,
    allowPendingPaneItems: true,
    telemetryConsent: 'undecided',
    titleBar: 'native',
    colorProfile: 'default',
    themes: ['one-dark-ui', 'one-dark-syntax'],
  },
  editor: {
    fontFamily: "Menlo, Consolas, 'DejaVu Sans Mono', monospace",
    fontSize: 14,
    lineHeight: 1.5,
    showInvisibles: false,
    showIndentGuide: false,
    showLineNumbers: true,
    showCursorOnSelection: true,
    atomicSoftTabs: true,
    autoIndent: true,
    autoIndentOnPaste: true,
    preferredLineLength: 80,
    tabLength: 2,
    softWrap: false,
    softTabs: true,
    tabType: 'auto',
    softWrapAtPreferredLineLength: false,
    scrollPastEnd: false,
    scrollSensitivity: 40,
    undoGroupingInterval: 300,
    confirmCheckoutHeadRevision: true,
  },
};

function loadConfig(): AtomConfig {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return structuredClone(defaultConfig);
    const parsed = JSON.parse(raw) as Partial<AtomConfig>;
    return {
      core: { ...defaultConfig.core, ...parsed.core },
      editor: { ...defaultConfig.editor, ...parsed.editor },
    };
  } catch {
    return structuredClone(defaultConfig);
  }
}

function persist(config: AtomConfig): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(config));
  } catch {
    // ignore quota / private mode
  }
}

function createConfigStore() {
  const { subscribe, set, update } = writable<AtomConfig>(loadConfig());

  return {
    subscribe,
    set(value: AtomConfig) {
      persist(value);
      set(value);
    },
    update(fn: (value: AtomConfig) => AtomConfig) {
      update((current) => {
        const next = fn(current);
        persist(next);
        return next;
      });
    },
    reset() {
      const next = structuredClone(defaultConfig);
      persist(next);
      set(next);
    },
    setCore<K extends keyof CoreConfig>(key: K, value: CoreConfig[K]) {
      update((current) => {
        const next = { ...current, core: { ...current.core, [key]: value } };
        persist(next);
        return next;
      });
    },
    setEditor<K extends keyof EditorConfig>(key: K, value: EditorConfig[K]) {
      update((current) => {
        const next = { ...current, editor: { ...current.editor, [key]: value } };
        persist(next);
        return next;
      });
    },
  };
}

export const atomConfig = createConfigStore();
export const editorConfig: Readable<EditorConfig> = derived(atomConfig, ($c) => $c.editor);
export const coreConfig: Readable<CoreConfig> = derived(atomConfig, ($c) => $c.core);

export type SettingField =
  | {
      key: string;
      namespace: 'core' | 'editor';
      type: 'boolean';
      title: string;
      description: string;
    }
  | {
      key: string;
      namespace: 'core' | 'editor';
      type: 'integer' | 'number';
      title: string;
      description: string;
      min?: number;
      max?: number;
      step?: number;
    }
  | {
      key: string;
      namespace: 'core' | 'editor';
      type: 'string';
      title: string;
      description: string;
    }
  | {
      key: string;
      namespace: 'core' | 'editor';
      type: 'enum';
      title: string;
      description: string;
      options: { value: string; label: string }[];
    };

/** Settings shown in Core panel (Atom general-panel / core schema). */
export const coreSettingFields: SettingField[] = [
  {
    key: 'excludeVcsIgnoredPaths',
    namespace: 'core',
    type: 'boolean',
    title: 'Exclude VCS Ignored Paths',
    description:
      "Files and directories ignored by the current project's VCS will be ignored by some packages, such as the fuzzy finder.",
  },
  {
    key: 'followSymlinks',
    namespace: 'core',
    type: 'boolean',
    title: 'Follow Symlinks',
    description: 'Follow symbolic links when searching files and when opening files with the fuzzy finder.',
  },
  {
    key: 'openEmptyEditorOnStart',
    namespace: 'core',
    type: 'boolean',
    title: 'Open Empty Editor On Start',
    description: 'When checked opens an untitled editor when loading a blank environment.',
  },
  {
    key: 'restorePreviousWindowsOnStart',
    namespace: 'core',
    type: 'enum',
    title: 'Restore Previous Windows On Start',
    description: 'When previous windows and their folders should be restored after a restart.',
    options: [
      { value: 'no', label: 'No' },
      { value: 'yes', label: 'Yes' },
      { value: 'always', label: 'Always' },
    ],
  },
  {
    key: 'audioBeep',
    namespace: 'core',
    type: 'boolean',
    title: 'Audio Beep',
    description: 'Trigger the system’s beep sound when certain actions cannot be executed or there are no results.',
  },
  {
    key: 'destroyEmptyPanes',
    namespace: 'core',
    type: 'boolean',
    title: 'Destroy Empty Panes',
    description: 'When the last tab of a pane is closed, remove that pane as well.',
  },
  {
    key: 'closeDeletedFileTabs',
    namespace: 'core',
    type: 'boolean',
    title: 'Close Deleted File Tabs',
    description: 'Close corresponding editors when a file is deleted outside Atom.',
  },
  {
    key: 'allowPendingPaneItems',
    namespace: 'core',
    type: 'boolean',
    title: 'Allow Pending Pane Items',
    description: 'Allow items to be previewed without adding a permanent tab.',
  },
  {
    key: 'telemetryConsent',
    namespace: 'core',
    type: 'enum',
    title: 'Send Telemetry to the Atom Team',
    description: 'Allow usage statistics to be sent to the Atom team.',
    options: [
      { value: 'limited', label: 'Allow limited anonymous usage stats' },
      { value: 'no', label: 'Do not send any telemetry data' },
      { value: 'undecided', label: 'Undecided (Atom will ask again)' },
    ],
  },
  {
    key: 'titleBar',
    namespace: 'core',
    type: 'enum',
    title: 'Title Bar',
    description: 'Experimental: The title bar can be completely hidden. May require a relaunch.',
    options: [
      { value: 'native', label: 'Native' },
      { value: 'hidden', label: 'Hidden' },
    ],
  },
  {
    key: 'colorProfile',
    namespace: 'core',
    type: 'enum',
    title: 'Color Profile',
    description: "Specify whether Atom should use the OS color profile or sRGB.",
    options: [
      { value: 'default', label: 'Use color profile configured in the operating system' },
      { value: 'srgb', label: 'Use sRGB color profile' },
    ],
  },
];

/** Settings shown in Editor panel. */
export const editorSettingFields: SettingField[] = [
  {
    key: 'fontFamily',
    namespace: 'editor',
    type: 'string',
    title: 'Font Family',
    description: 'The name of the font family used for editor text.',
  },
  {
    key: 'fontSize',
    namespace: 'editor',
    type: 'integer',
    title: 'Font Size',
    description: 'Height in pixels of editor text.',
    min: 1,
    max: 100,
  },
  {
    key: 'lineHeight',
    namespace: 'editor',
    type: 'number',
    title: 'Line Height',
    description: 'Height of editor lines, as a multiplier of font size.',
    min: 0.5,
    max: 5,
    step: 0.05,
  },
  {
    key: 'showInvisibles',
    namespace: 'editor',
    type: 'boolean',
    title: 'Show Invisibles',
    description: 'Render placeholders for invisible characters, such as tabs, spaces and newlines.',
  },
  {
    key: 'showIndentGuide',
    namespace: 'editor',
    type: 'boolean',
    title: 'Show Indent Guide',
    description: 'Show indentation indicators in the editor.',
  },
  {
    key: 'showLineNumbers',
    namespace: 'editor',
    type: 'boolean',
    title: 'Show Line Numbers',
    description: "Show line numbers in the editor's gutter.",
  },
  {
    key: 'showCursorOnSelection',
    namespace: 'editor',
    type: 'boolean',
    title: 'Show Cursor On Selection',
    description: 'Show cursor while there is a selection.',
  },
  {
    key: 'atomicSoftTabs',
    namespace: 'editor',
    type: 'boolean',
    title: 'Atomic Soft Tabs',
    description: 'Skip over tab-length runs of leading whitespace when moving the cursor.',
  },
  {
    key: 'autoIndent',
    namespace: 'editor',
    type: 'boolean',
    title: 'Auto Indent',
    description: 'Automatically indent the cursor when inserting a newline.',
  },
  {
    key: 'autoIndentOnPaste',
    namespace: 'editor',
    type: 'boolean',
    title: 'Auto Indent On Paste',
    description: 'Automatically indent pasted text based on the indentation of the previous line.',
  },
  {
    key: 'preferredLineLength',
    namespace: 'editor',
    type: 'integer',
    title: 'Preferred Line Length',
    description: 'Identifies the length of a line used when wrapping at preferred line length.',
    min: 1,
  },
  {
    key: 'tabLength',
    namespace: 'editor',
    type: 'integer',
    title: 'Tab Length',
    description: 'Number of spaces used to represent a tab.',
    min: 1,
    max: 32,
  },
  {
    key: 'softWrap',
    namespace: 'editor',
    type: 'boolean',
    title: 'Soft Wrap',
    description: 'Wraps lines that exceed the width of the window.',
  },
  {
    key: 'softTabs',
    namespace: 'editor',
    type: 'boolean',
    title: 'Soft Tabs',
    description: 'If Tab Type is auto and detection fails, use soft tabs (spaces).',
  },
  {
    key: 'tabType',
    namespace: 'editor',
    type: 'enum',
    title: 'Tab Type',
    description: 'Character inserted when Tab is pressed.',
    options: [
      { value: 'auto', label: 'Auto' },
      { value: 'soft', label: 'Soft' },
      { value: 'hard', label: 'Hard' },
    ],
  },
  {
    key: 'softWrapAtPreferredLineLength',
    namespace: 'editor',
    type: 'boolean',
    title: 'Soft Wrap At Preferred Line Length',
    description: 'Soft wrap at preferred line length instead of the edge of the window.',
  },
  {
    key: 'scrollPastEnd',
    namespace: 'editor',
    type: 'boolean',
    title: 'Scroll Past End',
    description: 'Allow the editor to be scrolled past the end of the buffer.',
  },
  {
    key: 'scrollSensitivity',
    namespace: 'editor',
    type: 'integer',
    title: 'Scroll Sensitivity',
    description: 'Determines how fast the editor scrolls when using a mouse or trackpad.',
    min: 10,
    max: 200,
  },
];
