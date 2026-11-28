/** Live quality checks of the open page (accessibility, search, performance) computed from the page model; every fix is a typed command. Also the entry to trying the sandbox on simulated shoppers. */
import Icon from "../../../../frontend/src/shared/ui/Icon";
import { useContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import { contentText } from "../../../../frontend/src/shared/i18n/content-language";
import { defaultTheme, explicitTheme, type Page, type Theme } from "../model";
import { flatten, type Command } from "../commands";
import { useCanvas } from "./canvas-context";
import { useDesignText } from "./design-i18n";
import { useWysiwygText, type WysiwygWord } from "./wysiwyg-i18n";

export type Issue = {
  id: string;
  area: "a11y" | "seo" | "performance";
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
        values: { tone: "text", ratio: ratio.toFixed(1) },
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
    const name = heading || b.kind;
    if (
      ["hero", "image"].includes(b.kind) &&
      (b.image || b.kind === "hero") &&
      !text(b.imageAlt).trim()
    )
      issues.push({
        id: `alt-${b.id}`,
        area: "a11y",
        word: "altMissing",
        values: { section: name },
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
        values: { section: b.kind },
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
    t = useDesignText(),
    { language, mainLocale } = useContentLanguage();
  if (!canvas) return null;
  const issues = checkPage(
    page,
    theme,
    language,
    mainLocale,
    canvas.products.length,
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
      {(["a11y", "seo", "performance"] as const).map((area) => {
        const list = issues.filter((i) => i.area === area);
        return (
          <section key={area} aria-label={w(area)}>
            <h3>
              {w(area)}{" "}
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
                  <span>{w(issue.word, issue.values)}</span>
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
      {onShoppers && (
        <section className="designer-shoppers">
          <h3>{w("shoppers")}</h3>
          <p>{w("shoppersHint")}</p>
          <button type="button" onClick={onShoppers}>
            <Icon name="people" size={15} />
            {t("testCustomers")}
          </button>
        </section>
      )}
    </section>
  );
}
