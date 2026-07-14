'use strict';

/**
 * Atom Tauri extension host bootstrap.
 * Speaks newline-delimited JSON-RPC on stdin/stdout.
 * Loads extension main modules only through a patched require that maps "vscode"
 * to our controlled API and rejects native .node addons.
 */

const fs = require('fs');
const path = require('path');
const Module = require('module');
const { createApi, Disposable } = require('./vscode-api');

const PROTOCOL_VERSION = 1;

/** @type {Map<string, any>} */
const extensions = new Map();
/** @type {Map<string, { activate?: Function, deactivate?: Function, context?: any }>} */
const activated = new Map();
/** @type {Map<number, { resolve: Function, reject: Function }>} */
const pending = new Map();

const hostState = {
  currentExtensionId: '',
  workspaceFolders: undefined,
  configuration: {},
  extensionRecords: [],
  notify(method, params) {
    write({ jsonrpc: '2.0', method, params });
  },
  request(method, params) {
    // Host-initiated requests are not needed for the MVP.
    return Promise.resolve(null);
  },
};

const vscodeApi = createApi(hostState);

// Intercept require('vscode') and block native modules.
const originalResolveFilename = Module._resolveFilename;
Module._resolveFilename = function patchedResolve(request, parent, isMain, options) {
  if (request === 'vscode') {
    return path.join(__dirname, 'vscode-api-shim.js');
  }
  return originalResolveFilename.call(this, request, parent, isMain, options);
};

const originalNodeLoader = Module._extensions['.node'];
Module._extensions['.node'] = function rejectNative(module, filename) {
  const error = new Error(
    `Native module blocked by Atom extension host: ${filename}. Native addons are not allowed in the MVP.`,
  );
  error.code = 'ATOM_NATIVE_MODULE_BLOCKED';
  throw error;
};
// Keep a reference so tests can restore if needed.
void originalNodeLoader;

// Live API object consumed by vscode-api-shim.js via require('vscode').
globalThis.__atomVscodeApi = vscodeApi;

function write(message) {
  try {
    process.stdout.write(`${JSON.stringify(message)}\n`);
  } catch {
    // ignore broken pipe during shutdown
  }
}

function respond(id, result) {
  write({ jsonrpc: '2.0', id, result: result === undefined ? null : result });
}

function respondError(id, code, message) {
  write({
    jsonrpc: '2.0',
    id,
    error: { code, message: String(message) },
  });
}

function log(level, message, extensionId) {
  hostState.notify('host/log', { level, message: String(message), extensionId });
}

function createContext(descriptor) {
  const subscriptions = [];
  const storage = new Map();
  const globalStorage = new Map();
  return {
    subscriptions,
    extensionPath: descriptor.extensionPath,
    extensionUri: vscodeApi.Uri.file(descriptor.extensionPath),
    extensionMode: 1, // Production
    globalState: {
      get(key, defaultValue) {
        return storage.has(key) ? storage.get(key) : defaultValue;
      },
      update(key, value) {
        storage.set(key, value);
        return Promise.resolve();
      },
      keys() {
        return [...storage.keys()];
      },
    },
    workspaceState: {
      get(key, defaultValue) {
        return globalStorage.has(key) ? globalStorage.get(key) : defaultValue;
      },
      update(key, value) {
        globalStorage.set(key, value);
        return Promise.resolve();
      },
      keys() {
        return [...globalStorage.keys()];
      },
    },
    asAbsolutePath(relative) {
      return path.join(descriptor.extensionPath, relative);
    },
    storageUri: undefined,
    globalStorageUri: undefined,
    logUri: undefined,
    extension: {
      id: descriptor.id,
      extensionPath: descriptor.extensionPath,
      isActive: false,
      packageJSON: descriptor.packageJSON || {},
      exports: undefined,
    },
  };
}

function shouldActivateEager(descriptor) {
  const events = descriptor.activationEvents || [];
  if (!events.length) return true;
  return events.some((event) =>
    event === '*' ||
    event === 'onStartupFinished' ||
    event === 'workspaceContains:**/*' ||
    event.startsWith('workspaceContains:'),
  );
}

function loadExtensionModule(descriptor) {
  const mainPath = path.resolve(descriptor.extensionPath, descriptor.main.replace(/^\.\//, ''));
  const candidates = [mainPath, `${mainPath}.js`, path.join(mainPath, 'index.js')];
  const resolved = candidates.find((candidate) => fs.existsSync(candidate) && fs.statSync(candidate).isFile());
  if (!resolved) {
    throw new Error(`Extension main not found for ${descriptor.id}: ${descriptor.main}`);
  }
  // Ensure relative requires resolve from the extension directory.
  const resolvedDir = path.dirname(resolved);
  const originalPaths = Module._nodeModulePaths;
  // Clear require cache for hot reload friendliness within one host lifetime.
  delete require.cache[require.resolve(resolved)];
  hostState.currentExtensionId = descriptor.id;
  try {
    // eslint-disable-next-line import/no-dynamic-require, global-require
    return require(resolved);
  } finally {
    hostState.currentExtensionId = '';
    void originalPaths;
    void resolvedDir;
  }
}

async function activateExtension(extensionId) {
  const descriptor = extensions.get(extensionId);
  if (!descriptor) {
    throw new Error(`Unknown extension: ${extensionId}`);
  }
  if (activated.has(extensionId)) {
    return { alreadyActive: true, extensionId };
  }
  if (!descriptor.enabled) {
    throw new Error(`Extension is disabled: ${extensionId}`);
  }

  hostState.currentExtensionId = extensionId;
  const context = createContext(descriptor);
  let exportsValue;
  try {
    const mod = loadExtensionModule(descriptor);
    const activate = typeof mod?.activate === 'function' ? mod.activate : typeof mod === 'function' ? mod : null;
    if (!activate) {
      throw new Error(`Extension ${extensionId} does not export activate()`);
    }
    exportsValue = await Promise.resolve(activate(context));
    context.extension.isActive = true;
    context.extension.exports = exportsValue;
    activated.set(extensionId, {
      activate,
      deactivate: typeof mod?.deactivate === 'function' ? mod.deactivate : undefined,
      context,
      exports: exportsValue,
    });
    hostState.notify('host/activated', {
      extensionId,
      displayName: descriptor.displayName,
    });
    log('info', `Activated ${extensionId}`, extensionId);
    return { activated: true, extensionId };
  } catch (error) {
    // Dispose partial subscriptions
    for (const item of context.subscriptions.splice(0)) {
      try {
        item?.dispose?.();
      } catch {
        // ignore
      }
    }
    hostState.notify('host/error', {
      extensionId,
      message: error?.message || String(error),
      stack: error?.stack,
    });
    throw error;
  } finally {
    hostState.currentExtensionId = '';
  }
}

async function activateEligible() {
  const results = [];
  for (const [id, descriptor] of extensions) {
    if (!descriptor.enabled || !descriptor.main) continue;
    if (!shouldActivateEager(descriptor)) continue;
    try {
      results.push(await activateExtension(id));
    } catch (error) {
      results.push({ extensionId: id, error: error?.message || String(error) });
    }
  }
  return { results };
}

async function executeCommand(command, args) {
  // Lazy-activate extensions that declared onCommand:command
  for (const [id, descriptor] of extensions) {
    if (activated.has(id)) continue;
    const events = descriptor.activationEvents || [];
    if (events.includes(`onCommand:${command}`) || events.includes('*')) {
      try {
        await activateExtension(id);
      } catch (error) {
        log('error', `Lazy activation failed for ${id}: ${error?.message || error}`, id);
      }
    }
  }
  const list = args === undefined || args === null ? [] : Array.isArray(args) ? args : [args];
  return vscodeApi.commands.executeCommand(command, ...list);
}

async function handleRequest(method, params) {
  switch (method) {
    case 'initialize': {
      if (params?.protocolVersion !== PROTOCOL_VERSION) {
        throw new Error(`Unsupported protocol version: ${params?.protocolVersion}`);
      }
      extensions.clear();
      activated.clear();
      const folder = params?.workspaceFolder;
      hostState.workspaceFolders = folder
        ? [
            {
              uri: vscodeApi.Uri.file(folder),
              name: path.basename(folder),
              index: 0,
            },
          ]
        : undefined;
      hostState.extensionRecords = [];
      for (const item of params?.extensions || []) {
        if (!item?.id || !item?.main || !item?.extensionPath) continue;
        const descriptor = {
          id: item.id,
          displayName: item.displayName || item.id,
          version: item.version || '0.0.0',
          extensionPath: item.extensionPath,
          main: item.main,
          activationEvents: item.activationEvents || [],
          enabled: item.enabled !== false,
          packageJSON: item.packageJSON || {},
        };
        extensions.set(descriptor.id, descriptor);
        hostState.extensionRecords.push({
          id: descriptor.id,
          extensionPath: descriptor.extensionPath,
          isActive: false,
          packageJSON: descriptor.packageJSON,
          exports: undefined,
        });
      }
      log('info', `Host initialized with ${extensions.size} executable extension(s)`);
      return {
        protocolVersion: PROTOCOL_VERSION,
        extensionCount: extensions.size,
        pid: process.pid,
      };
    }
    case 'activateEligible':
      return activateEligible();
    case 'activateExtension':
      return activateExtension(params?.extensionId);
    case 'executeCommand':
      return executeCommand(params?.command, params?.args);
    case 'shutdown': {
      for (const [id, entry] of activated) {
        try {
          if (typeof entry.deactivate === 'function') {
            hostState.currentExtensionId = id;
            await Promise.resolve(entry.deactivate());
          }
          for (const item of entry.context?.subscriptions || []) {
            try {
              item?.dispose?.();
            } catch {
              // ignore
            }
          }
        } catch (error) {
          log('error', `Deactivate failed for ${id}: ${error?.message || error}`, id);
        } finally {
          hostState.currentExtensionId = '';
        }
      }
      activated.clear();
      setTimeout(() => process.exit(0), 10);
      return { ok: true };
    }
    default:
      throw new Error(`Unknown method: ${method}`);
  }
}

function onMessage(message) {
  if (!message || typeof message !== 'object') return;
  const { id, method, params } = message;
  if (method && id !== undefined && id !== null) {
    Promise.resolve()
      .then(() => handleRequest(method, params || {}))
      .then((result) => respond(id, result))
      .catch((error) => respondError(id, -32000, error?.message || String(error)));
    return;
  }
  if (method === 'shutdown') {
    void handleRequest('shutdown', params || {});
  }
}

let buffer = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (chunk) => {
  buffer += chunk;
  let index;
  while ((index = buffer.indexOf('\n')) >= 0) {
    const line = buffer.slice(0, index).trim();
    buffer = buffer.slice(index + 1);
    if (!line) continue;
    try {
      onMessage(JSON.parse(line));
    } catch (error) {
      log('error', `Invalid host message: ${error?.message || error}`);
    }
  }
});

process.stdin.on('end', () => {
  process.exit(0);
});

process.on('uncaughtException', (error) => {
  log('error', `Uncaught exception: ${error?.stack || error?.message || error}`);
});
process.on('unhandledRejection', (reason) => {
  log('error', `Unhandled rejection: ${reason?.stack || reason}`);
});

log('info', `Atom extension host ready (pid ${process.pid})`);
