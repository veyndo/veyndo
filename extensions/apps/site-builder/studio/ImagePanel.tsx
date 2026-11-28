/** Image editing on the canvas: media library (owned catalogue and bundled media), address, crop and focal point per viewport, and a reviewed agent description. Applies typed commands only. */
import { useState, type MouseEvent } from "react";
import LocalizedField from "../../../../frontend/src/shared/i18n/LocalizedField";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import type { Block, SectionStyle } from "../model";
import { effectiveStyle, safeImage, type Command } from "../commands";
import { useCanvas } from "./canvas-context";
import { styleCommand } from "./style-command";
import { useWysiwygText } from "./wysiwyg-i18n";

const ratios = ["auto", "square", "portrait", "landscape", "wide"] as const;
const ratioWord = {
  auto: "ratioAuto",
  square: "ratioSquare",
  portrait: "ratioPortrait",
  landscape: "ratioLandscape",
  wide: "ratioWide",
} as const;

export default function ImagePanel({
  block,
  onClose,
}: {
  block: Block;
  onClose: () => void;
}) {
  const canvas = useCanvas()!,
    w = useWysiwygText(),
    { language, mainLocale } = useContentLanguage();
  const style = effectiveStyle(block, canvas.breakpoint);
  const [image, setImage] = useState(block.image),
    [alt, setAlt] = useState(block.imageAlt ?? {}),
    [ratio, setRatio] = useState(style.ratio ?? "auto"),
    [focal, setFocal] = useState({
      x: style.focalX ?? 50,
      y: style.focalY ?? 50,
    }),
    [suggesting, setSuggesting] = useState(false),
    [suggested, setSuggested] = useState(false);
  const valid = !image || safeImage(image);
  // Every product image of the shop the page contract can store.
  const media = canvas.products
    .flatMap((p) =>
      p.media.map((m) => ({ id: `${p.id}:${m.id}`, name: p.name, url: m.url })),
    )
    .filter((m) => safeImage(m.url))
    .slice(0, 24);
  const preview = image || block.image;
  const pick = (event: MouseEvent<HTMLButtonElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    setFocal({
      x: Math.round(((event.clientX - box.left) / box.width) * 100),
      y: Math.round(((event.clientY - box.top) / box.height) * 100),
    });
  };
  const suggest = async () => {
    if (!preview) return;
    setSuggesting(true);
    try {
      const result = await canvas.request("/api/merchant/media/caption", {
        locale: language,
        context: contentText(block.text, language, mainLocale).slice(0, 4000),
        imageUrl: preview,
        caption: contentText(block.caption ?? {}, language, mainLocale),
      });
      const text =
        typeof result.alt === "string" && result.alt.trim()
          ? result.alt
          : result.caption;
      // Model text: bounded, no markup; it only fills the field for review.
      if (
        typeof text === "string" &&
        text.trim() &&
        text.length <= 400 &&
        !/[<>\x00-\x1f]/.test(text)
      ) {
        setAlt({ ...alt, [language]: text.trim() });
        setSuggested(true);
      }
    } catch {
      setSuggested(false);
    } finally {
      setSuggesting(false);
    }
  };
  const apply = () => {
    if (!valid) return;
    const commands: Command[] = [];
    if (image !== block.image)
      commands.push({ op: "setImage", target: block.id, image });
    for (const key of new Set([
      ...Object.keys(alt),
      ...Object.keys(block.imageAlt ?? {}),
    ]))
      if ((alt[key] ?? null) !== (block.imageAlt?.[key] ?? null))
        commands.push({
          op: "setAlt",
          target: block.id,
          language: key,
          value: alt[key] ?? null,
        });
    const crop: Partial<SectionStyle> = {
      ratio: ratio === "auto" ? undefined : ratio,
      focalX: focal.x === 50 ? undefined : focal.x,
      focalY: focal.y === 50 ? undefined : focal.y,
    };
    if (
      (style.ratio ?? "auto") !== ratio ||
      (style.focalX ?? 50) !== focal.x ||
      (style.focalY ?? 50) !== focal.y
    )
      commands.push(styleCommand(block, canvas.breakpoint, crop));
    if (commands.length) canvas.d.dispatch(commands);
    onClose();
  };
  return (
    <div
      className="designer-toolbar-panel designer-image-panel"
      role="group"
      aria-label={w("image")}
    >
      {media.length > 0 && (
        <fieldset className="designer-media-choices">
          <legend>{w("mediaLibrary")}</legend>
          {media.map((m) => (
            <button
              type="button"
              key={m.id}
              aria-pressed={image === m.url}
              aria-label={m.name}
              title={m.name}
              onClick={() => setImage(m.url)}
            >
              <img src={m.url} alt="" />
            </button>
          ))}
        </fieldset>
      )}
      <label>
        {w("imageUrl")}
        <input
          value={image}
          aria-invalid={!valid}
          onChange={(e) => setImage(e.target.value.trim())}
        />
      </label>
      {!valid && <p role="alert">{w("invalidImage")}</p>}
      {preview && (
        <>
          <label>
            {w("ratio")}
            <select
              value={ratio}
              onChange={(e) => setRatio(e.target.value as typeof ratio)}
            >
              {ratios.map((r) => (
                <option key={r} value={r}>
                  {w(ratioWord[r])}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            className="designer-focal-picker"
            aria-label={`${w("focal")} (${focal.x} %, ${focal.y} %)`}
            onClick={pick}
            onKeyDown={(e) => {
              const step = e.shiftKey ? 10 : 2;
              const delta = {
                ArrowLeft: [-step, 0],
                ArrowRight: [step, 0],
                ArrowUp: [0, -step],
                ArrowDown: [0, step],
              }[e.key];
              if (!delta) return;
              e.preventDefault();
              setFocal((f) => ({
                x: Math.max(0, Math.min(100, f.x + delta[0])),
                y: Math.max(0, Math.min(100, f.y + delta[1])),
              }));
            }}
          >
            <img
              src={preview}
              alt=""
              style={{ objectPosition: `${focal.x}% ${focal.y}%` }}
            />
            <span
              className="designer-focal-dot"
              style={{ left: `${focal.x}%`, top: `${focal.y}%` }}
            />
          </button>
          <small>{w("focal")}</small>
        </>
      )}
      <LocalizedField
        label={w("alt")}
        value={alt}
        maxLength={400}
        onChange={setAlt}
        key={`${language}:${suggested}`}
      />
      {suggested && (
        <p className="designer-suggestion-note">{w("suggestion")}</p>
      )}
      <div className="designer-toolbar-actions">
        {preview && (
          <button
            type="button"
            disabled={suggesting}
            onClick={() => void suggest()}
          >
            {suggesting ? w("suggesting") : w("suggestAlt")}
          </button>
        )}
        {block.image && (
          <button type="button" onClick={() => setImage("")}>
            {w("removeImage")}
          </button>
        )}
        <button type="button" onClick={onClose}>
          {w("cancel")}
        </button>
        <button
          type="button"
          className="is-primary"
          disabled={!valid}
          onClick={apply}
        >
          {w("apply")}
        </button>
      </div>
    </div>
  );
}
