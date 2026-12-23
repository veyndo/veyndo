/** Preview composes the shared storefront renderer with editor-only gesture controls. */
import type { ReactNode } from "react";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import type { Page, Theme } from "../model";
import { effectivePages } from "../model";
import SiteRenderer, { type SiteProduct } from "../Renderer";
import StorefrontCanvas, { type HomeSnapshot } from "./StorefrontCanvas";
import { layoutKind } from "../commerce-layout";
import { useOverviewText } from "./overview-i18n";
import NativeProductPreview from "./NativeProductPreview";
import NativeCategoryPreview, {
  type PreviewCategory,
} from "./NativeCategoryPreview";
import EditableSection, { CellEnd, DropPosition } from "./EditableSection";
import EmptyCanvas from "./EmptyCanvas";
import { nativeSurface, surfaceOf } from "./native-surface";
import { useWysiwygText } from "./wysiwyg-i18n";
import type { Designer } from "./useDesigner";
export default function DesignerPreview({
  d,
  request,
  workspace,
  shopName,
  language,
  mainLocale,
  device,
  theme,
  products,
  comparison,
  writable,
  onHome,
  onSnapshot,
  onEdit,
  previewId,
  onCategory,
  onCategories,
  onKey,
  sideBySide = false,
}: {
  onKey?: (event: KeyboardEvent) => void;
  /** Shows desktop, tablet and mobile previews next to each other. */
  sideBySide?: boolean;
  d: Designer;
  request: RequestFn;
  workspace: string;
  shopName?: string;
  language: string;
  mainLocale: string;
  device: "desktop" | "tablet" | "mobile";
  theme: Theme;
  products: SiteProduct[];
  comparison: Page | null;
  writable: boolean;
  onHome: (snapshot: HomeSnapshot, section: "hero" | "products") => void;
  onSnapshot: (snapshot: HomeSnapshot) => void;
  onEdit: () => void;
  previewId: string;
  onCategory: (id: string) => void;
  onCategories: (items: PreviewCategory[]) => void;
}) {
  const t = useOverviewText(),
    x = useWysiwygText();
  const page = comparison ?? d.draft;
  const kind = layoutKind(page);
  const surface = surfaceOf(kind);
  const product =
    d.context!.catalogue.elements.find((p) => p.id === previewId) ??
    d.context!.catalogue.elements[0];
  const render = (nativeSections?: Record<string, ReactNode>) =>
    page && (
      <SiteRenderer
        nativeSections={nativeSections}
        page={page}
        pages={effectivePages(d.pages, d.channel)}
        products={products}
        theme={comparison ? { ...theme, ...comparison.theme } : theme}
        language={language}
        mainLocale={mainLocale}
        channel={d.channel}
        request={request}
        decorate={
          !comparison && !sideBySide
            ? (block, index, section, parent) => (
                <EditableSection
                  key={block.id}
                  block={block}
                  index={index}
                  parent={parent}
                  count={
                    parent
                      ? (d
                          .draft!.content.blocks.find(
                            (b) => b.id === parent.section,
                          )
                          ?.cells?.find((c) => c.id === parent.cell)?.blocks
                          .length ?? 0)
                      : d.draft!.content.blocks.length
                  }
                  selected={d.selected === block.id}
                >
                  {section}
                </EditableSection>
              )
            : undefined
        }
        cellTrailing={
          !comparison && !sideBySide
            ? (parent, count) => <CellEnd parent={parent} count={count} />
            : undefined
        }
        trailing={
          !comparison && !sideBySide ? (
            <>
              <DropPosition at={page.content.blocks.length} />
              {writable && !page.content.blocks.length && <EmptyCanvas />}
            </>
          ) : undefined
        }
        selected={d.selected}
        onSelect={(id, additive) => {
          if (additive && !id.startsWith("chrome."))
            d.setSelection(
              d.selection.includes(id)
                ? d.selection.filter((s) => s !== id)
                : [...d.selection.filter((s) => !s.startsWith("chrome.")), id],
            );
          else d.setSelected(id);
          onEdit();
        }}
        onInline={
          writable && !comparison
            ? (id, text) =>
                d.dispatch([
                  { op: "setText", target: id, language, value: text },
                ])
            : undefined
        }
      />
    );
  const content =
    kind === "product" ? (
      product ? (
        <NativeProductPreview
          id={product.id}
          request={request}
          workspace={workspace}
          channel={d.channel}
          language={language}
          renderLayout={render}
        />
      ) : (
        <main className="shop-content">
          <p role="status">{t("productUnavailable")}</p>
          {render(
            Object.fromEntries(
              page!.content.blocks
                .filter((block) => block.kind === "native")
                .map((block) => [
                  block.id,
                  <h2>{contentText(block.text, language, mainLocale)}</h2>,
                ]),
            ),
          )}
        </main>
      )
    ) : kind === "category" ? (
      <NativeCategoryPreview
        request={request}
        channel={d.channel}
        language={language}
        category={previewId}
        onCategory={onCategory}
        onCategories={onCategories}
        renderLayout={render}
      />
    ) : surface ? (
      <main className="shop-content">
        {render(nativeSurface(surface, language, t("surfaceSample")))}
      </main>
    ) : (
      render()
    );
  if (sideBySide)
    // Read-only previews of every viewport at once; editing stays in the single canvas.
    return (
      <div className="designer-side-by-side">
        {(["desktop", "tablet", "mobile"] as const).map((kind) => (
          <figure key={kind}>
            <figcaption>
              {kind === "desktop" ? x("desktop") : x(kind)}
            </figcaption>
            <StorefrontCanvas
              previewOnly
              pageKey={d.draft?.id}
              request={request}
              workspace={workspace}
              shopName={shopName}
              channel={d.channel}
              language={language}
              device={kind}
              appearance={d.draft ? theme : undefined}
              products={d.context!.catalogue.elements}
              onHome={onHome}
            >
              {content}
            </StorefrontCanvas>
          </figure>
        ))}
      </div>
    );
  return (
    <StorefrontCanvas
      key={`${workspace}:${d.channel}:${language}`}
      pageKey={d.draft?.id}
      request={request}
      workspace={workspace}
      shopName={shopName}
      channel={d.channel}
      language={language}
      device={device}
      appearance={d.draft ? theme : undefined}
      products={d.context!.catalogue.elements}
      onHome={onHome}
      onSnapshot={onSnapshot}
      onKey={onKey}
      onChrome={
        d.draft && writable && !comparison
          ? (id) => {
              d.setSelected(id);
              onEdit();
            }
          : undefined
      }
    >
      {content}
    </StorefrontCanvas>
  );
}
