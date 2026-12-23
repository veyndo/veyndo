/** Built-in and installed-app elements share a visual insertion gallery and one document model. */
import { useState, type DragEvent } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import {
  surfaceLabel,
  type AppSurface,
} from "../../../../frontend/src/shared/apps/AppSurfaces";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { newBlock, type Block, type BlockKind } from "../model";
import { useDesignText } from "./design-i18n";
import { useWorkspaceText } from "./workspace-i18n";
import BlockPreview from "./BlockPreview";
import { useBlocks } from "./useBlockEditing";
import { useInteractionText } from "./interaction-i18n";
import { newPartRef, partWords, siteParts } from "../site-parts";
import { useCanvas } from "./canvas-context";
import { useWysiwygText } from "./wysiwyg-i18n";
import {
  offerPlanBlocks,
  onlyOfferConfig,
  presetBlocks,
  presetCommands,
  presets,
  unsupportedCommitments,
} from "./section-library";
import { Notice } from "../../../../frontend/src/kit/ui";
import { cinematicElements } from "../cinematic/elements";
import {
  useCinematicText,
  type CinematicWord,
} from "../cinematic/cinematic-i18n";
import {
  cinematicBlock,
  elementDefaults,
  experienceTemplates,
  templatePage,
  type Shop,
} from "../cinematic/templates";
const builtIn = [
  "hero",
  "text",
  "products",
  "image",
  "form",
  "articles",
] as const;
export default function BlockPalette({
  elements,
  disabled,
  onAdd,
}: {
  elements: AppSurface[];
  disabled: boolean;
  onAdd: (block: Block) => void;
}) {
  const [query, setQuery] = useState(""),
    t = useDesignText(),
    w = useWorkspaceText(),
    i = useInteractionText(),
    editing = useBlocks(),
    canvas = useCanvas(),
    x = useWysiwygText(),
    c = useCinematicText(),
    { language, mainLocale } = useContentLanguage(),
    offerLines = canvas?.offerPlanLines ?? [],
    unsupported = unsupportedCommitments(offerLines);
  const shop: Shop = {
    products: canvas?.products ?? [],
    locales: canvas?.d.context?.locales ?? [mainLocale],
    mainLocale,
    channel:
      canvas?.d.channel === "*" || !canvas ? "default" : canvas.d.channel,
    now: Date.now(),
  };
  /** A cinematic section with defaults from the shop's products; null when the shop lacks the media it needs. */
  const cinematic = (id: string) => {
    const config = elementDefaults(id, shop);
    if (!config) return null;
    const page = canvas?.d.draft;
    let n = 1;
    while (
      page?.content.blocks.some(
        (b) => b.id === `${id.slice(7).replace(/-/g, "_")}_${n}`,
      )
    )
      n++;
    return cinematicBlock(
      id,
      config,
      `${id.slice(7).replace(/-/g, "_")}_${n}`,
      shop,
    );
  };
  const startTemplate = async (
    template: (typeof experienceTemplates)[number],
  ) => {
    if (!canvas) return;
    const name = c(template);
    const page = await canvas.d.createPage(templatePage(template, shop));
    canvas.openPage(page);
    canvas.announce(c("templateCreated", { name }));
  };
  /** Inserts a preset after the selection (or at the end) as one undoable step. */
  const addPreset = (blocks: Block[]) => {
    const page = canvas?.d.draft;
    if (!page || !canvas) {
      if (blocks.length === 1) onAdd(blocks[0]);
      return;
    }
    const anchor = page.content.blocks.findIndex(
      (b) => b.id === canvas.d.selected,
    );
    const at = anchor < 0 ? page.content.blocks.length : anchor + 1;
    if (canvas.d.dispatch(presetCommands(blocks, at)))
      canvas.d.setSelection(blocks.map((b) => b.id));
  };
  const wanted = query.trim().toLocaleLowerCase();
  const matches = (label: string) => label.toLocaleLowerCase().includes(wanted);
  const create = (kind: BlockKind, label: string, element?: AppSurface) => {
    const block = newBlock(kind, mainLocale, label);
    if (element)
      block.extension = { app: element.app, surface: element.surface.id };
    return block;
  };
  // Every group once: a search keeps the groups with an element that matches, with their headings and notes.
  const kinds = builtIn.filter((kind) => matches(t(kind))),
    moving = cinematicElements.filter((e) => matches(c(e.id as CinematicWord))),
    experiences =
      canvas && !disabled
        ? experienceTemplates.filter((template) => matches(c(template)))
        : [],
    offers = offerLines.length > 0 && matches(t("offerSections")),
    library = presets.filter((preset) => matches(x(preset.id))),
    parts = siteParts
      .filter((part) => part.id in partWords)
      .map((part) => {
        const [name, hint] = partWords[part.id as keyof typeof partWords];
        const make = () => {
          const block = create("part", t(name));
          block.part = newPartRef(
            part,
            onlyOfferConfig(part.id, offerLines, mainLocale),
          );
          return block;
        };
        return { part, name, hint, make };
      })
      .filter(({ name }) => matches(t(name))),
    fromApps = elements.filter((s) => matches(surfaceLabel(s, language))),
    found =
      kinds.length ||
      moving.length ||
      experiences.length ||
      offers ||
      library.length ||
      parts.length ||
      fromApps.length;
  return (
    <div className="designer-palette">
      <div className="designer-panel-heading">
        <Icon name="layers" />
        <div>
          <h2>{w("addElement")}</h2>
          <p>{w("builtIn")}</p>
        </div>
      </div>
      <p className="designer-drag-hint">{i("dragHint")}</p>
      <label className="designer-palette-search">
        <Icon name="search" size={16} />
        <input
          type="search"
          aria-label={w("search")}
          placeholder={w("search")}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </label>
      {!found && <p role="status">{x("noMatchingElements")}</p>}
      <div className="designer-palette-grid">
        {kinds.map((kind) => (
          <button
            className="designer-element-card"
            key={kind}
            disabled={disabled}
            {...editing?.pointer(() => create(kind, t(kind)))}
            draggable={!disabled && !!editing}
            onDragStart={(e: DragEvent) =>
              editing?.begin(e, create(kind, t(kind)))
            }
            onDragEnd={() => editing?.cancel()}
            onClick={() => onAdd(create(kind, t(kind)))}
          >
            <BlockPreview kind={kind} />
            <span>
              <strong>{t(kind)}</strong>
              <small>{w(`${kind}Hint`)}</small>
            </span>
            <Icon name="plus" size={15} />
          </button>
        ))}
      </div>
      {moving.length > 0 && (
        <>
          <h3 className="designer-palette-section">{c("cinematic")}</h3>
          <div className="designer-palette-grid">
            {moving.map((e) => {
              const make = () => cinematic(e.id);
              const ready = !!make();
              return (
                <button
                  className="designer-element-card is-cinematic"
                  key={e.id}
                  disabled={disabled || !ready}
                  {...(ready ? editing?.pointer(() => make()!) : {})}
                  draggable={!disabled && ready && !!editing}
                  onDragStart={(ev: DragEvent) => editing?.begin(ev, make()!)}
                  onDragEnd={() => editing?.cancel()}
                  onClick={() => {
                    const block = make();
                    if (block) onAdd(block);
                  }}
                >
                  <BlockPreview kind="hero" />
                  <span>
                    <strong>{c(e.id as CinematicWord)}</strong>
                    <small>{c(`${e.id}-hint` as CinematicWord)}</small>
                  </span>
                  <Icon name="plus" size={15} />
                </button>
              );
            })}
          </div>
        </>
      )}
      {experiences.length > 0 && (
        <>
          <h3 className="designer-palette-section">{c("experiences")}</h3>
          <p className="designer-empty-copy">{c("experiencesHint")}</p>
          <div className="designer-palette-grid designer-experiences">
            {experiences.map((tpl) => (
              <button
                className="designer-element-card is-experience"
                key={tpl}
                onClick={() => void startTemplate(tpl)}
              >
                <BlockPreview kind="hero" />
                <span>
                  <strong>{c(tpl)}</strong>
                  <small>{c(`${tpl}-hint`)}</small>
                </span>
                <Icon name="spark" size={15} />
              </button>
            ))}
          </div>
        </>
      )}
      {offers && (
        <>
          <h3 className="designer-palette-section">{t("offerSections")}</h3>
          <div className="designer-palette-grid">
            <button
              className="designer-element-card is-experience"
              disabled={disabled}
              onClick={() => addPreset(offerPlanBlocks(offerLines, mainLocale))}
            >
              <BlockPreview kind="products" />
              <span>
                <strong>{t("offerSections")}</strong>
                <small>{t("offerSectionsHint")}</small>
              </span>
              <Icon name="spark" size={15} />
            </button>
          </div>
          {unsupported.length > 0 && (
            <Notice>
              {t("offerSectionsUnsupported").replace(
                "{commitments}",
                unsupported.join(", "),
              )}
            </Notice>
          )}
        </>
      )}
      {library.length > 0 && (
        <>
          <h3 className="designer-palette-section">{x("library")}</h3>
          <div className="designer-palette-grid">
            {library.map((preset) => (
              <button
                className="designer-element-card"
                key={preset.id}
                disabled={disabled}
                onClick={() =>
                  addPreset(presetBlocks(preset.id, mainLocale, x))
                }
              >
                <BlockPreview kind={preset.kind} />
                <span>
                  <strong>{x(preset.id)}</strong>
                  <small>{x(preset.hint)}</small>
                </span>
                <Icon name="plus" size={15} />
              </button>
            ))}
          </div>
        </>
      )}
      {parts.length > 0 && (
        <>
          <h3 className="designer-palette-section">{t("parts")}</h3>
          <div className="designer-palette-grid">
            {parts.map(({ part, name, hint, make }) => (
              <button
                className="designer-element-card"
                key={part.id}
                disabled={disabled}
                {...editing?.pointer(make)}
                draggable={!disabled && !!editing}
                onDragStart={(e: DragEvent) => editing?.begin(e, make())}
                onDragEnd={() => editing?.cancel()}
                onClick={() => onAdd(make())}
              >
                <BlockPreview kind="products" />
                <span>
                  <strong>{t(name)}</strong>
                  <small>{t(hint)}</small>
                </span>
                <Icon name="plus" size={15} />
              </button>
            ))}
          </div>
        </>
      )}
      {(fromApps.length > 0 || !wanted) && (
        <>
          <h3 className="designer-palette-section">{w("fromApps")}</h3>
          {!elements.length && (
            <p className="designer-empty-copy">{w("noApps")}</p>
          )}
          <div className="designer-palette-grid">
            {fromApps.map((element) => (
              <button
                className="designer-element-card"
                key={`${element.app}:${element.surface.id}`}
                disabled={disabled}
                {...editing?.pointer(() =>
                  create("app", surfaceLabel(element, mainLocale), element),
                )}
                draggable={!disabled && !!editing}
                onDragStart={(e: DragEvent) =>
                  editing?.begin(
                    e,
                    create("app", surfaceLabel(element, mainLocale), element),
                  )
                }
                onDragEnd={() => editing?.cancel()}
                onClick={() =>
                  onAdd(
                    create("app", surfaceLabel(element, mainLocale), element),
                  )
                }
              >
                <BlockPreview
                  kind={
                    element.native?.view.blocks.some(
                      (b) => b.kind === "cards" || b.kind === "table",
                    )
                      ? "products"
                      : element.native?.view.blocks.some(
                            (b) => b.kind === "form",
                          )
                        ? "form"
                        : "text"
                  }
                />
                <span>
                  <strong>{surfaceLabel(element, language)}</strong>
                  <small>
                    {element.app} · {element.version}
                  </small>
                </span>
                <Icon name="plus" size={15} />
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
