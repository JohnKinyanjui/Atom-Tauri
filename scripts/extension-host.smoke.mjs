/**
 * Smoke-test the Node extension host bootstrap without Tauri.
 * Spawns bootstrap.js, initializes the fixture extension, executes atomHello.sayHello.
 */
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const bootstrap = path.join(root, 'extension-host', 'bootstrap.js');
const fixture = path.join(root, 'tests', 'fixtures', 'extensions', 'atom-hello-command');

const child = spawn(process.execPath, [bootstrap], {
  stdio: ['pipe', 'pipe', 'pipe'],
  env: { ...process.env, ATOM_EXTENSION_HOST: '1', NODE_NO_WARNINGS: '1' },
});

let buffer = '';
const messages = [];
let nextId = 1;
const pending = new Map();

function send(method, params = {}) {
  const id = nextId++;
  const payload = JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n';
  child.stdin.write(payload);
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error(`timeout waiting for ${method}`));
    }, 10000);
    pending.set(id, {
      resolve: (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      reject: (error) => {
        clearTimeout(timer);
        reject(error);
      },
    });
  });
}

child.stdout.setEncoding('utf8');
child.stdout.on('data', (chunk) => {
  buffer += chunk;
  let index;
  while ((index = buffer.indexOf('\n')) >= 0) {
    const line = buffer.slice(0, index).trim();
    buffer = buffer.slice(index + 1);
    if (!line) continue;
    try {
      const message = JSON.parse(line);
      messages.push(message);
      if (message.id != null && pending.has(message.id)) {
        const entry = pending.get(message.id);
        pending.delete(message.id);
        if (message.error) entry.reject(new Error(message.error.message || 'host error'));
        else entry.resolve(message.result);
      }
    } catch {
      // ignore
    }
  }
});

child.stderr.on('data', (chunk) => {
  process.stderr.write(chunk);
});

try {
  const init = await send('initialize', {
    protocolVersion: 1,
    workspaceFolder: root,
    extensions: [
      {
        id: 'atom-tauri.atom-hello-command',
        displayName: 'Atom Hello Command',
        version: '0.1.0',
        extensionPath: fixture,
        main: './extension.js',
        activationEvents: ['onStartupFinished', 'onCommand:atomHello.sayHello'],
        enabled: true,
      },
    ],
  });
  assert.equal(init.protocolVersion, 1);
  assert.equal(init.extensionCount, 1);

  const activated = await send('activateEligible', { reason: 'startup' });
  assert.ok(Array.isArray(activated.results));
  assert.ok(activated.results.some((item) => item.extensionId === 'atom-tauri.atom-hello-command' && item.activated));

  const result = await send('executeCommand', { command: 'atomHello.sayHello', args: [] });
  assert.equal(result.ok, true);

  const registered = messages.some(
    (message) => message.method === 'host/registerCommand' && message.params?.command === 'atomHello.sayHello',
  );
  assert.ok(registered, 'expected host/registerCommand notification');

  const info = messages.some(
    (message) => message.method === 'host/showMessage' && String(message.params?.message || '').includes('Hello from the Atom extension host'),
  );
  assert.ok(info, 'expected showInformationMessage notification');

  await send('shutdown', {});
  console.log('extension-host smoke: ok');
  process.exit(0);
} catch (error) {
  console.error('extension-host smoke failed:', error);
  child.kill('SIGTERM');
  process.exit(1);
}
