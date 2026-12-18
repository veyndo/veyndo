/** Semantic TaskSpec bindings and React state. Only the trusted host talks to commerce. */
import { useRef, useState } from "react";

export interface Schema {
  type?: string;
  required?: string[];
  properties?: Record<string, Schema>;
  minimum?: number;
  maximum?: number;
  enum?: (string | number)[];
}
export interface Action {
  id: string;
  labelKey: string;
  operation: string;
  fromStates: string[];
  toState: string;
  requiresApproval: boolean;
  contract: { name: string; inputSchema: Schema };
}
export interface Task {
  id: string;
  instanceId: string;
  goalKey: string;
  pattern: string;
  initialState: string;
  locales: Record<string, Record<string, string>>;
  actions: Action[];
}
export interface Surface {
  profileId: string;
  profileVersion: string;
  channel: "storefront" | "admin" | "embed" | "agent";
  tasks: Task[];
  missingBindings: string[];
}
export type Outcome =
  | { status: "ok"; nextState: string; data: unknown; receiptId?: string }
  | {
      status:
        | "needsInput"
        | "requiresApproval"
        | "awaitingExternal"
        | "conflict"
        | "rejected";
      code: string;
    };
export interface Command {
  taskId: string;
  instanceId: string;
  actionId: string;
  state: string;
  arguments: Record<string, unknown>;
}
export type Dispatch = (command: Command) => Promise<Outcome>;
export type OfferRef = { offerId: string; offerVersion: number };
export interface OfferSelection {
  offers: OfferRef[];
  choose: (offer: OfferRef) => void;
}
export function isBuyerTask(task: Task) {
  return (
    task.actions.length > 0 &&
    task.actions.every((a) =>
      [
        "commerce.offers.list",
        "commerce.offers.request",
        "commerce.quotes.confirm",
        "commerce.quotes.receipt",
      ].includes(a.operation),
    )
  );
}
export interface View {
  surface: Surface;
  locale: string;
  dispatch: Dispatch;
}

export function text(task: Task, locale: string, key: string) {
  return (
    task.locales[locale]?.[key] ??
    task.locales[locale.split("-")[0]]?.[key] ??
    task.locales.en?.[key] ??
    key
  );
}

export const rejected: Outcome = { status: "rejected", code: "unavailable" };

export function useTask(task: Task, dispatch: Dispatch) {
  const [state, setState] = useState(task.initialState);
  const [result, setResult] = useState<Outcome>();
  const [pending, setPending] = useState(false);
  const busy = useRef(false);
  const actions = task.actions.filter((a) => a.fromStates.includes(state));
  async function submit(action: Action, args: Record<string, unknown>) {
    if (busy.current || !actions.includes(action)) return;
    busy.current = true;
    setPending(true);
    try {
      const answer = await dispatch({
        taskId: task.id,
        instanceId: task.instanceId,
        actionId: action.id,
        state,
        arguments: args,
      });
      setResult(answer);
      if (answer.status === "ok") setState(answer.nextState);
    } catch {
      setResult(rejected);
    } finally {
      busy.current = false;
      setPending(false);
    }
  }
  return { state, actions, pending, result, submit };
}

/** Receive a one-use capability channel from the embedding parent, never credentials. */
export function frameDispatch(
  context?: (locale: string, selection: OfferSelection) => void,
): Dispatch {
  let seq = 0;
  const channel = new Promise<MessagePort>((resolve) => {
    function receive(event: MessageEvent) {
      if (
        event.source !== window.parent ||
        event.data !== "veyndo.tasks.v1" ||
        event.ports.length !== 1
      )
        return;
      window.removeEventListener("message", receive);
      const port = event.ports[0];
      port.onmessage = ({ data }) => {
        if (typeof data?.locale === "string" && Array.isArray(data?.offers)) {
          context?.(data.locale, {
            offers: data.offers,
            choose: (offer) => port.postMessage({ offer }),
          });
        }
      };
      resolve(port);
    }
    window.addEventListener("message", receive);
  });
  return (command) =>
    new Promise<Outcome>((resolve) => {
      const id = ++seq;
      let done = false;
      let connection: MessagePort | undefined;
      const timeout = setTimeout(() => finish(rejected), 30000);
      function finish(answer: Outcome) {
        done = true;
        connection?.removeEventListener("message", onMessage);
        clearTimeout(timeout);
        resolve(answer);
      }
      function onMessage(event: MessageEvent) {
        if (event.data?.id === id) finish(event.data.result);
      }
      void channel
        .then((port) => {
          if (done) return;
          connection = port;
          port.addEventListener("message", onMessage);
          port.start();
          port.postMessage({ id, command });
        })
        .catch(() => finish(rejected));
    });
}
