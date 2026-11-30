/** Localized category tree editor over a lazily loaded tree (one level per expanded category, name search); parent moves and revisions are validated in the API. */
import {
  Button,
  Card,
  Field,
  IconButton,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import "./catalog.css";
import "./catalog-editor.css";
import EntityHistory from "../../../../../frontend/src/shared/history/EntityHistory";
import { useUnsavedWorkspace } from "../../../../../frontend/src/shared/ui/useUnsavedWorkspace";
import { useEffect, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useCatalogText } from "../../../../../frontend/src/shared/i18n/catalog-i18n";
import { type Category } from "./catalog-model";
import TranslationFields from "../../../../../frontend/src/shared/geography/TranslationFields";
import { useCountryCatalogue } from "../../../../../frontend/src/shared/geography/useCountryCatalogue";
import { inheritedText } from "../../../../../frontend/src/shared/geography/geography-types";
import "../../../../../frontend/src/shared/styles/international.css";
import { ContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import CategoryFactQuery from "./CategoryFactQuery";
import {
  categoriesById,
  searchCategories,
  useCategoryTree,
  type TreeNode,
} from "./useCategoryTree";
export function orderedCategories(
  categories: Category[],
  parent: string | null = null,
  depth = 0,
): { category: Category; depth: number }[] {
  return depth > 20
    ? []
    : categories
        .filter((c) => c.parentId === parent)
        .sort((a, b) => a.position - b.position || a.id.localeCompare(b.id))
        .flatMap((category) => [
          { category, depth },
          ...orderedCategories(categories, category.id, depth + 1),
        ]);
}
export default function CategoriesWorkspace({
  request,
  onRefresh,
  canWrite = true,
  initialId,
  onDirtyChange,
}: {
  canWrite?: boolean;
  initialId?: string;
  onDirtyChange?: (dirty: boolean) => void;
  request: RequestFn;
  /** Unused: the workspace loads its tree level by level; kept for existing callers. */
  categories?: Category[];
  onRefresh: () => void;
}) {
  const { c, locale } = useCatalogText();

  const geography = useCountryCatalogue(request);
  const locales = geography?.locales ?? ["en-GB", "de-DE", "fr-FR", "es-ES"];
  const mainLocale = geography?.mainLocale ?? "en-GB";
  const [language, setLanguage] = useState<string>(locale);
  const langLocale = locales.includes(language) ? language : mainLocale;
  const lang =
    locales.filter((l) => l.split("-")[0] === langLocale.split("-")[0])
      .length === 1
      ? langLocale.split("-")[0]
      : langLocale;
  const mainKey =
    locales.filter((l) => l.split("-")[0] === mainLocale.split("-")[0])
      .length === 1
      ? mainLocale.split("-")[0]
      : mainLocale;
  const name = (cat: Category, language: string = locale) =>
    inheritedText(cat.data.translations, language, mainLocale, "name") ||
    cat.id;
  const tree = useCategoryTree(request);
  const [selected, setSelected] = useState<Category | null>(null);
  // The category as last loaded or saved: the unsaved-changes baseline.
  const [original, setOriginal] = useState<Category | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const [search, setSearch] = useState("");
  const [hits, setHits] = useState<TreeNode[] | null>(null);
  const [parentSearch, setParentSearch] = useState("");
  const [parentHits, setParentHits] = useState<TreeNode[]>([]);
  // Names of categories shown by ID only (search breadcrumbs, the chosen parent).
  const [known, setKnown] = useState<Record<string, Category>>({});
  const remember = (nodes: Category[]) =>
    setKnown((all) => ({
      ...all,
      ...Object.fromEntries(nodes.map((n) => [n.id, n])),
    }));
  const strip = (node: Category): Category => ({
    id: node.id,
    parentId: node.parentId,
    position: node.position,
    revision: node.revision,
    data: node.data,
  });
  const open = (node: Category) => {
    const plain = strip(node);
    setSelected(structuredClone(plain));
    setOriginal(plain);
    setSaved(false);
    setParentSearch("");
    setParentHits([]);
    if (plain.parentId && !known[plain.parentId])
      void categoriesById(request, [plain.parentId]).then(remember, () => {});
  };
  useEffect(() => {
    if (!initialId) return;
    void categoriesById(request, [initialId]).then(
      ([node]) => node && open(node),
      (e) => setError((e as Error).message),
    );
    // Only the initial category is opened here; later choices come from the tree.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialId, request]);
  useEffect(() => {
    const text = search.trim();
    if (text.length < 2) {
      setHits(null);
      return;
    }
    let active = true;
    const timer = setTimeout(async () => {
      try {
        const found = await searchCategories(request, text);
        const ancestors = [
          ...new Set(found.flatMap((n) => n.path.slice(0, -1))),
        ].slice(0, 200);
        const named = await categoriesById(request, ancestors);
        if (!active) return;
        remember([...found, ...named]);
        setHits(found);
      } catch (e) {
        if (active) setError((e as Error).message);
      }
    }, 250);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [search, request]);
  useEffect(() => {
    const text = parentSearch.trim();
    if (text.length < 2) {
      setParentHits([]);
      return;
    }
    let active = true;
    const timer = setTimeout(async () => {
      try {
        const found = await searchCategories(request, text);
        if (!active) return;
        remember(found);
        setParentHits(found);
      } catch (e) {
        if (active) setError((e as Error).message);
      }
    }, 250);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [parentSearch, request]);
  useUnsavedWorkspace(
    !!selected &&
      (busy || JSON.stringify(selected) !== JSON.stringify(original)),
    onDirtyChange,
  );
  const edit = (v: Category) => {
    setSelected(v);
    setSaved(false);
  };
  const crumb = (node: TreeNode) =>
    node.path
      .slice(0, -1)
      .map((id) => (known[id] ? name(known[id]) : id))
      .join(" › ");
  const tr = selected?.data.translations[lang] ?? {
    name: "",
    description: "",
    slug: "",
  };
  return (
    <div className="catalog-category-layout">
      <Card className="catalog-category-tree">
        <div className="catalog-heading">
          <h2>{c("categories")}</h2>
          {canWrite && (
            <Button
              type="submit"
              onClick={() =>
                edit({
                  id: "",
                  revision: 0,
                  parentId:
                    tree.rows.some(
                      (r) => r.kind === "node" && r.node.id === "catalog-root",
                    ) || known["catalog-root"]
                      ? "catalog-root"
                      : null,
                  position: 0,
                  data: {
                    active: false,
                    visible: true,
                    type: "page",
                    translations: Object.fromEntries(
                      locales.map((locale) => {
                        const l =
                          locales.filter(
                            (v) => v.split("-")[0] === locale.split("-")[0],
                          ).length === 1
                            ? locale.split("-")[0]
                            : locale;
                        return [
                          l,
                          {
                            name: l === mainKey ? "" : null,
                            description: null,
                            slug: null,
                          },
                        ];
                      }),
                    ),
                  },
                })
              }
            >
              + {c("newCategory")}
            </Button>
          )}
        </div>
        <TextInput
          type="search"
          aria-label={c("searchCategories")}
          placeholder={c("searchCategories")}
          value={search}
          maxLength={200}
          onChange={(e) => setSearch(e.target.value)}
        />
        {tree.error && <Notice tone="danger">{tree.error}</Notice>}
        {hits ? (
          hits.length ? (
            hits.map((node) => (
              <button
                className="catalog-tree-node"
                aria-pressed={selected?.id === node.id}
                key={node.id}
                onClick={() => open(node)}
              >
                <span>
                  ▱ {name(node)}
                  {node.path.length > 1 && <small> {crumb(node)}</small>}
                </span>
                <small>{c(node.data.active ? "active" : "inactive")}</small>
              </button>
            ))
          ) : (
            <p role="status">{c("noCategoryMatches")}</p>
          )
        ) : (
          tree.rows.map((row) =>
            row.kind === "more" ? (
              <button
                className="catalog-tree-node"
                key={"more:" + row.parent}
                disabled={row.loading}
                style={{ paddingInlineStart: `${16 + row.depth * 18}px` }}
                onClick={() => tree.more(row.parent)}
              >
                <span>{row.loading ? "…" : c("moreCategories")}</span>
              </button>
            ) : (
              <Stack
                direction="row"
                align="center"
                gap="1"
                key={row.node.id}
                style={{ paddingInlineStart: `${row.depth * 18}px` }}
              >
                <IconButton
                  size="sm"
                  tone="ghost"
                  icon={row.expanded ? "▾" : "▸"}
                  label={c(
                    row.expanded ? "collapseCategory" : "expandCategory",
                  )}
                  aria-expanded={row.expanded}
                  disabled={row.node.childCount === 0}
                  // A leaf keeps the toggle's room so names stay aligned.
                  style={
                    row.node.childCount === 0
                      ? { visibility: "hidden" }
                      : undefined
                  }
                  onClick={() => tree.toggle(row.node.id)}
                />
                <button
                  className="catalog-tree-node"
                  aria-pressed={selected?.id === row.node.id}
                  onClick={() => open(row.node)}
                >
                  <span>▱ {name(row.node)}</span>
                  <small>
                    {c(row.node.data.active ? "active" : "inactive")}
                  </small>
                </button>
              </Stack>
            ),
          )
        )}
      </Card>
      <Card className="catalog-category-editor">
        {!selected ? (
          <p>{c("categoryHint")}</p>
        ) : (
          <>
            <h2>
              {selected.id ? name(selected, langLocale) : c("newCategory")}
            </h2>
            <TranslationFields
              disabled={!canWrite}
              value={selected.data.translations}
              mainLocale={mainLocale}
              locales={locales}
              language={langLocale}
              onLanguageChange={setLanguage}
              onChange={(translations) =>
                edit({
                  ...selected,
                  data: {
                    ...selected.data,
                    translations: {
                      ...selected.data.translations,
                      ...Object.fromEntries(
                        Object.entries(translations).map(([key, tr]) => [
                          key,
                          { ...selected.data.translations[key], ...tr },
                        ]),
                      ),
                    },
                  },
                })
              }
            />
            <fieldset
              className="catalog-permission-fields"
              disabled={!canWrite}
            >
              <div className="catalog-form-grid">
                <Field label={c("parent")}>
                  <Stack gap="2">
                    <strong>
                      {selected.parentId
                        ? known[selected.parentId]
                          ? name(known[selected.parentId], langLocale)
                          : selected.parentId
                        : c("root")}
                    </strong>
                    <TextInput
                      type="search"
                      aria-label={c("chooseParent")}
                      placeholder={c("chooseParent")}
                      value={parentSearch}
                      maxLength={200}
                      onChange={(e) => setParentSearch(e.target.value)}
                    />
                    {parentSearch.trim().length >= 2 && (
                      <Stack gap="1" role="listbox" aria-label={c("parent")}>
                        <Button
                          size="sm"
                          tone={
                            selected.parentId === null ? "primary" : "ghost"
                          }
                          role="option"
                          aria-selected={selected.parentId === null}
                          onClick={() => edit({ ...selected, parentId: null })}
                        >
                          {c("root")}
                        </Button>
                        {parentHits
                          .filter(
                            // A category cannot move below itself; the API also refuses cycles.
                            (node) =>
                              !selected.id || !node.path.includes(selected.id),
                          )
                          .map((node) => (
                            <Button
                              size="sm"
                              tone={
                                selected.parentId === node.id
                                  ? "primary"
                                  : "ghost"
                              }
                              role="option"
                              key={node.id}
                              aria-selected={selected.parentId === node.id}
                              onClick={() => {
                                edit({ ...selected, parentId: node.id });
                                setParentSearch("");
                              }}
                            >
                              {name(node, langLocale)}
                            </Button>
                          ))}
                      </Stack>
                    )}
                  </Stack>
                </Field>
                <Field label={c("position")}>
                  <TextInput
                    type="number"
                    value={selected.position}
                    onChange={(e) =>
                      edit({ ...selected, position: Number(e.target.value) })
                    }
                  />
                </Field>
                <Field label={c("type")}>
                  <Select
                    value={selected.data.type}
                    onChange={(e) =>
                      edit({
                        ...selected,
                        data: {
                          ...selected.data,
                          type: e.target.value,
                          graphQuery:
                            e.target.value === "page"
                              ? selected.data.graphQuery
                              : null,
                        },
                      })
                    }
                  >
                    {["page", "folder", "link"].map((t) => (
                      <option key={t} value={t}>
                        {c(
                          t === "folder"
                            ? "structuring"
                            : (t as "page" | "link"),
                        )}
                      </option>
                    ))}
                  </Select>
                </Field>
                {selected.data.type === "link" && (
                  <Field label={c("url")}>
                    <TextInput
                      value={selected.data.url ?? ""}
                      onChange={(e) =>
                        edit({
                          ...selected,
                          data: { ...selected.data, url: e.target.value },
                        })
                      }
                    />
                  </Field>
                )}
                <Field label={c("slug")}>
                  <TextInput
                    value={tr.slug ?? ""}
                    placeholder={
                      lang !== mainKey && tr.slug == null
                        ? (selected.data.translations[mainKey]?.slug ?? "")
                        : undefined
                    }
                    maxLength={200}
                    onChange={(e) =>
                      edit({
                        ...selected,
                        data: {
                          ...selected.data,
                          translations: {
                            ...selected.data.translations,
                            [lang]: { ...tr, slug: e.target.value },
                          },
                        },
                      })
                    }
                  />
                </Field>
              </div>
              <div className="catalog-flags">
                <label className="checkbox-label">
                  <input
                    type="checkbox"
                    checked={selected.data.displayNestedProducts !== false}
                    onChange={(e) =>
                      edit({
                        ...selected,
                        data: {
                          ...selected.data,
                          displayNestedProducts: e.target.checked,
                        },
                      })
                    }
                  />
                  {c("nested")}
                </label>
                {(["active", "visible"] as const).map((k) => (
                  <label className="checkbox-label" key={k}>
                    <input
                      type="checkbox"
                      checked={selected.data[k]}
                      onChange={(e) =>
                        edit({
                          ...selected,
                          data: { ...selected.data, [k]: e.target.checked },
                        })
                      }
                    />
                    {c(k)}
                  </label>
                ))}
              </div>
              {selected.data.type === "page" && (
                <ContentLanguage
                  locales={locales}
                  mainLocale={mainLocale}
                  language={langLocale}
                  onLanguageChange={setLanguage}
                >
                  <CategoryFactQuery
                    value={selected.data.graphQuery}
                    onChange={(graphQuery) =>
                      edit({
                        ...selected,
                        data: { ...selected.data, graphQuery },
                      })
                    }
                  />
                </ContentLanguage>
              )}
              {error && <Notice tone="danger">{error}</Notice>}
              {saved && <p role="status">{c("saved")}</p>}
              <Button
                tone="primary"
                type="submit"
                disabled={
                  busy || !selected.data.translations[mainKey]?.name?.trim()
                }
                onClick={async () => {
                  setBusy(true);
                  setError("");
                  try {
                    const translations = { ...selected.data.translations };
                    const v = await request(
                      selected.id
                        ? `/api/merchant/categories/${selected.id}`
                        : "/api/merchant/categories",
                      {
                        revision: selected.id ? selected.revision : null,
                        parentId: selected.parentId,
                        position: selected.position,
                        data: { ...selected.data, translations },
                      },
                      selected.id ? "PUT" : "POST",
                    );
                    const stored = {
                      ...selected,
                      id: v.id,
                      revision: v.revision,
                      data: { ...selected.data, translations },
                    };
                    setSelected(stored);
                    setOriginal(stored);
                    setSaved(true);
                    tree.reload([original?.parentId, stored.parentId]);
                    onRefresh();
                  } catch (e) {
                    setError((e as Error).message);
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                {c(busy ? "saving" : "saveCategory")}
              </Button>
            </fieldset>
            {selected.id && (
              <EntityHistory
                request={request}
                entity="category"
                id={selected.id}
                revision={selected.revision}
                dirty={
                  busy || JSON.stringify(selected) !== JSON.stringify(original)
                }
                onRestored={async () => {
                  const [node] = await categoriesById(request, [selected.id]);
                  if (node) {
                    open(node);
                    tree.reload([original?.parentId, node.parentId]);
                  }
                  onRefresh();
                }}
              />
            )}
          </>
        )}
      </Card>
    </div>
  );
}
