/** Studio route of the saved views: one view, the editor of a draft or a saved view, or the list of all views. */
import { useEffect, useState } from "react";
import {
  Button,
  Card,
  EmptyState,
  Field,
  Notice,
  Spinner,
  Stack,
  TextArea,
} from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import "../../../../../frontend/src/shared/history/history.css";
import LostParts from "./LostParts";
import ViewEditor, { type Draft } from "./ViewEditor";
import ViewPage from "./ViewPage";
import { entryArea, useViewLists } from "./view-lists";
import {
  DESCRIBED,
  NEW_VIEW,
  newViewId,
  takeDescribed,
  viewTitle,
  type ViewList,
} from "./view-model";
import { useViewText } from "./views-i18n";

/** A new view: the one described in a sentence, else an empty form. */
function newDraft(list: ViewList, locale: string): Draft {
  const described = takeDescribed();
  const language = list.locales.includes(locale) ? locale : list.mainLocale;
  return {
    id: newViewId(),
    revision: 0,
    titles: described ? { [language]: described.title } : {},
    definition: described?.definition,
    sharedRole: null,
    described: !!described,
  };
}

function Directory({
  list,
  onShow,
  onCreate,
  onDescribe,
}: {
  list: ViewList;
  onShow: (id: string) => void;
  onCreate: () => void;
  onDescribe: (sentence: string) => void;
}) {
  const v = useViewText();
  const { locale } = useLocale();
  const lists = useViewLists({ source: "", mainLocale: list.mainLocale });
  const [sentence, setSentence] = useState("");
  const available = !list.lost.some((lost) => lost.part === "sentence");
  return (
    <Stack gap="4">
      <Card>
        {available ? (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (sentence.trim()) onDescribe(sentence.trim());
            }}
          >
            <Stack gap="3">
              <Field label={v("describe")}>
                <TextArea
                  rows={2}
                  maxLength={600}
                  value={sentence}
                  placeholder={v("describeExample")}
                  onChange={(event) => setSentence(event.target.value)}
                />
              </Field>
              <Stack direction="row" gap="3" wrap>
                <Button
                  type="submit"
                  tone="primary"
                  disabled={!sentence.trim()}
                >
                  {v("describeSend")}
                </Button>
                <Button type="button" onClick={onCreate}>
                  {v("create")}
                </Button>
              </Stack>
            </Stack>
          </form>
        ) : (
          <Stack gap="3">
            <LostParts lost={list.lost} lists={lists} />
            <Stack direction="row">
              <Button type="button" tone="primary" onClick={onCreate}>
                {v("create")}
              </Button>
            </Stack>
          </Stack>
        )}
      </Card>
      {list.elements.length ? (
        <Stack as="ul" gap="3">
          {list.elements.map((view) => (
            <li key={view.id}>
              <Card
                title={
                  <button
                    type="button"
                    className="entity-link"
                    onClick={() => onShow(view.id)}
                  >
                    {viewTitle(view.titles, locale, list.mainLocale)}
                  </button>
                }
              >
                <p>
                  {lists.listName(view.source)} ·{" "}
                  {v(view.sharedRole ? "shared" : "onlyYou")}
                </p>
              </Card>
            </li>
          ))}
        </Stack>
      ) : (
        <EmptyState title={v("empty")}>{v("hint")}</EmptyState>
      )}
    </Stack>
  );
}

export default function SavedViewsRoute() {
  const { request, access, view, selectTab, openEntity, intent } = useStudio();
  const v = useViewText();
  const { locale } = useLocale();
  // Another role reads another list, so the rights of the member are part of the read.
  const reading = useRead<ViewList>(request, "/api/studio/views", {
    version: access,
  });
  const [draft, setDraft] = useState<Draft>();
  const list = reading.data;
  useEffect(() => {
    if (!list) return;
    if (view !== NEW_VIEW) return setDraft(undefined);
    const start = () => setDraft(newDraft(list, locale));
    start();
    // Another sentence replaces the draft that is open.
    window.addEventListener(DESCRIBED, start);
    return () => window.removeEventListener(DESCRIBED, start);
  }, [view, !list]);
  const open: Parameters<typeof ViewPage>[0]["onOpen"] = (area, key) =>
    openEntity(entryArea[area], key);
  const show = (id?: string) => {
    setDraft(undefined);
    if (id !== view) selectTab("savedViews", id);
  };
  if (reading.status === "error")
    return (
      <div className="studio-page workbench operations">
        <Notice
          tone="danger"
          title={v("failed")}
          action={
            <Button type="button" onClick={() => void reading.refetch()}>
              {v("retry")}
            </Button>
          }
        >
          {reading.error instanceof Error
            ? reading.error.message
            : String(reading.error)}
        </Notice>
      </div>
    );
  if (!list) return <Spinner label={v("loading")} />;
  return (
    <div className="studio-page workbench operations">
      {draft ? (
        <>
          <div className="page-intro">
            <h1>{v(draft.saved ? "edit" : "newTitle")}</h1>
            <p>{v("hint")}</p>
          </div>
          <ViewEditor
            key={`${draft.id}:${draft.revision}`}
            draft={draft}
            list={list}
            request={request}
            onOpen={open}
            onClose={() => show(draft.saved?.id)}
            onSaved={show}
          />
        </>
      ) : view && view !== NEW_VIEW ? (
        <ViewPage
          key={view}
          id={view}
          request={request}
          mainLocale={list.mainLocale}
          onOpen={open}
          onAll={() => show()}
          onEdit={({ view: saved }) =>
            saved &&
            setDraft({
              id: saved.id,
              revision: saved.revision,
              titles: saved.titles,
              definition: saved.definition,
              sharedRole: saved.sharedRole,
              saved,
            })
          }
        />
      ) : (
        <>
          <div className="page-intro">
            <h1>{v("title")}</h1>
            <p>{v("hint")}</p>
          </div>
          <Directory
            list={list}
            onShow={show}
            onCreate={() => selectTab("savedViews", NEW_VIEW)}
            onDescribe={intent}
          />
        </>
      )}
    </div>
  );
}
