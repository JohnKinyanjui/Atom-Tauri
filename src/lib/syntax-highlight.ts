import type { Language } from '@codemirror/language';
import { javascriptLanguage, typescriptLanguage } from '@codemirror/lang-javascript';
import { goLanguage } from '@codemirror/lang-go';
import { markdownLanguage } from '@codemirror/lang-markdown';
import { classHighlighter, highlightCode } from '@lezer/highlight';

const parserByLanguage: Record<string, Language> = {
  javascript: javascriptLanguage,
  js: javascriptLanguage,
  jsx: javascriptLanguage,
  mjs: javascriptLanguage,
  cjs: javascriptLanguage,
  typescript: typescriptLanguage,
  ts: typescriptLanguage,
  tsx: typescriptLanguage,
  go: goLanguage,
  golang: goLanguage,
  markdown: markdownLanguage,
  md: markdownLanguage,
  json: javascriptLanguage,
  jsonc: javascriptLanguage,
};

const FALLBACK_KEYWORDS: Record<string, Set<string>> = {
  rust: new Set([
    'as', 'async', 'await', 'break', 'const', 'continue', 'crate', 'dyn', 'else', 'enum', 'extern',
    'false', 'fn', 'for', 'if', 'impl', 'in', 'let', 'loop', 'match', 'mod', 'move', 'mut', 'pub',
    'ref', 'return', 'self', 'Self', 'static', 'struct', 'super', 'trait', 'true', 'type', 'unsafe',
    'use', 'where', 'while', 'abstract', 'become', 'box', 'do', 'final', 'macro', 'override', 'priv',
    'typeof', 'unsized', 'virtual', 'yield', 'try',
  ]),
  python: new Set([
    'False', 'None', 'True', 'and', 'as', 'assert', 'async', 'await', 'break', 'class', 'continue',
    'def', 'del', 'elif', 'else', 'except', 'finally', 'for', 'from', 'global', 'if', 'import', 'in',
    'is', 'lambda', 'nonlocal', 'not', 'or', 'pass', 'raise', 'return', 'try', 'while', 'with', 'yield',
  ]),
  c: new Set([
    'auto', 'break', 'case', 'char', 'const', 'continue', 'default', 'do', 'double', 'else', 'enum',
    'extern', 'float', 'for', 'goto', 'if', 'inline', 'int', 'long', 'register', 'restrict', 'return',
    'short', 'signed', 'sizeof', 'static', 'struct', 'switch', 'typedef', 'union', 'unsigned', 'void',
    'volatile', 'while', '_Bool', '_Complex', '_Imaginary',
  ]),
  cpp: new Set([
    'alignas', 'alignof', 'and', 'and_eq', 'asm', 'auto', 'bitand', 'bitor', 'bool', 'break', 'case',
    'catch', 'char', 'class', 'compl', 'concept', 'const', 'consteval', 'constexpr', 'const_cast',
    'continue', 'co_await', 'co_return', 'co_yield', 'decltype', 'default', 'delete', 'do', 'double',
    'dynamic_cast', 'else', 'enum', 'explicit', 'export', 'extern', 'false', 'float', 'for', 'friend',
    'goto', 'if', 'inline', 'int', 'long', 'mutable', 'namespace', 'new', 'noexcept', 'not', 'not_eq',
    'nullptr', 'operator', 'or', 'or_eq', 'private', 'protected', 'public', 'register',
    'reinterpret_cast', 'requires', 'return', 'short', 'signed', 'sizeof', 'static', 'static_assert',
    'static_cast', 'struct', 'switch', 'template', 'this', 'thread_local', 'throw', 'true', 'try',
    'typedef', 'typeid', 'typename', 'union', 'unsigned', 'using', 'virtual', 'void', 'volatile',
    'wchar_t', 'while', 'xor', 'xor_eq',
  ]),
  csharp: new Set([
    'abstract', 'as', 'base', 'bool', 'break', 'byte', 'case', 'catch', 'char', 'checked', 'class',
    'const', 'continue', 'decimal', 'default', 'delegate', 'do', 'double', 'else', 'enum', 'event',
    'explicit', 'extern', 'false', 'finally', 'fixed', 'float', 'for', 'foreach', 'goto', 'if',
    'implicit', 'in', 'int', 'interface', 'internal', 'is', 'lock', 'long', 'namespace', 'new', 'null',
    'object', 'operator', 'out', 'override', 'params', 'private', 'protected', 'public', 'readonly',
    'ref', 'return', 'sbyte', 'sealed', 'short', 'sizeof', 'stackalloc', 'static', 'string', 'struct',
    'switch', 'this', 'throw', 'true', 'try', 'typeof', 'uint', 'ulong', 'unchecked', 'unsafe',
    'ushort', 'using', 'virtual', 'void', 'volatile', 'while', 'async', 'await', 'var', 'dynamic',
    'nameof', 'when', 'yield',
  ]),
  java: new Set([
    'abstract', 'assert', 'boolean', 'break', 'byte', 'case', 'catch', 'char', 'class', 'const',
    'continue', 'default', 'do', 'double', 'else', 'enum', 'extends', 'final', 'finally', 'float',
    'for', 'goto', 'if', 'implements', 'import', 'instanceof', 'int', 'interface', 'long', 'native',
    'new', 'package', 'private', 'protected', 'public', 'return', 'short', 'static', 'strictfp',
    'super', 'switch', 'synchronized', 'this', 'throw', 'throws', 'transient', 'try', 'void',
    'volatile', 'while', 'var', 'yield', 'record', 'sealed', 'permits', 'true', 'false', 'null',
  ]),
  shell: new Set([
    'if', 'then', 'else', 'elif', 'fi', 'case', 'esac', 'for', 'select', 'while', 'until', 'do',
    'done', 'in', 'function', 'time', 'coproc', 'export', 'local', 'readonly', 'return', 'exit',
    'source', 'alias', 'unalias', 'set', 'unset', 'shift', 'trap', 'true', 'false',
  ]),
  sql: new Set([
    'select', 'from', 'where', 'and', 'or', 'not', 'insert', 'into', 'values', 'update', 'set',
    'delete', 'create', 'table', 'index', 'view', 'drop', 'alter', 'join', 'left', 'right', 'inner',
    'outer', 'on', 'as', 'order', 'by', 'group', 'having', 'limit', 'offset', 'union', 'all',
    'distinct', 'null', 'is', 'in', 'like', 'between', 'exists', 'case', 'when', 'then', 'else',
    'end', 'true', 'false', 'primary', 'key', 'foreign', 'references', 'constraint', 'default',
  ]),
  yaml: new Set(['true', 'false', 'null', 'yes', 'no', 'on', 'off']),
  css: new Set(['important', 'from', 'to', 'and', 'or', 'not', 'only']),
};

FALLBACK_KEYWORDS.bash = FALLBACK_KEYWORDS.shell;
FALLBACK_KEYWORDS.sh = FALLBACK_KEYWORDS.shell;
FALLBACK_KEYWORDS.zsh = FALLBACK_KEYWORDS.shell;
FALLBACK_KEYWORDS.yml = FALLBACK_KEYWORDS.yaml;
FALLBACK_KEYWORDS['c++'] = FALLBACK_KEYWORDS.cpp;
FALLBACK_KEYWORDS['c#'] = FALLBACK_KEYWORDS.csharp;
FALLBACK_KEYWORDS.cs = FALLBACK_KEYWORDS.csharp;

export function escapeHtml(text: string): string {
  return text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

/** Normalize fence / LSP language ids: `typescript title="x"` → `typescript`. */
export function normalizeLang(lang: string | undefined | null): string {
  if (!lang) return '';
  return lang.trim().split(/[\s,:{]/)[0]?.toLowerCase().replace(/^\./, '') ?? '';
}

function highlightWithParser(code: string, language: Language): string {
  const tree = language.parser.parse(code);
  let html = '';
  highlightCode(
    code,
    tree,
    classHighlighter,
    (text, classes) => {
      const escaped = escapeHtml(text);
      html += classes ? `<span class="${classes}">${escaped}</span>` : escaped;
    },
    () => {
      html += '\n';
    },
  );
  return html;
}

function highlightFallback(code: string, lang: string): string {
  const keywords = FALLBACK_KEYWORDS[lang] ?? new Set<string>();
  const hashComments = new Set(['python', 'yaml', 'yml', 'shell', 'bash', 'sh', 'zsh', 'ruby', 'perl']);
  const lineComment = hashComments.has(lang) ? '#' : lang === 'sql' ? '--' : '//';
  const blockComments = !hashComments.has(lang);

  let html = '';
  let i = 0;
  const n = code.length;

  const push = (text: string, cls?: string) => {
    if (!text) return;
    const escaped = escapeHtml(text);
    html += cls ? `<span class="${cls}">${escaped}</span>` : escaped;
  };

  while (i < n) {
    const ch = code[i]!;

    if (
      (lineComment === '//' && ch === '/' && code[i + 1] === '/')
      || (lineComment === '#' && ch === '#')
      || (lineComment === '--' && ch === '-' && code[i + 1] === '-')
    ) {
      const start = i;
      while (i < n && code[i] !== '\n') i += 1;
      push(code.slice(start, i), 'tok-comment');
      continue;
    }

    if (blockComments && ch === '/' && code[i + 1] === '*') {
      const start = i;
      i += 2;
      while (i < n && !(code[i] === '*' && code[i + 1] === '/')) i += 1;
      i = Math.min(n, i + 2);
      push(code.slice(start, i), 'tok-comment');
      continue;
    }

    if (ch === '"' || ch === "'" || ch === '`') {
      const quote = ch;
      const start = i;
      i += 1;
      while (i < n) {
        if (code[i] === '\\') {
          i += 2;
          continue;
        }
        if (code[i] === quote) {
          i += 1;
          break;
        }
        if (code[i] === '\n' && quote !== '`') break;
        i += 1;
      }
      push(code.slice(start, i), 'tok-string');
      continue;
    }

    if (/\d/.test(ch) || (ch === '.' && /\d/.test(code[i + 1] ?? ''))) {
      const start = i;
      i += 1;
      while (i < n && /[\w.]/.test(code[i]!)) i += 1;
      push(code.slice(start, i), 'tok-number');
      continue;
    }

    if (/[A-Za-z_$@]/.test(ch)) {
      const start = i;
      i += 1;
      while (i < n && /[\w$]/.test(code[i]!)) i += 1;
      const word = code.slice(start, i);
      if (keywords.has(word)) push(word, 'tok-keyword');
      else if (/^[A-Z]/.test(word) && word.length > 1) push(word, 'tok-typeName');
      else push(word, 'tok-variableName');
      continue;
    }

    if (/[=+\-*/%<>!&|^~?:]/.test(ch)) {
      const start = i;
      while (i < n && /[=+\-*/%<>!&|^~?:]/.test(code[i]!)) i += 1;
      push(code.slice(start, i), 'tok-operator');
      continue;
    }

    push(ch);
    i += 1;
  }

  return html;
}

/** Highlight source for a language tag using Lezer parsers or a keyword fallback. */
export function highlightSource(code: string, languageTag?: string | null): string {
  if (!code) return '';
  const lang = normalizeLang(languageTag);
  try {
    const language = lang ? parserByLanguage[lang] : undefined;
    if (language) return highlightWithParser(code, language);
    if (lang) return highlightFallback(code, lang);
  } catch {
    // plain escape below
  }
  return escapeHtml(code);
}
