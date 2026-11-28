/** Inspector for the shop chrome the home page carries: announcement, navigation links and footer note, edited through chrome commands in one content language. */
import Icon from "../../../../frontend/src/shared/ui/Icon";
import LocalizedField from "../../../../frontend/src/shared/i18n/LocalizedField";
import type { LocalizedText } from "../../../../frontend/src/shared/i18n/content-language";
import type { NavItem, Page } from "../model";
import { newSectionId, type Command } from "../commands";
import { LinkEditor } from "./CanvasToolbar";
import { useCanvas } from "./canvas-context";
import { useWysiwygText } from "./wysiwyg-i18n";

/** One `setChrome` command per language whose text changed. */
function chromeCommands(
  part: "announcement" | "footer",
  before: LocalizedText,
  after: LocalizedText,
): Command[] {
  return [...new Set([...Object.keys(before), ...Object.keys(after)])]
    .filter(
      (language) => (before[language] ?? null) !== (after[language] ?? null),
    )
    .map((language) => ({
      op: "setChrome",
      part,
      language,
      value: after[language] ?? null,
    }));
}

export default function ChromeInspector({
  page,
  focus,
}: {
  page: Page;
  focus: string;
}) {
  const canvas = useCanvas(),
    w = useWysiwygText();
  if (!canvas) return null;
  const { d, writable } = canvas;
  if (page.slug !== "home")
    return (
      <section className="designer-chrome-inspector">
        <h2>{w("chromeTitle")}</h2>
        <p>{w("homeOnly")}</p>
      </section>
    );
  const chrome = page.theme.chrome ?? {};
  const items = chrome.navigation ?? [];
  const setItems = (next: NavItem[]) =>
    d.dispatch([{ op: "setNavigation", items: next }]);
  return (
    <section
      className="designer-chrome-inspector"
      aria-labelledby="designer-chrome-title"
    >
      <h2 id="designer-chrome-title">{w("chromeTitle")}</h2>
      <p>{w("chromeHint")}</p>
      <fieldset
        disabled={!writable}
        data-focus={focus === "chrome.announcement" || undefined}
      >
        <legend>{w("announcement")}</legend>
        <LocalizedField
          label={w("announcement")}
          value={chrome.announcement ?? {}}
          maxLength={300}
          onChange={(next) =>
            d.dispatch(
              chromeCommands("announcement", chrome.announcement ?? {}, next),
            )
          }
        />
      </fieldset>
      <fieldset
        disabled={!writable}
        data-focus={focus === "chrome.navigation" || undefined}
      >
        <legend>{w("navigation")}</legend>
        <ol className="designer-nav-items">
          {items.map((item, index) => (
            <li key={item.id}>
              <LocalizedField
                label={w("navLabel")}
                value={item.label}
                maxLength={100}
                onChange={(label) =>
                  setItems(
                    items.map((i) => (i.id === item.id ? { ...i, label } : i)),
                  )
                }
              />
              <LinkEditor
                value={item.link}
                onChange={(link) =>
                  link.target &&
                  setItems(
                    items.map((i) =>
                      i.id === item.id
                        ? {
                            ...i,
                            link: { kind: link.kind, target: link.target },
                          }
                        : i,
                    ),
                  )
                }
              />
              <div className="designer-toolbar-actions">
                <button
                  type="button"
                  aria-label={`${w("moveUp")}: ${index + 1}`}
                  disabled={index === 0}
                  onClick={() => {
                    const next = [...items];
                    next.splice(index - 1, 0, next.splice(index, 1)[0]);
                    setItems(next);
                  }}
                >
                  ↑
                </button>
                <button
                  type="button"
                  onClick={() =>
                    setItems(items.filter((i) => i.id !== item.id))
                  }
                >
                  <Icon name="close" size={14} />
                  {w("removeNavItem")}
                </button>
              </div>
            </li>
          ))}
        </ol>
        <button
          type="button"
          disabled={items.length >= 12}
          onClick={() =>
            setItems([
              ...items,
              {
                id: newSectionId().replace("block_", "nav_"),
                label: {},
                link: { kind: "category", target: "all" },
              },
            ])
          }
        >
          <Icon name="plus" size={14} />
          {w("addNavItem")}
        </button>
      </fieldset>
      <fieldset
        disabled={!writable}
        data-focus={focus === "chrome.footer" || undefined}
      >
        <legend>{w("footer")}</legend>
        <LocalizedField
          label={w("footer")}
          value={chrome.footer ?? {}}
          maxLength={300}
          multiline
          onChange={(next) =>
            d.dispatch(chromeCommands("footer", chrome.footer ?? {}, next))
          }
        />
      </fieldset>
    </section>
  );
}
