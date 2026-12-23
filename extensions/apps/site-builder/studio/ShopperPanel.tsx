/** Simulated shoppers inside the designer: checks the draft (page walk, the sandbox's checkout attack probes, the latest customer test) and lists the findings pinned to sections, with typed command fixes where a page edit helps. */
import { useState } from "react";
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../frontend/src/shared/i18n/i18n";
import { locate } from "../commands";
import { useCanvas } from "./canvas-context";
import type {
  AttackResult,
  JourneyRun,
  ShopperFinding,
} from "./shopper-findings";
import { useWysiwygText } from "./wysiwyg-i18n";

const kinds = ["blocker", "link", "attack", "journey"] as const;
const kindWord = {
  blocker: "kindBlocker",
  link: "kindLink",
  attack: "kindAttack",
  journey: "kindJourney",
} as const;

/** Reads the sandbox's saved attack report (running fresh probes) and the newest customer test; either may be unavailable. */
async function check(
  request: NonNullable<ReturnType<typeof useCanvas>>["request"],
) {
  const errors: string[] = [];
  const attack = await (
    request("/api/agent/scenario-probes", {}, "POST") as Promise<AttackResult>
  ).catch((e: Error) => {
    errors.push(e.message);
    return null;
  });
  let runs: JourneyRun[] | undefined;
  try {
    const list = (await request("/api/agent/scenarios")) as {
      scenarios?: { id: string; updatedAt?: string }[];
    };
    const latest = [...(list.scenarios ?? [])].sort((a, b) =>
      String(b.updatedAt ?? "").localeCompare(String(a.updatedAt ?? "")),
    )[0];
    if (latest)
      runs = (
        (await request(
          `/api/agent/scenarios/${encodeURIComponent(latest.id)}`,
        )) as { runs?: JourneyRun[] }
      ).runs;
  } catch (e) {
    errors.push((e as Error).message);
  }
  return { attack, runs, error: errors.join(" · ") || undefined };
}

export default function ShopperPanel({
  onShoppers,
}: {
  onShoppers?: () => void;
}) {
  const canvas = useCanvas(),
    w = useWysiwygText(),
    { locale } = useLocale(),
    { language, mainLocale } = useContentLanguage();
  const [busy, setBusy] = useState(false);
  if (!canvas) return null;
  const { run, setRun, findings } = canvas.shopper;
  const start = async () => {
    setBusy(true);
    canvas.announce(w("shoppersRunning"));
    // Probes and customer tests place sandbox orders; the live shop gets the page walk only.
    const result = canvas.sandbox ? await check(canvas.request) : {};
    setRun({ ...result, checkedAt: new Date().toISOString() });
    setBusy(false);
  };
  const reveal = (f: ShopperFinding) => {
    if (f.targets[0]) canvas.d.setSelected(f.targets[0]);
  };
  const sectionName = (id: string) => {
    const block = canvas.d.draft && locate(canvas.d.draft, id)?.block;
    return block
      ? contentText(block.text ?? {}, language, mainLocale) || block.kind
      : id;
  };
  return (
    <section className="designer-shoppers" aria-labelledby="designer-shoppers">
      <h3 id="designer-shoppers">{w("findings")}</h3>
      <p>{w("shoppersHint")}</p>
      <div className="designer-toolbar-actions">
        <button
          type="button"
          className="is-primary"
          disabled={busy}
          onClick={() => void start()}
        >
          <Icon name="people" size={15} />
          {w(busy ? "shoppersRunning" : "runShoppers")}
        </button>
        {onShoppers && (
          <button type="button" onClick={onShoppers}>
            {w("shopperNewTest")}
          </button>
        )}
      </div>
      {run && (
        <p className="designer-quality-ok" role="status">
          {w("shopperChecked", {
            time: new Date(run.checkedAt).toLocaleTimeString(locale),
          })}
          {run.attack &&
            !findings.some((f) => f.kind === "attack") &&
            ` · ${w("findingHeld", { count: run.attack.probes.length })}`}
        </p>
      )}
      {run?.error && (
        <p className="designer-shoppers-error">
          {w("shopperPartial", { detail: run.error })}
        </p>
      )}
      {run && !findings.length && <p>{w("noFindings")}</p>}
      {run &&
        kinds.map((kind) => {
          const list = findings.filter((f) => f.kind === kind);
          if (!list.length) return null;
          return (
            <section key={kind} aria-label={w(kindWord[kind])}>
              <h4>
                {w(kindWord[kind])}{" "}
                <span className="is-open">{list.length}</span>
              </h4>
              <ul>
                {list.map((f) => (
                  <li key={f.id} data-finding={f.id}>
                    <span>
                      {w(f.word, f.values)}
                      <small>
                        {f.targets.length
                          ? w("pinnedTo", {
                              section: f.targets.map(sectionName).join(", "),
                            })
                          : w("pageLevel")}
                      </small>
                    </span>
                    <span className="designer-toolbar-actions">
                      {f.targets.length > 0 && (
                        <button type="button" onClick={() => reveal(f)}>
                          {w("reveal")}
                        </button>
                      )}
                      {f.fix && canvas.writable && (
                        <button
                          type="button"
                          className="is-primary"
                          onClick={() => canvas.d.dispatch(f.fix!)}
                        >
                          {w("fix")}
                        </button>
                      )}
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          );
        })}
    </section>
  );
}
