/** A single opaque-origin application and private MessagePort per pinned deployment. */
import { useLayoutEffect, useRef, useState } from "react";
import {
  type OfferSelection,
  isBuyerTask,
  rejected,
  type Outcome,
  type Surface,
} from "@veyndo/ui-headless";
import { TaskPanel, Result } from "@veyndo/ui-patterns";
import { taskDispatch } from "./task-dispatch";

interface Props {
  surface: Surface;
  url: string;
  selection?: OfferSelection;
  locale: string;
  send: (body: unknown) => Promise<unknown>;
}
export function ExperienceFrame({
  surface,
  url,
  locale,
  send,
  selection,
}: Props) {
  const [selected, select] = useState<string>();
  const [result, setResult] = useState<Outcome>();
  const frame = useRef<HTMLIFrameElement>(null);
  const picker = useRef(selection);
  picker.current = selection;
  const port = useRef<MessagePort | null>(null);
  useLayoutEffect(() => {
    port.current?.postMessage({ locale, offers: selection?.offers ?? [] });
  }, [locale, selection?.offers]);
  const transport = useRef(send);
  transport.current = send;
  const [dispatch] = useState(() =>
    taskDispatch(
      selection
        ? { ...surface, tasks: surface.tasks.filter((t) => !isBuyerTask(t)) }
        : surface,
      (body) => transport.current(body),
      true,
    ),
  );
  useLayoutEffect(() => {
    const target = frame.current!;
    const channel = new MessageChannel();
    let active = true;
    let lastId = 0;
    function revoke() {
      active = false;
      port.current = null;
      channel.port1.close();
    }
    function attach() {
      target.removeEventListener("load", attach);
      target.addEventListener("load", revoke);
      target.contentWindow?.postMessage("veyndo.tasks.v1", "*", [
        channel.port2,
      ]);
      port.current = channel.port1;
      channel.port1.postMessage({
        locale,
        offers: picker.current?.offers ?? [],
      });
    }
    channel.port1.onmessage = async ({ data }) => {
      if (!active || !data) return;
      if (data.offer) {
        const offer = picker.current?.offers.find(
          (x) =>
            x.offerId === data.offer.offerId &&
            x.offerVersion === data.offer.offerVersion,
        );
        if (offer) picker.current?.choose(offer);
        return;
      }
      if (typeof data.select === "string") {
        select(data.select);
        return;
      }
      const { id, command } = data;
      if (!Number.isSafeInteger(id) || id <= lastId || !command) return;
      lastId = id;
      let answer: Outcome = rejected;
      try {
        answer = await dispatch(command);
      } catch {
        /* A malformed or cyclic payload gets no authority. */
      }
      if (!active) return;
      setResult(answer);
      // Native results and identifiers stay in trusted UI, even for an approved call.
      channel.port1.postMessage({
        id,
        result:
          answer.status === "ok"
            ? { status: "ok", nextState: answer.nextState, data: null }
            : { status: answer.status, code: "unavailable" },
      });
    };
    target.addEventListener("load", attach);
    target.src = url;
    return () => {
      target.removeEventListener("load", attach);
      target.removeEventListener("load", revoke);
      revoke();
    };
  }, [url, locale, dispatch]);
  const task = surface.tasks.find(
    (item) => item.id === selected && (!selection || !isBuyerTask(item)),
  );
  return (
    <>
      <iframe
        ref={frame}
        title={surface.profileId}
        sandbox="allow-scripts"
        referrerPolicy="no-referrer"
        style={{ width: "100%", height: "68vh", border: 0 }}
      />
      {task && <TaskPanel key={task.id} {...{ task, dispatch, locale }} />}
      {result?.status === "ok" && (
        <section aria-live="polite">
          {result.receiptId && <output>{result.receiptId}</output>}
          <Result data={result.data} locale={locale} />
        </section>
      )}
    </>
  );
}
