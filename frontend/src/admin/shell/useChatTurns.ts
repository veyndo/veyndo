/** Durable chat commands reuse native conversations; late responses cannot cross an account/shop/stage boundary. */
import { useEffect, useRef, useState } from "react";
import type { ConversationAppReference } from "../../shared/apps/ConversationAppViews";
import type { Message, RequestFn, StudioNotice } from "./studio-types";
import { useMergeDecision } from "../../shared/merge/useMergeDecision";
import type { Met } from "../../shared/merge/merge";
import type {
  Development,
  RunCost,
  TakenBack,
} from "../../../../components/intelligence/ui/admin/assistant/need-verdict-model";
/** The controls a person has over a saved run. */
export type RunAction = "pause" | "resume" | "cancel";
export type SavedRun = {
  taskId: string;
  state:
    | "queued"
    | "running"
    | "paused"
    | "ready"
    | "failed"
    | "uncertain"
    | "cancelled";
  /** The current step still finishes and is saved; then the run is paused. */
  pauseRequested?: boolean;
  revision: number;
  approvalRequired?: boolean;
  completedModelSteps?: number;
  appViews?: ConversationAppReference[];
  execution?: {
    completed: number;
    total: number;
    steps: {
      name: string;
      label: string;
      completed: boolean;
      translationJobId?: string | null;
    }[];
  } | null;
  error?: { code?: string; detail?: string };
  /** Approved development work of this run. */
  development?: Development | null;
  cost?: RunCost | null;
};
type Options = {
  scope: string;
  request: RequestFn;
  connected: boolean;
  busy: boolean;
  id?: string;
  setId: (id?: string) => void;
  messages: Message[];
  setMessages: (v: Message[]) => void;
  draft: string;
  setDraft: (v: string) => void;
  setPendingText: (v: string) => void;
  provider: string;
  model: string;
  workspaceContext?: { view: string; selected?: { kind: string; id: string } };
  run: (operation: () => Promise<void>) => Promise<void>;
  refresh: () => Promise<void>;
  onOpen: () => void;
  onNew: () => void;
};
export function useChatTurns(options: Options) {
  const pendingRequest = useRef<
    { fingerprint: string; id: string } | undefined
  >(undefined);
  const pollGeneration = useRef(0);
  const latest = useRef(options);
  latest.current = options;
  const [saved, setSaved] = useState<{
    scope: string;
    id?: string;
    value: SavedRun;
  }>();
  const [pollError, setPollError] = useState<{
    scope: string;
    id?: string;
    runId: string;
  }>();
  const savedRun =
    saved?.scope === options.scope && saved.id === options.id
      ? saved.value
      : undefined;
  const runId =
    savedRun?.taskId ??
    ([...options.messages].reverse().find((m) => m.data?.runId)?.data.runId as
      string | undefined);
  const active = savedRun?.state === "queued" || savedRun?.state === "running";
  const same = (scope: string, id?: string) =>
    latest.current.scope === scope && latest.current.id === id;
  const pollVersion = pollGeneration.current;
  useEffect(() => {
    // shell-effect: follows the chat's running agent run and, once it settles,
    // pulls the conversation into the transcript, fenced by chat generations.
    if (!runId || !options.id || !options.connected) return;
    const { scope, id, request } = options;
    const generation = pollVersion;
    const current = () =>
      !cancelled && generation === pollGeneration.current && same(scope, id);
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const poll = async () => {
      try {
        const value: SavedRun = await request(`/api/agent/runs/${runId}`);
        if (!current()) return;
        setPollError(undefined);
        if (value.state === "ready") {
          const conversation = await request(`/api/agent/conversations/${id}`);
          if (!current()) return;
          latest.current.setMessages(conversation.messages);
        }
        setSaved({ scope, id, value });
        if (value.state === "queued" || value.state === "running") {
          timer = setTimeout(poll, 1500);
        } else if (value.state !== "ready") {
          const conversation = await request(`/api/agent/conversations/${id}`);
          if (current()) latest.current.setMessages(conversation.messages);
        }
      } catch {
        if (current()) {
          setPollError({ scope, id, runId });
          timer = setTimeout(poll, 5000);
        }
      }
    };
    void poll();
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [
    options.scope,
    options.id,
    options.connected,
    options.request,
    runId,
    pollVersion,
    savedRun?.state === "queued",
  ]);
  const load = async (id: string) => {
    const o = latest.current;
    const scope = o.scope;
    const generation = ++pollGeneration.current;
    const value = await o.request(`/api/agent/conversations/${id}`);
    if (!same(scope, o.id) || generation !== pollGeneration.current) return;
    o.setId(value.conversationId);
    o.setMessages(value.messages);
    setSaved(value.run ? { scope, id, value: value.run } : undefined);
    o.onOpen();
  };
  const newChat = () => {
    const o = latest.current;
    pendingRequest.current = undefined;
    pollGeneration.current++;
    o.setId(undefined);
    o.setMessages([]);
    o.setDraft("");
    setSaved(undefined);
    o.onNew();
  };
  const send = async (context?: string) => {
    const o = latest.current;
    if (!o.draft.trim() || o.busy || active || !o.connected) return;
    const text = context ? `${context}\n\n${o.draft}` : o.draft;
    const scope = o.scope;
    const originalId = o.id;
    const fingerprint = JSON.stringify([
      scope,
      originalId,
      text,
      o.provider,
      o.model,
      o.workspaceContext,
    ]);
    if (pendingRequest.current?.fingerprint !== fingerprint)
      pendingRequest.current = { fingerprint, id: crypto.randomUUID() };
    const requestId = pendingRequest.current.id;
    o.setPendingText(text);
    o.setDraft("");
    await o.run(async () => {
      let accepted = false;
      try {
        const value = await o.request("/api/agent/chat", {
          message: text,
          conversationId: originalId,
          background: true,
          requestId,
          workspaceContext: o.workspaceContext,
          inference: { provider: o.provider, model: o.model || undefined },
        });
        accepted = true;
        if (!same(scope, originalId)) return;
        pendingRequest.current = undefined;
        pollGeneration.current++;
        o.setId(value.conversationId);
        o.setMessages(value.messages);
        setSaved({ scope, id: value.conversationId, value: value.run });
        await o.refresh();
      } catch (e) {
        if (!accepted && same(scope, originalId)) o.setDraft(text);
        throw e;
      } finally {
        if (latest.current.scope === scope) o.setPendingText("");
      }
    });
  };
  const decision = useMergeDecision();
  const [reviewed, setReviewed] = useState<{ task: string; merged: Met[] }>();
  const apply = async (message: Message) => {
    const o = latest.current,
      task = message.data.taskId ?? "";
    const result = await decision.run(
      (merge) =>
        o.request(`/api/agent/tasks/${task}/apply`, {
          approve: true,
          ...(merge ? { merge } : {}),
        }),
      reviewed?.task === task && decision.documents.length
        ? decision.chosen()
        : undefined,
    );
    setReviewed({ task, merged: result?.merged ?? [] });
    // Documents wait for the person's decision; nothing was saved.
    if (!result) return;
    if (!same(o.scope, o.id)) return;
    if (o.id) await load(o.id);
    if (!same(o.scope, o.id)) return;
    const generation = pollGeneration.current;
    const current = () =>
      same(o.scope, o.id) && generation === pollGeneration.current;
    await o.refresh();
    const notice: StudioNotice | undefined = result.applied
      ? { key: "approvedAction" }
      : result.queued
        ? { key: "acceptedWork" }
        : undefined;
    return current() ? { notice, current } : undefined;
  };
  const controlRun = async (action: RunAction) => {
    const o = latest.current;
    if (!savedRun) return;
    const value = await o.request(
      `/api/agent/runs/${savedRun.taskId}/${action}`,
      { revision: savedRun.revision, approve: true },
    );
    if (same(o.scope, o.id)) {
      pollGeneration.current++;
      setSaved({ scope: o.scope, id: o.id, value });
    }
  };
  /** Approves the development work a saved verdict proposes; the same run then builds it. A need that was approved before shows how far it is. */
  const developNeed = async (taskId: string, environment?: string) => {
    const o = latest.current;
    const current: SavedRun =
      savedRun?.taskId === taskId
        ? savedRun
        : await o.request(`/api/agent/runs/${taskId}`);
    // An earlier need of this conversation may be under way or built already: show that instead of asking again.
    if (current.development) {
      if (same(o.scope, o.id))
        setSaved({ scope: o.scope, id: o.id, value: current });
      return;
    }
    const queued = await o.request(`/api/agent/runs/${taskId}/develop`, {
      revision: current.revision,
      approve: true,
      environment,
    });
    if (same(o.scope, o.id)) {
      pollGeneration.current++;
      setSaved({ scope: o.scope, id: o.id, value: { ...current, ...queued } });
    }
  };
  /** Takes the released result of a run back and reads how the run stands afterwards. */
  const takeBack = async (taskId: string): Promise<TakenBack> => {
    const o = latest.current;
    const taken: TakenBack = await o.request(
      "/api/intelligence/autonomy.revert",
      { approve: true, taskId },
      "POST",
    );
    const value: SavedRun = await o.request(`/api/agent/runs/${taskId}`);
    if (same(o.scope, o.id)) setSaved({ scope: o.scope, id: o.id, value });
    return taken;
  };
  const progressUnavailable =
    pollError?.scope === options.scope &&
    pollError.id === options.id &&
    pollError.runId === runId;
  return {
    load,
    newChat,
    send,
    savedRun,
    controlRun,
    developNeed,
    takeBack,
    apply,
    /** What the merge of one proposal asks or decided. */
    mergeOf: (task?: string) =>
      task && reviewed?.task === task
        ? { decision, merged: reviewed.merged }
        : undefined,
    active,
    progressUnavailable,
  };
}
