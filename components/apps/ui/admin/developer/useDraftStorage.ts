/** Actor-private server autosaves serialize writes and preserve optimistic revisions across app switches. */
import { requestScope } from "../../../../../frontend/src/admin/shell/requests";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useEffect, useRef, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import type { Origin } from "./useAppProposal";
type Draft = {
  id: string;
  manifest: Manifest;
  environment: string | null;
  revision: number;
  lineage?: Origin | null;
};
export function useDraftStorage(
  request: RequestFn,
  manifest: Manifest,
  environment: string,
  edited: boolean,
  originOf: (app: string) => Origin,
  restore: (m: Manifest, env: string, origin: Origin) => void,
) {
  const latest = useRef({ manifest, environment, edited, originOf, restore });
  latest.current = { manifest, environment, edited, originOf, restore };
  const [ready, setReady] = useState(false),
    [pending, setPending] = useState(false),
    [error, setError] = useState(""),
    [restored, setRestored] = useState(false);
  const generation = useRef(0),
    revisions = useRef(new Map<string, number>()),
    snapshots = useRef(new Map<string, string>()),
    writing = useRef<number | null>(null);
  const stored = useRead<{ drafts: Draft[] }>(request, "/api/developer/drafts");
  // The drafts belong to a tenant. Another interface language only brings a new
  // request function and keeps their answer, so it must not end the autosave.
  const scope = requestScope(request);
  useEffect(() => {
    ++generation.current;
    revisions.current.clear();
    snapshots.current.clear();
    setReady(false);
    setRestored(false);
    return () => {
      generation.current++;
    };
  }, [scope]);
  // Each answer records revisions and snapshots; the newest draft is restored
  // unless the person already edited.
  useEffect(() => {
    if (!stored.data) return;
    const drafts = Array.isArray(stored.data.drafts) ? stored.data.drafts : [];
    for (const d of drafts) {
      revisions.current.set(d.id, d.revision);
      snapshots.current.set(
        d.id,
        JSON.stringify({
          manifest: d.manifest,
          environment: d.environment ?? "",
        }),
      );
    }
    const draft = drafts[0];
    if (draft && !latest.current.edited) {
      latest.current.restore(
        draft.manifest,
        draft.environment ?? "",
        draft.lineage ?? {},
      );
      setRestored(true);
    }
    setReady(true);
  }, [stored.data]);
  useEffect(() => {
    if (stored.error) setError((stored.error as Error).message);
  }, [stored.error]);
  const serialized = JSON.stringify({ manifest, environment });
  useEffect(() => {
    // write-effect: debounced autosave of the edited draft (a write, not a read).
    if (!ready) return;
    if (!edited || snapshots.current.get(manifest.id) === serialized) {
      // Nothing is left to save; a save that still runs ends the state itself.
      if (writing.current !== generation.current) setPending(false);
      return;
    }
    setPending(true);
    const epoch = generation.current;
    const timer = setTimeout(async () => {
      if (writing.current === epoch) return;
      writing.current = epoch;
      try {
        // A single writer also catches edits made while the previous save was in flight.
        while (generation.current === epoch) {
          const next = latest.current,
            id = next.manifest.id;
          const snapshot = JSON.stringify({
            manifest: next.manifest,
            environment: next.environment,
          });
          if (!next.edited || snapshots.current.get(id) === snapshot) break;
          const result = await request(
            `/api/developer/drafts/${id}`,
            {
              manifest: next.manifest,
              environment: next.environment || null,
              revision: revisions.current.get(id) ?? 0,
              lineage: next.originOf(id),
            },
            "PUT",
          );
          if (generation.current !== epoch) break;
          revisions.current.set(id, result.revision);
          snapshots.current.set(id, snapshot);
        }
        if (generation.current === epoch) {
          setPending(false);
          setError("");
        }
      } catch (e) {
        if (generation.current === epoch) setError((e as Error).message);
      } finally {
        if (writing.current === epoch) writing.current = null;
      }
    }, 500);
    return () => clearTimeout(timer);
  }, [ready, edited, manifest.id, serialized, request]);
  useEffect(() => {
    const warn = (e: BeforeUnloadEvent) => {
      if (pending || (edited && !ready)) {
        e.preventDefault();
        e.returnValue = "";
      }
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [pending, edited, ready]);
  return { ready, pending, error, restored };
}
