/** Opens the assistant of App Studio for one draft, with a request to start from when another place of the Studio hands one over. */
import { useMemo, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import type { AppStudio } from "./useAppStudio";
import type { AppAgentRequest } from "./AppAgentPanel";
import type { Mode } from "./useAppProposal";

export function useAppAgentEntry(
  studio: AppStudio,
  request: RequestFn,
  sandboxRequest?: (environment: string) => RequestFn,
) {
  const requestScope = useMemo(() => crypto.randomUUID(), [request]);
  const scope = `${requestScope}:${studio.env}`;
  const [openScope, setOpenScope] = useState<string>(),
    [requestSeed, setSeed] = useState<AppAgentRequest>();
  return {
    show: (
      prompt?: string,
      target?: { app: string; mode: Mode; environment?: string },
    ) => {
      if (prompt)
        setSeed({
          app: target?.app ?? studio.manifest.id,
          environment: target?.environment ?? studio.env,
          prompt,
          mode: target?.mode,
        });
      setOpenScope(`${requestScope}:${target?.environment ?? studio.env}`);
    },
    /** Where the assistant stands: which draft it belongs to, whether it is open and the request it starts with. */
    dock: {
      key: scope,
      studio,
      request,
      sandboxRequest,
      open: openScope === scope,
      onClose: () => setOpenScope(undefined),
      requestSeed: openScope === scope ? requestSeed : undefined,
      onRequestConsumed: () => setSeed(undefined),
    },
  };
}
