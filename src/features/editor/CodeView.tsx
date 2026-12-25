import { useLayoutEffect, useRef } from "react";
import { EditorState } from "@codemirror/state";
import { EditorView, keymap, lineNumbers, highlightActiveLine } from "@codemirror/view";
import { defaultKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, syntaxHighlighting, HighlightStyle } from "@codemirror/language";
import { tags } from "@lezer/highlight";
import { json } from "@codemirror/lang-json";
import type { CodeProps } from "./Code";
const colors = HighlightStyle.define([
  { tag: tags.propertyName, color: "var(--blue-11)" },
  { tag: tags.string, color: "var(--teal-11)" },
  { tag: [tags.number, tags.bool, tags.null], color: "var(--purple-11)" },
  { tag: tags.punctuation, color: "var(--gray-11)" },
]);
// CodeMirror virtualizes both long JSON arguments and read-only previews.
// Undo belongs to Session, so no independent editor history is installed.
export default function CodeView({ label, value, onChange, compact = false }: CodeProps) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const change = useRef(onChange);
  change.current = onChange;
  const readonly = !onChange;
  const replacing = useRef(false);
  useLayoutEffect(() => {
    const editor = new EditorView({
      parent: host.current!,
      doc: value,
      extensions: [
        json(),
        syntaxHighlighting(colors),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({
          "aria-label": label,
          "aria-readonly": String(readonly),
          spellcheck: "false",
          tabindex: "0",
        }),
        EditorState.readOnly.of(readonly),
        EditorView.editable.of(!readonly),
        ...(!compact ? [lineNumbers()] : []),
        ...(!readonly
          ? [bracketMatching(), highlightActiveLine(), keymap.of([indentWithTab, ...defaultKeymap])]
          : []),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !replacing.current)
            change.current?.(update.state.doc.toString());
        }),
      ],
    });
    view.current = editor;
    return () => {
      view.current = null;
      editor.destroy();
    };
  }, [label, readonly, compact]);
  useLayoutEffect(() => {
    const editor = view.current;
    if (!editor || editor.state.doc.toString() === value) return;
    replacing.current = true;
    try {
      editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: value } });
    } finally {
      replacing.current = false;
    }
  }, [value]);
  return <div className={"code-host" + (compact ? " compact" : "")} ref={host} />;
}
