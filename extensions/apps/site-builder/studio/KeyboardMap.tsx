/** Keyboard map overlay (press ?): every designer shortcut with its key, localized. */
import { useEffect, useRef } from "react";
import { useWysiwygText, type WysiwygWord } from "./wysiwyg-i18n";

const keys: [string, WysiwygWord][] = [
  ["⌘ K", "palette"],
  ["⌘ Z", "undo"],
  ["⇧ ⌘ Z", "redo"],
  ["⌘ S", "saveNow"],
  ["⌘ D", "duplicate"],
  ["⌘ C", "copy"],
  ["⌘ V", "paste"],
  ["⌘ A", "keySelectAll"],
  ["⌥ ↑", "moveUp"],
  ["⌥ ↓", "moveDown"],
  ["⌫", "remove"],
  ["Esc", "deselect"],
  ["?", "keyboard"],
];
export default function KeyboardMap({ onClose }: { onClose: () => void }) {
  const w = useWysiwygText();
  const close = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const restore = document.activeElement as HTMLElement | null;
    close.current?.focus();
    return () => restore?.focus?.();
  }, []);
  return (
    <div className="designer-palette-backdrop" onMouseDown={onClose}>
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="designer-keyboard-title"
        className="designer-keyboard-map"
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") onClose();
        }}
      >
        <h2 id="designer-keyboard-title">{w("keyboard")}</h2>
        <p>{w("keyboardHint")}</p>
        <dl>
          {keys.map(([key, word]) => (
            <div key={word}>
              <dt>
                <kbd>{key}</kbd>
              </dt>
              <dd>{w(word)}</dd>
            </div>
          ))}
        </dl>
        <button ref={close} type="button" onClick={onClose}>
          {w("close")}
        </button>
      </div>
    </div>
  );
}
