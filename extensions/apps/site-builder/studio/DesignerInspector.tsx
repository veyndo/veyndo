/** Visible edit, element, agent and history modes share the same native draft and approval path. */
import { Button } from "../../../../frontend/src/kit/ui";
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { AppPanelHandle } from "../../../../components/apps/ui/admin/developer/AppPanelSizing";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import ContentLanguagePicker from "../../../../frontend/src/shared/i18n/ContentLanguagePicker";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import PrivateFormInbox from "../../../../frontend/src/shared/apps/PrivateFormInbox";
import type { Page, Theme } from "../model";
import type { SiteProduct } from "../Renderer";
import type { Designer } from "./useDesigner";
import PageInspector from "./PageInspector";
import PageHistory from "./PageHistory";
import DesignAgent from "./DesignAgent";
import BlockPalette from "./BlockPalette";
import { useDesignText } from "./design-i18n";
import { useWorkspaceText } from "./workspace-i18n";
import { useBlocks } from "./useBlockEditing";
import LayersPanel from "./LayersPanel";
import ProtectionToggle from "./ProtectionToggle";
import DesignChat from "./DesignChat";
import ChromeInspector from "./ChromeInspector";
import { useWysiwygText } from "./wysiwyg-i18n";
import type { Breakpoint } from "../model";
import QualityPanel from "./QualityPanel";
import type { GlassProposal } from "./useGlassProposal";
export type DesignerMode =
  "edit" | "layers" | "blocks" | "agent" | "quality" | "history";
export default function DesignerInspector({
  width,
  onWidth,
  d,
  request,
  rights,
  writable,
  theme,
  products,
  setShowPages,
  onPreview,
  setup,
  mode,
  onMode,
  onPrepare,
  scopeKey,
  onViewport,
  initialReference,
  proposal,
  proposalNotice,
  onProposalDone,
  breakpoint = "base",
  onOpenPage,
  onShoppers,
}: {
  breakpoint?: Breakpoint;
  onOpenPage: (page: Page) => void;
  onShoppers?: () => void;
  width: number;
  onWidth: (value: number) => void;
  scopeKey: string;
  initialReference?: string;
  proposal?: GlassProposal;
  proposalNotice?: ReactNode;
  onProposalDone?: () => void;
  onViewport: (device: "desktop" | "mobile") => void;
  setup?: ReactNode;
  d: Designer;
  request: RequestFn;
  rights: string[];
  writable: boolean;
  theme: Theme;
  products: SiteProduct[];
  setShowPages: (value: boolean) => void;
  onPreview: (page: Page | null) => void;
  mode: DesignerMode;
  onMode: (mode: DesignerMode) => void;
  onPrepare: () => Promise<Page | undefined>;
}) {
  const t = useDesignText(),
    w = useWorkspaceText(),
    x = useWysiwygText(),
    { mainLocale } = useContentLanguage();
  const panel = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (panel.current) panel.current.scrollTop = 0;
  }, [mode, d.selected, d.draft?.id]);
  const block = d.draft?.content.blocks.find((b) => b.id === d.selected);
  const editing = useBlocks();
  // Until somebody decides, the alternatives are open only while no page is. A request or work inside keeps them open: the result says what was merged.
  const [alternatives, setAlternatives] = useState<boolean>();
  const requested = !!initialReference || !!proposal;
  useEffect(() => {
    if (requested) setAlternatives(true);
  }, [requested]);
  const keepOpen = () => setAlternatives(true);
  return (
    <aside className="designer-inspector" aria-label={t("tools")}>
      <AppPanelHandle side="inspector" value={width} onChange={onWidth} />
      <div className="designer-modes" role="tablist" aria-label={t("tools")}>
        {(
          ["edit", "layers", "blocks", "agent", "quality", "history"] as const
        ).map((value) => (
          <button
            type="button"
            key={value}
            role="tab"
            aria-selected={mode === value}
            onClick={() => onMode(value)}
          >
            <Icon
              name={
                value === "edit"
                  ? "settings"
                  : value === "layers"
                    ? "menu"
                    : value === "quality"
                      ? "gauge"
                      : value === "blocks"
                        ? "layers"
                        : value === "agent"
                          ? "spark"
                          : "history"
              }
              size={16}
            />
            {value === "layers" || value === "quality" ? x(value) : w(value)}
          </button>
        ))}
      </div>
      <div
        ref={panel}
        className="designer-panel-scroll"
        role="tabpanel"
        aria-label={mode === "layers" || mode === "quality" ? x(mode) : w(mode)}
      >
        {setup}
        {!setup && d.selection.length > 1 && (
          <p className="designer-context-hint" role="status">
            {x("hintMulti", { count: d.selection.length })}
          </p>
        )}
        {!setup && d.draft && breakpoint !== "base" && mode === "edit" && (
          <p className="designer-context-hint">
            {x("hintViewport", { viewport: x(breakpoint) })}
          </p>
        )}
        {!setup && mode === "layers" && <LayersPanel />}
        {!setup && mode === "quality" && d.draft && (
          <QualityPanel page={d.draft} theme={theme} onShoppers={onShoppers} />
        )}
        {mode === "blocks" && (
          <BlockPalette
            elements={d.context?.elements ?? []}
            disabled={
              !writable ||
              !editing?.enabled ||
              (d.draft?.content.blocks.length ?? 0) >= 24
            }
            onAdd={(block) => editing?.insert(block)}
          />
        )}
        {!setup && mode === "agent" && d.draft && (
          <DesignChat
            request={request}
            d={d}
            breakpoint={breakpoint}
            disabled={!writable || !rights.includes("assistant.use")}
            onPrepare={onPrepare}
            onOpenPage={onOpenPage}
            theme={theme}
            products={products}
          />
        )}
        {!setup && (
          <details
            className="designer-alternatives"
            hidden={mode !== "agent"}
            open={alternatives ?? (requested || !d.draft)}
          >
            <summary
              onClick={(event) => {
                event.preventDefault();
                setAlternatives(
                  !(event.currentTarget.parentElement as HTMLDetailsElement)
                    .open,
                );
              }}
            >
              {x("alternatives")}
            </summary>
            <div onFocus={keepOpen} onClick={keepOpen}>
              <DesignAgent
                initialReference={initialReference}
                proposal={proposal}
                proposalNotice={proposalNotice}
                key={scopeKey}
                request={request}
                page={d.draft}
                selected={d.selected}
                disabled={!writable || !rights.includes("assistant.use")}
                onViewport={onViewport}
                onPreview={onPreview}
                onPrepare={onPrepare}
                onApplied={async () => {
                  onPreview(null);
                  onProposalDone?.();
                  await d.adopt();
                }}
              />
            </div>
          </details>
        )}
        {!setup && mode === "edit" && !d.draft && (
          <div className="designer-welcome">
            <div className="designer-welcome-symbol">
              <Icon name="palette" size={28} />
            </div>
            <h2>{t("nativeHome")}</h2>
            <p>{w("choose")}</p>
            <Button
              tone="primary"
              type="button"
              disabled={!writable}
              onClick={() => void onPrepare()}
            >
              {w("prepare")}
            </Button>
            <Button type="button" onClick={() => onMode("agent")}>
              <Icon name="spark" size={16} />
              {w("agent")}
            </Button>
            <Button type="button" onClick={() => setShowPages(true)}>
              {w("addPage")}
            </Button>
          </div>
        )}
        {!setup &&
          mode === "edit" &&
          d.draft &&
          d.selected.startsWith("chrome.") && (
            <>
              <ContentLanguagePicker />
              <ChromeInspector page={d.draft} focus={d.selected} />
            </>
          )}
        {!setup &&
          mode === "edit" &&
          d.draft &&
          !d.selected.startsWith("chrome.") && (
            <>
              <ContentLanguagePicker />
              <ProtectionToggle d={d} disabled={!writable} />
              <PageInspector
                canGenerate={rights.includes("assistant.use")}
                page={d.draft}
                appearance={theme}
                block={block}
                products={products}
                request={request}
                workspace={scopeKey.split(":")[0]}
                onSearch={d.search}
                disabled={!writable}
                onChange={d.edit}
                onSelect={d.setSelected}
              />
            </>
          )}
        {!setup && mode === "history" && d.draft && (
          <>
            <h2>{w("history")}</h2>
            {rights.includes("apps.read") && (
              <PageHistory
                theme={theme}
                request={request}
                page={d.draft}
                selected={d.selected}
                disabled={!writable}
                onRestore={(page) => {
                  d.edit(page);
                  onMode("edit");
                }}
              />
            )}
            {rights.includes("customers.pii") &&
              rights.includes("customers.read") && (
                <PrivateFormInbox
                  key={d.draft.id}
                  request={request}
                  pageId={d.draft.id}
                  mainLocale={mainLocale}
                  labels={Object.fromEntries(
                    d.draft.content.blocks.flatMap((b) =>
                      b.fields.map((f) => [`${b.id}:${f.id}`, f.label]),
                    ),
                  )}
                />
              )}
          </>
        )}
      </div>
    </aside>
  );
}
