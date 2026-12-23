/** Live quality checks of the open page (accessibility, search, performance) computed from the page model; every fix is a typed command. Also the entry to trying the sandbox on simulated shoppers. */
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import { useMeasures } from "../../../../frontend/src/shared/i18n/measures";
import { defaultTheme, explicitTheme, type Page, type Theme } from "../model";
import { flatten, type Command } from "../commands";
import {
  cinematicElement,
  isCinematic,
  mediaBudget,
} from "../cinematic/elements";
import { isPlaceholder } from "../cinematic/template-copy";
import { useCanvas } from "./canvas-context";
import ShopperPanel from "./ShopperPanel";
import ExperimentPanel from "./ExperimentPanel";
import { useSectionName, type SectionName } from "./section-name";
import { useWysiwygText, type WysiwygWord } from "./wysiwyg-i18n";

export type Issue = {
  id: string;
  area: "a11y" | "seo" | "performance" | "motion";
  word: WysiwygWord;
  values?: Record<string, string | number>;
  target?: string;
  fix?: Command[];
};
const channel = (h: string) => {
  const c = parseInt(h, 16) / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
};
const luminance = (hex: string) => {
  const [r, g, b] = hex.slice(1).match(/../g)!.map(channel);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
/** WCAG contrast ratio of two #RRGGBB colours. */
export function contrast(a: string, b: string) {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}
const vague =
  /^(click here|here|more|read more|hier|mehr|hier klicken|ici|plus|aquí|más)$/i;

/** All findings for a page in one content language; pure, so the checks are testable without a browser. */
export function checkPage(
  page: Page,
  theme: Theme,
  language: string,
  mainLocale: string,
  catalogue: number,
  named: SectionName,
): Issue[] {
  const issues: Issue[] = [];
  const t = { ...defaultTheme, ...explicitTheme(theme) };
  const text = (map: Record<string, string | null | undefined> | undefined) =>
    contentText(map ?? {}, language, mainLocale);
  if (!t.brand) {
    const ratio = contrast(t.foreground!, t.background!);
    if (ratio < 4.5)
      issues.push({
        id: "contrast",
        area: "a11y",
        word: "contrastLow",
        values: { tone: "text", ratio },
        fix: [
          {
            op: "setTheme",
            token: "foreground",
            value: luminance(t.background!) > 0.18 ? "#14283d" : "#ffffff",
          },
        ],
      });
  }
  const headings = new Map<string, string>();
  // Sections inside columns are checked like top-level ones.
  const blocks = flatten(page)
    .map((l) => l.block)
    .filter((b) => b.kind !== "native" && b.kind !== "columns");
  for (const b of blocks) {
    const heading = text(b.text).trim();
    if (
      ["hero", "image"].includes(b.kind) &&
      (b.image || b.kind === "hero") &&
      !text(b.imageAlt).trim()
    )
      issues.push({
        id: `alt-${b.id}`,
        area: "a11y",
        word: "altMissing",
        values: { section: named(b) },
        target: b.id,
        fix: heading
          ? [
              {
                op: "setAlt",
                target: b.id,
                language,
                value: heading.slice(0, 400),
              },
            ]
          : undefined,
      });
    if (!heading && ["hero", "text", "products", "image"].includes(b.kind))
      issues.push({
        id: `heading-${b.id}`,
        area: "a11y",
        word: "headingEmpty",
        values: { section: named(b) },
        target: b.id,
      });
    if (heading) {
      const key = heading.toLocaleLowerCase();
      if (headings.has(key))
        issues.push({
          id: `dup-${b.id}`,
          area: "a11y",
          word: "headingDuplicate",
          values: { text: heading },
          target: b.id,
        });
      headings.set(key, b.id);
    }
    const label = text(b.link?.label).trim();
    if (label && vague.test(label))
      issues.push({
        id: `link-${b.id}`,
        area: "seo",
        word: "linkText",
        values: { text: label },
        target: b.id,
      });
    const shown =
      b.kind === "products"
        ? b.productMode === "selected" || b.products.length
          ? b.products.length
          : catalogue
        : 0;
    if (shown > 12)
      issues.push({
        id: `products-${b.id}`,
        area: "performance",
        word: "productsMany",
        values: { count: shown },
        target: b.id,
      });
  }
  const first = blocks.map((b) => text(b.text).trim()).find(Boolean) ?? "";
  const title = page.title[language] ?? "";
  if (!title.trim())
    issues.push({
      id: "title",
      area: "seo",
      word: "titleMissing",
      values: { language },
      fix: first
        ? [
            {
              op: "setPageText",
              field: "title",
              language,
              value: first.slice(0, 60),
            },
          ]
        : undefined,
    });
  else if (title.length > 60)
    issues.push({ id: "title-long", area: "seo", word: "titleLong" });
  const description = text(page.seo?.description).trim();
  const body = blocks
    .flatMap((b) => b.rich?.[language] ?? b.rich?.[mainLocale] ?? [])
    .map((r) => r.text ?? "")
    .join(" ")
    .trim();
  const proposal = (body || first).slice(0, 155);
  if (!description)
    issues.push({
      id: "description",
      area: "seo",
      word: "descriptionMissing",
      fix:
        proposal.length >= 20
          ? [
              {
                op: "setPageText",
                field: "description",
                language,
                value: proposal,
              },
            ]
          : undefined,
    });
  else if (description.length < 50 || description.length > 160)
    issues.push({
      id: "description-length",
      area: "seo",
      word: "descriptionLength",
      values: { count: description.length },
    });
  const images = blocks.filter((b) => b.image || b.kind === "hero").length;
  if (images > 6)
    issues.push({
      id: "images",
      area: "performance",
      word: "imagesHeavy",
      values: { count: images },
    });
  if (page.content.blocks.length > 12)
    issues.push({
      id: "sections",
      area: "performance",
      word: "sectionsMany",
      values: { count: page.content.blocks.length },
    });
  issues.push(...cinematicIssues(page, theme, language, mainLocale, named));
  return issues;
}

/** Motion, accessibility and performance checks of cinematic sections and scroll scenes. */
export function cinematicIssues(
  page: Page,
  theme: Theme,
  language: string,
  mainLocale: string,
  named: SectionName,
  now = Date.now(),
): Issue[] {
  const issues: Issue[] = [];
  const text = (map: unknown) =>
    contentText((map ?? {}) as Record<string, string>, language, mainLocale);
  const all = flatten(page).map((l) => l.block);
  const parts = all.filter((b) => b.kind === "part" && isCinematic(b.part?.id));
  const scenes = all.filter((b) =>
    (["base", "tablet", "mobile"] as const).some((k) => b.style?.[k]?.scroll),
  );
  const animated =
    parts.some((b) => cinematicElement(b.part!.id)?.animated) ||
    scenes.length > 0;
  const motion = page.theme.motion ?? theme.motion ?? "off";
  if (animated && motion === "off")
    issues.push({
      id: "motion-off",
      area: "motion",
      word: "cineMotionOff",
      fix: [{ op: "setTheme", token: "motion", value: "subtle" }],
    });
  if (scenes.length > 6)
    issues.push({
      id: "motion-many",
      area: "motion",
      word: "cineScenesMany",
      values: { count: scenes.length },
    });
  for (const b of scenes) {
    const big = (["base", "tablet", "mobile"] as const).some((k) => {
      const s = b.style?.[k]?.scroll;
      return (
        !!s &&
        [s.from, s.to].some(
          (f) =>
            Math.abs(f.x ?? 0) > 200 ||
            Math.abs(f.y ?? 0) > 200 ||
            Math.abs(f.rotate ?? 0) > 15,
        )
      );
    });
    if (big)
      issues.push({
        id: `motion-big-${b.id}`,
        area: "motion",
        word: "cineMovementLarge",
        values: { section: named(b) },
        target: b.id,
        fix: [
          {
            op: "setStyle",
            target: b.id,
            breakpoint: "base",
            style: {
              ...b.style?.base,
              scroll: {
                start: 0,
                end: 40,
                from: { opacity: 0, y: 60 },
                to: {},
              },
            },
          },
        ],
      });
  }
  let weight = 0;
  for (const b of parts) {
    const id = b.part!.id,
      config = b.part!.config as Record<string, any>;
    weight += cinematicElement(id)?.weight(config) ?? 0;
    if (
      id === "cinema-quote" &&
      (isPlaceholder(text(config.quote)) ||
        isPlaceholder(String(config.author ?? "")))
    )
      issues.push({
        id: `quote-${b.id}`,
        area: "a11y",
        word: "cineQuotePlaceholder",
        target: b.id,
        fix: [{ op: "removeSection", target: b.id }],
      });
    if (id === "cinema-slider" && config.autoplay && (config.interval ?? 6) < 5)
      issues.push({
        id: `autoplay-${b.id}`,
        area: "a11y",
        word: "cineAutoplayFast",
        values: { seconds: config.interval },
        target: b.id,
        fix: [
          { op: "setPart", target: b.id, config: { ...config, interval: 6 } },
        ],
      });
    if (id === "cinema-countdown" && Date.parse(config.endsAt) <= now)
      issues.push({
        id: `ended-${b.id}`,
        area: "motion",
        word: "cineCountdownEnded",
        values: { section: named(b) },
        target: b.id,
        fix: [{ op: "removeSection", target: b.id }],
      });
    if (id === "cinema-lookbook" && !text(config.headline))
      issues.push({
        id: `lookbook-${b.id}`,
        area: "a11y",
        word: "cineLookbookName",
        target: b.id,
      });
    if (id === "cinema-hero" && config.video && all[0]?.id !== b.id)
      issues.push({
        id: `video-${b.id}`,
        area: "performance",
        word: "cineVideoLow",
        target: b.id,
      });
  }
  if (weight > mediaBudget)
    issues.push({
      id: "media-budget",
      area: "performance",
      word: "cineMediaBudget",
      values: { count: weight, budget: mediaBudget },
    });
  return issues;
}

export default function QualityPanel({
  page,
  theme,
  onShoppers,
}: {
  page: Page;
  theme: Theme;
  onShoppers?: () => void;
}) {
  const canvas = useCanvas(),
    w = useWysiwygText(),
    named = useSectionName(),
    { decimal } = useMeasures(),
    { language, mainLocale } = useContentLanguage();
  if (!canvas) return null;
  const described = ({ word, values }: Issue) =>
    w(
      word,
      typeof values?.ratio === "number"
        ? { ...values, ratio: decimal(values.ratio, 1) }
        : values,
    );
  const issues = checkPage(
    page,
    theme,
    language,
    mainLocale,
    canvas.products.length,
    named,
  );
  return (
    <section
      className="designer-quality"
      aria-labelledby="designer-quality-title"
    >
      <div className="designer-panel-heading">
        <Icon name="gauge" />
        <div>
          <h2 id="designer-quality-title">{w("quality")}</h2>
        </div>
      </div>
      {(["a11y", "seo", "performance", "motion"] as const).map((area) => {
        const list = issues.filter((i) => i.area === area);
        return (
          <section
            key={area}
            aria-label={w(area === "motion" ? "motionArea" : area)}
          >
            <h3>
              {w(area === "motion" ? "motionArea" : area)}{" "}
              <span className={list.length ? "is-open" : "is-ok"}>
                {list.length || "✓"}
              </span>
            </h3>
            {!list.length && (
              <p className="designer-quality-ok">{w("noIssues")}</p>
            )}
            <ul>
              {list.map((issue) => (
                <li key={issue.id}>
                  <span>{described(issue)}</span>
                  <span className="designer-toolbar-actions">
                    {issue.target && (
                      <button
                        type="button"
                        onClick={() => canvas.d.setSelected(issue.target!)}
                      >
                        {w("reveal")}
                      </button>
                    )}
                    {issue.fix && canvas.writable && (
                      <button
                        type="button"
                        className="is-primary"
                        onClick={() => canvas.d.dispatch(issue.fix!)}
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
      <ShopperPanel onShoppers={onShoppers} />
      <ExperimentPanel page={page} />
    </section>
  );
}
