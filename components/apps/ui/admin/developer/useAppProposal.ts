/** AI proposals for the open app: where its draft comes from, the server merge that keeps a person's edits, the reviewer's choices and merging again after later edits. */
import { useRef, useState, type RefObject } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import type { Build } from "./useAppStudio";
/** A place both sides touched. The person's value is in the proposal unless `accepted` gives it to the AI. */
export type Conflict = {
  pointer: string;
  kind: "changed" | "removed" | "restored" | "order";
  human: unknown;
  ai: unknown;
  accepted: boolean;
};
/** What a draft started from: a stored version, or the pattern a person began with. */
export type Origin = { parent?: string; start?: Manifest };
export type Proposal = {
  build: Build;
  /** The canvas the proposal was merged with. */
  base: string;
  /** Pointers of the conflicts the reviewer gives to the AI. */
  accept: string[];
};
/** Whether the canvas has moved on since the proposal was merged with it. A proposal for another app opens that app and has nothing to merge here. */
export function overtaken(
  proposal: Proposal | null,
  manifest: Manifest,
  env: string,
) {
  return (
    proposal?.build.manifest.id === manifest.id &&
    (proposal.base !== JSON.stringify(manifest) ||
      proposal.build.environment !== env)
  );
}
/** An answer that starts no build: something in this shop already does it, or App Studio cannot build it. */
export type BriefAnswer = (
  | {
      outcome: "exists";
      entry: {
        id: string;
        module: string;
        kind: string;
        active: boolean;
        availability?: string;
        title: string;
      };
    }
  | { outcome: "not_possible"; reason: string }
) & {
  /** Asks again for an own app although something similar exists. */
  again: () => Promise<void>;
};
export type Mode = "edit" | "compose" | "hook" | "program";
export type Design = {
  context?: {
    view: string;
    selected: string;
    language: string;
    channel: string;
  };
  references?: { urls: string[]; images: string[] };
};
export function useAppProposal({
  request,
  manifest,
  stored,
  env,
  epoch,
  adopt,
}: {
  request: RequestFn;
  manifest: Manifest;
  /** The package an unedited canvas stands for when it was not written by this editor. Completed actions are no edit of a person. */
  stored?: Manifest;
  env: string;
  epoch: RefObject<number>;
  adopt: (build: Build) => void;
}) {
  const [proposal, setProposal] = useState<Proposal | null>(null),
    [briefAnswer, setBriefAnswer] = useState<BriefAnswer | null>(null);
  const definition = stored ?? manifest;
  const live = useRef({ manifest, definition, env });
  live.current = { manifest, definition, env };
  const origins = useRef(new Map<string, Origin>());
  const originOf = (app: string): Origin => origins.current.get(app) ?? {};
  const merge = async (build: Build, accept: string[]) => {
    const now = live.current;
    const merged: Build = await request(
      `/api/developer/builds/${build.id}/merge`,
      { environment: now.env, manifest: now.definition, accept },
    );
    return { build: merged, base: JSON.stringify(now.manifest), accept };
  };
  /** Shows an answer. Edits made while the AI worked are merged in first; another app or account drops it. */
  const settle = async (build: Build, base: string, current: number) => {
    if (current !== epoch.current || live.current.manifest.id !== build.app)
      return;
    const moved =
      JSON.stringify(live.current.manifest) !== base ||
      live.current.env !== build.environment;
    const next = moved ? await merge(build, []) : { build, base, accept: [] };
    if (
      current === epoch.current &&
      live.current.manifest.id === next.build.app
    )
      setProposal(next);
  };
  const stale = overtaken(proposal, manifest, env);
  const generate = async (
    prompt: string,
    provider: string,
    model: string,
    mode: Mode = "edit",
    design?: Design,
    regardless = false,
  ) => {
    const current = epoch.current;
    setProposal(null);
    setBriefAnswer(null);
    const answer = await request("/api/developer/generate", {
      environment: env,
      prompt,
      manifest: definition,
      inference: { provider, model },
      // A program for frozen examples is a hook whose examples stay as they are.
      mode: mode === "program" ? "hook" : mode,
      ...(mode === "program" ? { examples: "keep" } : {}),
      ...(regardless ? { regardless } : {}),
      ...originOf(manifest.id),
      ...design,
    });
    if (answer.outcome === "build") {
      await settle(answer, JSON.stringify(manifest), current);
      return;
    }
    if (current === epoch.current)
      setBriefAnswer({
        ...answer,
        again: () => generate(prompt, provider, model, mode, design, true),
      });
  };
  return {
    proposal,
    briefAnswer,
    dismissBriefAnswer: () => setBriefAnswer(null),
    originOf,
    startFrom: (app: string, origin: Origin) =>
      void origins.current.set(app, origin),
    discardProposal: () => setProposal(null),
    /** Gives conflicts to the AI, or takes them back. Applied when the proposal is used or merged again. */
    chooseConflicts: (pointers: string[], ai: boolean) =>
      setProposal(
        (p) =>
          p && {
            ...p,
            accept: ai
              ? [...new Set([...p.accept, ...pointers])]
              : p.accept.filter((pointer) => !pointers.includes(pointer)),
          },
      ),
    mergeProposal: async () => {
      if (!proposal) return;
      const current = epoch.current,
        next = await merge(proposal.build, proposal.accept);
      if (current === epoch.current) setProposal(next);
    },
    /** Installs the open proposal in its sandbox to try its service; the canvas and the review stay as they are. */
    stageProposal: async () => {
      if (!proposal) return;
      const { id, digest } = proposal.build;
      await request(`/api/developer/builds/${id}/stage`, {
        approve: true,
        digest,
      });
      setProposal((p) =>
        p?.build.id === id
          ? { ...p, build: { ...p.build, state: "staged" } }
          : p,
      );
      dispatchEvent(new Event("commerce.apps.changed"));
    },
    acceptProposal: async () => {
      if (!proposal || stale) return;
      const current = epoch.current,
        decided = (proposal.build.conflicts ?? [])
          .filter((c) => c.accepted)
          .map((c) => c.pointer),
        settled =
          proposal.accept.length === decided.length &&
          proposal.accept.every((pointer) => decided.includes(pointer));
      const { build } = settled
        ? proposal
        : await merge(proposal.build, proposal.accept);
      if (current !== epoch.current) return;
      // An edit typed during the merge keeps the proposal open, now marked as overtaken.
      if (
        build.app === live.current.manifest.id &&
        proposal.base !== JSON.stringify(live.current.manifest)
      )
        return;
      adopt(build);
      setProposal(null);
    },
    generate,
    /** A definition a coding agent wrote. For the open app it is merged like an AI answer. */
    proposeImport: async (m: Manifest) => {
      const current = epoch.current;
      const build = await request("/api/developer/import", {
        environment: env,
        prompt: "Reviewed coding-agent import",
        summary: m.name,
        manifest: m,
        ...(m.id === manifest.id
          ? { ...originOf(m.id), current: definition }
          : {}),
      });
      if (current !== epoch.current) return;
      if (build.app === manifest.id)
        await settle(build, JSON.stringify(manifest), current);
      else setProposal({ build, base: JSON.stringify(manifest), accept: [] });
    },
  };
}
