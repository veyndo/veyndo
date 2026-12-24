/** Protects the selected sections from machine-written changes, or lifts that protection; people can edit them either way. */
import { Button } from "../../../../frontend/src/kit/ui";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { protection } from "../commands";
import type { Designer } from "./useDesigner";
import { useWysiwygText } from "./wysiwyg-i18n";

export default function ProtectionToggle({
  d,
  disabled,
}: {
  d: Designer;
  disabled: boolean;
}) {
  const x = useWysiwygText();
  const page = d.draft;
  const states = d.selection
    .filter((id) => page && !id.startsWith("chrome."))
    .map((id) => ({ id, state: protection(page!, id) }));
  // A section inside a protected column section follows that column section.
  const own = states.filter((s) => s.state !== "columns");
  if (!states.length) return null;
  const on = own.every((s) => s.state === "own");
  return (
    <div className="designer-protection">
      <Button
        type="button"
        aria-pressed={on}
        disabled={disabled || !own.length}
        onClick={() =>
          d.dispatch(
            own
              .filter((s) => (s.state === "own") === on)
              .map(({ id }) => ({
                op: "setProtected",
                target: id,
                protected: !on,
              })),
          )
        }
      >
        <Icon name="lock" size={15} />
        {on ? x("protected") : x("protect")}
      </Button>
      <small>{own.length ? x("protectHint") : x("protectedColumns")}</small>
    </div>
  );
}
