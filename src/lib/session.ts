import type { EditorDocument, PaneNode } from './models';

const SESSION_KEY = 'atom.workspaceSession.v1';
const MAX_SESSION_BYTES = 4 * 1024 * 1024;

export type SessionPaneNode =
  | { kind: 'axis'; id: string; orientation: 'horizontal' | 'vertical'; children: SessionPaneNode[]; sizes?: number[] }
  | { kind: 'pane'; id: string; paths: string[]; activePath?: string };

export interface DocumentViewState {
  path: string;
  cursorLine: number;
  cursorCharacter: number;
  scrollTop?: number;
}

export interface WorkspaceSession {
  version: 1;
  rootPath: string;
  activePaneId: string;
  sidebarWidth: number;
  paneTree: SessionPaneNode;
  documents: Array<{
    path: string;
    title: string;
    grammar: string;
    modified: boolean;
    content?: string;
  }>;
  issuesOpen?: boolean;
  outputOpen?: boolean;
  issuesPanelHeight?: number;
  outputPanelHeight?: number;
  documentViews?: DocumentViewState[];
}

function serializePane(node: PaneNode, byId: Map<string, EditorDocument>): SessionPaneNode {
  if (node.kind === 'axis') {
    return {
      kind: 'axis',
      id: node.id,
      orientation: node.orientation,
      children: node.children.map((child) => serializePane(child, byId)),
      sizes: node.sizes,
    };
  }
  const paths = node.tabs.flatMap((tab) => {
    const document = byId.get(tab.documentId);
    return document ? [document.path] : [];
  });
  const activeDocumentId = node.tabs.find((tab) => tab.id === node.activeTabId)?.documentId;
  return {
    kind: 'pane',
    id: node.id,
    paths,
    activePath: activeDocumentId ? byId.get(activeDocumentId)?.path : undefined,
  };
}

export function createWorkspaceSession(
  rootPath: string,
  documents: EditorDocument[],
  paneTree: PaneNode,
  activePaneId: string,
  sidebarWidth: number,
  extras?: {
    issuesOpen?: boolean;
    outputOpen?: boolean;
    issuesPanelHeight?: number;
    outputPanelHeight?: number;
    documentViews?: DocumentViewState[];
  },
): WorkspaceSession {
  const byId = new Map(documents.map((document) => [document.id, document]));
  return {
    version: 1,
    rootPath,
    activePaneId,
    sidebarWidth,
    paneTree: serializePane(paneTree, byId),
    documents: documents.map((document) => ({
      path: document.path,
      title: document.title,
      grammar: document.grammar,
      modified: document.modified,
      ...(document.modified ? { content: document.content } : {}),
    })),
    issuesOpen: extras?.issuesOpen,
    outputOpen: extras?.outputOpen,
    issuesPanelHeight: extras?.issuesPanelHeight,
    outputPanelHeight: extras?.outputPanelHeight,
    documentViews: extras?.documentViews,
  };
}

export function saveWorkspaceSession(session: WorkspaceSession): boolean {
  const encoded = JSON.stringify(session);
  if (new TextEncoder().encode(encoded).byteLength > MAX_SESSION_BYTES) return false;
  localStorage.setItem(SESSION_KEY, encoded);
  return true;
}

export function loadWorkspaceSession(): WorkspaceSession | null {
  const raw = localStorage.getItem(SESSION_KEY);
  if (!raw) return null;
  try {
    const session = JSON.parse(raw) as WorkspaceSession;
    return session.version === 1 && typeof session.rootPath === 'string' ? session : null;
  } catch {
    localStorage.removeItem(SESSION_KEY);
    return null;
  }
}
