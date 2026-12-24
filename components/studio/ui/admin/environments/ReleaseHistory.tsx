/** The releases of the live shop and what it consisted of after each: every unit by kind, the software that ran and what the models on sale need. A release can be taken back from here. */
import { useState } from "react";
import {
  Badge,
  Button,
  Card,
  Notice,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useWorkbenchText } from "../../../../../frontend/src/shared/i18n/workbench-i18n";
import { useReleaseText } from "./release-units-i18n";
import TakeBack from "./TakeBack";
import { useTakeBackText } from "./take-back-i18n";
import { useUnitNames } from "./useUnitNames";

export type PastRelease = {
  id: string;
  environment: string;
  selections: string[];
  /** What the shop calls the first of them today; one it no longer has is missing. */
  names?: Record<string, string>;
  createdAt: string;
  /** Whether the contents of the shop were stored with it. */
  recorded?: boolean;
  /** The release this one took back. */
  takesBack?: string | null;
  /** Who took it back, and when. */
  takenBack?: { id: string; at: string; by: string } | null;
};
type Versioned = { id: string; version: string };
type Unit = {
  key: string;
  change?: "added" | "changed" | null;
  value?: unknown;
};
type Contents = {
  origin: "live" | "release";
  createdAt: string;
  parent: { id: string } | null;
  software: { version?: string };
  requires: { capabilities: Versioned[]; apps: Versioned[] };
  mainLocale?: string;
  units: Unit[];
  removed: Unit[];
};

function ReleaseContents({ id, request }: { id: string; request: RequestFn }) {
  const { r, date, number } = useReleaseText();
  const { data, error } = useRead<Contents>(request, `/api/releases/${id}`);
  const names = useUnitNames(data?.mainLocale ?? "");
  if (error) return <Notice tone="danger">{(error as Error).message}</Notice>;
  if (!data) return <Spinner label={r("loading")} />;
  const changed = [
    ...data.units.filter((unit) => unit.change),
    ...data.removed.map((unit) => ({ ...unit, change: "removed" as const })),
  ];
  const kinds = new Map<string, Unit[]>();
  for (const unit of data.units) {
    const kind = names.kind(unit.key);
    kinds.set(kind, [...(kinds.get(kind) ?? []), unit]);
  }
  const needed = [...data.requires.capabilities, ...data.requires.apps];
  return (
    <section
      className="release-contents"
      aria-label={r(data.origin === "release" ? "contentsOf" : "recorded", {
        date: date(data.createdAt),
      })}
    >
      <p>
        {r("size", { count: number(data.units.length) })}
        {data.software.version &&
          ` · ${r("software", { version: data.software.version })}`}
      </p>
      {needed.length > 0 && (
        <p>
          {r("requires", {
            names: needed.map((one) => `${one.id} ${one.version}`).join(", "),
          })}
        </p>
      )}
      <h3>{r("changedHeading")}</h3>
      {!data.parent && <p>{r("first")}</p>}
      {data.parent && !changed.length && <p>{r("unchanged")}</p>}
      <ul>
        {changed.map((unit) => {
          const name = names.name(unit.key, unit.value);
          const kind = names.kind(unit.key);
          return (
            <li key={unit.key}>
              <strong>{name}</strong> {kind !== name && <Badge>{kind}</Badge>}{" "}
              <Badge tone="accent">{r(unit.change ?? "changed")}</Badge>
            </li>
          );
        })}
      </ul>
      <details>
        <summary>{r("everything")}</summary>
        {[...kinds].map(([kind, units]) => (
          <details key={kind}>
            <summary>
              {kind} · {number(units.length)}
            </summary>
            <ul>
              {units.map((unit) => (
                <li key={unit.key}>
                  {names.name(unit.key, unit.value)} <code>{unit.key}</code>
                </li>
              ))}
            </ul>
          </details>
        ))}
      </details>
    </section>
  );
}

export default function ReleaseHistory({
  releases,
  request,
  manage,
  onTakenBack,
}: {
  releases: PastRelease[];
  request: RequestFn;
  manage: boolean;
  onTakenBack: () => Promise<void>;
}) {
  const { w } = useWorkbenchText();
  const { r, date, number } = useReleaseText();
  const t = useTakeBackText();
  const names = useUnitNames("");
  const [open, setOpen] = useState("");
  const [returning, setReturning] = useState("");
  const [done, setDone] = useState(false);
  const [recorded, setRecorded] = useState<{ id: string }>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const record = async () => {
    setBusy(true);
    setError("");
    try {
      setRecorded(await request("/api/releases", {}));
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card>
      <Stack gap="4">
        <div>
          <h2>{w("history")}</h2>
          <p className="muted">{r("recordHint")}</p>
        </div>
        <Stack direction="row">
          <Button
            type="button"
            disabled={busy || !manage}
            onClick={() => void record()}
          >
            {r("record")}
          </Button>
        </Stack>
        {error && <Notice tone="danger">{error}</Notice>}
        {recorded && <ReleaseContents id={recorded.id} request={request} />}
        {done && <Notice tone="positive">{t("done")}</Notice>}
        <div>
          {releases.map((release) => {
            const shown = open === release.id;
            const first = release.selections.slice(0, 5);
            const before = releases.find((one) => one.id === release.takesBack);
            return (
              <Stack
                as="article"
                gap="2"
                className="release-change"
                key={release.id}
              >
                <p>
                  <strong>{date(release.createdAt)}</strong> ·{" "}
                  {first
                    .map((key) =>
                      names.full(key, { name: release.names?.[key] }),
                    )
                    .join("; ")}
                  {release.selections.length > first.length &&
                    ` … ${r("size", { count: number(release.selections.length) })}`}
                </p>
                {release.takesBack && (
                  <p>
                    {before
                      ? t("takesBack", { date: date(before.createdAt) })
                      : t("takesBackEarlier")}
                  </p>
                )}
                {release.takenBack && (
                  <p>
                    {t("takenBack", {
                      date: date(release.takenBack.at),
                      name: release.takenBack.by,
                    })}
                  </p>
                )}
                {release.recorded === false ? (
                  <p className="muted">{r("notRecorded")}</p>
                ) : (
                  <Stack direction="row">
                    <Button
                      type="button"
                      aria-expanded={shown}
                      onClick={() => setOpen(shown ? "" : release.id)}
                    >
                      {r(shown ? "hide" : "contents")}
                    </Button>
                    {!release.takenBack && (
                      <Button
                        type="button"
                        disabled={!manage}
                        aria-expanded={returning === release.id}
                        onClick={() => {
                          setDone(false);
                          setReturning(
                            returning === release.id ? "" : release.id,
                          );
                        }}
                      >
                        {t("takeBack")}
                      </Button>
                    )}
                  </Stack>
                )}
                {shown && <ReleaseContents id={release.id} request={request} />}
                {returning === release.id && (
                  <TakeBack
                    release={release}
                    request={request}
                    onClose={() => setReturning("")}
                    onDone={async () => {
                      setReturning("");
                      setDone(true);
                      await onTakenBack();
                    }}
                  />
                )}
              </Stack>
            );
          })}
        </div>
      </Stack>
    </Card>
  );
}
