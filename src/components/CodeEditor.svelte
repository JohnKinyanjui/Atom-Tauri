<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { get } from 'svelte/store';
  import { basicSetup } from 'codemirror';
  import { EditorView, hoverTooltip, keymap, highlightSpecialChars, Decoration } from '@codemirror/view';
  import { Annotation, EditorState, StateEffect, StateField, type Range, type Text } from '@codemirror/state';
  import { lintGutter, setDiagnostics, type Diagnostic } from '@codemirror/lint';
  import { indentUnit, syntaxHighlighting, StreamLanguage } from '@codemirror/language';
  import { autocompletion, type Completion, type CompletionContext, type CompletionResult } from '@codemirror/autocomplete';
  import { javascript } from '@codemirror/lang-javascript';
  import { go } from '@codemirror/lang-go';
  import { markdown } from '@codemirror/lang-markdown';
  import type { EditorDocument, LspDiagnostic, NavigationTarget } from '../lib/models';
  import { renderHoverMarkdown } from '../lib/hover-markdown';
  import { activeHighlightStyle, textMateScopeColor, themeRevision } from '../lib/extensions/themes';
  import { editorConfig, type EditorConfig } from '../lib/config';
  import { installedExtensions } from '../lib/extensions/registry';
  import { TextMateTokenizer } from '../lib/extensions/tokenization';
  import { atomNative } from '../lib/tauri';
  import type { StateStack } from 'vscode-textmate';

  export let document: EditorDocument;
  export let onchange: (content: string) => void;
  export let diagnostics: LspDiagnostic[];
  export let navigationTarget: NavigationTarget | undefined;
  export let initialCursor: { line: number; character: number } | undefined = undefined;
  export let oncursor: (line: number, character: number, scrollTop: number) => void = () => undefined;
  export let ondefinition: (line: number, character: number) => void;
  export let onhover: (line: number, character: number) => Promise<string | null>;
  export let oncomplete: (line: number, character: number) => Promise<Completion[]>;

  let host: HTMLDivElement;
  let view: EditorView | undefined;
  let renderedDocumentId = '';
  let appliedNavigationNonce = -1;
  let renderedThemeRevision = $themeRevision;
  let renderedEditorConfigKey = JSON.stringify(get(editorConfig));
  let textMateTimer: ReturnType<typeof setTimeout> | undefined;
  let cursorTimer: ReturnType<typeof setTimeout> | undefined;
  const externalDocumentSync = Annotation.define<boolean>();

  function reportCursor(currentView: EditorView): void {
    const head = currentView.state.selection.main.head;
    const line = currentView.state.doc.lineAt(head);
    oncursor(line.number - 1, head - line.from, currentView.scrollDOM.scrollTop);
  }

  async function lspCompletions(context: CompletionContext): Promise<CompletionResult | null> {
    if (!oncomplete) return null;
    const line = context.state.doc.lineAt(context.pos);
    const character = context.pos - line.from;
    const word = context.matchBefore(/[\w$./:@-]+/);
    if (!context.explicit && (!word || word.from === word.to)) return null;
    try {
      const options = await oncomplete(line.number - 1, character);
      if (!options.length) return null;
      return {
        from: word?.from ?? context.pos,
        options: options.map((option) => ({
          ...option,
          type: option.type ?? 'variable',
        })),
        validFor: /^[\w$./:@-]*$/,
      };
    } catch {
      return null;
    }
  }

  const setTextMateDecorations = StateEffect.define<ReturnType<typeof Decoration.set>>();
  const textMateDecorationField = StateField.define({
    create: () => Decoration.set([]),
    update(value, transaction) {
      for (const effect of transaction.effects) if (effect.is(setTextMateDecorations)) return effect.value;
      return value.map(transaction.changes);
    },
    provide: field => EditorView.decorations.from(field),
  });
  let tokenizerPromise: Promise<TextMateTokenizer> | undefined;

  function textMateTokenizer(): Promise<TextMateTokenizer> {
    tokenizerPromise ??= TextMateTokenizer.create(async (scopeName) => {
      const contribution = get(installedExtensions).flatMap(extension => extension.grammars)
        .find(grammar => grammar.scopeName === scopeName && grammar.resourceId);
      if (!contribution?.resourceId) return null;
      return {
        scopeName,
        content: await atomNative.readExtensionResource(contribution.resourceId),
        format: contribution.path.toLowerCase().endsWith('.json') ? 'json' : 'plist',
      };
    });
    return tokenizerPromise;
  }

  async function applyTextMateGrammar(currentView: EditorView, grammarName: string): Promise<void> {
    const extensions = get(installedExtensions);
    const language = extensions.flatMap(extension => extension.languages)
      .find(item => item.id.toLowerCase() === grammarName.toLowerCase() || item.aliases.some(alias => alias.toLowerCase() === grammarName.toLowerCase()));
    const languageId = language?.id ?? grammarName.toLowerCase();
    const contribution = extensions.flatMap(extension => extension.grammars)
      .find(grammar => grammar.language?.toLowerCase() === languageId && grammar.resourceId);
    if (!contribution) return;
    try {
      const tokenizer = await textMateTokenizer();
      const grammar = await tokenizer.loadGrammar(contribution.scopeName);
      if (!grammar || currentView !== view) return;
      let stack: StateStack | undefined;
      const ranges: Range<Decoration>[] = [];
      const lineLimit = Math.min(currentView.state.doc.lines, 20_000);
      for (let number = 1; number <= lineLimit; number += 1) {
        const line = currentView.state.doc.line(number);
        const tokenized = tokenizer.tokenizeLine(grammar, line.text, stack);
        stack = tokenized.ruleStack;
        for (const token of tokenized.tokens) {
          const color = textMateScopeColor(token.scopes);
          if (!color || token.endIndex <= token.startIndex) continue;
          ranges.push(Decoration.mark({ attributes: { style: `color:${color}` } }).range(line.from + token.startIndex, Math.min(line.to, line.from + token.endIndex)));
        }
      }
      if (currentView === view) currentView.dispatch({ effects: setTextMateDecorations.of(Decoration.set(ranges, true)) });
    } catch {
      // The built-in stream parser remains active if a third-party grammar is malformed.
    }
  }

  type SimpleState = { blockComment: boolean };
  const languageKeywords: Record<string, Set<string>> = {
    Rust: new Set('as async await break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while dyn'.split(' ')),
    Python: new Set('and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield'.split(' ')),
    C: new Set('auto break case char const continue default do double else enum extern float for goto if int long register return short signed sizeof static struct switch typedef union unsigned void volatile while'.split(' ')),
    'C++': new Set('alignas auto bool break case catch class const constexpr continue decltype default delete do double else enum explicit export extern false float for friend if inline int long mutable namespace new noexcept nullptr operator private protected public register return short signed sizeof static struct switch template this throw true try typedef typename union unsigned using virtual void volatile while'.split(' ')),
    Java: new Set('abstract boolean break byte case catch char class const continue default do double else enum extends final finally float for goto if implements import instanceof int interface long native new package private protected public return short static strictfp super switch synchronized this throw throws transient try void volatile while'.split(' ')),
    PHP: new Set('abstract and array as break callable case catch class clone const continue declare default do echo else elseif empty enddeclare endfor endforeach endif endswitch endwhile eval exit extends final finally for foreach function global goto if implements include include_once instanceof insteadof interface isset list namespace new or print private protected public require require_once return static switch throw trait try unset use var while xor yield'.split(' ')),
    SQL: new Set('select from where insert update delete create alter drop table join inner left right on as and or not null group by order having limit distinct union into values set case when then end'.split(' ')),
    Shell: new Set('if then else elif fi for while do done case esac function in export local readonly return source'.split(' ')),
    JSON: new Set('true false null'.split(' ')),
    YAML: new Set('true false null yes no on off'.split(' ')),
    Svelte: new Set('as async await break case catch class const continue debugger default delete do else export extends false finally for from function get if import in instanceof let new null of return set static super switch this throw true try typeof undefined var void while with yield'.split(' ')),
    svelte: new Set('as async await break case catch class const continue debugger default delete do else export extends false finally for from function get if import in instanceof let new null of return set static super switch this throw true try typeof undefined var void while with yield'.split(' ')),
  };
  function matchedText(result: boolean | RegExpMatchArray | null): string | null {
    if (!result || result === true) return null;
    return Array.isArray(result) ? result[0] ?? null : null;
  }
  function simpleLanguage(grammar: string) {
    const keywords = languageKeywords[grammar] ?? new Set<string>();
    const hashComment = grammar === 'Python' || grammar === 'YAML' || grammar === 'Shell';
    return StreamLanguage.define<SimpleState>({
      startState: () => ({ blockComment: false }),
      token(stream, state): string | null {
        if (stream.eatSpace()) return null;
        if (state.blockComment) { if (stream.match('*/')) state.blockComment = false; else stream.next(); return 'comment'; }
        if (stream.match('//')) { stream.skipToEnd(); return 'comment'; }
        if (stream.match('/*')) { state.blockComment = true; return 'comment'; }
        if (hashComment && stream.match('#')) { stream.skipToEnd(); return 'comment'; }
        const quote = stream.peek();
        if (quote === '"' || quote === "'" || quote === '`') {
          stream.next();
          while (stream.peek() && stream.peek() !== quote) {
            if (stream.next() === '\\') stream.next();
          }
          stream.next();
          return 'string';
        }
        const number = matchedText(stream.match(/[-+]?\d+(?:\.\d+)?/));
        if (number) return 'number';
        const word = matchedText(stream.match(/[A-Za-z_$][\w$]*/));
        if (word) return keywords.has(word) ? 'keyword' : 'variableName';
        stream.next();
        return 'punctuation';
      },
    });
  }

  function buildAtomTheme(cfg: EditorConfig) {
    return EditorView.theme(
      {
        '&': {
          height: '100%',
          backgroundColor: 'var(--atom-editor-background)',
          color: 'var(--atom-text-color)',
          fontSize: `${cfg.fontSize}px`,
        },
        '.cm-scroller': {
          fontFamily: cfg.fontFamily,
          lineHeight: String(cfg.lineHeight),
          overflow: 'auto',
        },
        '.cm-content': {
          padding: '7px 0',
          caretColor: 'var(--atom-cursor-color)',
        },
        '.cm-line': { padding: '0 12px' },
        '.cm-cursor, .cm-dropCursor': {
          borderLeftColor: 'var(--atom-cursor-color)',
          borderLeftWidth: '2px',
        },
        '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection': {
          backgroundColor: 'var(--atom-selection-background) !important',
        },
        '.cm-selectionLayer .cm-selectionBackground': {
          backgroundColor: 'var(--atom-selection-background) !important',
        },
        '.cm-activeLine': {
          backgroundColor: 'var(--atom-hover-background)',
        },
        '.cm-gutters': {
          backgroundColor: 'var(--atom-gutter-background)',
          color: 'var(--atom-text-muted)',
          border: 'none',
          minWidth: cfg.showLineNumbers ? '46px' : '0',
          display: cfg.showLineNumbers ? 'flex' : 'none',
        },
        '.cm-activeLineGutter': {
          backgroundColor: 'var(--atom-hover-background)',
          color: 'var(--atom-text-highlight)',
        },
        '.cm-lineNumbers .cm-gutterElement': {
          padding: '0 12px 0 6px',
        },
        '.cm-matchingBracket, .cm-nonmatchingBracket': {
          backgroundColor: 'var(--atom-selection-background)',
          outline: '1px solid var(--atom-accent)',
          color: 'inherit',
        },
        '.cm-tooltip': {
          border: '1px solid var(--atom-border-color)',
          backgroundColor: 'var(--atom-overlay-background)',
          color: 'var(--atom-text-color)',
          borderRadius: '3px',
          boxShadow: '0 4px 14px rgba(0, 0, 0, 0.45)',
        },
        '.cm-tooltip.cm-tooltip-autocomplete > ul': {
          fontFamily: cfg.fontFamily,
          backgroundColor: 'var(--atom-overlay-background)',
          color: 'var(--atom-text-color)',
        },
        '.cm-tooltip.cm-tooltip-autocomplete > ul > li': {
          color: 'var(--atom-text-color)',
        },
        '.cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]': {
          backgroundColor: 'var(--atom-accent-background)',
          color: '#ffffff',
        },
        '.cm-tooltip.cm-tooltip-autocomplete > ul > completion-section': {
          borderBottomColor: 'var(--atom-border-color)',
          color: 'var(--atom-text-muted)',
        },
        '.cm-completionMatchedText': {
          color: 'var(--atom-accent)',
          textDecoration: 'none',
          fontWeight: 600,
        },
        '.cm-completionDetail': {
          color: 'var(--atom-text-muted)',
        },
        '.cm-completionIcon': {
          color: 'var(--atom-text-muted)',
        },
        '.cm-tooltip.cm-completionInfo': {
          backgroundColor: 'var(--atom-overlay-background)',
          color: 'var(--atom-text-color)',
          border: '1px solid var(--atom-border-color)',
          maxWidth: '420px',
          maxHeight: '280px',
          overflow: 'auto',
          whiteSpace: 'pre-wrap',
        },
        '.cm-tooltip-arrow:before, .cm-tooltip-arrow:after': {
          borderTopColor: 'var(--atom-overlay-background) !important',
          borderBottomColor: 'var(--atom-overlay-background) !important',
        },
        '.cm-panels': {
          backgroundColor: 'var(--atom-panel-background)',
          color: 'var(--atom-text-color)',
          borderColor: 'var(--atom-border-color)',
        },
        '.cm-panels .cm-panel': {
          backgroundColor: 'var(--atom-panel-background)',
          color: 'var(--atom-text-color)',
        },
        '.cm-searchMatch': {
          backgroundColor: 'rgba(229, 192, 123, 0.25)',
        },
        '.cm-searchMatch.cm-searchMatch-selected': {
          backgroundColor: 'rgba(82, 139, 255, 0.35)',
        },
        '.cm-foldPlaceholder': {
          backgroundColor: 'var(--atom-hover-background)',
          border: '1px solid var(--atom-border-color)',
          color: 'var(--atom-text-muted)',
        },
      },
      { dark: true },
    );
  }

  function editorDiagnostics(doc: Text, items: LspDiagnostic[]): Diagnostic[] {
    return items.flatMap((item) => {
      if (item.range.start.line >= doc.lines || item.range.end.line >= doc.lines) return [];
      const startLine = doc.line(item.range.start.line + 1);
      const endLine = doc.line(item.range.end.line + 1);
      const from = Math.min(startLine.to, startLine.from + item.range.start.character);
      let to = Math.max(from, Math.min(endLine.to, endLine.from + item.range.end.character));
      if (to === from && from < startLine.to) {
        const token = startLine.text.slice(from - startLine.from).match(/^[\p{L}\p{N}_]+/u)?.[0];
        to = Math.min(startLine.to, from + Math.max(1, token?.length ?? 1));
      }
      return [{
        from,
        to: Math.max(from, to),
        severity: item.severity === 1 ? 'error' : item.severity === 2 ? 'warning' : 'info',
        message: item.message,
        source: item.source,
      } satisfies Diagnostic];
    });
  }

  function diagnosticAt(line: number, character: number): LspDiagnostic | undefined {
    return diagnostics.find((item) => {
      const start = item.range.start;
      const end = item.range.end;
      if (line < start.line || line > end.line) return false;
      if (line === start.line && character < start.character) return false;
      if (line === end.line && character > end.character) return false;
      return true;
    });
  }

  function createView(): void {
    view?.destroy();
    renderedDocumentId = document.id;
    const cfg = get(editorConfig);
    renderedEditorConfigKey = JSON.stringify(cfg);
    const tabSize = Math.max(1, cfg.tabLength || 2);
    const unit = cfg.tabType === 'hard' || (cfg.tabType === 'auto' && !cfg.softTabs)
      ? '\t'
      : ' '.repeat(tabSize);
    const languageExtension =
      document.grammar === 'Go'
        ? go()
        : document.grammar === 'Markdown'
          ? markdown()
          : document.grammar === 'JavaScript' || document.grammar === 'TypeScript'
            ? javascript({ typescript: document.grammar === 'TypeScript' })
            : document.grammar === 'Plain Text' ? [] : simpleLanguage(document.grammar);

    const selection = (() => {
      if (!initialCursor) return undefined;
      const lines = document.content.split('\n');
      const lineIndex = Math.max(0, Math.min(initialCursor.line, Math.max(0, lines.length - 1)));
      const lineText = lines[lineIndex] ?? '';
      const character = Math.max(0, Math.min(initialCursor.character, lineText.length));
      let offset = 0;
      for (let index = 0; index < lineIndex; index += 1) offset += (lines[index]?.length ?? 0) + 1;
      return { anchor: offset + character };
    })();

    view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: document.content,
        selection,
        extensions: [
          basicSetup,
          languageExtension,
          buildAtomTheme(cfg),
          EditorState.tabSize.of(tabSize),
          indentUnit.of(unit),
          cfg.softWrap ? EditorView.lineWrapping : [],
          cfg.showInvisibles ? highlightSpecialChars() : [],
          syntaxHighlighting(activeHighlightStyle),
          textMateDecorationField,
          lintGutter(),
          autocompletion({
            override: [lspCompletions],
            activateOnTyping: true,
            maxRenderedOptions: 80,
          }),
          hoverTooltip(
            async (currentView, position) => {
              const line = currentView.state.doc.lineAt(position);
              const character = position - line.from;
              const diagnostic = diagnosticAt(line.number - 1, character);
              if (diagnostic) {
                return {
                  pos: position,
                  above: true,
                  create() {
                    const dom = globalThis.document.createElement('div');
                    dom.className = 'atom-lsp-hover atom-diagnostic-hover';
                    dom.textContent = `${diagnostic.source ? `${diagnostic.source}: ` : ''}${diagnostic.message}`;
                    return { dom };
                  },
                };
              }
              const content = await onhover(line.number - 1, character);
              if (!content) return null;
              return {
                pos: position,
                above: true,
                create() {
                  const dom = globalThis.document.createElement('div');
                  dom.className = 'atom-lsp-hover';
                  renderHoverMarkdown(dom, content);
                  return { dom };
                },
              };
            },
            { hoverTime: 350 },
          ),
          keymap.of([]),
          EditorView.domEventHandlers({
            mousedown(event, currentView) {
              if (!(event.ctrlKey || event.metaKey) || event.button !== 0) return false;
              const position = currentView.posAtCoords({ x: event.clientX, y: event.clientY });
              if (position === null) return false;
              const line = currentView.state.doc.lineAt(position);
              event.preventDefault();
              ondefinition(line.number - 1, position - line.from);
              return true;
            },
          }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) {
              const external = update.transactions.some((transaction) => transaction.annotation(externalDocumentSync));
              if (!external) onchange(update.state.doc.toString());
              if (textMateTimer) clearTimeout(textMateTimer);
              textMateTimer = setTimeout(() => void applyTextMateGrammar(update.view, document.grammar), 180);
            }
            // Only track intentional caret moves — geometry thrash must not spam session saves.
            if (update.selectionSet || update.docChanged) {
              if (cursorTimer) clearTimeout(cursorTimer);
              cursorTimer = setTimeout(() => reportCursor(update.view), 120);
            }
          }),
        ],
      }),
    });
    view.dispatch(setDiagnostics(view.state, editorDiagnostics(view.state.doc, diagnostics)));
    void applyTextMateGrammar(view, document.grammar);
    view.focus();
    reportCursor(view);
  }

  onMount(createView);
  $: if (view && renderedDocumentId !== document.id) queueMicrotask(createView);
  $: if (view && renderedDocumentId === document.id && view.state.doc.toString() !== document.content) {
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: document.content },
      annotations: externalDocumentSync.of(true),
    });
  }
  $: if (view && renderedThemeRevision !== $themeRevision) {
    renderedThemeRevision = $themeRevision;
    queueMicrotask(createView);
  }
  $: if (view && renderedEditorConfigKey !== JSON.stringify($editorConfig)) {
    queueMicrotask(createView);
  }
  $: if (view && diagnostics) view.dispatch(setDiagnostics(view.state, editorDiagnostics(view.state.doc, diagnostics)));
  $: if (view && navigationTarget && navigationTarget.nonce !== appliedNavigationNonce) {
    appliedNavigationNonce = navigationTarget.nonce;
    const line = view.state.doc.line(Math.min(view.state.doc.lines, navigationTarget.line + 1));
    const anchor = Math.min(line.to, line.from + navigationTarget.character);
    view.dispatch({ selection: { anchor }, effects: EditorView.scrollIntoView(anchor, { y: 'center' }) });
    view.focus();
  }
  onDestroy(() => {
    if (textMateTimer) clearTimeout(textMateTimer);
    if (cursorTimer) clearTimeout(cursorTimer);
    view?.destroy();
  });
</script>

<div class="editor" bind:this={host} aria-label={`Editor for ${document.title}`}></div>

<style>
  .editor {
    min-width: 0;
    min-height: 0;
    height: 100%;
    overflow: hidden;
    background: var(--atom-editor-background);
    /* Promote the editor host so WebView2 can composite it on the GPU. */
    transform: translateZ(0);
    contain: layout style paint;
  }
  .editor :global(.cm-editor) {
    height: 100%;
    transform: translateZ(0);
  }
  .editor :global(.cm-scroller) {
    transform: translateZ(0);
    contain: content;
    overflow: auto;
  }
  .editor :global(.cm-editor.cm-focused) {
    outline: none;
  }

  .editor :global(.cm-lintRange) {
    background-image: none !important;
    padding-bottom: 0;
  }
  .editor :global(.cm-lintRange-error) {
    text-decoration: underline wavy #e05252 !important;
    text-decoration-skip-ink: none;
    text-decoration-thickness: 1px;
    text-underline-offset: 2px;
  }
  .editor :global(.cm-lintRange-warning) {
    text-decoration: underline wavy #e5c07b !important;
    text-decoration-skip-ink: none;
    text-underline-offset: 2px;
  }
  .editor :global(.cm-lintRange-info) {
    text-decoration: underline dotted #61afef !important;
    text-decoration-skip-ink: none;
    text-underline-offset: 2px;
  }
  .editor :global(.cm-diagnostic-error) {
    border-left-color: #e05252;
  }
  .editor :global(.cm-diagnostic-warning) {
    border-left-color: #e5c07b;
  }
  .editor :global(.cm-panel-lint) {
    background: #151920;
    color: #abb2bf;
    border-top: 1px solid #0f1218;
  }

  .editor :global(.cm-tooltip:has(.atom-lsp-hover)) {
    background: #151920;
    border: 1px solid #0f1218;
    padding: 0;
  }
  .editor :global(.atom-lsp-hover) {
    max-width: 620px;
    max-height: 360px;
    overflow: auto;
    padding: 10px 12px;
    background: #151920;
    color: #abb2bf;
    font: 12px/1.55 system-ui, -apple-system, 'Segoe UI', sans-serif;
  }
  .editor :global(.atom-lsp-hover > :first-child) {
    margin-top: 0;
  }
  .editor :global(.atom-lsp-hover > :last-child) {
    margin-bottom: 0;
  }
  .editor :global(.atom-lsp-hover h1),
  .editor :global(.atom-lsp-hover h2),
  .editor :global(.atom-lsp-hover h3),
  .editor :global(.atom-lsp-hover h4),
  .editor :global(.atom-lsp-hover h5),
  .editor :global(.atom-lsp-hover h6) {
    margin: 0.55em 0 0.35em;
    color: #e5c07b;
    font-weight: 600;
    line-height: 1.3;
  }
  .editor :global(.atom-lsp-hover h1) { font-size: 1.25em; }
  .editor :global(.atom-lsp-hover h2) { font-size: 1.15em; }
  .editor :global(.atom-lsp-hover h3) { font-size: 1.05em; }
  .editor :global(.atom-lsp-hover p) {
    margin: 0.4em 0;
  }
  .editor :global(.atom-lsp-hover a) {
    color: #61afef;
    text-decoration: underline;
  }
  .editor :global(.atom-lsp-hover strong) {
    color: #d7dae0;
    font-weight: 600;
  }
  .editor :global(.atom-lsp-hover em) {
    color: #abb2bf;
    font-style: italic;
  }
  .editor :global(.atom-lsp-hover ul),
  .editor :global(.atom-lsp-hover ol) {
    margin: 0.4em 0;
    padding-left: 1.35em;
  }
  .editor :global(.atom-lsp-hover li) {
    margin: 0.15em 0;
  }
  .editor :global(.atom-lsp-hover li + li) {
    margin-top: 0.2em;
  }
  .editor :global(.atom-lsp-hover blockquote) {
    margin: 0.5em 0;
    padding: 0.25em 0 0.25em 0.75em;
    border-left: 3px solid #3f74c5;
    color: #7f848e;
  }
  .editor :global(.atom-lsp-hover hr) {
    border: 0;
    border-top: 1px solid #0f1218;
    margin: 0.75em 0;
  }
  .editor :global(.atom-lsp-hover table) {
    border-collapse: collapse;
    margin: 0.5em 0;
    width: 100%;
    font-size: 11px;
  }
  .editor :global(.atom-lsp-hover th),
  .editor :global(.atom-lsp-hover td) {
    border: 1px solid #0f1218;
    padding: 4px 8px;
    text-align: left;
  }
  .editor :global(.atom-lsp-hover th) {
    background: #1d222e;
    color: #d7dae0;
  }
  .editor :global(.atom-lsp-hover pre) {
    margin: 0.55em 0;
    padding: 8px 10px;
    border: 1px solid #0f1218;
    border-radius: 3px;
    background: #1d222e;
    color: #abb2bf;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-word;
    font: 12px/1.45 Menlo, Consolas, 'DejaVu Sans Mono', monospace;
  }
  .editor :global(.atom-lsp-hover code) {
    padding: 1px 4px;
    border-radius: 2px;
    background: #1d222e;
    color: #98c379;
    font: 12px/1.4 Menlo, Consolas, 'DejaVu Sans Mono', monospace;
  }
  .editor :global(.atom-lsp-hover pre code) {
    padding: 0;
    background: transparent;
    color: #abb2bf;
  }
  .editor :global(.atom-lsp-hover img) {
    max-width: 100%;
    height: auto;
  }
</style>
