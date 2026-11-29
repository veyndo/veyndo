/** Designer keyboard shortcuts on the Studio page and inside the preview frame; text fields keep their own editing keys. */
import { useEffect, useRef } from "react";
import type { Designer } from "./useDesigner";
import type { BlockEditing } from "./useBlockEditing";

export type ShortcutActions = {
  d: Designer;
  editing: BlockEditing | null;
  enabled: boolean;
  onPalette: () => void;
  onKeyboardMap?: () => void;
  announce: (text: string) => void;
  words: {
    copied: (n: number) => string;
    pasted: (n: number) => string;
    undone: string;
    redone: string;
  };
};

const editable = (target: EventTarget | null) => {
  const el = target as HTMLElement | null;
  return (
    !!el &&
    (el.isContentEditable ||
      ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName) ||
      el.getAttribute?.("role") === "slider")
  );
};

/** Handles one key press; returns whether it was a designer shortcut. */
export function handleShortcut(e: KeyboardEvent, a: ShortcutActions): boolean {
  const { d, editing } = a;
  const mod = e.metaKey || e.ctrlKey;
  const key = e.key.toLowerCase();
  if (mod && key === "k") {
    a.onPalette();
    return true;
  }
  if (e.key === "?" && !editable(e.target) && a.onKeyboardMap) {
    a.onKeyboardMap();
    return true;
  }
  if (!a.enabled || !d.draft) return false;
  if (mod && key === "s") {
    void d.save();
    return true;
  }
  if (editable(e.target)) return false;
  const blocks = d.draft.content.blocks;
  if (mod && key === "z") {
    if (e.shiftKey ? d.canRedo : d.canUndo) {
      if (e.shiftKey) d.redo();
      else d.undo();
      a.announce(e.shiftKey ? a.words.redone : a.words.undone);
    }
    return true;
  }
  if (mod && key === "y") {
    if (d.canRedo) d.redo();
    return true;
  }
  if (mod && key === "d") {
    editing?.duplicate();
    return true;
  }
  if (mod && key === "c" && d.selection.length) {
    const n = editing?.copy() ?? 0;
    if (n) a.announce(a.words.copied(n));
    return !!n;
  }
  if (mod && key === "v" && editing?.canPaste()) {
    const n = editing.paste();
    if (n) a.announce(a.words.pasted(n));
    return true;
  }
  if (mod && key === "a") {
    d.setSelection(blocks.map((b) => b.id));
    return true;
  }
  if ((e.key === "Delete" || e.key === "Backspace") && d.selection.length) {
    editing?.remove();
    return true;
  }
  if (e.key === "Escape" && d.selection.length) {
    d.setSelection([]);
    return true;
  }
  if (
    e.altKey &&
    (e.key === "ArrowUp" || e.key === "ArrowDown") &&
    d.selected
  ) {
    editing?.move(d.selected, e.key === "ArrowUp" ? -1 : 1);
    return true;
  }
  return false;
}

export default function useDesignerShortcuts(actions: ShortcutActions) {
  const live = useRef(actions);
  live.current = actions;
  const handler = useRef((e: KeyboardEvent) => {
    if (handleShortcut(e, live.current)) e.preventDefault();
  });
  useEffect(() => {
    const listener = handler.current;
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);
  /** For the preview frame, whose key events do not reach the Studio window. */
  return handler.current;
}
