/** What a simulated shopper finds on the open draft: a deterministic page walk (broken links, dead ends, sold-out or missing products) plus the sandbox's attack probes and customer tests, each pinned to the sections that show the affected products, with typed command fixes where a page edit can fix it. */
import type { Block, Page, SiteLink } from "../model";
import type { SiteProduct } from "../Renderer";
import { flatten, safeHref, type Command } from "../commands";
import { cinematicProducts } from "../site-parts";
import type { WysiwygWord } from "./wysiwyg-i18n";

export type ShopperFinding = {
  id: string;
  /** blocker: costs a sale; link: leads nowhere; attack: checkout probe; journey: a simulated customer's run. */
  kind: "blocker" | "link" | "attack" | "journey";
  word: WysiwygWord;
  values?: Record<string, string | number>;
  /** Sections the finding belongs to; empty means the whole page or shop. */
  targets: string[];
  fix?: Command[];
};
/** The closed subset of the attack report the designer reads. */
export type AttackResult = {
  product: { id: string; name: string };
  probes: {
    id: string;
    outcome: "held" | "breached" | "review";
    finding?: string;
  }[];
};
/** The closed subset of one customer test run the designer reads. */
export type JourneyRun = {
  state: string;
  scenario?: {
    profile?: { name?: string };
    steps?: {
      action?: string;
      error?: { detail?: string };
      observation?: unknown;
    }[];
  };
  preview?: { scenario?: { outcome?: string; profile?: { name?: string } } };
};

const productsOf = (b: Block, catalogue: SiteProduct[]) =>
  b.kind !== "products"
    ? []
    : b.productMode === "selected" || b.products.length
      ? b.products
      : catalogue.map((p) => p.id);

/** Where a link would take a shopper, or why it cannot. */
function brokenLink(
  link: SiteLink,
  pages: Page[],
  catalogue: SiteProduct[],
): WysiwygWord | null {
  if (!link.target) return "findingBrokenLink";
  if (link.kind === "url")
    return safeHref(link.target) ? null : "findingBrokenLink";
  if (link.kind === "page")
    return pages.some((p) => p.slug === link.target)
      ? null
      : "findingBrokenLink";
  if (link.kind === "product") {
    const product = catalogue.find((p) => p.id === link.target);
    if (!product) return "findingMissingProduct";
    return product.stock === 0 ? "findingSoldOut" : null;
  }
  return null;
}

/** The page walk: everything a shopper would hit on this draft, computed without a model or a network call. */
export function pageFindings(
  page: Page,
  pages: Page[],
  catalogue: SiteProduct[],
  text: (map: Record<string, string | null | undefined> | undefined) => string,
): ShopperFinding[] {
  const found: ShopperFinding[] = [];
  const blocks = flatten(page).map((l) => l.block);
  const named = (b: Block) => text(b.text).trim() || b.kind;
  const inStock = catalogue.find((p) => p.stock !== 0);
  const shopPage = pages.find(
    (p) =>
      p.id !== page.id && p.content.blocks.some((b) => b.kind === "products"),
  );
  for (const b of blocks) {
    if (b.link) {
      const word = brokenLink(b.link, pages, catalogue);
      if (word)
        found.push({
          id: `link-${b.id}`,
          kind: "link",
          word,
          values: { section: named(b), target: b.link.target },
          targets: [b.id],
          fix: [{ op: "setLink", target: b.id, link: null }],
        });
    } else if (b.kind === "hero") {
      // Without a link the hero offers its first product (as the renderer does); none, or a sold-out one, ends the visit there.
      const first = catalogue.find((p) =>
        b.productMode === "selected" || b.products.length
          ? b.products.includes(p.id)
          : true,
      );
      if (first && first.stock !== 0) continue;
      const link: SiteLink | undefined = shopPage
        ? { kind: "page", target: shopPage.slug }
        : inStock
          ? { kind: "product", target: inStock.id }
          : undefined;
      found.push({
        id: `dead-${b.id}`,
        kind: "blocker",
        word: "findingNoButton",
        values: { section: named(b) },
        targets: [b.id],
        fix: link ? [{ op: "setLink", target: b.id, link }] : undefined,
      });
    }
    if (b.kind === "global" && !pages.some((p) => p.slug === b.global))
      found.push({
        id: `global-${b.id}`,
        kind: "link",
        word: "findingBrokenLink",
        values: { target: b.global ?? "" },
        targets: [b.id],
        fix: [{ op: "removeSection", target: b.id }],
      });
    // Cinematic hotspots, spotlights and buttons name products too; a missing one leads nowhere.
    if (b.kind === "part" && b.part)
      for (const id of cinematicProducts(b.part.config).filter(
        (id) => !catalogue.some((p) => p.id === id),
      ))
        found.push({
          id: `cine-${b.id}-${id}`,
          kind: "link",
          word: "findingMissingProduct",
          values: { target: id },
          targets: [b.id],
        });
    if (b.kind !== "products") continue;
    const shown = productsOf(b, catalogue);
    if (b.productMode === "selected" && !b.products.length) {
      found.push({
        id: `empty-${b.id}`,
        kind: "blocker",
        word: "findingEmptyProducts",
        values: { section: named(b) },
        targets: [b.id],
        fix: [{ op: "setProducts", target: b.id, mode: "all", products: [] }],
      });
      continue;
    }
    const missing = shown.filter((id) => !catalogue.some((p) => p.id === id));
    const soldOut = shown.filter(
      (id) => catalogue.find((p) => p.id === id)?.stock === 0,
    );
    const gone = [...missing, ...soldOut];
    if (!gone.length) continue;
    const keep = shown.filter((id) => !gone.includes(id));
    found.push({
      id: `stock-${b.id}`,
      kind: missing.length ? "link" : "blocker",
      word: "findingProductsUnavailable",
      values: { section: named(b), count: gone.length },
      targets: [b.id],
      // A selection keeps what can still be bought; an "all" section cannot drop single products.
      fix:
        b.productMode === "selected" || b.products.length
          ? [
              keep.length
                ? {
                    op: "setProducts",
                    target: b.id,
                    mode: "selected",
                    products: keep,
                  }
                : {
                    op: "setProducts",
                    target: b.id,
                    mode: "all",
                    products: [],
                  },
            ]
          : undefined,
    });
  }
  for (const item of page.theme?.chrome?.navigation ?? []) {
    const word = brokenLink(item.link, pages, catalogue);
    if (!word) continue;
    const label = text(item.label).trim() || item.link.target;
    found.push({
      id: `nav-${item.id}`,
      kind: "link",
      word,
      values: { target: label },
      targets: [],
      fix: [
        {
          op: "setNavigation",
          items: (page.theme?.chrome?.navigation ?? []).filter(
            (n) => n.id !== item.id,
          ),
        },
      ],
    });
  }
  return found;
}

/** Sections that show or link to one product. */
export function sectionsShowing(
  page: Page,
  product: string,
  catalogue: SiteProduct[],
) {
  return flatten(page)
    .map((l) => l.block)
    .filter(
      (b) =>
        productsOf(b, catalogue).includes(product) ||
        (b.link?.kind === "product" && b.link.target === product),
    )
    .map((b) => b.id);
}

/** Breached or unclear checkout probes, pinned to the sections that sell the probed product. A page edit cannot fix checkout, so there is no command. */
export function attackFindings(
  report: AttackResult | null | undefined,
  page: Page,
  catalogue: SiteProduct[],
): ShopperFinding[] {
  if (!report || !Array.isArray(report.probes)) return [];
  const targets = sectionsShowing(page, report.product.id, catalogue);
  return report.probes
    .filter((p) => p.outcome !== "held")
    .map((p) => ({
      id: `attack-${p.id}`,
      kind: "attack" as const,
      word:
        p.outcome === "breached"
          ? ("findingAttack" as const)
          : ("findingAttackReview" as const),
      values: {
        detail: [p.id, p.finding, report.product.name]
          .filter(Boolean)
          .join(" · "),
      },
      targets,
    }));
}

/** Customer runs that did not end in a purchase, pinned to sections showing a product the shopper looked at last. */
export function journeyFindings(
  runs: JourneyRun[] | undefined,
  page: Page,
  catalogue: SiteProduct[],
): ShopperFinding[] {
  const found: ShopperFinding[] = [];
  (runs ?? []).forEach((run, index) => {
    const outcome = run.preview?.scenario?.outcome ?? run.state;
    if (["purchased", "queued", "running", "completed"].includes(outcome))
      return;
    const steps = run.scenario?.steps ?? [];
    const seen = JSON.stringify(steps.map((s) => s.observation ?? null));
    // The last product the shopper saw is where the journey stopped.
    const product = [...catalogue]
      .filter((p) => seen.includes(`"${p.id}"`))
      .sort(
        (a, b) => seen.lastIndexOf(`"${b.id}"`) - seen.lastIndexOf(`"${a.id}"`),
      )[0];
    const targets = product ? sectionsShowing(page, product.id, catalogue) : [];
    const sold = product?.stock === 0;
    const fix = sold
      ? flatten(page)
          .map((l) => l.block)
          .filter(
            (b) =>
              targets.includes(b.id) &&
              b.kind === "products" &&
              b.products.includes(product!.id),
          )
          .map((b): Command => {
            const keep = b.products.filter((id) => id !== product!.id);
            return keep.length
              ? {
                  op: "setProducts",
                  target: b.id,
                  mode: "selected",
                  products: keep,
                }
              : { op: "setProducts", target: b.id, mode: "all", products: [] };
          })
      : [];
    found.push({
      id: `journey-${index}`,
      kind: "journey",
      word: "findingBlocker",
      values: {
        name:
          run.preview?.scenario?.profile?.name ??
          run.scenario?.profile?.name ??
          `#${index + 1}`,
        detail: product ? `${outcome} · ${product.name}` : outcome,
      },
      targets,
      fix: fix.length ? fix : undefined,
    });
  });
  return found;
}

/** Finding counts per section, for the canvas badges. */
export const findingsBySection = (findings: ShopperFinding[]) =>
  findings.reduce<Record<string, number>>((counts, f) => {
    for (const t of f.targets) counts[t] = (counts[t] ?? 0) + 1;
    return counts;
  }, {});

/** One shopper check of the draft: when it ran and what the sandbox reported. */
export type ShopperRun = {
  checkedAt: string;
  attack?: AttackResult | null;
  runs?: JourneyRun[];
  /** Why attack probes or customer tests could not be read; the page walk still counts. */
  error?: string;
};
/** Every finding for the draft as it is now; reports stay fixed, the page walk follows each edit. */
export const allFindings = (
  run: ShopperRun,
  page: Page,
  pages: Page[],
  catalogue: SiteProduct[],
  text: (map: Record<string, string | null | undefined> | undefined) => string,
) => [
  ...pageFindings(page, pages, catalogue, text),
  ...attackFindings(run.attack, page, catalogue),
  ...journeyFindings(run.runs, page, catalogue),
];
