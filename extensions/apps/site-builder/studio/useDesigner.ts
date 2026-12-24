/** Designer state: every change is a typed command with an inverse; saves keep record CAS, a page saved elsewhere is merged with the unsaved draft by the server, and agent changes stay tracked until accepted or rejected. */
import { useEffect, useRef, useState } from "react";
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import {
  appPath,
  pageFields,
  normalizePage,
  newPage,
  type Page,
  type PageFields,
} from "../model";
import {
  applyCommand,
  applyCommands,
  CommandError,
  commandTarget,
  locate,
  structural,
  type Command,
} from "../commands";
import { diffPages } from "../commands-diff";
import type { SiteProduct } from "../Renderer";
import {
  decisions,
  type Decisions,
  type Met,
} from "../../../../frontend/src/shared/merge/merge";
import type { AppSurface } from "../../../../frontend/src/shared/apps/AppSurfaces";
export type Context = {
  channels: { id: string; data: { name: Record<string, string> } }[];
  locales: string[];
  mainLocale: string;
  installed: string[];
  elements?: AppSurface[];
  catalogue: {
    elements: SiteProduct[];
    hasMore: boolean;
    nextCursor: string | null;
  };
};
/** One undoable step: the commands it applied and the inverses that undo it. */
export type HistoryEntry = {
  commands: Command[];
  inverses: Command[];
  batch?: string;
};
/** An agent change shown in the canvas until the merchant accepts or rejects it. */
export type TrackedChange = {
  id: string;
  /** The change id within its agent batch (as the server named it). */
  change: string;
  batch: string;
  target: string;
  command: Command;
  inverse: Command;
  /** The state of the changed field right after the change; reject checks it is still there. */
  after: string;
  reason: string;
  outsideSelection: boolean;
  explanation?: unknown;
  status: "pending" | "accepted" | "rejected";
};
/** The page was saved elsewhere: how the server merges the unsaved draft into it, and the places given to the draft. */
export type Conflict = { revision: number; met?: Met; accept: string[] };
/** A change an agent proposed, as the server validated it. */
export type AgentChange = {
  id: string;
  command: Command;
  reason: string;
  outsideSelection?: boolean;
};
type Kept = {
  page: Page;
  base: string;
  past: HistoryEntry[];
  future: HistoryEntry[];
  selection: string[];
  unsaved: Command[];
  tracked: TrackedChange[];
};

/** The exact field a command writes, so reject can tell whether someone changed it since. */
export function aspect(page: Page, c: Command): string {
  const block = locate(page, commandTarget(c))?.block;
  const of = (v: unknown) => JSON.stringify(v ?? null);
  switch (c.op) {
    case "insertSection":
    case "duplicateSection":
    case "removeSection":
    case "moveSection":
    case "nestSections":
    case "unnestSection":
      return of(block && [locate(page, block.id), JSON.stringify(block)]);
    case "setCellSpan":
      return of(block?.cells?.find((x) => x.id === c.cell)?.span);
    case "setText":
      return of(block?.text[c.language]);
    case "setRichText":
      return of(block?.rich?.[c.language]);
    case "setImage":
      return of(block?.image);
    case "setAlt":
      return of(block?.imageAlt?.[c.language]);
    case "setCaption":
      return of(block?.caption?.[c.language]);
    case "setStyle":
      return of(block?.style?.[c.breakpoint]);
    case "setProducts":
      return of([block?.productMode, block?.products]);
    case "setLink":
      return of(block?.link);
    case "setPart":
      return of(block?.part?.config);
    case "setFields":
      return of(block?.fields);
    case "setProtected":
      return of(!!block?.protected);
    case "setChrome":
      return of(page.theme.chrome?.[c.part]?.[c.language]);
    case "setNavigation":
      return of(page.theme.chrome?.navigation);
    case "setTheme":
      return of(page.theme[c.token]);
    case "setPageText":
      return of(
        c.field === "title"
          ? page.title[c.language]
          : page.seo?.description?.[c.language],
      );
    case "setPageMeta":
      return of(page[c.field]);
  }
}
/** The field a command writes: operation, target and its language, breakpoint, part or token. */
const fieldKey = (c: Command) => {
  const k = c as Record<string, unknown>;
  return [
    c.op,
    commandTarget(c),
    k.language,
    k.breakpoint,
    k.part,
    k.token,
    k.field,
  ].join("|");
};
/** Text commands that typing sends per keystroke; consecutive ones on one field merge into one undo step. */
const typingOps = [
  "setText",
  "setRichText",
  "setAlt",
  "setCaption",
  "setChrome",
  "setPageText",
];
/** Changes that write the same field, or edit a section the earlier change created. */
const overlaps = (earlier: TrackedChange, later: TrackedChange) =>
  later.target === earlier.target &&
  (structural(earlier.command) ||
    fieldKey(later.command) === fieldKey(earlier.command));

export default function useDesigner(request: RequestFn, workspace: string) {
  const [context, setContext] = useState<Context>(),
    [pages, setPages] = useState<Page[]>([]),
    [draft, setDraftState] = useState<Page>(),
    [channel, setChannel] = useState(
      new URLSearchParams(location.search).get("designChannel") ?? "default",
    );
  const [selection, setSelectionState] = useState<string[]>([]),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false),
    [saved, setSaved] = useState(false),
    [savedAt, setSavedAt] = useState<Date>(),
    [loaded, setLoaded] = useState(false),
    [more, setMore] = useState<string | null>(null),
    [conflict, setConflict] = useState<Conflict | null>(null),
    [message, setMessage] = useState("");
  const [past, setPast] = useState<HistoryEntry[]>([]),
    [future, setFuture] = useState<HistoryEntry[]>([]),
    [tracked, setTracked] = useState<TrackedChange[]>([]),
    scope = useRef(0),
    baseline = useRef(""),
    current = useRef<Page | undefined>(undefined),
    unsaved = useRef<Command[]>([]),
    typing = useRef<{ key: string; at: number } | undefined>(undefined),
    inflight = useRef<Promise<Page | undefined> | undefined>(undefined),
    [unsavedCount, setUnsavedCount] = useState(0);
  const setDraft = (page: Page | undefined) => {
    current.current = page;
    setDraftState(page);
  };
  const setUnsaved = (list: Command[]) => {
    unsaved.current = list;
    setUnsavedCount(list.length);
  };
  const working = useRef(new Map<string, Kept>());
  const remember = () => {
    const page = current.current;
    if (page)
      working.current.set(page.id, {
        page,
        base: baseline.current,
        past,
        future,
        selection,
        unsaved: unsaved.current,
        tracked,
      });
  };
  const [catalogueLanguage, setCatalogueLanguage] = useState("");
  const contextScope = useRef("");
  contextScope.current = `${workspace}:${channel}:${catalogueLanguage}`;
  const limits = () => ({ languages: context?.locales });
  const readContext = async (query = "") =>
    request(
      `/api/merchant/site/context?channel=${encodeURIComponent(channel)}${query ? `&query=${encodeURIComponent(query)}` : ""}${catalogueLanguage ? `&locale=${encodeURIComponent(catalogueLanguage)}` : ""}`,
    ) as Promise<Context>;
  const load = async () => {
    const ticket = ++scope.current;
    setError("");
    setLoaded(false);
    try {
      const c = await readContext();
      if (ticket !== scope.current) return;
      setContext(c);
      const rows = c.installed.includes("site_builder")
        ? await request(`${appPath}editor_pages`, { limit: 100 })
        : { elements: [], nextCursor: null };
      if (ticket !== scope.current) return;
      setPages(rows.elements.map(normalizePage));
      setMore(rows.nextCursor ?? null);
      setLoaded(true);
    } catch (e) {
      if (ticket === scope.current) setError((e as Error).message);
    }
  };
  const reset = () => {
    setPast([]);
    setFuture([]);
    setTracked([]);
    setUnsaved([]);
    setConflict(null);
  };
  useEffect(() => {
    working.current.clear();
    setDraft(undefined);
    reset();
    void load();
    return () => {
      scope.current++;
    };
  }, [workspace, request]);
  useEffect(() => {
    if (!context) return;
    let active = true;
    void readContext()
      .then((c) => {
        if (active) setContext(c);
      })
      .catch((e) => {
        if (active) setError(e.message);
      });
    return () => {
      active = false;
    };
  }, [channel, catalogueLanguage]);
  useEffect(() => {
    let active = true;
    const refresh = () => {
      void readContext()
        .then((c) => {
          if (active) setContext(c);
        })
        .catch(() => {});
    };
    addEventListener("commerce.apps.changed", refresh);
    return () => {
      active = false;
      removeEventListener("commerce.apps.changed", refresh);
    };
  }, [workspace, request, channel, catalogueLanguage]);
  const dirty = !!draft && baseline.current !== JSON.stringify(draft);
  const hasUnsaved =
    dirty ||
    [...working.current.values()].some(
      (v) => v.page.id !== draft?.id && JSON.stringify(v.page) !== v.base,
    );
  useEffect(() => {
    if (!hasUnsaved) return;
    const warn = (e: BeforeUnloadEvent) => {
      e.preventDefault();
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [hasUnsaved]);
  const open = (page: Page, fresh = false) => {
    remember();
    if (fresh) working.current.delete(page.id);
    const kept = working.current.get(page.id);
    if (kept && !fresh) {
      setDraft(kept.page);
      baseline.current = kept.base;
      setPast(kept.past);
      setFuture(kept.future);
      setSelectionState(kept.selection);
      setUnsaved(kept.unsaved);
      setTracked(kept.tracked);
      setConflict(null);
      setSaved(false);
      return;
    }
    page = normalizePage(page);
    setDraft(page);
    baseline.current = page.revision ? JSON.stringify(page) : "";
    setSelectionState([]);
    reset();
    setSaved(false);
  };
  /** A global page edited inside a channel becomes that channel's own copy. */
  const channelCopy = (page: Page) =>
    page.channel === "*" && channel !== "*"
      ? { ...page, id: newPage(channel, "", "").id, revision: 0, channel }
      : page;
  /** Applies commands as one undoable step; a refused command changes nothing and is reported. */
  const dispatch = (
    commands: Command[],
    options: { base?: Page; batch?: string; record?: boolean } = {},
  ): Page | undefined => {
    const base = options.base ?? current.current;
    if (!base || !commands.length) return undefined;
    try {
      const { page, inverses } = applyCommands(base, commands, limits());
      const next = channelCopy(page);
      if (options.record !== false) {
        // Typing into one field within a moment is one undo step: keep the first inverse, the latest value.
        const key =
          commands.length === 1 &&
          typingOps.includes(commands[0].op) &&
          !options.batch
            ? fieldKey(commands[0])
            : "";
        const now = Date.now();
        const merge =
          !!key &&
          typing.current?.key === key &&
          now - typing.current.at < 1200;
        typing.current = key ? { key, at: now } : undefined;
        setPast((p) =>
          merge && p.length
            ? [...p.slice(0, -1), { commands, inverses: p.at(-1)!.inverses }]
            : [...p, { commands, inverses, batch: options.batch }].slice(-50),
        );
        setFuture([]);
      }
      setUnsaved([...unsaved.current, ...commands]);
      setDraft(next);
      setSaved(false);
      setError("");
      return next;
    } catch (e) {
      if (e instanceof CommandError) {
        setError(e.message);
        return undefined;
      }
      throw e;
    }
  };
  const edit = (page: Page, previous = current.current) => {
    if (!previous) {
      setDraft(page);
      return;
    }
    const commands = diffPages(previous, page);
    if (!commands.length) {
      if (previous !== current.current) setDraft(previous);
      return;
    }
    dispatch(commands, { base: previous });
  };
  const replay = (list: Command[], entry: HistoryEntry, back: boolean) => {
    typing.current = undefined;
    const page = current.current;
    if (!page) return false;
    try {
      setDraft(applyCommands(page, list, limits()).page);
      setUnsaved([...unsaved.current, ...list]);
      setSaved(false);
      if (entry.batch)
        setTracked((all) =>
          back ? all.filter((t) => t.batch !== entry.batch) : all,
        );
      return true;
    } catch (e) {
      setError((e as Error).message);
      return false;
    }
  };
  /** How the server merges the draft with the page saved in the meantime. A draft without a saved version has nothing to merge from. */
  const meet = async (page: Page, merge?: Decisions) => {
    const base = baseline.current
      ? (JSON.parse(baseline.current) as Page)
      : undefined;
    if (!base?.revision || base.id !== page.id) return undefined;
    return (await request("/api/merchant/site/merge", {
      id: page.id,
      base: { revision: base.revision, fields: pageFields(base) },
      fields: pageFields(page),
      merge,
    })) as Met;
  };
  /** A save while another runs waits for it, then saves whatever is still unsaved on top of it. */
  const save = async (page = current.current): Promise<Page | undefined> => {
    if (!page) return;
    if (inflight.current) {
      const done = await inflight.current;
      const latest = current.current;
      if (!latest || baseline.current === JSON.stringify(latest))
        return done ?? latest;
      return save(latest);
    }
    const run = persist(page);
    inflight.current = run;
    try {
      return await run;
    } finally {
      inflight.current = undefined;
    }
  };
  const persist = async (page: Page): Promise<Page | undefined> => {
    page = channelCopy(page);
    setBusy(true);
    setError("");
    const ticket = scope.current;
    const included = unsaved.current.length;
    try {
      const result = await request(`${appPath}save_page`, {
        id: page.id,
        revision: page.revision,
        fields: pageFields(page),
      });
      if (ticket !== scope.current) return;
      const next = normalizePage({
        ...result.fields,
        id: result.id,
        revision: result.revision,
      } as Page);
      working.current.delete(page.id);
      // Edits made while the save was in flight stay unsaved on top of the saved revision.
      const later = unsaved.current.slice(included);
      let shown = next;
      try {
        shown = applyCommands(next, later, limits()).page;
      } catch {
        shown = next;
      }
      setDraft(shown);
      baseline.current = JSON.stringify(next);
      setUnsaved(later);
      setPages((rows) => [...rows.filter((p) => p.id !== next.id), next]);
      setSaved(true);
      setSavedAt(new Date());
      setConflict(null);
      return next;
    } catch (e) {
      if (ticket !== scope.current) return;
      if ((e as Error & { status?: number }).status === 409) {
        const met = await meet(page).catch(() => undefined);
        if (ticket === scope.current)
          setConflict({ revision: page.revision, met, accept: [] });
      } else setError((e as Error).message);
    } finally {
      if (ticket === scope.current) setBusy(false);
    }
  };
  /** Shows the page a review saved. A draft edited since stays as it is: its next save meets that page on the server. */
  const adopt = async () => {
    const id = current.current?.id,
      ticket = scope.current;
    if (!id) return;
    const response = await request(`${appPath}editor_pages`, { id });
    await inflight.current;
    if (ticket !== scope.current || !response.elements?.[0]) return;
    const next = normalizePage(response.elements[0]);
    setPages((rows) => [...rows.filter((p) => p.id !== id), next]);
    const page = current.current;
    if (
      page?.id !== id ||
      page.revision >= next.revision ||
      baseline.current !== JSON.stringify(page)
    )
      return;
    working.current.delete(id);
    setDraft(next);
    baseline.current = JSON.stringify(next);
    reset();
    setSaved(false);
    // What the person selected meanwhile stays selected while the page still has it.
    setSelectionState((ids) => ids.filter((block) => locate(next, block)));
  };
  /** The draft becomes the merged page on top of the newest saved version, or that version alone. */
  const resolveConflict = async (choice: "merge" | "discard") => {
    const page = current.current;
    if (!page || !conflict) return;
    const ticket = scope.current;
    try {
      const { met, accept } = conflict;
      const settled =
        choice === "merge" && met
          ? await meet(page, decisions([met], { [met.key]: accept }))
          : undefined;
      const response = await request(`${appPath}editor_pages`, {
        id: page.id,
      });
      if (ticket !== scope.current) return;
      const latest = response.elements?.[0]
        ? normalizePage(response.elements[0])
        : undefined;
      if (!latest) {
        setError("unavailable");
        return;
      }
      if (
        choice === "merge" &&
        (!settled || settled.open || settled.revision !== latest.revision)
      ) {
        // Saved once more, or the draft changed: the person sees the new places before anything is taken over.
        const again =
          settled?.revision === latest.revision ? settled : await meet(page);
        if (ticket === scope.current)
          setConflict({ revision: latest.revision, met: again, accept: [] });
        return;
      }
      const merged = settled
        ? normalizePage({
            ...(settled.document as PageFields),
            id: page.id,
            revision: latest.revision,
          })
        : latest;
      const own = settled ? diffPages(latest, merged) : [];
      baseline.current = JSON.stringify(latest);
      setPages((rows) => [...rows.filter((p) => p.id !== latest.id), latest]);
      setDraft(own.length ? merged : latest);
      setPast([]);
      setFuture([]);
      setTracked([]);
      setConflict(null);
      setUnsaved(own);
      setMessage(choice);
    } catch (e) {
      if (ticket === scope.current) setError((e as Error).message);
    }
  };
  /** Whether the canvas shows exactly this saved version, without a later edit. */
  const isAt = (revision: number) =>
    current.current?.revision === revision &&
    baseline.current === JSON.stringify(current.current);
  /** Shows server-validated agent commands live; each stays tracked until accepted or rejected. */
  const track = (
    changes: AgentChange[],
    explanation?: { actions?: unknown[] },
    /** The stored review task these changes belong to; its decision is recorded once all are decided. */
    task?: string,
  ) => {
    const page = current.current;
    if (!page || !changes.length) return false;
    const batch = task ?? `agent_${Date.now().toString(36)}`;
    let state = page;
    const items: TrackedChange[] = [];
    try {
      changes.forEach((change, index) => {
        const next = applyCommand(state, change.command, limits());
        items.push({
          id: `${batch}_${change.id}`,
          change: change.id,
          batch,
          target: commandTarget(change.command),
          command: change.command,
          inverse: inverseFor(state, change.command),
          after: aspect(next, change.command),
          reason: change.reason,
          outsideSelection: !!change.outsideSelection,
          explanation: explanation?.actions?.[index],
          status: "pending",
        });
        state = next;
      });
    } catch (e) {
      setError((e as Error).message);
      return false;
    }
    if (
      !dispatch(
        changes.map((c) => c.command),
        { batch },
      )
    )
      return false;
    setTracked((all) => [
      ...all.filter((t) => t.status === "pending"),
      ...items,
    ]);
    return true;
  };
  /** Shows what the server merged into the saved draft as tracked changes; the browser only reads the difference. */
  const trackMerged = (
    met: Met,
    changes: AgentChange[],
    explanation: { actions?: unknown[] } | undefined,
    task: string,
  ): "shown" | "nothing" | "moved" => {
    const page = current.current;
    if (!page || !isAt(met.revision)) return "moved";
    const commands = diffPages(
      page,
      normalizePage({
        ...(met.document as PageFields),
        id: page.id,
        revision: page.revision,
      }),
    );
    if (!commands.length) return "nothing";
    const source = commands.map((command) =>
      changes.findIndex((c) => fieldKey(c.command) === fieldKey(command)),
    );
    const shown = track(
      commands.map((command, i) => ({
        id: changes[source[i]]?.id ?? `merged_${i + 1}`,
        command,
        reason: changes[source[i]]?.reason ?? "",
        outsideSelection: changes[source[i]]?.outsideSelection,
      })),
      { actions: source.map((i) => explanation?.actions?.[i]) },
      task,
    );
    return shown ? "shown" : "moved";
  };
  const resolve = (id: string, status: "accepted" | "rejected") =>
    setTracked((all) => all.map((t) => (t.id === id ? { ...t, status } : t)));
  const reject = (id: string, list = tracked): boolean => {
    const change = list.find((t) => t.id === id && t.status === "pending");
    const page = current.current;
    if (!change || !page) return false;
    // Later pending changes to the same field (or to a section this change created) go first.
    const later = list.filter(
      (t) =>
        t.status === "pending" &&
        list.indexOf(t) > list.indexOf(change) &&
        overlaps(change, t),
    );
    for (const t of later.reverse()) if (!reject(t.id, list)) return false;
    const now = current.current!;
    if (aspect(now, change.command) !== change.after) {
      setError("changedSince");
      return false;
    }
    let inverse = change.inverse;
    const length = now.content.blocks.length;
    if (inverse.op === "insertSection")
      inverse = { ...inverse, at: Math.min(inverse.at, length) };
    if (inverse.op === "moveSection")
      inverse = { ...inverse, to: Math.min(inverse.to, length - 1) };
    if (!dispatch([inverse])) return false;
    list.forEach((t) => {
      if (t.id === change.id) t.status = "rejected";
    });
    resolve(change.id, "rejected");
    return true;
  };
  /** Saves a new page record (for example a reusable section) and adds it to the page list. */
  const createPage = async (page: Page) => {
    const result = await request(`${appPath}save_page`, {
      id: page.id,
      revision: 0,
      fields: pageFields(page),
    });
    const saved = normalizePage({
      ...result.fields,
      id: result.id,
      revision: result.revision,
    } as Page);
    setPages((rows) => [...rows.filter((p) => p.id !== saved.id), saved]);
    return saved;
  };
  /** Applies command lists to other saved pages through the server's command operation (private drafts, revision CAS). */
  const applyElsewhere = async (
    work: { page: Page; commands: Command[] }[],
  ) => {
    const done: Page[] = [];
    for (const { page, commands } of work) {
      const result = await request("/api/merchant/site/commands", {
        id: page.id,
        revision: page.revision,
        commands,
      });
      done.push(
        normalizePage({
          ...result.fields,
          id: result.id,
          revision: result.revision,
        } as Page),
      );
    }
    setPages((rows) => [
      ...rows.filter((p) => !done.some((d) => d.id === p.id)),
      ...done,
    ]);
    return done;
  };
  return {
    adopt,
    createPage,
    applyElsewhere,
    context,
    setContext,
    setCatalogueLanguage,
    pages,
    workingPages: [
      ...new Map([
        ...pages.map((p) => [p.id, p] as const),
        ...Array.from(
          working.current.values(),
          (v) => [v.page.id, v.page] as const,
        ),
      ]).values(),
    ],
    setPages,
    draft,
    /** The primary selection: the last section added to the selection. */
    selected: selection.at(-1) ?? "",
    selection,
    setSelected: (id: string) => setSelectionState(id ? [id] : []),
    setSelection: setSelectionState,
    channel,
    changeChannel: (next: string) => {
      working.current.clear();
      setChannel(next);
      setDraft(undefined);
      setSelectionState([]);
      reset();
      setSaved(false);
    },
    search: async (query: string) => {
      const ticket = scope.current;
      const scopeKey = contextScope.current;
      try {
        const c = await readContext(query);
        if (ticket === scope.current && scopeKey === contextScope.current)
          setContext(c);
      } catch (e) {
        if (ticket === scope.current) setError((e as Error).message);
      }
    },
    error,
    setError,
    message,
    setMessage,
    busy,
    loaded,
    saved,
    savedAt,
    dirty,
    hasUnsaved,
    unsavedCount,
    conflict,
    /** Gives places of the open conflict to the draft, or back to the saved page. */
    chooseConflict: (pointers: string[], draft: boolean) =>
      setConflict(
        (c) =>
          c && {
            ...c,
            accept: draft
              ? [...new Set([...c.accept, ...pointers])]
              : c.accept.filter((pointer) => !pointers.includes(pointer)),
          },
      ),
    resolveConflict,
    isAt,
    open,
    close: () => {
      remember();
      setDraft(undefined);
      baseline.current = "";
      setSelectionState([]);
    },
    dispatch,
    edit,
    save,
    load,
    readContext,
    more,
    loadMore: async () => {
      const ticket = scope.current;
      try {
        const value = await request(`${appPath}editor_pages`, {
          limit: 100,
          after: more,
        });
        if (ticket !== scope.current) return;
        setPages((rows) => [...rows, ...value.elements]);
        setMore(value.nextCursor ?? null);
      } catch (e) {
        if (ticket === scope.current) setError((e as Error).message);
      }
    },
    canUndo: !!past.length,
    canRedo: !!future.length,
    undo: () => {
      const entry = past.at(-1);
      if (!entry || !replay(entry.inverses, entry, true)) return;
      setPast((p) => p.slice(0, -1));
      setFuture((f) => [entry, ...f]);
    },
    redo: () => {
      const entry = future[0];
      if (!entry || !replay(entry.commands, entry, false)) return;
      setFuture((f) => f.slice(1));
      setPast((p) => [...p, entry]);
    },
    tracked,
    pendingChanges: tracked.filter((t) => t.status === "pending"),
    track,
    trackMerged,
    accept: (id: string) => resolve(id, "accepted"),
    acceptAll: () =>
      setTracked((all) =>
        all.map((t) =>
          t.status === "pending" ? { ...t, status: "accepted" } : t,
        ),
      ),
    reject: (id: string) =>
      reject(
        id,
        tracked.map((t) => ({ ...t })),
      ),
    rejectAll: () => {
      const list = tracked.map((t) => ({ ...t }));
      for (const t of [...list].reverse())
        if (t.status === "pending" && !reject(t.id, list)) return false;
      return true;
    },
    clearTracked: () =>
      setTracked((all) => all.filter((t) => t.status === "pending")),
  };
}
function inverseFor(page: Page, command: Command) {
  return applyCommands(page, [command]).inverses[0];
}
export type Designer = ReturnType<typeof useDesigner>;
