import { get } from 'svelte/store';
import { atomNative } from '../tauri';
import { installedExtensions } from './registry';
import { TextMateTokenizer, warmOniguruma } from './tokenization';

let warmPromise: Promise<void> | undefined;

const PRIORITY_SCOPES = [
  'source.ts',
  'source.tsx',
  'source.js',
  'source.jsx',
  'source.json',
  'source.python',
  'source.rust',
  'source.go',
  'source.css',
  'text.html.markdown',
  'text.html.basic',
  'source.yaml',
];

/**
 * Background warm-up so the first file open doesn't pay the full WASM + grammar cost.
 * Safe to call multiple times; only runs once.
 */
export function preloadEditorRuntime(): Promise<void> {
  if (warmPromise) return warmPromise;
  warmPromise = (async () => {
    try {
      // Start WASM download immediately, even before extension list is ready.
      void warmOniguruma();

      const tokenizer = await TextMateTokenizer.create(async (scopeName) => {
        const contribution = get(installedExtensions)
          .flatMap((extension) => extension.grammars)
          .find((grammar) => grammar.scopeName === scopeName && grammar.resourceId);
        if (!contribution?.resourceId) return null;
        return {
          scopeName,
          content: await atomNative.readExtensionResource(contribution.resourceId),
          format: contribution.path.toLowerCase().endsWith('.json') ? 'json' : 'plist',
        };
      });

      // Prefer scopes that actually exist in installed / built-in packs.
      const available = new Set(
        get(installedExtensions).flatMap((extension) => extension.grammars.map((g) => g.scopeName)),
      );
      const scopes = PRIORITY_SCOPES.filter((scope) => available.has(scope));
      // Warm a few in parallel without blocking the UI thread for long.
      for (let i = 0; i < scopes.length; i += 3) {
        await Promise.all(
          scopes.slice(i, i + 3).map(async (scope) => {
            try {
              await tokenizer.loadGrammar(scope);
            } catch {
              // Optional warm-up
            }
          }),
        );
      }
    } catch {
      // Preload failures must never block the editor.
    }
  })();
  return warmPromise;
}
