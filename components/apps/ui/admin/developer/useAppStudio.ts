/** Tenant-scoped build lifecycle; immutable saved snapshots gate sandbox previews and selected app-only releases. */
import {
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import { useEffect, useReducer, useRef, useState } from "react";
import type {
  RequestFn,
  Provider,
} from "../../../../../frontend/src/admin/shell/studio-types";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import { appText } from "../../../../../frontend/src/shared/i18n/app-studio-i18n";
import { useDraftStorage } from "./useDraftStorage";
import { compile, editHistory, template } from "./app-model";
import { nextAppVersion } from "./app-version";
export type Build = {
  businessSource?: import("../../../../../frontend/src/kit/api").JsonValue;
  id: string;
  environment: string;
  app: string;
  version: string;
  digest: string;
  manifest: Manifest;
  summary: Record<string, string>;
  designEvidence?: {
    businessSource?: import("../../../../../frontend/src/kit/api").JsonValue;
    version: number;
    context: Record<string, unknown>;
    sources: {
      url?: string;
      kind?: string;
      status: string;
      digest?: string;
      note?: string;
    }[];
  };
  state: "draft" | "staged";
  provider: string;
  model?: string;
};
export type Change = {
  key: string;
  digest: string;
  conflict: boolean;
  before: unknown;
  after: unknown;
};
export function useAppStudio(
  request: RequestFn,
  initialEnvironment: string,
  refresh: () => Promise<void>,
) {
  const [history, dispatch] = useReducer(editHistory, undefined, () => ({
    present: template(),
    past: [],
    future: [],
  }));
  const [env, setEnv] = useState(initialEnvironment);
  const developer = useRead(request, "/api/developer");
  const setRead = useSetRead(request);
  const builds: Build[] = developer.data?.builds ?? [];
  const archivedBuilds: Build[] = developer.data?.archivedBuilds ?? [];
  const providers: Provider[] = developer.data?.providers.providers ?? [];
  const locales: string[] = developer.data?.locales ?? [
    "en-GB",
    "de-DE",
    "fr-FR",
    "es-ES",
  ];
  const mainLocale: string = developer.data?.mainLocale ?? "en-GB";
  const [busy, setBusy] = useState(false),
    [actionError, setError] = useState(""),
    [notice, setNotice] = useState("");
  const [saved, setSaved] = useState<Build | null>(null),
    [baseline, setBaseline] = useState("");
  const [change, setChange] = useState<Change | null>(null),
    [reviewed, setReviewed] = useState(false);
  const [proposal, setProposal] = useState<{
    build: Build;
    base: string;
  } | null>(null);
  const epoch = useRef(0),
    running = useRef(false);
  const error =
    actionError || (developer.error as Error | undefined)?.message || "";
  const load = async () => {
    setRead("/api/developer", await request("/api/developer"));
  };
  useEffect(() => {
    return () => {
      epoch.current++;
    };
  }, [request]);
  const run = async (fn: () => Promise<void>) => {
    if (running.current) return;
    running.current = true;
    const current = epoch.current;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await fn();
      if (current === epoch.current) await load();
    } catch (e) {
      if (current === epoch.current) setError((e as Error).message);
    } finally {
      running.current = false;
      setBusy(false);
    }
  };
  const adopt = (b: Build) => {
    const m = compile(b.manifest);
    dispatch(m);
    setSaved(b);
    setBaseline(JSON.stringify(m));
    setEnv(b.environment);
    setChange(null);
    setReviewed(false);
  };
  const manifest = history.present,
    dirty = JSON.stringify(manifest) !== baseline;
  const liveScope = useRef("");
  liveScope.current = `${env}:${JSON.stringify(manifest)}`;
  const draftStorage = useDraftStorage(
    request,
    manifest,
    env,
    history.past.length > 0,
    (m, target) => {
      dispatch(m);
      setEnv(target);
      setSaved(null);
      setBaseline("");
    },
  );
  // Autosave and immutable history arrive independently. Reattach only an exact
  // snapshot; never mark a modified draft saved or overwrite its fields.
  useEffect(() => {
    if (saved) return;
    const snapshot = JSON.stringify(manifest);
    const match = builds.find(
      (b) =>
        b.environment === env &&
        b.app === manifest.id &&
        JSON.stringify(compile(b.manifest)) === snapshot,
    );
    if (match) {
      setSaved(match);
      setBaseline(snapshot);
    }
  }, [builds, manifest, env, saved]);
  const importVersion = async () => {
    const b = await request("/api/developer/import", {
      environment: env,
      prompt: "Visual App Studio build",
      summary: manifest.name,
      manifest,
    });
    adopt(b);
    setNotice("saved");
  };
  const stage = async (b: Build) => {
    await request(`/api/developer/builds/${b.id}/stage`, {
      approve: true,
      digest: b.digest,
    });
    adopt({ ...b, state: "staged" });
    dispatchEvent(new Event("commerce.apps.changed"));
  };
  const review = async () => {
    setChange(null);
    setReviewed(false);
    const v = await request(`/api/environments/${env}/diff`);
    setChange(
      v.changes.find((c: Change) => c.key === `app:${manifest.id}`) ?? null,
    );
    setReviewed(true);
  };
  const publish = async () => {
    if (
      !change ||
      change.conflict ||
      dirty ||
      saved?.environment !== env ||
      change.key !== `app:${manifest.id}`
    )
      return;
    await request(`/api/environments/${env}/release`, {
      approve: true,
      selections: [{ key: change.key, digest: change.digest }],
    });
    setChange(null);
    setReviewed(false);
    setNotice("released");
    dispatchEvent(new Event("commerce.apps.changed"));
  };
  const edit = (m: Manifest) => {
    // Editing a persisted snapshot starts a new version; never overwrite its package.
    dispatch(
      saved && m.version === saved.version
        ? {
            ...m,
            version: nextAppVersion(
              saved.version,
              [...builds, ...archivedBuilds]
                .filter((b) => b.app === m.id)
                .map((b) => b.version),
            ),
          }
        : m,
    );
    if (saved) setSaved(null);
    setChange(null);
    setReviewed(false);
  };
  return {
    request,
    manifest,
    draftStorage,
    history,
    dispatch,
    edit,
    env,
    setEnv: (next: string) => {
      setEnv(next);
      setChange(null);
      setReviewed(false);
    },
    builds,
    archivedBuilds,
    archiveApp: async (app: string, archived: boolean) => {
      await request(
        `/api/developer/apps/${app}${archived ? "" : "/restore"}`,
        { approve: true },
        archived ? "DELETE" : "POST",
      );
      if (archived && manifest.id === app) {
        dispatch("reset");
        setSaved(null);
        setBaseline("");
        setChange(null);
        setReviewed(false);
      }
    },
    providers,
    locales,
    mainLocale,
    busy,
    error,
    setError,
    notice,
    saved,
    dirty,
    change,
    reviewed,
    run,
    importVersion,
    stage,
    review,
    publish,
    adopt,
    editVersion: (b: Build) => {
      edit({
        ...b.manifest,
        version: nextAppVersion(
          b.version,
          [...builds, ...archivedBuilds]
            .filter((v) => v.app === b.app)
            .map((v) => v.version),
        ),
      });
      setSaved(null);
      setBaseline("");
      setEnv(b.environment);
    },
    createSandbox: async (name: string) => {
      const current = epoch.current;
      const v = await request("/api/environments", { name });
      if (current !== epoch.current) return;
      await refresh();
      if (current !== epoch.current) return;
      setEnv(v.id);
      return v.id as string;
    },
    proposal,
    discardProposal: () => setProposal(null),
    acceptProposal: () => {
      if (
        !proposal ||
        proposal.base !== JSON.stringify(manifest) ||
        proposal.build.environment !== env
      )
        return;
      adopt(proposal.build);
      setProposal(null);
    },
    generate: async (
      prompt: string,
      provider: string,
      model: string,
      mode: "edit" | "compose" | "business" = "edit",
      design?: {
        context?: {
          view: string;
          selected: string;
          language: string;
          channel: string;
        };
        references?: { urls: string[]; images: string[] };
      },
      isCurrent?: () => boolean,
    ) => {
      const base = JSON.stringify(manifest),
        current = epoch.current;
      setProposal(null);
      const b = await request("/api/developer/generate", {
        environment: env,
        prompt,
        manifest,
        inference: { provider, model },
        mode,
        ...design,
      });
      if (
        current === epoch.current &&
        liveScope.current === `${env}:${base}` &&
        (!isCurrent || isCurrent())
      )
        setProposal({ build: b, base });
    },
    proposeImport: async (m: Manifest) => {
      const base = JSON.stringify(manifest),
        current = epoch.current;
      const b = await request("/api/developer/import", {
        environment: env,
        prompt: "Reviewed coding-agent import",
        summary: m.name,
        manifest: m,
      });
      if (current === epoch.current && liveScope.current === `${env}:${base}`)
        setProposal({ build: b, base });
    },
    startDraft: (m: Manifest) => {
      dispatch(m);
      setSaved(null);
      setBaseline("");
      setChange(null);
      setReviewed(false);
    },
    reset: () => {
      dispatch("reset");
      setSaved(null);
      setBaseline("");
      setChange(null);
      setReviewed(false);
    },
    summary: appText("saved"),
  };
}
export type AppStudio = ReturnType<typeof useAppStudio>;
