/** A/B test of the open page against a variant page through the experiments owner: prepared in a sandbox, carried to the live shop by the reviewed release, started and read out on the live shop. */
import { useEffect, useState } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { isGlobal } from "../Renderer";
import { layoutKind } from "../commerce-layout";
import { newPage, type Page } from "../model";
import { useCanvas } from "./canvas-context";
import { useWysiwygText } from "./wysiwyg-i18n";

type Experiment = {
  id: string;
  revision: number;
  state: "draft" | "running" | "stopped" | "completed";
  design: {
    control: string;
    treatment: string;
    durationHours: number;
    canaryPercent?: number;
  };
  endsAt?: string | null;
};
type Readout = {
  causalUpliftProven?: boolean;
  unitsPerArm?: number[];
  interval95?: number[] | null;
  netCollectedMinor?: string;
  currency?: string;
};
const stateWord = {
  draft: "abDraft",
  running: "abRunning",
  stopped: "abStopped",
  completed: "abCompleted",
} as const;
/** The first free `<slug>-b`, `-c`, … for a variant page. */
export function variantSlug(slug: string, taken: string[]) {
  const base = slug.slice(0, 96);
  for (const letter of "bcdefghijklmnopqrstuvwxyz") {
    const candidate = `${base}-${letter}`;
    if (!taken.includes(candidate)) return candidate;
  }
  return `${base}-${crypto.randomUUID().slice(0, 3)}`;
}

export default function ExperimentPanel({ page }: { page: Page }) {
  const canvas = useCanvas(),
    w = useWysiwygText(),
    { mainLocale } = useContentLanguage();
  const [experiments, setExperiments] = useState<Experiment[]>([]),
    [currency, setCurrency] = useState(""),
    [variant, setVariant] = useState(""),
    [percent, setPercent] = useState(50),
    [hours, setHours] = useState(168),
    [readout, setReadout] = useState<Readout>(),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [notice, setNotice] = useState("");
  const request = canvas?.request;
  const load = async () => {
    if (!request) return;
    const list = (await request(
      "/api/intelligence/experiments",
      {},
      "POST",
    )) as {
      experiments?: Experiment[];
    };
    setExperiments(list.experiments ?? []);
  };
  useEffect(() => {
    setReadout(undefined);
    setNotice("");
    setError("");
    if (!request) return;
    void load().catch((e: Error) => setError(e.message));
    void (
      request("/api/merchant/commerce") as Promise<{
        data?: { currencies?: { defaultCurrency?: string } };
      }>
    )
      .then((c) => setCurrency(c.data?.currencies?.defaultCurrency ?? ""))
      .catch(() => {});
  }, [request, page.id]);
  if (!canvas) return null;
  const control = `page:${page.slug}`;
  const mine = experiments.find(
    (e) => e.design.control === control && e.state !== "stopped",
  );
  const candidates = canvas.pages.filter(
    (p) =>
      p.slug !== page.slug &&
      !isGlobal(p) &&
      !layoutKind(p) &&
      p.status !== "archived",
  );
  const pageOf = (arm: string) =>
    canvas.pages.find((p) => `page:${p.slug}` === arm) ??
    (arm === control ? page : undefined);
  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const createVariant = () =>
    run(async () => {
      // Shop-wide header, footer and brand stay on the home page; the variant keeps the page's own look.
      const {
        chrome: _chrome,
        brand: _brand,
        ...theme
      } = structuredClone(page.theme ?? {});
      const copy: Page = {
        ...structuredClone(page),
        theme,
        id: newPage(page.channel, mainLocale, "").id,
        revision: 0,
        slug: variantSlug(
          page.slug,
          canvas.pages.map((p) => p.slug),
        ),
      };
      const saved = await canvas.d.createPage(copy);
      setVariant(saved.slug);
      canvas.announce(w("abCreateVariant"));
    });
  const prepare = () =>
    run(async () => {
      await request!(
        "/api/intelligence/experiment.create",
        {
          design: {
            title: `${page.slug} vs ${variant}`.slice(0, 240),
            locale: mainLocale,
            channel: canvas.d.channel,
            control,
            treatment: `page:${variant}`,
            currency,
            durationHours: hours,
            ...(percent === 50 ? {} : { canaryPercent: percent }),
            settlementDays: 14,
            minimumPerArm: 100,
            outcomeCapMinor: 10000,
            cupedTheta: 0,
          },
          approve: true,
        },
        "POST",
      );
      await load();
      setNotice(w("abPrepared"));
    });
  const transition = (e: Experiment, stop = false) =>
    run(async () => {
      await request!(
        stop
          ? "/api/intelligence/experiment.stop"
          : "/api/intelligence/experiment.start",
        { id: e.id, revision: e.revision, approve: true },
        "POST",
      );
      await load();
    });
  const read = (e: Experiment) =>
    run(async () => {
      setReadout(
        (await request!(
          "/api/intelligence/experiment.report",
          { id: e.id },
          "POST",
        )) as Readout,
      );
    });
  const treatmentPage = mine && pageOf(mine.design.treatment);
  const live = (p?: Page) => p?.status === "published";
  return (
    <section className="designer-ab" aria-labelledby="designer-ab-title">
      <h3 id="designer-ab-title">
        <Icon name="frame" size={15} /> {w("abTest")}
      </h3>
      <p>{w("abHint")}</p>
      {error && (
        <p className="designer-shoppers-error" role="alert">
          {error}
        </p>
      )}
      {notice && <p role="status">{notice}</p>}
      {!mine && !canvas.sandbox && (
        <p>
          {w("abNone")} {w("abInSandbox")}
        </p>
      )}
      {!mine && canvas.sandbox && canvas.d.channel !== "*" && (
        <form
          className="designer-ab-form"
          onSubmit={(e) => {
            e.preventDefault();
            void prepare();
          }}
        >
          <label>
            {w("abVariant")}
            <select
              value={variant}
              onChange={(e) => setVariant(e.target.value)}
              disabled={busy}
            >
              <option value="">—</option>
              {candidates.map((p) => (
                <option key={p.id} value={p.slug}>
                  {p.slug}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            disabled={busy || !canvas.writable}
            onClick={() => void createVariant()}
          >
            {w("abCreateVariant")}
          </button>
          <label>
            {w("abTraffic")}
            <select
              value={percent}
              disabled={busy}
              onChange={(e) => setPercent(Number(e.target.value))}
            >
              {[50, 25, 10, 5, 1].map((n) => (
                <option value={n} key={n}>
                  {n}%
                </option>
              ))}
            </select>
          </label>
          {percent !== 50 && <p>{w("abCanary")}</p>}
          <label>
            {w("abHours")}
            <input
              type="number"
              min={1}
              max={720}
              value={hours}
              onChange={(e) =>
                setHours(
                  Math.min(720, Math.max(1, Number(e.target.value) || 1)),
                )
              }
            />
          </label>
          <button
            type="submit"
            className="is-primary"
            disabled={busy || !variant || !currency}
          >
            {w("abPrepare")}
          </button>
        </form>
      )}
      {!mine && canvas.d.channel === "*" && <p>{w("abChannel")}</p>}
      {mine && (
        <div className="designer-ab-state" data-experiment={mine.id}>
          <p>
            <strong>{w(stateWord[mine.state])}</strong> ·{" "}
            {w("abArms", {
              control: page.slug,
              treatment: mine.design.treatment.slice(5),
            })}
          </p>
          {mine.design.canaryPercent && (
            <p>
              {w("abTraffic")} · {mine.design.canaryPercent}% · {w("abCanary")}
            </p>
          )}
          <ul>
            {[page, treatmentPage].map((p, index) => (
              <li key={index} className={live(p) ? "is-ok" : "is-open"}>
                {w(index ? "abTreatment" : "abControl")}:{" "}
                {p?.slug ?? mine.design.treatment.slice(5)} —{" "}
                {w(live(p) ? "abPublished" : "abNotPublished")}
                {index === 1 && p && p.id !== page.id && (
                  <button type="button" onClick={() => canvas.openPage(p)}>
                    {w("reveal")}
                  </button>
                )}
              </li>
            ))}
          </ul>
          {canvas.sandbox && mine.state === "draft" && (
            <p>{w("abWithRelease")}</p>
          )}
          {!canvas.sandbox && mine.state === "draft" && (
            <button
              type="button"
              className="is-primary"
              disabled={busy || !live(page) || !live(treatmentPage)}
              onClick={() => void transition(mine)}
            >
              {w("abStart")}
            </button>
          )}
          {!canvas.sandbox && mine.state === "running" && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void transition(mine, true)}
            >
              {w("abStop")}
            </button>
          )}
          {mine.state !== "draft" && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void read(mine)}
            >
              {w("abReadout")}
            </button>
          )}
          {readout && (
            <div className="designer-ab-readout" role="status">
              {(readout.unitsPerArm ?? []).map((count, arm) => (
                <span key={arm}>
                  {w("abArm", {
                    arm: w(arm ? "abTreatment" : "abControl"),
                    count,
                  })}
                </span>
              ))}
              <strong>
                {w(
                  mine.design.canaryPercent
                    ? "abCanary"
                    : readout.causalUpliftProven
                      ? "abProven"
                      : "abNoReadout",
                )}
              </strong>
            </div>
          )}
        </div>
      )}
    </section>
  );
}
