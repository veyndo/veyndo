/** Runs the test situations of the current draft on the server; results count only for the draft they were made from. */
import { useEffect, useRef, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { Manifest } from "../../../../../frontend/src/shared/apps/native/types";
import { compile } from "./app-model";
import type { ExampleReport } from "./app-examples";
/** Members whose compiler message its author needs word for word. */
const sources = ["/commerceHooks/source", "/configuration/wasmSource"];
/** A price rule is named by its place in the list. */
const rule = /^\/priceRules\/\d+\/source$/;
const none = { stamp: "", message: "", source: "" };
export function useExampleRun(manifest: Manifest, request?: RequestFn) {
  const [done, setDone] = useState<{ stamp: string; report: ExampleReport }>(),
    [busy, setBusy] = useState(false),
    [failure, setFailure] = useState(none);
  const turn = useRef(0);
  const stamp = JSON.stringify(compile(manifest));
  useEffect(() => {
    setDone(undefined);
    setFailure(none);
    setBusy(false);
    return () => {
      turn.current++;
    };
  }, [request]);
  const run = async () => {
    if (!request) return;
    const mine = ++turn.current;
    setBusy(true);
    setFailure(none);
    try {
      const report: ExampleReport = await request("/api/developer/examples", {
        manifest: JSON.parse(stamp),
      });
      if (mine === turn.current) setDone({ stamp, report });
    } catch (e) {
      if (mine === turn.current) {
        setDone(undefined);
        const { message, pointer, diagnostic } = e as Error & {
          pointer?: string;
          diagnostic?: string;
        };
        const source =
          !!pointer && (sources.includes(pointer) || rule.test(pointer));
        setFailure({
          stamp,
          message,
          source: source ? (diagnostic ?? "") : "",
        });
      }
    } finally {
      if (mine === turn.current) setBusy(false);
    }
  };
  return {
    run,
    busy,
    report: done?.stamp === stamp ? done.report : undefined,
    outdated: !!done && done.stamp !== stamp,
    error: failure.stamp === stamp ? failure : undefined,
  };
}
