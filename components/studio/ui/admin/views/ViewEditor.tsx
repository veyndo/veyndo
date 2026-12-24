/** The one editor of a view, for a draft from a sentence and for changes by hand: list, filters, columns, order, steps and who sees it. */
import { useEffect, useMemo, useState } from "react";
import {
  Button,
  Card,
  Checkbox,
  Dialog,
  Field,
  Notice,
  Select,
  Spinner,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { childPath, withQuery } from "../../../../../frontend/src/kit/api";
import {
  useInvalidateRead,
  useRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { ContentLanguage } from "../../../../../frontend/src/shared/i18n/ContentLanguage";
import ContentLanguagePicker from "../../../../../frontend/src/shared/i18n/ContentLanguagePicker";
import LocalizedField from "../../../../../frontend/src/shared/i18n/LocalizedField";
import { useShopText } from "../../../../../frontend/src/shared/i18n/shop-i18n";
import type { LocalizedText } from "../../../../../frontend/src/shared/i18n/content-language";
import ViewGrid from "./ViewGrid";
import { isNative, useViewLists, type ViewLists } from "./view-lists";
import {
  appFieldId,
  appFieldOf,
  appFieldValues,
  moved,
  narrowed,
  startingView,
  timeZone,
  toggled,
  without,
  type AppField,
  type FilterOffer,
  type FilterValue,
  type SourceOffer,
  type ViewDefinition,
  type ViewList,
  type ViewPage,
  type ViewSources,
  type ViewSummary,
} from "./view-model";
import { useViewText } from "./views-i18n";

type Change = (view: ViewDefinition) => void;

/** One filter of the list in the form its value is entered in. */
function FilterField({
  filter,
  view,
  lists,
  onChange,
}: {
  filter: FilterOffer;
  view: ViewDefinition;
  lists: ViewLists;
  onChange: Change;
}) {
  const v = useViewText();
  const value = view.filter[filter.name];
  const set = (next: FilterValue | undefined) =>
    onChange(narrowed(view, filter.name, next));
  const label = lists.filterName(filter.name);
  const chosen = Array.isArray(value)
    ? (value as string[])
    : typeof value === "string"
      ? [value]
      : [];
  // A word the shop stopped offering stays visible until somebody takes it out.
  const words = [
    ...new Set([
      ...(filter.choices ?? []).map((choice) => choice.value),
      ...chosen,
    ]),
  ];
  if (filter.entry === "words")
    return (
      <fieldset>
        <legend>{label}</legend>
        <Stack direction="row" gap="3" wrap>
          {words.map((word) => (
            <Checkbox
              key={word}
              label={lists.wordName(filter.name, word)}
              checked={chosen.includes(word)}
              onChange={() => set(toggled(chosen, word))}
            />
          ))}
        </Stack>
      </fieldset>
    );
  if (filter.entry === "word" || filter.entry === "flag")
    return (
      <Field label={label}>
        <Select
          value={value === undefined ? "" : String(value)}
          onChange={(event) => {
            const next = event.target.value;
            set(
              filter.entry === "flag" && next
                ? next === "true"
                : next || undefined,
            );
          }}
        >
          <option value="">{v("everything")}</option>
          {filter.entry === "flag"
            ? ["true", "false"].map((flag) => (
                <option key={flag} value={flag}>
                  {v(flag === "true" ? "yes" : "no")}
                </option>
              ))
            : words.map((word) => (
                <option key={word} value={word}>
                  {lists.wordName(filter.name, word)}
                </option>
              ))}
        </Select>
      </Field>
    );
  return (
    <Field label={label}>
      <TextInput
        type={filter.entry === "date" ? "date" : "text"}
        maxLength={200}
        value={typeof value === "string" ? value : ""}
        onChange={(event) => set(event.target.value)}
      />
    </Field>
  );
}

/** Narrows the list to an exact value of a field an app adds. */
function AppFieldFilter({
  field,
  view,
  lists,
  onChange,
}: {
  field: AppField;
  view: ViewDefinition;
  lists: ViewLists;
  onChange: Change;
}) {
  const v = useViewText();
  const named = appFieldOf(field.id);
  if (!named) return null;
  const values = appFieldValues(view);
  const current = values.find((one) => appFieldId(one) === field.id)?.value;
  const set = (text: string) => {
    const others = values.filter((one) => appFieldId(one) !== field.id);
    const value =
      field.kind === "boolean"
        ? text === "true"
        : field.kind === "integer"
          ? Number(text)
          : text;
    onChange(
      narrowed(
        view,
        "appFilter",
        text.trim() && !Number.isNaN(value)
          ? [...others, { ...named, value }]
          : others,
      ),
    );
  };
  const options =
    field.kind === "boolean"
      ? [
          { value: "true", label: v("yes") },
          { value: "false", label: v("no") },
        ]
      : field.choices?.map((choice) => ({
          value: choice.value,
          label: lists.localized(choice.label) || choice.value,
        }));
  return (
    <Field label={lists.fieldName(field.id)}>
      {options?.length ? (
        <Select
          value={current === undefined ? "" : String(current)}
          onChange={(event) => set(event.target.value)}
        >
          <option value="">{v("everything")}</option>
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </Select>
      ) : (
        <TextInput
          type={field.kind === "integer" ? "number" : "text"}
          maxLength={200}
          value={current === undefined ? "" : String(current)}
          onChange={(event) => set(event.target.value)}
        />
      )}
    </Field>
  );
}

/** The chosen columns in their order, then the others the list has. */
function Columns({
  offer,
  view,
  lists,
  onChange,
}: {
  offer: SourceOffer;
  view: ViewDefinition;
  lists: ViewLists;
  onChange: Change;
}) {
  const v = useViewText();
  const offered = [
    ...offer.columns.map((column) => column.id),
    ...(offer.appFields ?? []).map((field) => field.id),
  ];
  const chosen = view.columns.filter((column) => offered.includes(column));
  const rows = [
    ...chosen,
    ...offered.filter((column) => !chosen.includes(column)),
  ];
  return (
    <Card title={v("columns")} aria-label={v("columns")}>
      <p>{v("columnsHint")}</p>
      <Stack as="ol" gap="2">
        {rows.map((column) => {
          const name = lists.columnName(column);
          const at = chosen.indexOf(column);
          return (
            <Stack
              as="li"
              key={column}
              direction="row"
              align="center"
              gap="3"
              wrap
            >
              <Checkbox
                label={name}
                checked={at >= 0}
                onChange={() =>
                  onChange({ ...view, columns: toggled(view.columns, column) })
                }
              />
              {at >= 0 &&
                ([-1, 1] as const).map((by) => (
                  <Button
                    key={by}
                    type="button"
                    size="sm"
                    disabled={by < 0 ? at === 0 : at === chosen.length - 1}
                    onClick={() =>
                      onChange({
                        ...view,
                        columns: moved(view.columns, column, by),
                      })
                    }
                  >
                    {v(by < 0 ? "earlier" : "later", { column: name })}
                  </Button>
                ))}
            </Stack>
          );
        })}
      </Stack>
    </Card>
  );
}

function Order({
  offer,
  view,
  lists,
  onChange,
}: {
  offer: SourceOffer;
  view: ViewDefinition;
  lists: ViewLists;
  onChange: Change;
}) {
  const v = useViewText();
  const known = view.order && offer.orders.includes(view.order.by);
  return (
    <Stack direction="row" gap="3" wrap>
      <Field label={v("order")}>
        <Select
          value={known ? view.order!.by : ""}
          onChange={(event) =>
            onChange({
              ...view,
              order: event.target.value
                ? {
                    by: event.target.value,
                    direction: view.order?.direction ?? "asc",
                  }
                : null,
            })
          }
        >
          <option value="">{v("usualOrder")}</option>
          {offer.orders.map((by) => (
            <option key={by} value={by}>
              {lists.orderName(by)}
            </option>
          ))}
        </Select>
      </Field>
      {known && (
        <Field label={v("direction")}>
          <Select
            value={view.order!.direction}
            onChange={(event) =>
              onChange({
                ...view,
                order: {
                  by: view.order!.by,
                  direction: event.target.value as "asc" | "desc",
                },
              })
            }
          >
            <option value="asc">{v("ascending")}</option>
            <option value="desc">{v("descending")}</option>
          </Select>
        </Field>
      )}
    </Stack>
  );
}

/** Reads the first entries of the draft with the rights of the member; nothing is saved by it. */
function Preview({
  view,
  offer,
  mainLocale,
  request,
  onOpen,
  onChange,
}: {
  view: ViewDefinition;
  offer?: SourceOffer;
  mainLocale: string;
  request: RequestFn;
  onOpen: Parameters<typeof ViewGrid>[0]["onOpen"];
  onChange: Change;
}) {
  const v = useViewText();
  // Typing in a filter asks once the member pauses.
  const [asked, setAsked] = useState(view);
  useEffect(() => {
    const timer = setTimeout(() => setAsked(view), 300);
    return () => clearTimeout(timer);
  }, [view]);
  const page = useRead<ViewPage>(
    request,
    asked.columns.length ? "/api/studio/views/preview" : null,
    { body: { definition: asked, zone: timeZone(), limit: 5 } },
  );
  if (!asked.columns.length)
    return <Notice tone="warning">{v("columnMissing")}</Notice>;
  if (page.status === "error")
    return (
      <Notice
        tone="danger"
        title={v("failed")}
        action={
          <Button type="button" onClick={() => void page.refetch()}>
            {v("retry")}
          </Button>
        }
      >
        {page.error instanceof Error ? page.error.message : String(page.error)}
      </Notice>
    );
  if (!page.data) return <Spinner label={v("loading")} />;
  return (
    <ViewGrid
      id="preview"
      title={v("preview")}
      page={page.data}
      paging={{ loading: false, onRefresh: () => void page.refetch() }}
      mainLocale={mainLocale}
      offer={offer}
      request={request}
      onOpen={onOpen}
      onTakeOut={(lost) => onChange(without(view, lost))}
    />
  );
}

export type Draft = {
  id: string;
  revision: number;
  titles: Record<string, string>;
  definition?: ViewDefinition;
  sharedRole: string | null;
  /** The saved view that is changed; none for a new one. */
  saved?: ViewSummary;
  /** Whether an assistant wrote the draft from a sentence. */
  described?: boolean;
};

export default function ViewEditor({
  draft,
  list,
  request,
  onOpen,
  onClose,
  onSaved,
}: {
  draft: Draft;
  list: ViewList;
  request: RequestFn;
  onOpen: Parameters<typeof ViewGrid>[0]["onOpen"];
  onClose: () => void;
  /** The view was saved, or removed when there is no id. */
  onSaved: (id?: string) => void;
}) {
  const v = useViewText();
  const { s } = useShopText();
  const { mainLocale, locales, mayShare } = list;
  const invalidate = useInvalidateRead(request);
  const sources = useRead<ViewSources>(request, "/api/studio/views/sources");
  const [titles, setTitles] = useState<LocalizedText>(draft.titles);
  const [chosen, setChosen] = useState(draft.definition);
  const [role, setRole] = useState(draft.sharedRole);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const [removing, setRemoving] = useState(false);
  const offers = sources.data?.sources;
  const first = offers?.[0];
  const view = useMemo(
    () => chosen ?? (first && startingView(first)),
    [chosen, first],
  );
  const offer = offers?.find((one) => one.name === view?.source);
  const lists = useViewLists({
    source: view?.source ?? "",
    mainLocale,
    offer,
    request,
  });
  const named = Object.values(titles).some((title) => title?.trim());
  const mayChange = draft.saved?.mayChange ?? true;
  const path = childPath("/api/studio/views", draft.id);
  const send = async (work: () => Promise<unknown>, id?: string) => {
    setBusy(true);
    setFailure("");
    try {
      await work();
      invalidate("/api/studio/views");
      onSaved(id);
    } catch (problem) {
      setFailure(problem instanceof Error ? problem.message : String(problem));
      setBusy(false);
    }
  };
  const save = () =>
    send(
      () =>
        request(
          path,
          {
            revision: draft.revision,
            // An empty or inherited title is not stored; the main language stands in for it.
            titles: Object.fromEntries(
              Object.entries(titles).filter(([, title]) => title?.trim()),
            ),
            definition: view,
            sharedRole: role,
          },
          "PUT",
        ),
      draft.id,
    );
  const remove = () =>
    send(() =>
      request(
        withQuery(path, { revision: draft.revision }),
        undefined,
        "DELETE",
      ),
    );
  if (sources.status === "error")
    return (
      <Notice
        tone="danger"
        title={v("failed")}
        action={
          <Button type="button" onClick={() => void sources.refetch()}>
            {v("retry")}
          </Button>
        }
      >
        {sources.error instanceof Error
          ? sources.error.message
          : String(sources.error)}
      </Notice>
    );
  if (!offers || !view) return <Spinner label={v("loading")} />;
  const roles = sources.data?.roles ?? [];
  const change: Change = setChosen;
  return (
    <ContentLanguage locales={locales} mainLocale={mainLocale}>
      <Stack gap="4">
        {draft.described && <Notice>{v("draftNote")}</Notice>}
        {failure && (
          <Notice tone="danger" title={v("saveFailed")}>
            {failure}
          </Notice>
        )}
        {mayChange && (
          <>
            <Card>
              <ContentLanguagePicker />
              <LocalizedField
                label={v("name")}
                value={titles}
                maxLength={120}
                onChange={setTitles}
              />
              <Field label={v("list")}>
                <Select
                  value={view.source}
                  onChange={(event) => {
                    const next = offers.find(
                      (one) => one.name === event.target.value,
                    );
                    if (next) setChosen(startingView(next));
                  }}
                >
                  {!offer && (
                    <option value={view.source}>
                      {lists.listName(view.source)}
                    </option>
                  )}
                  {offers.map((one) => (
                    <option key={one.name} value={one.name}>
                      {lists.listName(one.name)}
                    </option>
                  ))}
                </Select>
              </Field>
            </Card>
            {offer && (
              <>
                <Card title={v("filters")} aria-label={v("filters")}>
                  {offer.filters
                    .filter((filter) => filter.entry !== "fields")
                    .map((filter) => (
                      <FilterField
                        key={filter.name}
                        filter={filter}
                        view={view}
                        lists={lists}
                        onChange={change}
                      />
                    ))}
                  {offer.appFields
                    ?.filter((field) => field.indexed)
                    .map((field) => (
                      <AppFieldFilter
                        key={field.id}
                        field={field}
                        view={view}
                        lists={lists}
                        onChange={change}
                      />
                    ))}
                </Card>
                <Columns
                  offer={offer}
                  view={view}
                  lists={lists}
                  onChange={change}
                />
                <Card title={v("steps")} aria-label={v("steps")}>
                  <Order
                    offer={offer}
                    view={view}
                    lists={lists}
                    onChange={change}
                  />
                  {isNative(view.source) ? (
                    <p>{v("openHint")}</p>
                  ) : (
                    <>
                      <p>{v("stepsHint")}</p>
                      <Stack direction="row" gap="3" wrap>
                        {offer.actions.map(({ id }) => (
                          <Checkbox
                            key={id}
                            label={lists.stepName(id)}
                            checked={view.actions.includes(id)}
                            onChange={() =>
                              change({
                                ...view,
                                actions: toggled(view.actions, id),
                              })
                            }
                          />
                        ))}
                      </Stack>
                    </>
                  )}
                </Card>
              </>
            )}
            {mayShare && (
              <Card>
                <Field label={v("who")} hint={v("whoHint")}>
                  <Select
                    value={role ?? ""}
                    onChange={(event) => setRole(event.target.value || null)}
                  >
                    {(draft.saved?.own ?? true) && (
                      <option value="">{v("onlyYou")}</option>
                    )}
                    {role && !roles.some((one) => one.id === role) && (
                      <option value={role}>{v("goneRole")}</option>
                    )}
                    {roles.map((one) => (
                      <option key={one.id} value={one.id}>
                        {v("sharedWith", {
                          role: lists.localized(one.name) || s(one.id),
                        })}
                      </option>
                    ))}
                  </Select>
                </Field>
              </Card>
            )}
            <Card title={v("preview")} aria-label={v("preview")}>
              <Preview
                view={view}
                offer={offer}
                mainLocale={mainLocale}
                request={request}
                onOpen={onOpen}
                onChange={change}
              />
            </Card>
            {!named && <Notice tone="warning">{v("nameMissing")}</Notice>}
          </>
        )}
        <Stack direction="row" gap="3" wrap>
          {mayChange && (
            <Button
              type="button"
              tone="primary"
              busy={busy}
              disabled={!named || !view.columns.length}
              onClick={() => void save()}
            >
              {v("save")}
            </Button>
          )}
          <Button type="button" disabled={busy} onClick={onClose}>
            {v("cancel")}
          </Button>
          {draft.saved?.mayRemove && (
            <Button
              type="button"
              tone="danger"
              disabled={busy}
              onClick={() => setRemoving(true)}
            >
              {v("remove")}
            </Button>
          )}
        </Stack>
      </Stack>
      {removing && (
        <Dialog
          title={v("remove")}
          description={v(draft.sharedRole ? "removeShared" : "removeOwn")}
          onClose={() => setRemoving(false)}
          footer={
            <>
              <Button type="button" onClick={() => setRemoving(false)}>
                {v("cancel")}
              </Button>
              <Button
                type="button"
                tone="danger"
                busy={busy}
                onClick={() => {
                  setRemoving(false);
                  void remove();
                }}
              >
                {v("remove")}
              </Button>
            </>
          }
        />
      )}
    </ContentLanguage>
  );
}
