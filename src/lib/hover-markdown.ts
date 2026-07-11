import { marked, type Tokens } from 'marked';
import { escapeHtml, highlightSource, normalizeLang } from './syntax-highlight';

let configured = false;

/**
 * Convert an LSP Hover / MarkupContent / MarkedString payload into markdown source.
 * Language-tagged MarkedString becomes a fenced code block so highlighting applies.
 */
export function lspContentsToMarkdown(contents: unknown): string | null {
  if (contents == null) return null;
  if (Array.isArray(contents)) {
    const parts = contents.map(markedStringToMarkdown).filter(Boolean);
    return parts.length ? parts.join('\n\n') : null;
  }
  const text = markedStringToMarkdown(contents);
  return text || null;
}

export function hoverResultToMarkdown(result: unknown): string | null {
  if (!result || typeof result !== 'object') return null;
  return lspContentsToMarkdown((result as { contents?: unknown }).contents);
}

function markedStringToMarkdown(item: unknown): string {
  if (typeof item === 'string') return item;
  if (!item || typeof item !== 'object') return '';
  const record = item as { value?: unknown; language?: unknown; kind?: unknown };
  const value = record.value != null ? String(record.value) : '';
  if (!value) return '';

  // LSP MarkedString: { language, value }
  if (record.language != null && String(record.language) !== '') {
    const lang = normalizeLang(String(record.language)) || String(record.language);
    return '```' + lang + '\n' + value.replace(/\n$/, '') + '\n```';
  }

  // MarkupContent
  if (record.kind === 'plaintext') {
    return escapePlaintextAsMarkdown(value);
  }
  // kind === 'markdown' or unspecified value
  return value;
}

function escapePlaintextAsMarkdown(value: string): string {
  // Preserve as a plain code-ish block so markdown does not reformat it.
  return '```\n' + value.replace(/\n$/, '') + '\n```';
}

function configureMarked(): void {
  if (configured) return;

  const renderer = new marked.Renderer();
  renderer.code = ({ text, lang }: Tokens.Code): string => {
    const language = normalizeLang(lang);
    const highlighted = highlightSource(text, language);
    const classAttr = language ? ` class="language-${escapeHtml(language)}"` : '';
    const langAttr = language ? ` data-lang="${escapeHtml(language)}"` : '';
    return `<pre${langAttr}><code${classAttr}>${highlighted}</code></pre>\n`;
  };

  // Prefer marked.use (v9+) so custom renderers always stick.
  marked.use({
    gfm: true,
    breaks: true,
    renderer,
  });

  configured = true;
}

/** Parse markdown to HTML with One Dark syntax highlighting on language-tagged fences. */
export function markdownToHtml(source: string): string {
  configureMarked();
  return marked.parse(source ?? '', { async: false }) as string;
}

/** Render GFM markdown into a container (LSP hover / completion docs). */
export function renderHoverMarkdown(container: HTMLElement, source: string): void {
  container.innerHTML = markdownToHtml(source);
  container.querySelectorAll('a[href]').forEach((node) => {
    const link = node as HTMLAnchorElement;
    link.target = '_blank';
    link.rel = 'noopener noreferrer';
  });
}
