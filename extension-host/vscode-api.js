'use strict';

/**
 * Minimal vscode API surface for Atom Tauri's extension host MVP.
 * Unsupported APIs throw clear errors instead of silently no-oping.
 */

function unsupported(api) {
  const error = new Error(
    `vscode.${api} is not implemented in Atom Tauri extension host MVP. ` +
      'Only commands, window messages, basic workspace folders/configuration, Uri, EventEmitter, and Disposable are available.',
  );
  error.name = 'AtomUnsupportedApiError';
  error.code = 'VSCODE_API_UNSUPPORTED';
  throw error;
}

class Disposable {
  constructor(callOnDispose) {
    this._callOnDispose = callOnDispose;
    this._disposed = false;
  }
  dispose() {
    if (this._disposed) return;
    this._disposed = true;
    try {
      if (typeof this._callOnDispose === 'function') this._callOnDispose();
    } catch {
      // ignore disposer failures
    }
  }
  static from(...disposables) {
    return new Disposable(() => {
      for (const item of disposables) {
        try {
          item?.dispose?.();
        } catch {
          // ignore
        }
      }
    });
  }
}

class EventEmitter {
  constructor() {
    this._listeners = new Set();
  }
  get event() {
    return (listener, thisArgs, disposables) => {
      const bound = thisArgs ? listener.bind(thisArgs) : listener;
      this._listeners.add(bound);
      const disposable = new Disposable(() => this._listeners.delete(bound));
      if (Array.isArray(disposables)) disposables.push(disposable);
      return disposable;
    };
  }
  fire(data) {
    for (const listener of [...this._listeners]) {
      try {
        listener(data);
      } catch (error) {
        console.error('[atom-extension-host] event listener failed', error);
      }
    }
  }
  dispose() {
    this._listeners.clear();
  }
}

class Uri {
  constructor(scheme, path, fsPath) {
    this.scheme = scheme;
    this.path = path;
    this.fsPath = fsPath ?? path;
  }
  static file(path) {
    const normalized = String(path).replace(/\\/g, '/');
    return new Uri('file', normalized, String(path));
  }
  static parse(value) {
    const text = String(value);
    if (text.startsWith('file:')) {
      let path = text.replace(/^file:\/\//i, '');
      if (/^\/[A-Za-z]:/.test(path)) path = path.slice(1);
      path = decodeURIComponent(path).replace(/\//g, require('path').sep);
      return Uri.file(path);
    }
    return new Uri('unknown', text, text);
  }
  toString() {
    if (this.scheme === 'file') {
      const path = this.fsPath.replace(/\\/g, '/');
      return path.startsWith('/') ? `file://${path}` : `file:///${path}`;
    }
    return `${this.scheme}:${this.path}`;
  }
}

function createApi(host) {
  const commands = new Map();
  const outputChannels = new Map();

  const api = {
    version: '1.85.0-atom-partial',
    commands: {
      registerCommand(command, callback) {
        if (typeof command !== 'string' || typeof callback !== 'function') {
          throw new Error('registerCommand requires (command: string, callback: Function)');
        }
        commands.set(command, callback);
        host.notify('host/registerCommand', {
          extensionId: host.currentExtensionId,
          command,
          title: command,
        });
        return new Disposable(() => {
          if (commands.get(command) === callback) commands.delete(command);
        });
      },
      async executeCommand(command, ...args) {
        const handler = commands.get(command);
        if (!handler) {
          // Ask parent/editor for built-in commands in a later slice.
          throw new Error(`Command not found: ${command}`);
        }
        return handler(...args);
      },
      getCommands() {
        return Promise.resolve([...commands.keys()]);
      },
    },
    window: {
      showInformationMessage(message, ..._items) {
        host.notify('host/showMessage', {
          type: 'info',
          message: String(message ?? ''),
          extensionId: host.currentExtensionId,
        });
        return Promise.resolve(undefined);
      },
      showWarningMessage(message, ..._items) {
        host.notify('host/showMessage', {
          type: 'warning',
          message: String(message ?? ''),
          extensionId: host.currentExtensionId,
        });
        return Promise.resolve(undefined);
      },
      showErrorMessage(message, ..._items) {
        host.notify('host/showMessage', {
          type: 'error',
          message: String(message ?? ''),
          extensionId: host.currentExtensionId,
        });
        return Promise.resolve(undefined);
      },
      createOutputChannel(name) {
        const channelName = String(name || 'extension');
        const channel = {
          name: channelName,
          append(value) {
            host.notify('host/log', {
              level: 'info',
              message: `[${channelName}] ${String(value)}`,
              extensionId: host.currentExtensionId,
            });
          },
          appendLine(value) {
            this.append(`${String(value)}\n`);
          },
          clear() {},
          show() {},
          hide() {},
          dispose() {
            outputChannels.delete(channelName);
          },
        };
        outputChannels.set(channelName, channel);
        return channel;
      },
      get activeTextEditor() {
        return undefined;
      },
      showTextDocument() {
        return unsupported('window.showTextDocument');
      },
      createStatusBarItem() {
        return unsupported('window.createStatusBarItem');
      },
      createTreeView() {
        return unsupported('window.createTreeView');
      },
      createWebviewPanel() {
        return unsupported('window.createWebviewPanel');
      },
      withProgress(_options, task) {
        return Promise.resolve(typeof task === 'function' ? task({ report() {} }) : undefined);
      },
    },
    workspace: {
      get workspaceFolders() {
        return host.workspaceFolders;
      },
      get name() {
        return host.workspaceFolders?.[0]?.name;
      },
      get workspaceFile() {
        return undefined;
      },
      get textDocuments() {
        return [];
      },
      getConfiguration(section) {
        return {
          get(key, defaultValue) {
            const full = section ? `${section}.${key}` : key;
            if (Object.prototype.hasOwnProperty.call(host.configuration, full)) {
              return host.configuration[full];
            }
            return defaultValue;
          },
          has() {
            return false;
          },
          inspect() {
            return undefined;
          },
          update() {
            return Promise.resolve();
          },
        };
      },
      onDidChangeConfiguration: new EventEmitter().event,
      onDidOpenTextDocument: new EventEmitter().event,
      onDidCloseTextDocument: new EventEmitter().event,
      onDidChangeTextDocument: new EventEmitter().event,
      onDidSaveTextDocument: new EventEmitter().event,
      openTextDocument() {
        return unsupported('workspace.openTextDocument');
      },
      applyEdit() {
        return unsupported('workspace.applyEdit');
      },
      fs: new Proxy(
        {},
        {
          get() {
            return unsupported('workspace.fs');
          },
        },
      ),
    },
    languages: new Proxy(
      {},
      {
        get(_t, prop) {
          return () => unsupported(`languages.${String(prop)}`);
        },
      },
    ),
    extensions: {
      get all() {
        return host.extensionRecords;
      },
      getExtension(id) {
        return host.extensionRecords.find((item) => item.id === id);
      },
      onDidChange: new EventEmitter().event,
    },
    env: {
      appName: 'Atom Tauri',
      appRoot: '',
      language: 'en',
      machineId: 'atom-tauri',
      sessionId: `session-${process.pid}`,
      uriScheme: 'atom',
      clipboard: {
        readText: () => Promise.resolve(''),
        writeText: () => Promise.resolve(),
      },
    },
    Uri,
    Disposable,
    EventEmitter,
    // Internals used by the host bootstrap
    __atom: {
      commands,
      Disposable,
    },
  };

  return api;
}

module.exports = {
  createApi,
  Disposable,
  EventEmitter,
  Uri,
  unsupported,
};
