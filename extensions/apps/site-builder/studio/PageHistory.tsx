/** Whole-page and section restoration use retained native app revisions; restoration is an editable draft. A version compares visually with the current draft: the changed sections (as commands) and both pages side by side. */
import { useState } from "react";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import type { Page, PageFields, Theme } from "../model";
import { useEditorText } from "./editor-i18n";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { commandTarget } from "../commands";
import { diffPages } from "../commands-diff";
import SiteRenderer from "../Renderer";
import { useCanvas } from "./canvas-context";
import { useWysiwygText } from "./wysiwyg-i18n";
import { opWord, useTargetLabel } from "./TrackedChanges";

/** Before/now miniatures and the changed targets between a version and the current draft. */
function VersionCompare({
  version,
  page,
  theme,
}: {
  version: Page;
  page: Page;
  theme: Theme;
}) {
  const w = useWysiwygText(),
    canvas = useCanvas(),
    label = useTargetLabel(page),
    { language, mainLocale } = useContentLanguage();
  const changes = diffPages(version, page);
  const targets = [
    ...new Map(changes.map((c) => [commandTarget(c), c])).values(),
  ];
  const mini = (p: Page) => (
    <div className="designer-variant-preview" aria-hidden="true">
      <SiteRenderer
        page={p}
        products={canvas?.products ?? []}
        theme={{ ...theme, ...p.theme }}
        language={language}
        mainLocale={mainLocale}
        request={canvas?.request ?? (async () => ({}))}
        channel={p.channel}
      />
    </div>
  );
  return (
    <div className="designer-version-compare">
      <p>{w("changedSections", { count: targets.length })}</p>
      <ul>
        {targets.map((c) => (
          <li key={commandTarget(c)}>
            <strong>{w(opWord(c.op))}</strong> {label(commandTarget(c))}
          </li>
        ))}
      </ul>
      <div className="designer-variant-grid">
        <figure>
          <figcaption>{w("before")}</figcaption>
          {mini(version)}
        </figure>
        <figure>
          <figcaption>{w("after")}</figcaption>
          {mini(page)}
        </figure>
      </div>
    </div>
  );
}
type Version = {
  revision: number;
  fields: PageFields;
  actor: string | null;
  source: string;
  createdAt: string;
};
export default function PageHistory({
  request,
  page,
  selected,
  disabled,
  onRestore,
  theme = {},
}: {
  theme?: Theme;
  request: RequestFn;
  page: Page;
  selected: string;
  disabled: boolean;
  onRestore: (page: Page) => void;
}) {
  const t = useEditorText(),
    w = useWysiwygText(),
    [rows, setRows] = useState<Version[]>([]),
    [error, setError] = useState("");
  return (
    <details
      className="designer-history"
      key={page.id}
      onToggle={(event) => {
        if (!event.currentTarget.open || !page.revision) return;
        setError("");
        void request(
          `/api/apps/site_builder/entities/pages/${encodeURIComponent(page.id)}/history`,
        )
          .then((v) => setRows(v.versions))
          .catch((e) => setError(e.message));
      }}
    >
      <summary>{t("history")}</summary>
      {error && <p role="alert">{error}</p>}
      {rows.map((v) => (
        <article key={v.revision}>
          <strong>{v.revision}</strong>
          <small>
            {v.createdAt} · {v.actor ?? v.source}
          </small>
          <button
            disabled={disabled}
            onClick={() => onRestore({ ...page, ...v.fields, status: "draft" })}
          >
            {t("restore")}
          </button>
          {selected &&
            v.fields.content.blocks.some((b) => b.id === selected) && (
              <button
                disabled={disabled}
                onClick={() => {
                  const old = v.fields.content.blocks.find(
                    (b) => b.id === selected,
                  )!;
                  onRestore({
                    ...page,
                    content: {
                      blocks: page.content.blocks.map((b) =>
                        b.id === selected ? old : b,
                      ),
                    },
                  });
                }}
              >
                {t("restoreSection")}
              </button>
            )}
          <details>
            <summary>{w("compare")}</summary>
            <VersionCompare
              version={{ ...page, ...v.fields }}
              page={page}
              theme={theme}
            />
          </details>
        </article>
      ))}
    </details>
  );
}
