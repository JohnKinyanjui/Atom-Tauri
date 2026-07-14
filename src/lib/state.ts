import { derived, get, writable } from 'svelte/store';
import type { EditorDocument, Pane, PaneNode } from './models';
import {
  closeTabNode,
  mapPane,
  moveTabNode,
  nextTabId,
  paneById,
  panesIn,
  pushClosedTab,
  removePaneNode,
  resizeAxisNode,
  splitPaneNode,
  type ClosedTabEntry,
} from './pane-ops';

export type { ClosedTabEntry };
export { panesIn, paneById, nextTabId };

export const documents = writable<EditorDocument[]>([]);
const initialPane: Pane = { kind: 'pane', id: 'main-pane', tabs: [], activeTabId: '' };
export const paneTree = writable<PaneNode>(initialPane);
export const activePaneId = writable(initialPane.id);
export const projectTree = writable<import('./models').ProjectTreeEntry[]>([]);
export const selectedTreePath = writable('');
export const sidebarWidth = writable(250);
export const paletteOpen = writable(false);
export const quickOpenOpen = writable(false);
export const closedTabs = writable<ClosedTabEntry[]>([]);
export const issuesPanelHeight = writable(180);
export const outputPanelHeight = writable(190);
export const issuesOpenStore = writable(false);
export const outputOpenStore = writable(false);

export const activePane = derived([paneTree, activePaneId], ([$tree, $activePaneId]) =>
  paneById($tree, $activePaneId) ?? panesIn($tree)[0]
);

export const activeDocument = derived([documents, activePane], ([$documents, $pane]) => {
  const tab = $pane?.tabs.find((candidate) => candidate.id === $pane.activeTabId);
  return $documents.find((document) => document.id === tab?.documentId);
});

export function setActivePane(paneId: string): void {
  if (paneById(get(paneTree), paneId)) activePaneId.set(paneId);
}

export function activateDocument(documentId: string, preferredPaneId?: string): void {
  const tree = get(paneTree);
  const owner = preferredPaneId && paneById(tree, preferredPaneId)?.tabs.some((tab) => tab.documentId === documentId)
    ? preferredPaneId
    : panesIn(tree).find((pane) => pane.tabs.some((tab) => tab.documentId === documentId))?.id;
  if (!owner) return;
  activePaneId.set(owner);
  paneTree.update((current) => mapPane(current, owner, (pane) => {
    const tab = pane.tabs.find((candidate) => candidate.documentId === documentId);
    return tab ? { ...pane, activeTabId: tab.id } : pane;
  }));
}

export function activateTab(tabId: string): void {
  const tree = get(paneTree);
  const owner = panesIn(tree).find((pane) => pane.tabs.some((tab) => tab.id === tabId));
  if (!owner) return;
  activePaneId.set(owner.id);
  paneTree.update((current) => mapPane(current, owner.id, (pane) => ({ ...pane, activeTabId: tabId })));
}

export function cycleActiveTab(direction: 1 | -1): void {
  const pane = get(activePane);
  if (!pane) return;
  const tabId = nextTabId(pane, direction);
  if (tabId) activateTab(tabId);
}

export function closeTab(tabId: string): void {
  let closedDocumentId: string | undefined;
  let remainingReferences = 0;
  let closedEntry: ClosedTabEntry | undefined;
  paneTree.update((current) => {
    const result = closeTabNode(current, tabId);
    closedDocumentId = result.closedDocumentId;
    remainingReferences = result.remainingReferences;
    if (result.closedTab && result.closedDocumentId) {
      const document = get(documents).find((item) => item.id === result.closedDocumentId);
      if (document) {
        closedEntry = {
          path: document.path,
          title: document.title,
          grammar: document.grammar,
          modified: document.modified,
          content: document.modified ? document.content : undefined,
          sourcePaneId: result.sourcePaneId,
        };
      }
    }
    return result.tree;
  });
  if (closedEntry) closedTabs.update((stack) => pushClosedTab(stack, closedEntry!));
  if (closedDocumentId && remainingReferences === 0) {
    documents.update((items) => items.filter((document) => document.id !== closedDocumentId));
  }
}

export function addDocumentToActivePane(documentId: string): void {
  const paneId = get(activePaneId);
  paneTree.update((current) => mapPane(current, paneId, (pane) => {
    const existing = pane.tabs.find((tab) => tab.documentId === documentId);
    if (existing) return { ...pane, activeTabId: existing.id };
    const tab = { id: `tab-${crypto.randomUUID()}`, documentId };
    return { ...pane, tabs: [...pane.tabs, tab], activeTabId: tab.id };
  }));
}

export function splitPane(paneId: string, orientation: 'horizontal' | 'vertical'): string | undefined {
  const result = splitPaneNode(get(paneTree), paneId, orientation);
  if (!result) return undefined;
  paneTree.set(result.tree);
  activePaneId.set(result.newPaneId);
  return result.newPaneId;
}

export function updatePane(paneId: string, update: (pane: Pane) => Pane): void {
  paneTree.update((current) => mapPane(current, paneId, update));
}

export function resizePaneAxis(axisId: string, index: number, first: number, second: number): void {
  paneTree.update((current) => resizeAxisNode(current, axisId, index, first, second));
}

export function removePane(paneId: string): boolean {
  const updated = removePaneNode(get(paneTree), paneId);
  if (!updated) return false;
  paneTree.set(updated);
  if (get(activePaneId) === paneId) activePaneId.set(panesIn(updated)[0]?.id ?? 'main-pane');
  return true;
}

export function moveTab(tabId: string, targetPaneId: string, beforeTabId?: string): boolean {
  const updated = moveTabNode(get(paneTree), tabId, targetPaneId, beforeTabId);
  if (!updated) return false;
  paneTree.set(updated);
  activePaneId.set(targetPaneId);
  return true;
}

export function updateDocument(documentId: string, content: string): void {
  documents.update((items) => items.map((document) =>
    document.id === documentId ? { ...document, content, modified: true } : document
  ));
}

export function popClosedTab(): ClosedTabEntry | undefined {
  const stack = get(closedTabs);
  if (stack.length === 0) return undefined;
  const [entry, ...rest] = stack;
  closedTabs.set(rest);
  return entry;
}
