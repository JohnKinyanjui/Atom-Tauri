import { derived, writable } from 'svelte/store';
import type { EditorDocument, Pane, ProjectTreeEntry } from './models';

export const documents = writable<EditorDocument[]>([]);
export const pane = writable<Pane>({ id: 'main-pane', tabs: [], activeTabId: '' });
export const projectTree = writable<ProjectTreeEntry[]>([]);
export const selectedTreePath = writable('');
export const sidebarWidth = writable(250);
export const paletteOpen = writable(false);

export const activeDocument = derived([documents, pane], ([$documents, $pane]) => {
  const tab = $pane.tabs.find((candidate) => candidate.id === $pane.activeTabId);
  return $documents.find((document) => document.id === tab?.documentId) ?? $documents[0];
});

export function activateDocument(documentId: string): void {
  pane.update((current) => {
    const tab = current.tabs.find((candidate) => candidate.documentId === documentId);
    return tab ? { ...current, activeTabId: tab.id } : current;
  });
}

export function closeTab(tabId: string): void {
  let closingDocumentId: string | undefined;
  pane.update((current) => {
    closingDocumentId = current.tabs.find((tab) => tab.id === tabId)?.documentId;
    if (current.tabs.length <= 1) return { ...current, tabs: [], activeTabId: '' };
    const closingIndex = current.tabs.findIndex((tab) => tab.id === tabId);
    const tabs = current.tabs.filter((tab) => tab.id !== tabId);
    const activeTabId = current.activeTabId === tabId
      ? tabs[Math.min(Math.max(closingIndex, 0), tabs.length - 1)].id
      : current.activeTabId;
    return { ...current, tabs, activeTabId };
  });
  if (closingDocumentId) {
    documents.update((items) => items.filter((document) => document.id !== closingDocumentId));
  }
}

export function updateDocument(documentId: string, content: string): void {
  documents.update((items) => items.map((document) =>
    document.id === documentId ? { ...document, content, modified: true } : document
  ));
}
