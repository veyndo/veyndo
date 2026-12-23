/** Three-panel standard-shop editor inside the native shell; Storyfront retains its separate original editor. */
import { useEffect, useRef, useState } from "react";
import { useAppPanelSizing } from "../../../../components/apps/ui/admin/developer/AppPanelSizing";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import ConfirmDialog from "../../../../frontend/src/shared/ui/ConfirmDialog";
import type { PreviewCategory } from "./NativeCategoryPreview";
import {
  commercePage,
  layoutKind,
  type CommerceLayout,
} from "../commerce-layout";
import { commerceDraft } from "./commerce-layout-draft";
import DesignerPreviewPane from "./DesignerPreviewPane";
import { homeDraft } from "./home-draft";
import {
  inheritedTheme,
  effectivePages,
  explicitTheme,
  type Page,
} from "../model";
import { useDesignText } from "./design-i18n";
import { useEditorText } from "./editor-i18n";
import { type Designer } from "./useDesigner";
import PageTree from "./PageTree";
import usePageProducts from "../usePageProducts";
import DesignerInspector, { type DesignerMode } from "./DesignerInspector";
import DesignerHeader from "./DesignerHeader";
import type { HomeSnapshot } from "./StorefrontCanvas";
import "./designer.css";
import "./canvas.css";
import "./inspector.css";
import "./workspace.css";
import "./navigation.css";
import "./palette.css";
import { BlockEditingContext, useBlockEditing } from "./useBlockEditing";
import "./interactions.css";
import DesignSetup, { designIntent, intendedLayout } from "./DesignSetup";
import { surfaceParts } from "../../../../frontend/src/shared/commerce/surfaces";
import type { Props } from "./ShopDesigner";
import useCommerceCanvas from "./useCommerceCanvas";
import { preparePage } from "./prepare-page";
import useDesignResume from "./useDesignResume";
import { CanvasContext, breakpointOf } from "./canvas-context";
import useAutosave from "./useAutosave";
import useGlassProposal from "./useGlassProposal";
import ProposalNotice from "./ProposalNotice";
import useDesignerShortcuts from "./useDesignerShortcuts";
import CommandPalette, { type PaletteAction } from "./CommandPalette";
import DesignerCoach, { coachSeen } from "./DesignerCoach";
import DesignerStatus from "./DesignerStatus";
import KeyboardMap from "./KeyboardMap";
import { useWysiwygText } from "./wysiwyg-i18n";
import { newBlock } from "../model";
import { presetBlocks, presetCommands, presets } from "./section-library";
import "./wysiwyg.css";
import { MediaScope } from "../site-media";
import usePrivateMedia from "./usePrivateMedia";
import {
  allFindings,
  findingsBySection,
  type ShopperRun,
} from "./shopper-findings";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
export default function DesignerView({
  request,
  workspace,
  shopName,
  initialReference,
  initialProposal,
  onProposalConsumed,
  rights,
  sandbox,
  offerPlanLines,
  onEnvironments,
  onTest,
  onSandbox,
  d,
}: Props & { d: Designer }) {
  const t = useDesignText(),
    x = useWysiwygText(),
    e = useEditorText(),
    panels = useAppPanelSizing(),
    { language, mainLocale } = useContentLanguage();
  useEffect(() => {
    d.setCatalogueLanguage(language);
  }, [language]);
  const intent = designIntent();
  const resumeLayout = !!intendedLayout(intent);
  const [device, setDevice] = useState<"desktop" | "tablet" | "mobile">(() =>
      window.matchMedia("(max-width: 650px)").matches ? "mobile" : "desktop",
    ),
    [showPages, setShowPages] = useState(resumeLayout),
    [overview, setOverview] = useState(
      !initialReference && !initialProposal && !designIntent(),
    ),
    [toolsOpen, setToolsOpen] = useState(
      !!initialReference || !!initialProposal || !!designIntent(),
    ),
    [pendingChannel, setPendingChannel] = useState<string>(),
    [pendingHome, setPendingHome] = useState(false);
  const [shopperRun, setShopperRun] = useState<ShopperRun | null>(null);
  const media = usePrivateMedia(workspace);
  const [scrub, setScrub] = useState<{ id: string; value: number } | null>(
    null,
  );

  const [mode, setMode] = useState<DesignerMode>(
    initialReference || initialProposal || designIntent() === "agent"
      ? "agent"
      : designIntent() === "blocks"
        ? "blocks"
        : "edit",
  );
  const commerce = useCommerceCanvas(request, workspace, d.channel, () =>
    setOverview(false),
  );
  const [previewId, setPreviewId] = useState("");
  const [previewCategories, setPreviewCategories] = useState<PreviewCategory[]>(
    [],
  );
  const nativeSnapshot = useRef<HomeSnapshot | undefined>(undefined);
  const [snapshotScope, setSnapshotScope] = useState("");
  const scopeKey = `${workspace}:${d.channel}:${language}`;
  const [comparison, setComparison] = useState<Page | null>(null);
  useEffect(() => setComparison(null), [workspace, d.channel, request]);
  const requiresForms =
    d.draft?.content.blocks.some((block) => block.kind === "form") ?? false;
  const missing = (
    requiresForms ? ["site_builder", "site_forms"] : ["site_builder"]
  ).find((id) => !d.context!.installed.includes(id));
  const writable = sandbox && rights.includes("channels.manage") && !missing;
  const open = (page: Page) => {
    d.open(page);
    commerce.setVisible(false);
    setComparison(null);
  };
  /** The document of a commerce page: the shop's own, or the controls and records its published offers start with. */
  const layoutPage = (kind: CommerceLayout) =>
    commercePage(d.workingPages, d.channel, kind) ??
    commerceDraft(
      kind,
      d.channel,
      mainLocale,
      language,
      surfaceParts(
        kind,
        (offerPlanLines ?? []).map((line) => line.commitment),
      ),
    );
  const beginSetup = useDesignResume({
    workspace,
    request,
    sandbox,
    writable,
    missing,
    d,
    language,
    mainLocale,
    nativeSnapshot,
    snapshotScope,
    scopeKey,
    setMode,
    openLayout: (kind) => d.open(layoutPage(kind)),
  });
  const openLayout = (kind: CommerceLayout, id: string) => {
    setPreviewId(id);
    setOverview(false);
    setToolsOpen(true);
    setShowPages(true);
    if (layoutKind(d.draft) !== kind) open(layoutPage(kind));
    if (!writable) beginSetup(`${kind}-layout`);
    else setMode("edit");
  };
  const layout = layoutKind(d.draft);
  const previewProducts = d.context!.catalogue.elements;
  const previewOptions: { id: string }[] =
    layout === "product"
      ? previewProducts
      : layout === "category"
        ? previewCategories
        : [];
  const currentPreviewId =
    previewOptions.find((item) => item.id === previewId)?.id ??
    previewOptions[0]?.id ??
    "";
  useEffect(() => {
    if (!d.loaded || d.draft || resumeLayout) return;
    const pages = effectivePages(d.pages, d.channel);
    const home = pages.find(
      (p) => p.slug === "home" && p.status !== "archived",
    );
    if (home) d.open(home);
  }, [d.loaded, d.pages, d.channel, d.draft, resumeLayout]);
  const customizeHome = (
    snapshot: HomeSnapshot,
    section: "hero" | "products",
  ) => {
    if (d.draft) return;
    if (!sandbox || missing) {
      beginSetup(section);
      return;
    }
    if (!writable) {
      d.setError(t("readOnly"));
      return;
    }
    const page = homeDraft(
      d.channel,
      mainLocale,
      language,
      d.context!.catalogue.elements,
      snapshot,
    );
    d.open(page);
    setMode("edit");
    d.setSelected(
      section === "hero"
        ? page.content.blocks[0].id
        : page.content.blocks[1].id,
    );
  };
  const editing = useBlockEditing({
    d,
    enabled: writable && !comparison,
    scope: `${workspace}:${d.channel}:${language}`,
    prepare: () =>
      nativeSnapshot.current
        ? homeDraft(
            d.channel,
            mainLocale,
            language,
            d.context!.catalogue.elements,
            nativeSnapshot.current,
          )
        : undefined,
    onSelect: () => {
      setMode((m) => (m === "agent" || m === "layers" ? m : "edit"));
      setToolsOpen(true);
    },
  });
  const theme = {
    ...inheritedTheme(d.pages, d.channel),
    ...explicitTheme(d.draft?.theme),
  };
  const breakpoint = breakpointOf(device);
  const [palette, setPalette] = useState(false),
    [coach, setCoach] = useState(false),
    [spoken, setSpoken] = useState(""),
    [keyboard, setKeyboard] = useState(false),
    [sideBySide, setSideBySide] = useState(false);
  useEffect(() => {
    if (writable && d.draft && !coachSeen()) setCoach(true);
  }, [writable, !!d.draft]);
  useAutosave(d, writable && !comparison);
  const glass = useGlassProposal({
    incoming: initialProposal,
    ready: writable,
    d,
    nativeHome: () =>
      nativeSnapshot.current && snapshotScope === scopeKey
        ? homeDraft(
            d.channel,
            mainLocale,
            language,
            d.context!.catalogue.elements,
            nativeSnapshot.current,
          )
        : undefined,
    onOpen: open,
    onShow: () => {
      setOverview(false);
      commerce.setVisible(false);
      setToolsOpen(true);
      setMode("agent");
    },
    onConsumed: onProposalConsumed,
  });
  const selectedBlock = d.draft?.content.blocks.find(
    (block) => block.id === d.selected,
  );
  const openAgent = () => {
    setOverview(false);
    commerce.setVisible(false);
    setToolsOpen(true);
    if (!writable || missing) beginSetup("agent");
    else setMode("agent");
  };
  const showMode = (next: DesignerMode) => {
    setOverview(false);
    commerce.setVisible(false);
    setToolsOpen(true);
    setMode(next);
  };
  const frameKeys = useDesignerShortcuts({
    d,
    editing,
    enabled: writable && !comparison,
    onPalette: () => setPalette(true),
    onKeyboardMap: () => setKeyboard(true),
    announce: setSpoken,
    words: {
      copied: (count) => x("copied", { count }),
      pasted: (count) => x("pasted", { count }),
      undone: x("undone"),
      redone: x("redone"),
    },
  });
  const canEdit = writable && !!d.draft && !comparison;
  const insertAt = () => {
    const at =
      d.draft?.content.blocks.findIndex((b) => b.id === d.selected) ?? -1;
    return at < 0 ? (d.draft?.content.blocks.length ?? 0) : at + 1;
  };
  const paletteActions: PaletteAction[] = [
    {
      id: "undo",
      group: "groupEdit",
      label: x("undo"),
      shortcut: "⌘Z",
      disabled: !canEdit || !d.canUndo,
      run: d.undo,
    },
    {
      id: "redo",
      group: "groupEdit",
      label: x("redo"),
      shortcut: "⇧⌘Z",
      disabled: !canEdit || !d.canRedo,
      run: d.redo,
    },
    {
      id: "save",
      group: "groupEdit",
      label: x("saveNow"),
      shortcut: "⌘S",
      disabled: !canEdit || !d.dirty,
      run: () => void d.save(),
    },
    {
      id: "duplicate",
      group: "groupEdit",
      label: x("duplicate"),
      shortcut: "⌘D",
      disabled: !canEdit || !d.selection.length,
      run: () => editing.duplicate(),
    },
    {
      id: "copy",
      group: "groupEdit",
      label: x("copy"),
      shortcut: "⌘C",
      disabled: !canEdit || !d.selection.length,
      run: () => editing.copy(),
    },
    {
      id: "paste",
      group: "groupEdit",
      label: x("paste"),
      shortcut: "⌘V",
      disabled: !canEdit || !editing.canPaste(),
      run: () => editing.paste(),
    },
    {
      id: "remove",
      group: "groupEdit",
      label: x("remove"),
      shortcut: "⌫",
      disabled: !canEdit || !d.selection.length,
      run: () => editing.remove(),
    },
    {
      id: "up",
      group: "groupEdit",
      label: x("moveUp"),
      shortcut: "⌥↑",
      disabled: !canEdit || !d.selected,
      run: () => editing.move(d.selected, -1),
    },
    {
      id: "down",
      group: "groupEdit",
      label: x("moveDown"),
      shortcut: "⌥↓",
      disabled: !canEdit || !d.selected,
      run: () => editing.move(d.selected, 1),
    },
    {
      id: "nest",
      group: "groupEdit",
      label: x("nest"),
      disabled: !canEdit || d.selection.length < 2,
      run: () => editing.nest(),
    },
    {
      id: "all",
      group: "groupEdit",
      label: x("selectAll"),
      shortcut: "⌘A",
      disabled: !canEdit,
      run: () => d.setSelection(d.draft!.content.blocks.map((b) => b.id)),
    },
    {
      id: "none",
      group: "groupEdit",
      label: x("deselect"),
      shortcut: "Esc",
      disabled: !d.selection.length,
      run: () => d.setSelection([]),
    },
    ...(["hero", "text", "products", "image", "form", "articles"] as const).map(
      (kind): PaletteAction => ({
        id: `insert-${kind}`,
        group: "groupInsert",
        label: x("insert", { element: t(kind) }),
        disabled: !canEdit || (d.draft?.content.blocks.length ?? 24) >= 24,
        run: () => editing.insert(newBlock(kind, mainLocale, t(kind))),
      }),
    ),
    ...presets.map((preset): PaletteAction => ({
      id: `preset-${preset.id}`,
      group: "groupInsert",
      label: x("insert", { element: x(preset.id) }),
      disabled: !canEdit,
      run: () => {
        const blocks = presetBlocks(preset.id, mainLocale, x);
        if (d.dispatch(presetCommands(blocks, insertAt())))
          d.setSelection(blocks.map((b) => b.id));
      },
    })),
    ...(["desktop", "tablet", "mobile"] as const).map(
      (kind): PaletteAction => ({
        id: `view-${kind}`,
        group: "groupView",
        label: x("view", { viewport: x(kind) }),
        run: () => setDevice(kind),
      }),
    ),
    {
      id: "layers",
      group: "groupView",
      label: x("openLayers"),
      run: () => showMode("layers"),
    },
    {
      id: "tour",
      group: "groupView",
      label: x("showTour"),
      run: () => setCoach(true),
    },
    {
      id: "keys",
      group: "groupView",
      label: x("keyboard"),
      shortcut: "?",
      run: () => setKeyboard(true),
    },
    {
      id: "side-by-side",
      group: "groupView",
      label: x("allViewports"),
      run: () => setSideBySide((v) => !v),
    },
    { id: "agent", group: "groupPage", label: x("openAgent"), run: openAgent },
    {
      id: "theme",
      group: "groupPage",
      label: x("openTheme"),
      disabled: !d.draft,
      run: () => {
        d.setSelected("");
        showMode("edit");
      },
    },
    {
      id: "chrome",
      group: "groupPage",
      label: x("openChrome"),
      disabled: d.draft?.slug !== "home",
      run: () => {
        d.setSelected("chrome.navigation");
        showMode("edit");
      },
    },
    {
      id: "review",
      group: "groupPage",
      label: x("review"),
      disabled: !rights.includes("environments.read"),
      run: onEnvironments,
    },
    {
      id: "preview",
      group: "groupPage",
      label: x("previewTwin"),
      disabled: !sandbox,
      run: () =>
        window.open(
          `/?shop=${encodeURIComponent(workspace)}`,
          "_blank",
          "noopener",
        ),
    },
  ];
  // Findings follow every edit of the draft once a shopper check ran.
  const shopperFindings =
    shopperRun && d.draft
      ? allFindings(
          shopperRun,
          d.draft,
          effectivePages(d.pages, d.channel),
          d.context!.catalogue.elements,
          (map) => contentText(map ?? {}, language, mainLocale),
        )
      : [];
  const canvasControls = {
    d,
    breakpoint,
    products: d.context!.catalogue.elements,
    pages: effectivePages(d.pages, d.channel),
    writable: canEdit,
    onAgent: openAgent,
    announce: setSpoken,
    request,
    openPage: open,
    sandbox,
    offerPlanLines,
    scrub,
    setScrub,
    shopper: {
      run: shopperRun,
      setRun: setShopperRun,
      findings: shopperFindings,
      counts: findingsBySection(shopperFindings),
    },
  };
  const selection = usePageProducts(
    comparison ?? d.draft,
    d.context!.catalogue.elements,
    `${workspace}:${d.channel}:${language}`,
    async (ids) =>
      (
        await request(
          `/api/merchant/site/context?channel=${encodeURIComponent(d.channel)}&locale=${encodeURIComponent(language)}&ids=${encodeURIComponent(JSON.stringify(ids))}`,
        )
      ).catalogue.elements,
  );
  const setup =
    !writable || missing ? (
      <>
        {initialProposal && (
          <p className="designer-context-hint" role="status">
            {x("proposalKept", { instruction: initialProposal.instruction })}
          </p>
        )}
        <DesignSetup
          request={request}
          workspace={workspace}
          rights={rights}
          sandbox={sandbox}
          installed={d.context!.installed}
          requiresForms={requiresForms}
          loaded={d.loaded}
          onSandbox={onSandbox}
          onReload={d.load}
        />
      </>
    ) : null;
  return (
    <BlockEditingContext.Provider value={editing}>
      <MediaScope.Provider value={media}>
        <CanvasContext.Provider value={canvasControls}>
          <div className="shop-designer">
            <DesignerHeader
              d={d}
              dataEditing={commerce.visible && !overview}
              rights={rights}
              sandbox={sandbox}
              writable={writable}
              creating={false}
              selectionError={!!selection.error}
              onChannel={(channel) => {
                if (d.hasUnsaved || commerce.dirty) setPendingChannel(channel);
                else d.changeChannel(channel);
              }}
              onSandbox={() => beginSetup(layout ? `${layout}-layout` : "edit")}
              onEnvironments={onEnvironments}
              onTest={onTest}
              onAgent={openAgent}
              agentOpen={mode === "agent"}
              status={
                <DesignerStatus d={d} workspace={workspace} sandbox={sandbox} />
              }
            />

            <div
              className={`designer-layout ${overview || commerce.visible || !toolsOpen ? "is-overview" : showPages ? "with-pages" : ""}`}
              style={panels.style}
            >
              {showPages && !overview && !commerce.visible && (
                <PageTree
                  d={d}
                  writable={writable}
                  onOpen={open}
                  onAdd={() => setMode("blocks")}
                  onEdit={() => setMode("edit")}
                  onHome={() => {
                    if (d.dirty) setPendingHome(true);
                    else d.close();
                  }}
                />
              )}
              <DesignerPreviewPane
                {...{
                  d,
                  workspace,
                  shopName,
                  request,
                  language,
                  mainLocale,
                  rights,
                  sandbox,
                  overview,
                  setOverview,
                  commerce,
                  showPages,
                  setShowPages,
                  toolsOpen,
                  setToolsOpen,
                  writable,
                  device,
                  setDevice,
                  scopeKey,
                  openLayout,
                  open,
                  setPendingHome,
                  layout,
                  offerPlanLines,
                  previewId: currentPreviewId,
                  setPreviewId,
                  setPreviewCategories,
                  theme,
                  products: selection.products,
                  comparison,
                  onHome: customizeHome,
                  onSnapshot: (snapshot) => {
                    nativeSnapshot.current = snapshot;
                    setSnapshotScope(scopeKey);
                  },
                  onEdit: () => {
                    setMode((m) =>
                      m === "agent" || m === "layers" ? m : "edit",
                    );
                    setToolsOpen(true);
                  },
                  onKey: frameKeys,
                  sideBySide,
                  onSideBySide: () => setSideBySide((v) => !v),
                }}
              />
              <div
                hidden={overview || commerce.visible || !toolsOpen}
                style={{
                  display:
                    overview || commerce.visible || !toolsOpen
                      ? "none"
                      : "contents",
                }}
              >
                <DesignerInspector
                  width={panels.widths.inspector}
                  onWidth={(value) => panels.resize("inspector", value)}
                  initialReference={initialReference}
                  proposal={glass.proposal}
                  proposalNotice={
                    glass.proposal && (
                      <ProposalNotice
                        proposal={glass.proposal}
                        section={
                          selectedBlock
                            ? contentText(
                                selectedBlock.text,
                                language,
                                mainLocale,
                              ) || t(selectedBlock.kind)
                            : ""
                        }
                        onWholePage={glass.useWholePage}
                        onDismiss={glass.dismiss}
                      />
                    )
                  }
                  onProposalDone={glass.dismiss}
                  onViewport={setDevice}
                  scopeKey={`${workspace}:${d.channel}`}
                  d={d}
                  request={request}
                  rights={rights}
                  writable={writable}
                  theme={theme}
                  products={selection.products}
                  setShowPages={setShowPages}
                  setup={setup}
                  mode={mode}
                  onMode={(next) => {
                    // The live shop opens the read-only quality tab (shopper findings, A/B start and readout); every edit needs a sandbox.
                    if (
                      (!writable && !(next === "quality" && d.draft)) ||
                      missing
                    )
                      beginSetup(
                        ["history", "layers", "quality"].includes(next)
                          ? "edit"
                          : (next as "agent" | "blocks" | "edit"),
                      );
                    else {
                      setMode(next);
                      setToolsOpen(true);
                    }
                  }}
                  onPrepare={() =>
                    preparePage(
                      d,
                      !!writable,
                      () => beginSetup("edit"),
                      nativeSnapshot.current,
                      mainLocale,
                      language,
                      e("unavailable"),
                    )
                  }
                  onPreview={setComparison}
                  breakpoint={breakpoint}
                  onOpenPage={open}
                  onShoppers={
                    onTest && sandbox && d.channel !== "*"
                      ? () => onTest(d.channel)
                      : undefined
                  }
                />
              </div>
            </div>
            <p
              className="visually-hidden-status"
              role="status"
              aria-live="polite"
            >
              {spoken}
            </p>
            {palette && (
              <CommandPalette
                actions={paletteActions}
                onClose={() => setPalette(false)}
              />
            )}
            {coach && <DesignerCoach onClose={() => setCoach(false)} />}
            {keyboard && <KeyboardMap onClose={() => setKeyboard(false)} />}
            {(commerce.pending ||
              pendingHome ||
              pendingChannel !== undefined) && (
              <ConfirmDialog
                title={t("discardTitle")}
                onCancel={() => {
                  commerce.cancel();
                  setPendingHome(false);
                  setPendingChannel(undefined);
                }}
                onConfirm={() => {
                  commerce.confirm();
                  if (pendingHome) d.close();
                  setPendingHome(false);
                  if (pendingChannel !== undefined) {
                    commerce.setDirty(false);
                    d.changeChannel(pendingChannel);
                  }
                  setPendingChannel(undefined);
                }}
                confirmLabel={t("discardTitle")}
              >
                <p>{t("discardHint")}</p>
              </ConfirmDialog>
            )}
          </div>
        </CanvasContext.Provider>
      </MediaScope.Provider>
    </BlockEditingContext.Provider>
  );
}
