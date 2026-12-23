/** Whole-page and section restoration use retained native app revisions; restoration is an editable draft. A version compares visually with the current draft: the changed sections (as commands) and both pages side by side. */
import { useState } from "react";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import type { Page, PageFields, Theme } from "../model";
import { useEditorText } from "./editor-i18n";
import { useActorName } from "../../../../frontend/src/shared/history/actor-name";
import { useLocale } from "../../../../frontend/src/shared/i18n/i18n";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { commandTarget } from "../commands";
import { diffPages } from "../commands-diff";
import PageMiniature from "./PageMiniature";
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
    <PageMiniature
      page={p}
      theme={theme}
      products={canvas?.products ?? []}
      language={language}
      mainLocale={mainLocale}
      request={canvas?.request}
    />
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
/** One version against the draft; its pictures are drawn when somebody opens the comparison. */
function CompareWithDraft(props: Parameters<typeof VersionCompare>[0]) {
  const w = useWysiwygText(),
    [open, setOpen] = useState(false);
  return (
    <details onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{w("compare")}</summary>
      {open && <VersionCompare {...props} />}
    </details>
  );
}
type Version = {
  revision: number;
  fields: PageFields;
  actor: string | null;
  /** The person behind the actor; none for the system. */
  actorName: string | null;
  source: string;
  createdAt: string;
  /** The merchant's name for this version, if any. */
  label?: string | null;
};
/** Names one version inline; the name is stored with the version on the server. */
function NameVersion({
  version,
  onSave,
}: {
  version: Version;
  onSave: (label: string) => Promise<void>;
}) {
  const w = useWysiwygText();
  const [value, setValue] = useState(version.label ?? "");
  return (
    <form
      className="designer-version-name"
      onSubmit={(e) => {
        e.preventDefault();
        if (value.trim()) void onSave(value.trim());
      }}
    >
      <input
        aria-label={`${w("versionName")} · ${version.revision}`}
        value={value}
        maxLength={80}
        placeholder={w("versionName")}
        onChange={(e) => setValue(e.target.value)}
      />
      <button
        type="submit"
        disabled={!value.trim() || value.trim() === version.label}
      >
        {w("nameVersion")}
      </button>
    </form>
  );
}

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
    { locale } = useLocale(),
    actorName = useActorName(),
    [rows, setRows] = useState<Version[]>([]),
    [error, setError] = useState(""),
    [message, setMessage] = useState(""),
    [pair, setPair] = useState<[string, string]>(["", "current"]);
  const base = `/api/apps/site_builder/entities/pages/${encodeURIComponent(page.id)}/history`;
  const load = () =>
    request(base)
      .then((v) => setRows(v.versions))
      .catch((e) => setError(e.message));
  const name = async (version: Version, label: string) => {
    setError("");
    try {
      await request(`${base}/${version.revision}/label`, { label }, "PUT");
      setMessage(
        w("versionNamed", { revision: version.revision, name: label }),
      );
      await load();
    } catch (e) {
      setError((e as Error).message);
    }
  };
  const named = rows.filter((v) => v.label);
  const pick = (key: string): Page | undefined =>
    key === "current"
      ? page
      : rows.find((v) => String(v.revision) === key) && {
          ...page,
          ...rows.find((v) => String(v.revision) === key)!.fields,
        };
  const versionLabel = (v: Version) =>
    v.label ? `${v.label} · ${v.revision}` : String(v.revision);
  const [first, second] = [pick(pair[0]), pick(pair[1])];
  return (
    <details
      className="designer-history"
      key={page.id}
      onToggle={(event) => {
        if (!event.currentTarget.open || !page.revision) return;
        setError("");
        void load();
      }}
    >
      <summary>{t("history")}</summary>
      {error && <p role="alert">{error}</p>}
      {message && <p role="status">{message}</p>}
      {!page.revision && <p>{w("saveVersionFirst")}</p>}
      <section
        className="designer-named-versions"
        aria-label={w("namedVersions")}
      >
        <h3>{w("namedVersions")}</h3>
        {!named.length && <p>{w("noNamed")}</p>}
        <ul>
          {named.map((v) => (
            <li key={v.revision}>
              <strong>{v.label}</strong> <small>{v.revision}</small>
              <button
                type="button"
                disabled={disabled}
                onClick={() =>
                  onRestore({ ...page, ...v.fields, status: "draft" })
                }
              >
                {w("restoreDraft")}
              </button>
            </li>
          ))}
        </ul>
      </section>
      {rows.length > 0 && (
        <section className="designer-compare-two" aria-label={w("compareTwo")}>
          <h3>{w("compareTwo")}</h3>
          <div className="designer-compare-picks">
            {([0, 1] as const).map((side) => (
              <label key={side}>
                {side === 0 ? w("pickA") : w("pickB")}
                <select
                  value={pair[side]}
                  onChange={(e) =>
                    setPair((p) =>
                      side === 0
                        ? [e.target.value, p[1]]
                        : [p[0], e.target.value],
                    )
                  }
                >
                  <option value="">—</option>
                  <option value="current">{w("after")}</option>
                  {rows.map((v) => (
                    <option key={v.revision} value={String(v.revision)}>
                      {versionLabel(v)}
                    </option>
                  ))}
                </select>
              </label>
            ))}
          </div>
          {first && second && (
            <VersionCompare version={first} page={second} theme={theme} />
          )}
        </section>
      )}
      {rows.map((v) => (
        <article key={v.revision}>
          <strong>{versionLabel(v)}</strong>
          <small>
            {new Date(v.createdAt).toLocaleString(locale)} ·{" "}
            {actorName(v.actor, v.actorName)}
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
          {!disabled && (
            <NameVersion version={v} onSave={(label) => name(v, label)} />
          )}
          <CompareWithDraft
            version={{ ...page, ...v.fields }}
            page={page}
            theme={theme}
          />
        </article>
      ))}
    </details>
  );
}
