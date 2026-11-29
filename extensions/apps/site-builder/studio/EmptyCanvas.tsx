/** Smart empty state inside the preview: start a page from a section, a preset or the agent. */
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { newBlock } from "../model";
import { useDesignText } from "./design-i18n";
import { useCanvas } from "./canvas-context";
import { useWysiwygText } from "./wysiwyg-i18n";
import { presetBlocks, presetCommands } from "./section-library";

export default function EmptyCanvas() {
  const canvas = useCanvas(),
    w = useWysiwygText(),
    t = useDesignText(),
    { mainLocale } = useContentLanguage();
  if (!canvas?.writable) return null;
  const { d } = canvas;
  const start = (kind: "hero" | "products") =>
    d.dispatch([
      {
        op: "insertSection",
        at: 0,
        block: newBlock(kind, mainLocale, t(kind)),
      },
    ]);
  return (
    <section
      className="designer-empty-canvas"
      aria-labelledby="designer-empty-title"
    >
      <h2 id="designer-empty-title">{w("emptyTitle")}</h2>
      <p>{w("emptyHint")}</p>
      <div>
        <button type="button" onClick={() => start("hero")}>
          {t("hero")}
        </button>
        <button type="button" onClick={() => start("products")}>
          {t("products")}
        </button>
        <button
          type="button"
          onClick={() =>
            d.dispatch(presetCommands(presetBlocks("split", mainLocale, w), 0))
          }
        >
          {w("split")}
        </button>
        <button type="button" className="is-agent" onClick={canvas.onAgent}>
          {w("openAgent")}
        </button>
      </div>
    </section>
  );
}
