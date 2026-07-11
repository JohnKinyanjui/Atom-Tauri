import { HighlightStyle } from '@codemirror/language';
import { tags } from '@lezer/highlight';

/** Atom One Dark palette (matches theme.css / one-dark-syntax). */
export const oneDarkColors = {
  bg: '#1d222e',
  panel: '#151920',
  border: '#0f1218',
  text: '#abb2bf',
  muted: '#7f848e',
  highlight: '#d7dae0',
  selection: '#3e4451',
  hover: '#2c313a',
  accent: '#528bff',
  accentBg: '#3f74c5',
  cyan: '#56b6c2',
  blue: '#61afef',
  purple: '#c678dd',
  green: '#98c379',
  red: '#e06c75',
  orange: '#d19a66',
  yellow: '#e5c07b',
  comment: '#5c6370',
} as const;

/** Editor HighlightStyle for CodeMirror. */
export const oneDarkHighlight = HighlightStyle.define([
  { tag: [tags.name], color: oneDarkColors.text },
  {
    tag: [
      tags.keyword,
      tags.operatorKeyword,
      tags.modifier,
      tags.controlKeyword,
      tags.moduleKeyword,
      tags.operator,
    ],
    color: oneDarkColors.purple,
  },
  { tag: [tags.variableName], color: oneDarkColors.red },
  {
    tag: [tags.function(tags.variableName), tags.function(tags.propertyName)],
    color: oneDarkColors.blue,
  },
  {
    tag: [
      tags.propertyName,
      tags.punctuation,
      tags.brace,
      tags.squareBracket,
      tags.paren,
      tags.separator,
    ],
    color: oneDarkColors.text,
  },
  { tag: [tags.string, tags.special(tags.string)], color: oneDarkColors.green },
  { tag: [tags.regexp], color: oneDarkColors.green },
  { tag: [tags.escape, tags.special(tags.string)], color: oneDarkColors.cyan },
  { tag: [tags.number, tags.bool, tags.null], color: oneDarkColors.orange },
  { tag: [tags.typeName], color: oneDarkColors.cyan },
  { tag: [tags.className], color: oneDarkColors.yellow },
  { tag: [tags.heading], color: oneDarkColors.red },
  { tag: [tags.attributeName, tags.labelName], color: oneDarkColors.orange },
  { tag: [tags.link, tags.url], color: oneDarkColors.cyan, textDecoration: 'underline' },
  {
    tag: [tags.comment, tags.lineComment, tags.blockComment],
    color: oneDarkColors.comment,
    fontStyle: 'italic',
  },
  { tag: [tags.meta, tags.processingInstruction], color: oneDarkColors.comment },
  { tag: [tags.invalid], color: '#ffffff', backgroundColor: '#e05252' },
]);
