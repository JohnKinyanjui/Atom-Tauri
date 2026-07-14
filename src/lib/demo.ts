import type { EditorDocument, Pane, ProjectTreeEntry } from './models';

export const demoDocuments: EditorDocument[] = [
  {
    id: 'app', title: 'app.js', path: 'src/app.js', grammar: 'JavaScript', modified: true,
    content: `import { Workspace } from './workspace';\nimport { commands } from './commands';\n\nconst workspace = new Workspace({\n  projectPath: '/Users/atom/projects/hello-world',\n  theme: 'one-dark',\n});\n\ncommands.add('atom-workspace', {\n  'application:open-folder': () => workspace.openFolder(),\n  'core:save': () => workspace.saveActiveItem(),\n});\n\nworkspace.open();\n`
  },
  {
    id: 'workspace', title: 'workspace.js', path: 'src/workspace.js', grammar: 'JavaScript', modified: false,
    content: `export class Workspace {\n  constructor(options) {\n    this.projectPath = options.projectPath;\n    this.theme = options.theme;\n  }\n\n  open() {\n    return this.projectPath;\n  }\n}\n`
  },
  {
    id: 'package', title: 'package.json', path: 'package.json', grammar: 'JSON', modified: false,
    content: `{\n  "name": "hello-atom",\n  "version": "1.0.0",\n  "main": "src/app.js"\n}\n`
  }
];

export const demoPane: Pane = {
  kind: 'pane',
  id: 'main-pane',
  tabs: demoDocuments.map((document) => ({ id: `tab-${document.id}`, documentId: document.id })),
  activeTabId: 'tab-app'
};

export const demoTree: ProjectTreeEntry[] = [{
  id: 'root', name: 'HELLO-ATOM', path: '', kind: 'directory', expanded: true, children: [
    { id: 'src', name: 'src', path: 'src', kind: 'directory', expanded: true, children: [
      { id: 'app-file', name: 'app.js', path: 'src/app.js', kind: 'file' },
      { id: 'commands-file', name: 'commands.js', path: 'src/commands.js', kind: 'file' },
      { id: 'workspace-file', name: 'workspace.js', path: 'src/workspace.js', kind: 'file' }
    ]},
    { id: 'styles', name: 'styles', path: 'styles', kind: 'directory', expanded: false, children: [
      { id: 'index-less', name: 'index.less', path: 'styles/index.less', kind: 'file' }
    ]},
    { id: 'gitignore', name: '.gitignore', path: '.gitignore', kind: 'file' },
    { id: 'package-file', name: 'package.json', path: 'package.json', kind: 'file' },
    { id: 'readme', name: 'README.md', path: 'README.md', kind: 'file' }
  ]
}];
