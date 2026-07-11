import { loadWASM, createOnigScanner, createOnigString } from 'vscode-oniguruma';
import { INITIAL, Registry, parseRawGrammar, type IGrammar, type IRawGrammar, type StateStack } from 'vscode-textmate';
import onigurumaWasmUrl from 'vscode-oniguruma/release/onig.wasm?url';

export interface GrammarResource {
  scopeName: string;
  content: string;
  format: 'json' | 'plist';
}

export interface ScopedToken {
  startIndex: number;
  endIndex: number;
  scopes: string[];
}

export interface TokenizedLine {
  tokens: ScopedToken[];
  ruleStack: StateStack;
  stoppedEarly: boolean;
}

export type GrammarResourceLoader = (scopeName: string) => Promise<GrammarResource | null>;

const MAX_LINE_LENGTH = 20_000;
const TOKENIZE_TIME_LIMIT_MS = 50;
let onigurumaInitialization: Promise<void> | undefined;
const grammarCache = new Map<string, IGrammar | null>();

/** Kick off Oniguruma WASM fetch early (called from app preload). */
export function warmOniguruma(): Promise<void> {
  return initializeOniguruma();
}

async function initializeOniguruma(): Promise<void> {
  if (!onigurumaInitialization) {
    onigurumaInitialization = fetch(onigurumaWasmUrl)
      .then(response => {
        if (!response.ok) throw new Error(`Unable to load Oniguruma WASM (${response.status})`);
        return response.arrayBuffer();
      })
      .then(bytes => loadWASM(bytes));
  }
  return onigurumaInitialization;
}

export class TextMateTokenizer {
  readonly #registry: Registry;

  private constructor(loadGrammar: GrammarResourceLoader) {
    this.#registry = new Registry({
      onigLib: Promise.resolve({ createOnigScanner, createOnigString }),
      loadGrammar: async scopeName => {
        const resource = await loadGrammar(scopeName);
        if (!resource) return null;
        return parseRawGrammar(resource.content, resource.format === 'json' ? `${scopeName}.json` : `${scopeName}.plist`);
      }
    });
  }

  static async create(loadGrammar: GrammarResourceLoader): Promise<TextMateTokenizer> {
    await initializeOniguruma();
    return new TextMateTokenizer(loadGrammar);
  }

  async loadGrammar(scopeName: string): Promise<IGrammar | null> {
    if (grammarCache.has(scopeName)) return grammarCache.get(scopeName) ?? null;
    const grammar = await this.#registry.loadGrammar(scopeName);
    grammarCache.set(scopeName, grammar);
    return grammar;
  }

  tokenizeLine(grammar: IGrammar, line: string, previousRuleStack: StateStack = INITIAL): TokenizedLine {
    if (line.length > MAX_LINE_LENGTH) {
      return {
        tokens: [{ startIndex: 0, endIndex: line.length, scopes: [] }],
        ruleStack: previousRuleStack,
        stoppedEarly: true
      };
    }
    const result = grammar.tokenizeLine(line, previousRuleStack, TOKENIZE_TIME_LIMIT_MS);
    return {
      tokens: result.tokens.map(token => ({
        startIndex: token.startIndex,
        endIndex: token.endIndex,
        scopes: [...token.scopes]
      })),
      ruleStack: result.ruleStack,
      stoppedEarly: result.stoppedEarly
    };
  }
}

export type { IRawGrammar };

