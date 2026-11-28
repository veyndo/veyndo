/** ⌘K command palette: every designer action and every insertable element, filterable and keyboard driven (combobox + listbox). */
import { useEffect, useId, useMemo, useRef, useState } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useWysiwygText, type WysiwygWord } from "./wysiwyg-i18n";

export type PaletteAction = {
  id: string;
  group: "groupEdit" | "groupInsert" | "groupView" | "groupPage";
  label: string;
  shortcut?: string;
  disabled?: boolean;
  run: () => void;
};

export default function CommandPalette({
  actions,
  onClose,
}: {
  actions: PaletteAction[];
  onClose: () => void;
}) {
  const w = useWysiwygText(),
    id = useId();
  const [query, setQuery] = useState(""),
    [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const restore = useRef<Element | null>(null);
  useEffect(() => {
    restore.current = document.activeElement;
    input.current?.focus();
    return () => (restore.current as HTMLElement | null)?.focus?.();
  }, []);
  const shown = useMemo(() => {
    const q = query.trim().toLocaleLowerCase();
    return actions.filter(
      (a) => !a.disabled && (!q || a.label.toLocaleLowerCase().includes(q)),
    );
  }, [actions, query]);
  useEffect(() => setActive(0), [query]);
  const run = (action?: PaletteAction) => {
    if (!action) return;
    onClose();
    action.run();
  };
  const groups = [...new Set(shown.map((a) => a.group))];
  return (
    <div className="designer-palette-backdrop" onMouseDown={onClose}>
      <div
        role="dialog"
        aria-modal="true"
        aria-label={w("palette")}
        className="designer-command-palette"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <label className="designer-palette-search">
          <Icon name="search" size={16} />
          <input
            ref={input}
            role="combobox"
            aria-expanded="true"
            aria-controls={`${id}-list`}
            aria-activedescendant={
              shown[active] ? `${id}-${shown[active].id}` : undefined
            }
            aria-label={w("palette")}
            placeholder={w("paletteSearch")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                setActive((i) =>
                  shown.length
                    ? (i + (e.key === "ArrowDown" ? 1 : -1) + shown.length) %
                      shown.length
                    : 0,
                );
              } else if (e.key === "Enter") {
                e.preventDefault();
                run(shown[active]);
              } else if (e.key === "Escape") {
                e.preventDefault();
                onClose();
              }
            }}
          />
        </label>
        <ul id={`${id}-list`} role="listbox" aria-label={w("palette")}>
          {!shown.length && (
            <li className="designer-palette-empty">{w("noCommands")}</li>
          )}
          {groups.map((group) => (
            <li key={group} role="presentation">
              <span className="designer-palette-group" aria-hidden="true">
                {w(group as WysiwygWord)}
              </span>
              <ul role="group" aria-label={w(group as WysiwygWord)}>
                {shown
                  .filter((a) => a.group === group)
                  .map((a) => (
                    <li
                      key={a.id}
                      id={`${id}-${a.id}`}
                      role="option"
                      aria-selected={shown[active] === a}
                      onMouseEnter={() => setActive(shown.indexOf(a))}
                      onClick={() => run(a)}
                    >
                      <span>{a.label}</span>
                      {a.shortcut && <kbd>{a.shortcut}</kbd>}
                    </li>
                  ))}
              </ul>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
