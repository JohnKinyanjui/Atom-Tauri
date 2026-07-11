import { writable } from 'svelte/store';
import { HighlightStyle } from '@codemirror/language';
import { tags, type Tag } from '@lezer/highlight';
import { atomNative } from '../tauri';
import { oneDarkColors, oneDarkHighlight } from '../one-dark';

type ThemeRule = { scope?: string | string[]; settings?: { foreground?: string; fontStyle?: string; background?: string } };
type ThemeDocument = { colors?: Record<string, string>; tokenColors?: ThemeRule[] };

export const themeRevision = writable(0);
export let activeHighlightStyle: HighlightStyle = oneDarkHighlight;
let activeTokenRules: ThemeRule[] = [];

const colorVariables: Record<string, string> = {
  'editor.background': '--atom-editor-background',
  'editor.foreground': '--atom-text-color',
  'editorCursor.foreground': '--atom-cursor-color',
  'editor.selectionBackground': '--atom-selection-background',
  'editor.lineHighlightBackground': '--atom-hover-background',
  'editorGutter.background': '--atom-gutter-background',
  'sideBar.background': '--atom-tree-background',
  'sideBar.foreground': '--atom-text-color',
  'panel.background': '--atom-panel-background',
  'statusBar.background': '--atom-status-background',
  'titleBar.activeBackground': '--atom-panel-background',
  'tab.activeBackground': '--atom-tab-active-background',
  'tab.inactiveBackground': '--atom-tab-background',
  'editorGroupHeader.tabsBackground': '--atom-tab-bar-background',
  'focusBorder': '--atom-accent',
  'editorLineNumber.foreground': '--atom-text-muted',
  'editorLineNumber.activeForeground': '--atom-text-highlight',
  'editorWidget.background': '--atom-overlay-background',
  'editorHoverWidget.background': '--atom-overlay-background',
  'editorSuggestWidget.background': '--atom-overlay-background',
  'input.background': '--atom-overlay-background',
  'input.foreground': '--atom-text-color',
  'dropdown.background': '--atom-overlay-background',
  'list.activeSelectionBackground': '--atom-accent-background',
  'list.hoverBackground': '--atom-hover-background',
};

function ruleScopes(rule: ThemeRule): string[] {
  if (Array.isArray(rule.scope)) return rule.scope.map((s) => s.trim()).filter(Boolean);
  if (typeof rule.scope === 'string') {
    return rule.scope.split(',').map((s) => s.trim()).filter(Boolean);
  }
  return [];
}

/** VS Code-style: pick the most specific matching scope rule. */
function matchRule(rules: ThemeRule[], scopes: string[]): ThemeRule | undefined {
  let best: { rule: ThemeRule; score: number } | undefined;
  for (const rule of rules) {
    const targets = ruleScopes(rule);
    if (!targets.length) continue;
    for (const scope of scopes) {
      for (const target of targets) {
        if (scope === target || scope.startsWith(`${target}.`)) {
          const score = target.length + (scope === target ? 1 : 0);
          if (!best || score > best.score) best = { rule, score };
        }
      }
    }
  }
  return best?.rule;
}

function firstColor(rules: ThemeRule[], scopes: string[]): string | undefined {
  return matchRule(rules, scopes)?.settings?.foreground;
}

function colorOr(fallback: string, color?: string): string {
  return color && color.trim() ? color.trim() : fallback;
}

export async function applyExtensionTheme(resourceId: string): Promise<void> {
  const theme = await atomNative.loadExtensionTheme(resourceId) as ThemeDocument;
  const root = document.documentElement.style;

  for (const variable of Object.values(colorVariables)) root.removeProperty(variable);
  for (const [vscodeColor, variable] of Object.entries(colorVariables)) {
    const value = theme.colors?.[vscodeColor];
    if (value) root.setProperty(variable, value);
  }

  const rules = Array.isArray(theme.tokenColors) ? theme.tokenColors : [];
  activeTokenRules = rules;

  // Resolve real color values for CodeMirror (hex/rgb — CSS vars alone often fail in StyleModule).
  const fg = (scopes: string[], fallback: string) => colorOr(fallback, firstColor(rules, scopes));
  const style = (
    scopes: string[],
    tag: Tag | readonly Tag[],
    fallback: string,
    extras: Record<string, string | number> = {},
  ) => {
    const rule = matchRule(rules, scopes);
    const fontStyle = rule?.settings?.fontStyle ?? '';
    return {
      tag,
      color: colorOr(fallback, rule?.settings?.foreground),
      ...(fontStyle.includes('italic') ? { fontStyle: 'italic' as const } : {}),
      ...(fontStyle.includes('bold') ? { fontWeight: 'bold' as const } : {}),
      ...extras,
    };
  };

  const text = theme.colors?.['editor.foreground'] ?? oneDarkColors.text;
  activeHighlightStyle = HighlightStyle.define([
    style(['source', 'text'], [tags.name], text),
    style(
      ['keyword', 'storage', 'storage.type', 'storage.modifier'],
      [tags.keyword, tags.operatorKeyword, tags.modifier, tags.controlKeyword, tags.moduleKeyword, tags.operator],
      oneDarkColors.purple,
    ),
    style(['variable', 'variable.other', 'identifier'], [tags.variableName], oneDarkColors.red),
    style(
      ['entity.name.function', 'support.function', 'meta.function-call'],
      [tags.function(tags.variableName), tags.function(tags.propertyName)],
      oneDarkColors.blue,
    ),
    style(
      ['variable.other.property', 'meta.object-literal.key', 'support.variable.property'],
      [tags.propertyName],
      text,
    ),
    style(
      ['punctuation', 'meta.brace', 'meta.delimiter'],
      [tags.punctuation, tags.brace, tags.squareBracket, tags.paren, tags.separator],
      text,
    ),
    style(['string', 'string.quoted'], [tags.string, tags.special(tags.string)], oneDarkColors.green),
    style(['string.regexp'], [tags.regexp], oneDarkColors.green),
    style(['constant.character.escape'], [tags.escape], oneDarkColors.cyan),
    style(
      ['constant.numeric', 'constant.language', 'constant.language.boolean'],
      [tags.number, tags.bool, tags.null],
      oneDarkColors.orange,
    ),
    style(
      ['entity.name.type', 'entity.name.class', 'support.type', 'support.class'],
      [tags.typeName, tags.className],
      oneDarkColors.cyan,
    ),
    style(['markup.heading'], [tags.heading], oneDarkColors.red),
    style(['entity.other.attribute-name', 'entity.name.tag'], [tags.attributeName, tags.labelName, tags.tagName], oneDarkColors.orange),
    style(['markup.underline.link'], [tags.link, tags.url], oneDarkColors.cyan, { textDecoration: 'underline' }),
    style(
      ['comment', 'comment.line', 'comment.block'],
      [tags.comment, tags.lineComment, tags.blockComment],
      oneDarkColors.comment,
      { fontStyle: 'italic' },
    ),
    style(['meta', 'meta.preprocessor'], [tags.meta, tags.processingInstruction], oneDarkColors.comment),
    style(['invalid'], [tags.invalid], '#ffffff', { backgroundColor: '#e05252' }),
  ]);

  // Keep CSS syntax tokens in sync for non-CM surfaces.
  const syntaxVariables: Array<[string, string[], string]> = [
    ['--atom-syntax-comment', ['comment'], oneDarkColors.comment],
    ['--atom-syntax-green', ['string'], oneDarkColors.green],
    ['--atom-syntax-purple', ['keyword', 'storage'], oneDarkColors.purple],
    ['--atom-syntax-orange', ['constant.numeric', 'constant.language'], oneDarkColors.orange],
    ['--atom-syntax-blue', ['entity.name.function', 'support.function'], oneDarkColors.blue],
    ['--atom-syntax-cyan', ['entity.name.type', 'entity.name.class', 'support.type'], oneDarkColors.cyan],
    ['--atom-syntax-red', ['variable', 'identifier'], oneDarkColors.red],
    ['--atom-syntax-yellow', ['entity.name.class', 'entity.name.type.class'], oneDarkColors.yellow],
  ];
  for (const [variable, scopes, fallback] of syntaxVariables) {
    root.setProperty(variable, fg(scopes, fallback));
  }

  const editorBackground = theme.colors?.['editor.background'];
  const editorForeground = theme.colors?.['editor.foreground'];
  if (editorBackground) {
    const chromeBackground =
      theme.colors?.['sideBar.background']
      ?? theme.colors?.['editorGroupHeader.tabsBackground']
      ?? editorBackground;
    for (const variable of [
      '--atom-workspace-background',
      '--atom-pane-background',
      '--atom-ui-background',
      '--atom-editor-background',
      '--atom-gutter-background',
    ]) {
      root.setProperty(variable, editorBackground);
    }
    for (const variable of [
      '--atom-panel-background',
      '--atom-tree-background',
      '--atom-status-background',
      '--atom-tab-bar-background',
      '--atom-tab-background',
      '--atom-overlay-background',
    ]) {
      root.setProperty(variable, chromeBackground);
    }
    root.setProperty('--atom-tab-active-background', editorBackground);
  }
  if (editorForeground) {
    for (const variable of ['--atom-text-color', '--atom-text-highlight']) {
      root.setProperty(variable, editorForeground);
    }
  }

  localStorage.setItem('atom.activeThemeResource', resourceId);
  themeRevision.update((value) => value + 1);
}

export async function restoreExtensionTheme(): Promise<void> {
  const resourceId = localStorage.getItem('atom.activeThemeResource');
  if (resourceId) await applyExtensionTheme(resourceId);
}

export function resetToOneDarkTheme(): void {
  localStorage.removeItem('atom.activeThemeResource');
  const root = document.documentElement;
  for (const variable of [
    ...Object.values(colorVariables),
    '--atom-workspace-background',
    '--atom-pane-background',
    '--atom-ui-background',
    '--atom-text-highlight',
    '--atom-syntax-comment',
    '--atom-syntax-green',
    '--atom-syntax-purple',
    '--atom-syntax-orange',
    '--atom-syntax-blue',
    '--atom-syntax-cyan',
    '--atom-syntax-red',
    '--atom-syntax-yellow',
  ]) {
    root.style.removeProperty(variable);
  }
  activeHighlightStyle = oneDarkHighlight;
  activeTokenRules = [];
  themeRevision.update((value) => value + 1);
}

/** Resolve a TextMate token's scopes to the active syntax theme (most-specific wins). */
export function textMateScopeColor(scopes: string[]): string | undefined {
  const rule = matchRule(activeTokenRules, scopes);
  if (rule?.settings?.foreground) return rule.settings.foreground;

  const joined = scopes.join(' ');
  if (joined.includes('comment')) return 'var(--atom-syntax-comment)';
  if (joined.includes('string')) return 'var(--atom-syntax-green)';
  if (joined.includes('keyword') || joined.includes('storage')) return 'var(--atom-syntax-purple)';
  if (joined.includes('constant.numeric') || joined.includes('constant.language')) return 'var(--atom-syntax-orange)';
  if (joined.includes('entity.name.function') || joined.includes('support.function')) return 'var(--atom-syntax-blue)';
  if (joined.includes('entity.name.type') || joined.includes('entity.name.tag') || joined.includes('support.type')) {
    return 'var(--atom-syntax-cyan)';
  }
  if (joined.includes('variable')) return 'var(--atom-syntax-red)';
  return undefined;
}
