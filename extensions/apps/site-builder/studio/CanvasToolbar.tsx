/** The on-canvas toolbar of the selected section: text, image, button, appearance per breakpoint, spacing and section actions. Every control dispatches typed commands. */
import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import LocalizedField from "../../../../frontend/src/shared/i18n/LocalizedField";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { mediaImage } from "../../../../frontend/src/shared/media/product-media";
import type { Block, Breakpoint, SectionStyle, SiteLink } from "../model";
import {
  effectiveStyle,
  hasOverride,
  safeHref,
  safeImage,
  type Command,
} from "../commands";
import { useCanvas } from "./canvas-context";
import { useWysiwygText } from "./wysiwyg-i18n";
import { useBlocks } from "./useBlockEditing";

const hasMedia = (b: Block) => b.kind === "hero" || b.kind === "image";
const canLink = (b: Block) =>
  ["hero", "text", "image", "products"].includes(b.kind);

/** Changes one style key at the current breakpoint; `undefined` removes the key. */
export function styleCommand(
  block: Block,
  breakpoint: Breakpoint,
  patch: Partial<SectionStyle>,
): Command {
  const next: Record<string, unknown> = {
    ...block.style?.[breakpoint],
    ...patch,
  };
  for (const key of Object.keys(next))
    if (next[key] === undefined) delete next[key];
  return {
    op: "setStyle",
    target: block.id,
    breakpoint,
    style: Object.keys(next).length ? (next as SectionStyle) : null,
  };
}

export default function CanvasToolbar({ block }: { block: Block }) {
  const canvas = useCanvas(),
    editing = useBlocks(),
    w = useWysiwygText(),
    { language } = useContentLanguage();
  const [panel, setPanel] = useState<"image" | "link" | null>(null);
  if (!canvas || !editing) return null;
  const { d, breakpoint } = canvas;
  const native = block.kind === "native";
  const style = effectiveStyle(block, breakpoint);
  const viewport = w(breakpoint);
  const set = (patch: Partial<SectionStyle>) =>
    d.dispatch([styleCommand(block, breakpoint, patch)]);
  const focusText = () => {
    const heading = document
      .querySelector<HTMLIFrameElement>(".designer-storefront iframe")
      ?.contentDocument?.querySelector<HTMLElement>(
        `[data-block-id="${block.id}"] h2`,
      );
    heading?.focus();
  };
  if (native) return null;
  return (
    <div className="designer-canvas-toolbar">
      <div
        role="toolbar"
        aria-label={w("toolbar")}
        className="designer-toolbar-row"
        onKeyDown={(e) => {
          // Roving arrow-key focus between toolbar buttons.
          if (!["ArrowLeft", "ArrowRight"].includes(e.key)) return;
          const buttons = [
            ...e.currentTarget.querySelectorAll<HTMLElement>(
              "button:not(:disabled),select",
            ),
          ];
          const at = buttons.indexOf(document.activeElement as HTMLElement);
          buttons[
            (at + (e.key === "ArrowRight" ? 1 : -1) + buttons.length) %
              buttons.length
          ]?.focus();
          e.preventDefault();
        }}
      >
        {block.text[language] !== undefined ||
        Object.keys(block.text).length ? (
          <button
            type="button"
            title={w("editText")}
            aria-label={w("editText")}
            onClick={focusText}
          >
            <Icon name="text" size={16} />
          </button>
        ) : null}
        {hasMedia(block) && (
          <button
            type="button"
            aria-label={w("image")}
            title={w("image")}
            aria-expanded={panel === "image"}
            onClick={() => setPanel(panel === "image" ? null : "image")}
          >
            <Icon name="image" size={16} />
          </button>
        )}
        {canLink(block) && (
          <button
            type="button"
            aria-label={w("link")}
            title={w("link")}
            aria-expanded={panel === "link"}
            aria-pressed={!!block.link}
            onClick={() => setPanel(panel === "link" ? null : "link")}
          >
            <Icon name="link" size={16} />
          </button>
        )}
        <span className="designer-toolbar-divider" aria-hidden="true" />
        {(["start", "center", "end"] as const).map((align) => (
          <button
            key={align}
            type="button"
            aria-label={w(
              align === "start"
                ? "alignStart"
                : align === "center"
                  ? "alignCenter"
                  : "alignEnd",
            )}
            title={w(
              align === "start"
                ? "alignStart"
                : align === "center"
                  ? "alignCenter"
                  : "alignEnd",
            )}
            aria-pressed={(style.align ?? "start") === align}
            onClick={() => set({ align })}
          >
            <span
              aria-hidden="true"
              className={`designer-align-glyph is-${align}`}
            />
          </button>
        ))}
        <span className="designer-toolbar-select">
          <select
            aria-label={w("tone")}
            value={style.tone ?? "default"}
            onChange={(e) =>
              set({ tone: e.target.value as SectionStyle["tone"] })
            }
          >
            <option value="default">{w("toneDefault")}</option>
            <option value="muted">{w("toneMuted")}</option>
            <option value="accent">{w("toneAccent")}</option>
            <option value="inverted">{w("toneInverted")}</option>
          </select>
        </span>
        <button
          type="button"
          aria-pressed={style.width === "half"}
          aria-label={style.width === "half" ? w("widthFull") : w("widthHalf")}
          title={style.width === "half" ? w("widthFull") : w("widthHalf")}
          onClick={() =>
            set({ width: style.width === "half" ? undefined : "half" })
          }
        >
          <Icon name={style.width === "half" ? "box" : "frame"} size={16} />
        </button>
        {block.kind === "products" && (
          <span
            className="designer-toolbar-columns"
            role="group"
            aria-label={w("columns", { count: style.columns ?? 3 })}
          >
            <button
              type="button"
              aria-label={w("columnsLess")}
              title={w("columnsLess")}
              disabled={(style.columns ?? 3) <= 1}
              onClick={() =>
                set({ columns: Math.max(1, (style.columns ?? 3) - 1) })
              }
            >
              −
            </button>
            <output>{style.columns ?? 3}</output>
            <button
              type="button"
              aria-label={w("columnsMore")}
              title={w("columnsMore")}
              disabled={(style.columns ?? 3) >= 4}
              onClick={() =>
                set({ columns: Math.min(4, (style.columns ?? 3) + 1) })
              }
            >
              +
            </button>
          </span>
        )}
        <button
          type="button"
          aria-pressed={!!style.hidden}
          aria-label={
            style.hidden ? w("show", { viewport }) : w("hide", { viewport })
          }
          title={
            style.hidden ? w("show", { viewport }) : w("hide", { viewport })
          }
          onClick={() => set({ hidden: style.hidden ? undefined : true })}
        >
          <Icon name="eye" size={16} />
        </button>
        {breakpoint !== "base" && hasOverride(block, breakpoint) && (
          <button
            type="button"
            className="designer-override-badge"
            aria-label={w("resetOverride", { viewport })}
            title={w("resetOverride", { viewport })}
            onClick={() =>
              d.dispatch([
                { op: "setStyle", target: block.id, breakpoint, style: null },
              ])
            }
          >
            {w("override", { viewport })} ✕
          </button>
        )}
        <span className="designer-toolbar-divider" aria-hidden="true" />
        <button
          type="button"
          aria-label={w("copy")}
          title={w("copy")}
          onClick={() => {
            d.setSelection(
              d.selection.includes(block.id) ? d.selection : [block.id],
            );
            const count = editing.copy();
            if (count) canvas.announce(w("copied", { count }));
          }}
        >
          <Icon name="copy" size={16} />
        </button>
        <button
          type="button"
          aria-label={w("askAgent")}
          title={w("askAgent")}
          onClick={canvas.onAgent}
        >
          <Icon name="spark" size={16} />
        </button>
      </div>
      {panel === "image" && (
        <ImagePanel block={block} onClose={() => setPanel(null)} />
      )}
      {panel === "link" && (
        <LinkPanel block={block} onClose={() => setPanel(null)} />
      )}
    </div>
  );
}

/** Drag or arrow keys change the section's spacing at the current breakpoint. */
export function SpacingHandle({ block }: { block: Block }) {
  const canvas = useCanvas(),
    w = useWysiwygText();
  const start = useRef<{ y: number; value: number; scale: number } | null>(
    null,
  );
  const [preview, setPreview] = useState<number | null>(null);
  if (!canvas || block.kind === "native") return null;
  const { d, breakpoint } = canvas;
  const value = effectiveStyle(block, breakpoint).padding ?? 40;
  const commit = (padding: number) =>
    d.dispatch([
      styleCommand(block, breakpoint, {
        padding: Math.round(Math.max(0, Math.min(160, padding))),
      }),
    ]);
  const down = (e: PointerEvent<HTMLDivElement>) => {
    const frame = e.currentTarget
      .closest(".designer-storefront")
      ?.querySelector("iframe");
    const scale = frame
      ? frame.getBoundingClientRect().width / frame.offsetWidth || 1
      : 1;
    start.current = { y: e.clientY, value, scale };
    e.currentTarget.setPointerCapture?.(e.pointerId);
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    if (!start.current) return;
    const next =
      start.current.value +
      (e.clientY - start.current.y) / start.current.scale / 2;
    setPreview(Math.round(Math.max(0, Math.min(160, next))));
  };
  const up = () => {
    if (start.current && preview !== null && preview !== value) commit(preview);
    start.current = null;
    setPreview(null);
  };
  const key = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.shiftKey ? 16 : 4;
    const next =
      e.key === "ArrowUp" || e.key === "ArrowRight"
        ? value + step
        : e.key === "ArrowDown" || e.key === "ArrowLeft"
          ? value - step
          : e.key === "Home"
            ? 0
            : e.key === "End"
              ? 160
              : null;
    if (next === null) return;
    e.preventDefault();
    e.stopPropagation();
    commit(next);
  };
  return (
    <div
      className="designer-spacing-handle"
      role="slider"
      tabIndex={0}
      aria-label={w("spacing")}
      aria-valuemin={0}
      aria-valuemax={160}
      aria-valuenow={preview ?? value}
      aria-valuetext={w("spacingValue", { value: preview ?? value })}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={up}
      onPointerCancel={up}
      onKeyDown={key}
    >
      <span>{w("spacingValue", { value: preview ?? value })}</span>
    </div>
  );
}

function ImagePanel({ block, onClose }: { block: Block; onClose: () => void }) {
  const canvas = useCanvas()!,
    w = useWysiwygText(),
    { language } = useContentLanguage();
  const [image, setImage] = useState(block.image),
    [alt, setAlt] = useState(block.imageAlt ?? {});
  const valid = !image || safeImage(image);
  const media = canvas.products
    .map((p) => ({ id: p.id, name: p.name, url: mediaImage(p.media) }))
    // Only owned media the page contract stores (HTTPS or product-media paths).
    .filter((p) => p.url && safeImage(p.url))
    .slice(0, 8);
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
    if (commands.length) canvas.d.dispatch(commands);
    onClose();
  };
  return (
    <div
      className="designer-toolbar-panel"
      role="group"
      aria-label={w("image")}
    >
      <label>
        {w("imageUrl")}
        <input
          value={image}
          aria-invalid={!valid}
          onChange={(e) => setImage(e.target.value.trim())}
        />
      </label>
      {!valid && <p role="alert">{w("invalidImage")}</p>}
      {media.length > 0 && (
        <fieldset className="designer-media-choices">
          <legend>{w("productImages")}</legend>
          {media.map((m) => (
            <button
              type="button"
              key={m.id}
              aria-pressed={image === m.url}
              aria-label={m.name}
              onClick={() => setImage(m.url ?? "")}
            >
              <img src={m.url} alt="" />
            </button>
          ))}
        </fieldset>
      )}
      <LocalizedField
        label={w("alt")}
        value={alt}
        maxLength={400}
        onChange={setAlt}
        key={language}
      />
      <div className="designer-toolbar-actions">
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

/** Edits a section button or navigation link: product, page, collection or a safe address. */
export function LinkEditor({
  value,
  onChange,
}: {
  value: SiteLink;
  onChange: (link: SiteLink) => void;
}) {
  const canvas = useCanvas(),
    w = useWysiwygText();
  const products = canvas?.products ?? [],
    pages = canvas?.pages ?? [];
  return (
    <>
      <label>
        {w("linkKind")}
        <select
          value={value.kind}
          onChange={(e) =>
            onChange({
              ...value,
              kind: e.target.value as SiteLink["kind"],
              target: "",
            })
          }
        >
          <option value="product">{w("kindProduct")}</option>
          <option value="page">{w("kindPage")}</option>
          <option value="category">{w("kindCategory")}</option>
          <option value="url">{w("kindUrl")}</option>
        </select>
      </label>
      <label>
        {w("linkTarget")}
        {value.kind === "product" ? (
          <select
            value={value.target}
            onChange={(e) => onChange({ ...value, target: e.target.value })}
          >
            <option value="">{w("notSet")}</option>
            {products.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        ) : value.kind === "page" ? (
          <select
            value={value.target}
            onChange={(e) => onChange({ ...value, target: e.target.value })}
          >
            <option value="">{w("notSet")}</option>
            {pages
              .filter((p) => !p.slug.startsWith("layout-"))
              .map((p) => (
                <option key={p.id} value={p.slug}>
                  {Object.values(p.title).find(Boolean) ?? p.slug}
                </option>
              ))}
          </select>
        ) : (
          <input
            value={value.target}
            aria-invalid={
              value.kind === "url" && !!value.target && !safeHref(value.target)
            }
            onChange={(e) =>
              onChange({ ...value, target: e.target.value.trim() })
            }
          />
        )}
      </label>
      {value.kind === "url" && value.target && !safeHref(value.target) && (
        <p role="alert">{w("invalidLink")}</p>
      )}
      <LocalizedField
        label={w("linkLabel")}
        value={value.label ?? {}}
        maxLength={100}
        onChange={(label) => onChange({ ...value, label })}
      />
    </>
  );
}

function LinkPanel({ block, onClose }: { block: Block; onClose: () => void }) {
  const canvas = useCanvas()!,
    w = useWysiwygText();
  const [link, setLink] = useState<SiteLink>(
    block.link ?? { kind: "product", target: canvas.products[0]?.id ?? "" },
  );
  const valid = !!link.target && (link.kind !== "url" || safeHref(link.target));
  const clean = (l: SiteLink): SiteLink => {
    const label = Object.fromEntries(
      Object.entries(l.label ?? {}).filter(([, v]) => v != null),
    );
    return Object.keys(label).length
      ? { ...l, label }
      : { kind: l.kind, target: l.target };
  };
  return (
    <div className="designer-toolbar-panel" role="group" aria-label={w("link")}>
      <LinkEditor value={link} onChange={setLink} />
      <div className="designer-toolbar-actions">
        {block.link && (
          <button
            type="button"
            onClick={() => {
              canvas.d.dispatch([
                { op: "setLink", target: block.id, link: null },
              ]);
              onClose();
            }}
          >
            {w("removeLink")}
          </button>
        )}
        <button type="button" onClick={onClose}>
          {w("cancel")}
        </button>
        <button
          type="button"
          className="is-primary"
          disabled={!valid}
          onClick={() => {
            canvas.d.dispatch([
              { op: "setLink", target: block.id, link: clean(link) },
            ]);
            onClose();
          }}
        >
          {w("apply")}
        </button>
      </div>
    </div>
  );
}
