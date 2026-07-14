import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  closeTabNode,
  moveTabNode,
  nextTabId,
  panesIn,
  pushClosedTab,
  removePaneNode,
  resizeAxisNode,
  splitPaneNode,
} from '../src/lib/pane-ops.ts';

/** Mirrors src/lib/extensions/icons.ts decodeFontCharacter for pure unit testing. */
function decodeFontCharacter(value) {
  if (!value) return undefined;
  const escaped = value.match(/^\\([uU]?[0-9a-fA-F]{3,6})$/);
  if (escaped) {
    const hex = escaped[1].replace(/^[uU]/, '');
    const code = Number.parseInt(hex, 16);
    if (!Number.isNaN(code)) return String.fromCodePoint(code);
  }
  if (value.length === 1) return value;
  return value;
}

function pane(id, tabs, active = tabs[0] ?? '') {
  return {
    kind: 'pane',
    id,
    tabs: tabs.map((documentId) => ({ id: `tab-${documentId}`, documentId })),
    activeTabId: active ? `tab-${active}` : '',
  };
}

describe('pane-ops', () => {
  it('splits a pane into a horizontal axis with shared buffer tabs', () => {
    const source = pane('main', ['a', 'b'], 'a');
    const result = splitPaneNode(source, 'main', 'horizontal', () => 'fixed');
    assert.ok(result);
    assert.equal(result.tree.kind, 'axis');
    assert.equal(result.tree.orientation, 'horizontal');
    assert.deepEqual(result.tree.sizes, [0.5, 0.5]);
    assert.equal(panesIn(result.tree).length, 2);
    const created = panesIn(result.tree).find((item) => item.id === result.newPaneId);
    assert.equal(created?.tabs[0]?.documentId, 'a');
  });

  it('removes a pane and collapses single-child axes', () => {
    const tree = {
      kind: 'axis',
      id: 'axis-1',
      orientation: 'horizontal',
      sizes: [0.4, 0.6],
      children: [pane('left', ['a']), pane('right', ['b'])],
    };
    const updated = removePaneNode(tree, 'right');
    assert.ok(updated);
    assert.equal(updated.kind, 'pane');
    assert.equal(updated.id, 'left');
  });

  it('resizes adjacent axis children while keeping total weight', () => {
    const tree = {
      kind: 'axis',
      id: 'axis-1',
      orientation: 'horizontal',
      sizes: [0.5, 0.5],
      children: [pane('left', ['a']), pane('right', ['b'])],
    };
    const updated = resizeAxisNode(tree, 'axis-1', 0, 0.7, 0.3);
    assert.equal(updated.kind, 'axis');
    const total = updated.sizes[0] + updated.sizes[1];
    assert.ok(Math.abs(total - 1) < 1e-9);
    assert.ok(updated.sizes[0] > updated.sizes[1]);
  });

  it('reorders tabs inside the same pane', () => {
    const source = pane('main', ['a', 'b', 'c'], 'a');
    const moved = moveTabNode(source, 'tab-c', 'main', 'tab-a');
    assert.ok(moved);
    assert.equal(moved.kind, 'pane');
    assert.deepEqual(moved.tabs.map((tab) => tab.documentId), ['c', 'a', 'b']);
    assert.equal(moved.activeTabId, 'tab-c');
  });

  it('moves tabs between panes and deduplicates document tabs', () => {
    const tree = {
      kind: 'axis',
      id: 'axis-1',
      orientation: 'horizontal',
      sizes: [0.5, 0.5],
      children: [pane('left', ['a', 'b'], 'b'), pane('right', ['c'], 'c')],
    };
    const moved = moveTabNode(tree, 'tab-b', 'right');
    assert.ok(moved);
    const left = panesIn(moved).find((item) => item.id === 'left');
    const right = panesIn(moved).find((item) => item.id === 'right');
    assert.deepEqual(left?.tabs.map((tab) => tab.documentId), ['a']);
    assert.deepEqual(right?.tabs.map((tab) => tab.documentId), ['c', 'b']);
  });

  it('closes tabs and reports remaining document references', () => {
    const tree = {
      kind: 'axis',
      id: 'axis-1',
      orientation: 'horizontal',
      sizes: [0.5, 0.5],
      children: [pane('left', ['a'], 'a'), pane('right', ['a'], 'a')],
    };
    const first = closeTabNode(tree, 'tab-a');
    assert.equal(first.closedDocumentId, 'a');
    assert.equal(first.remainingReferences, 1);
  });

  it('cycles tab ids and tracks closed-tab history', () => {
    const current = pane('main', ['a', 'b', 'c'], 'b');
    assert.equal(nextTabId(current, 1), 'tab-c');
    assert.equal(nextTabId(current, -1), 'tab-a');
    const stack = pushClosedTab([], { path: 'C:\\a.ts', title: 'a.ts', grammar: 'TypeScript', modified: false });
    const again = pushClosedTab(stack, { path: 'C:\\a.ts', title: 'a.ts', grammar: 'TypeScript', modified: true, content: 'x' });
    assert.equal(again.length, 1);
    assert.equal(again[0].modified, true);
  });
});

describe('icon font decoding', () => {
  it('decodes VS Code fontCharacter escapes used by Seti', () => {
    assert.equal(decodeFontCharacter('\\E001'), String.fromCodePoint(0xe001));
    assert.equal(decodeFontCharacter('\\E0A9'), String.fromCodePoint(0xe0a9));
    assert.equal(decodeFontCharacter('A'), 'A');
  });
});
