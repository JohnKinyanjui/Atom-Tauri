import type { Pane, PaneNode, Tab } from './models.ts';

export interface ClosedTabEntry {
  path: string;
  title: string;
  grammar: string;
  modified: boolean;
  content?: string;
  sourcePaneId?: string;
}

export function panesIn(node: PaneNode): Pane[] {
  return node.kind === 'pane' ? [node] : node.children.flatMap(panesIn);
}

export function paneById(node: PaneNode, id: string): Pane | undefined {
  return panesIn(node).find((pane) => pane.id === id);
}

export function mapPane(node: PaneNode, id: string, update: (pane: Pane) => Pane): PaneNode {
  if (node.kind === 'pane') return node.id === id ? update(node) : node;
  return { ...node, children: node.children.map((child) => mapPane(child, id, update)) };
}

export function normalizeSizes(sizes: number[], length: number): number[] {
  if (length <= 0) return [];
  if (sizes.length !== length) return Array.from({ length }, () => 1 / length);
  const total = sizes.reduce((sum, value) => sum + Math.max(0.01, value), 0);
  return sizes.map((value) => Math.max(0.01, value) / total);
}

export function splitPaneNode(
  tree: PaneNode,
  paneId: string,
  orientation: 'horizontal' | 'vertical',
  createId: () => string = () => crypto.randomUUID(),
): { tree: PaneNode; newPaneId: string } | undefined {
  const source = paneById(tree, paneId);
  if (!source) return undefined;
  const activeTab = source.tabs.find((tab) => tab.id === source.activeTabId);
  const newPane: Pane = {
    kind: 'pane',
    id: `pane-${createId()}`,
    tabs: activeTab ? [{ id: `tab-${createId()}`, documentId: activeTab.documentId }] : [],
    activeTabId: '',
  };
  if (newPane.tabs[0]) newPane.activeTabId = newPane.tabs[0].id;

  const replace = (node: PaneNode): PaneNode => {
    if (node.kind === 'pane') {
      if (node.id !== paneId) return node;
      return {
        kind: 'axis',
        id: `axis-${createId()}`,
        orientation,
        children: [node, newPane],
        sizes: [0.5, 0.5],
      };
    }
    return { ...node, children: node.children.map(replace) };
  };

  return { tree: replace(tree), newPaneId: newPane.id };
}

export function removePaneNode(tree: PaneNode, paneId: string): PaneNode | undefined {
  if (panesIn(tree).length <= 1 || !paneById(tree, paneId)) return undefined;
  const remove = (node: PaneNode): PaneNode | null => {
    if (node.kind === 'pane') return node.id === paneId ? null : node;
    const retained = node.children.flatMap((child, index) => {
      const result = remove(child);
      return result ? [{ child: result, size: node.sizes[index] ?? 1 }] : [];
    });
    if (retained.length === 0) return null;
    if (retained.length === 1) return retained[0].child;
    const total = retained.reduce((sum, item) => sum + item.size, 0) || retained.length;
    return {
      ...node,
      children: retained.map((item) => item.child),
      sizes: retained.map((item) => item.size / total),
    };
  };
  return remove(tree) ?? undefined;
}

export function resizeAxisNode(
  tree: PaneNode,
  axisId: string,
  index: number,
  first: number,
  second: number,
): PaneNode {
  const update = (node: PaneNode): PaneNode => {
    if (node.kind === 'pane') return node;
    if (node.id === axisId && index >= 0 && index + 1 < node.children.length) {
      const sizes = [...node.sizes];
      sizes[index] = Math.max(0.05, first);
      sizes[index + 1] = Math.max(0.05, second);
      const pair = sizes[index] + sizes[index + 1];
      const originalPair = (node.sizes[index] ?? 0.5) + (node.sizes[index + 1] ?? 0.5);
      const scale = originalPair / pair;
      sizes[index] *= scale;
      sizes[index + 1] *= scale;
      return { ...node, sizes: normalizeSizes(sizes, node.children.length) };
    }
    return { ...node, children: node.children.map(update) };
  };
  return update(tree);
}

/** Move a tab between panes or reorder within a pane. beforeTabId inserts before that tab; omit to append. */
export function moveTabNode(
  tree: PaneNode,
  tabId: string,
  targetPaneId: string,
  beforeTabId?: string,
): PaneNode | undefined {
  const source = panesIn(tree).find((pane) => pane.tabs.some((tab) => tab.id === tabId));
  const target = paneById(tree, targetPaneId);
  const tab = source?.tabs.find((candidate) => candidate.id === tabId);
  if (!source || !target || !tab) return undefined;

  if (source.id === target.id) {
    const without = source.tabs.filter((candidate) => candidate.id !== tabId);
    let insertAt = without.length;
    if (beforeTabId) {
      const beforeIndex = without.findIndex((candidate) => candidate.id === beforeTabId);
      if (beforeIndex >= 0) insertAt = beforeIndex;
    }
    const tabs = [...without.slice(0, insertAt), tab, ...without.slice(insertAt)];
    if (tabs.every((candidate, index) => candidate.id === source.tabs[index]?.id)) return tree;
    return mapPane(tree, source.id, (pane) => ({ ...pane, tabs, activeTabId: tab.id }));
  }

  let updated = mapPane(tree, source.id, (pane) => {
    const index = pane.tabs.findIndex((candidate) => candidate.id === tabId);
    const tabs = pane.tabs.filter((candidate) => candidate.id !== tabId);
    const activeTabId = pane.activeTabId === tabId
      ? tabs[Math.min(Math.max(index, 0), Math.max(0, tabs.length - 1))]?.id ?? ''
      : pane.activeTabId;
    return { ...pane, tabs, activeTabId };
  });

  updated = mapPane(updated, target.id, (pane) => {
    const existing = pane.tabs.find((candidate) => candidate.documentId === tab.documentId);
    if (existing) return { ...pane, activeTabId: existing.id };
    let insertAt = pane.tabs.length;
    if (beforeTabId) {
      const beforeIndex = pane.tabs.findIndex((candidate) => candidate.id === beforeTabId);
      if (beforeIndex >= 0) insertAt = beforeIndex;
    }
    const tabs = [...pane.tabs.slice(0, insertAt), tab, ...pane.tabs.slice(insertAt)];
    return { ...pane, tabs, activeTabId: tab.id };
  });
  return updated;
}

export function closeTabNode(tree: PaneNode, tabId: string): {
  tree: PaneNode;
  closedDocumentId?: string;
  remainingReferences: number;
  closedTab?: Tab;
  sourcePaneId?: string;
} {
  const owner = panesIn(tree).find((pane) => pane.tabs.some((tab) => tab.id === tabId));
  if (!owner) return { tree, remainingReferences: 0 };
  const closedTab = owner.tabs.find((tab) => tab.id === tabId);
  const closedDocumentId = closedTab?.documentId;
  const updated = mapPane(tree, owner.id, (pane) => {
    if (pane.tabs.length <= 1) return { ...pane, tabs: [], activeTabId: '' };
    const closingIndex = pane.tabs.findIndex((tab) => tab.id === tabId);
    const tabs = pane.tabs.filter((tab) => tab.id !== tabId);
    const activeTabId = pane.activeTabId === tabId
      ? tabs[Math.min(Math.max(closingIndex, 0), tabs.length - 1)].id
      : pane.activeTabId;
    return { ...pane, tabs, activeTabId };
  });
  const remainingReferences = closedDocumentId
    ? panesIn(updated).flatMap((pane) => pane.tabs).filter((tab) => tab.documentId === closedDocumentId).length
    : 0;
  return {
    tree: updated,
    closedDocumentId,
    remainingReferences,
    closedTab,
    sourcePaneId: owner.id,
  };
}

export function nextTabId(pane: Pane, direction: 1 | -1): string | undefined {
  if (pane.tabs.length === 0) return undefined;
  const index = Math.max(0, pane.tabs.findIndex((tab) => tab.id === pane.activeTabId));
  const next = (index + direction + pane.tabs.length) % pane.tabs.length;
  return pane.tabs[next]?.id;
}

export function pushClosedTab(stack: ClosedTabEntry[], entry: ClosedTabEntry, limit = 30): ClosedTabEntry[] {
  const filtered = stack.filter((item) => item.path.toLowerCase() !== entry.path.toLowerCase());
  return [entry, ...filtered].slice(0, limit);
}
