/** Bridge between an isolated Glass experience and the trusted shop page that hosts it: actions go out, receipts and host state come in. */
import type { ActionSpaceEntry, OperationReceipt } from "./index.ts";

export type FrameAction = Pick<ActionSpaceEntry, "actionId" | "verb" | "title"> &
  Partial<Pick<ActionSpaceEntry, "executable" | "defaults">>;

/** State the host restores after a reload, read back from the server. */
export interface FrameHostState {
  actions?: FrameAction[];
  lastQuoteId?: string | null;
  lastOperation?: string | null;
  lastIdempotencyKey?: string | null;
  reloadedFromServer?: boolean;
  persistedAgreementId?: string | null;
  persistedLedger?: unknown;
}

export interface FrameHostHandlers {
  onState?(state: FrameHostState): void;
  /** The host is the merchant preview and accepts design proposals. */
  onMerchantPreview?(): void;
}

export interface FrameBridge {
  execute(action: FrameAction, args: Record<string, unknown>): Promise<OperationReceipt>;
  propose(region: string, instruction: string): void;
}

/** Reads a JSON block the build placed into the document. */
export function readFrameData<T>(id: string, fallback: T): T {
  try {
    return JSON.parse(document.getElementById(id)?.textContent || "null") ?? fallback;
  } catch {
    return fallback;
  }
}

/** Connects this frame to its parent. Messages from any other window are ignored. */
export function createFrameBridge(handlers: FrameHostHandlers = {}): FrameBridge {
  const pending = new Map<string, { resolve(r: OperationReceipt): void; reject(e: Error): void }>();
  const post = (message: Record<string, unknown>) => window.parent.postMessage(message, "*");

  window.addEventListener("message", (event) => {
    if (event.source !== window.parent) return;
    const message = (event.data ?? {}) as Record<string, unknown>;
    if (message.type === "veyndo.headless.result") {
      const call = pending.get(String(message.requestId));
      if (!call) return;
      pending.delete(String(message.requestId));
      if (message.error) call.reject(new Error(String(message.error)));
      else call.resolve(message.receipt as OperationReceipt);
    } else if (message.type === "veyndo.headless.actionSpace") {
      handlers.onState?.(message as FrameHostState);
    } else if (message.type === "veyndo.studio.host" && message.mode === "merchant") {
      handlers.onMerchantPreview?.();
    }
  });

  return {
    execute(action, args) {
      const requestId = `req-${Math.random().toString(36).slice(2)}`;
      return new Promise((resolve, reject) => {
        pending.set(requestId, { resolve, reject });
        post({ type: "veyndo.headless.exec", requestId, verb: action.verb, actionId: action.actionId, args });
      });
    },
    propose(region, instruction) {
      post({ type: "veyndo.studio.propose", region, instruction });
    },
  };
}
