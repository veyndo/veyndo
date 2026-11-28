/** The on-canvas toolbar of the selected section: text, image, button, appearance per breakpoint, spacing and section actions. Every control dispatches typed commands. */
import {
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
} from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import LocalizedField from "../../../../frontend/src/shared/i18n/LocalizedField";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import type { Block, SectionStyle, SiteLink } from "../model";
import { effectiveStyle, hasOverride, safeHref } from "../commands";
import { useCanvas } from "./canvas-context";
import { useWysiwygText } from "./wysiwyg-i18n";
import { useBlocks } from "./useBlockEditing";
import ImagePanel from "./ImagePanel";
import TimelinePanel from "./TimelinePanel";
import { useCinematicText } from "../cinematic/cinematic-i18n";
import { styleCommand } from "./style-command";
import SectionPanel from "./SectionPanel";

const hasMedia = (b: Block) => b.kind === "hero" || b.kind === "image";
const canLink = (b: Block) =>
  ["hero", "text", "image", "products"].includes(b.kind);

export default function CanvasToolbar({ block }: { block: Block }) {
  const canvas = useCanvas(),
    editing = useBlocks(),
    w = useWysiwygText(),
    { language } = useContentLanguage();
  const [panel, setPanel] = useState<
    "image" | "link" | "more" | "timeline" | null
  >(null);
  const c = useCinematicText();
  const opened = useRef<HTMLDivElement>(null);
  // A panel opens below the toolbar; bring it fully into view in the canvas.
  useEffect(() => {
    if (panel)
      opened.current
        ?.querySelector(".designer-toolbar-panel")
        ?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [panel]);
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
    <div className="designer-canvas-toolbar" ref={opened}>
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
        <span className="designer-toolbar-select">
          <select
            aria-label={w("widthLabel")}
            title={w("widthLabel")}
            value={style.width ?? "full"}
            onChange={(e) =>
              set({
                width:
                  e.target.value === "full"
                    ? undefined
                    : (e.target.value as SectionStyle["width"]),
              })
            }
          >
            <option value="full">{w("widthFull")}</option>
            <option value="two-thirds">{w("widthTwoThirds")}</option>
            <option value="half">{w("widthHalf")}</option>
            <option value="third">{w("widthThird")}</option>
          </select>
        </span>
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
        {block.kind === "columns" && (
          <>
            {(block.cells ?? []).map((cell, n) => (
              <span className="designer-toolbar-select" key={cell.id}>
                <select
                  aria-label={w("columnWidth", { n: n + 1 })}
                  title={w("columnWidth", { n: n + 1 })}
                  value={
                    cell.span?.[breakpoint] ??
                    (breakpoint === "mobile"
                      ? 6
                      : Math.max(1, Math.round(6 / (block.cells?.length ?? 1))))
                  }
                  onChange={(e) =>
                    d.dispatch([
                      {
                        op: "setCellSpan",
                        target: block.id,
                        cell: cell.id,
                        breakpoint,
                        span: Number(e.target.value),
                      },
                    ])
                  }
                >
                  {[1, 2, 3, 4, 5, 6].map((v) => (
                    <option key={v} value={v}>
                      {w("spanOf", { n: v })}
                    </option>
                  ))}
                </select>
              </span>
            ))}
            <button
              type="button"
              aria-label={w("unnest")}
              title={w("unnest")}
              onClick={() => editing.unnest(block.id)}
            >
              <Icon name="layers" size={16} />
            </button>
          </>
        )}
        {d.selection.length > 1 && d.selection.length <= 6 && (
          <button
            type="button"
            aria-label={w("nest")}
            title={w("nestHint")}
            onClick={() => editing.nest()}
          >
            <Icon name="table" size={16} />
          </button>
        )}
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
          aria-label={c("timeline")}
          title={c("timeline")}
          aria-expanded={panel === "timeline"}
          aria-pressed={
            !!block.style?.base?.scroll ||
            !!block.style?.[canvas.breakpoint]?.scroll
          }
          onClick={() => setPanel(panel === "timeline" ? null : "timeline")}
        >
          <Icon name="pulse" size={16} />
        </button>
        <button
          type="button"
          aria-label={w("more")}
          title={w("more")}
          aria-expanded={panel === "more"}
          onClick={() => setPanel(panel === "more" ? null : "more")}
        >
          ⋯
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
      {panel === "timeline" && (
        <TimelinePanel block={block} onClose={() => setPanel(null)} />
      )}
      {panel === "more" && (
        <SectionPanel block={block} onClose={() => setPanel(null)} />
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
  // Neighbouring sections' spacing at this viewport are snap targets besides the 8 px grid.
  const blocks = d.draft?.content.blocks ?? [];
  const at = blocks.findIndex((b) => b.id === block.id);
  const neighbours = [blocks[at - 1], blocks[at + 1]]
    .filter((b): b is Block => !!b && b.kind !== "native")
    .map((b) => effectiveStyle(b, breakpoint).padding ?? 40);
  const snap = (raw: number, free: boolean) => {
    const bounded = Math.max(0, Math.min(160, raw));
    if (free) return Math.round(bounded);
    const near = neighbours.find((n) => Math.abs(n - bounded) <= 6);
    return near ?? Math.round(bounded / 8) * 8;
  };
  const snapped = preview !== null && neighbours.includes(preview);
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
    const raw =
      start.current.value +
      (e.clientY - start.current.y) / start.current.scale / 2;
    setPreview(snap(raw, e.altKey));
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
      className={`designer-spacing-handle${snapped ? " is-snapped" : ""}`}
      title={w("snapping")}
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
