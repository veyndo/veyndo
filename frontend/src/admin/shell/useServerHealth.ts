/** Public server health is independent of the personal Studio session: whether the server answers and which version it runs. */
import { useEffect, useState } from "react";

/** The version of a health answer; an answer without a readable one states none. */
async function versionOf(answer: Response) {
  try {
    const health = (await answer.json()) as { version?: unknown } | null;
    return typeof health?.version === "string" ? health.version : "";
  } catch {
    return "";
  }
}

export function useServerHealth() {
  const [serverReady, setServerReady] = useState(false);
  const [serverVersion, setServerVersion] = useState("");
  useEffect(() => {
    let active = true;
    const check = async () => {
      const answer = await fetch("/health").catch(() => undefined);
      if (active) setServerReady(!!answer?.ok);
      if (!answer?.ok) return;
      const version = await versionOf(answer);
      if (active && version) setServerVersion(version);
    };
    void check();
    const timer = setInterval(() => void check(), 30000);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, []);

  return { serverReady, serverVersion };
}
