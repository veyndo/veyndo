/** Card-present payment at the register: pick a paired reader, present the sale on it or cancel, and pair a new reader with its code. */
import { Notice } from "../../../../../frontend/src/kit/ui";
import { useEffect, useState } from "react";
import { usePosText } from "./pos-i18n";
import type { useRegister } from "./useRegister";

type Reader = { id: string; label: string; status: string };

export default function RegisterTerminal({
  register: r,
  canPair,
}: {
  register: ReturnType<typeof useRegister>;
  canPair: boolean;
}) {
  const t = usePosText();
  const [readers, setReaders] = useState<Reader[]>();
  const [reader, setReader] = useState("");
  const [code, setCode] = useState("");
  const [label, setLabel] = useState("");
  const [waiting, setWaiting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    r.readers(true)
      .then((list) => {
        if (!current) return;
        setReaders(list);
        setReader(
          (v) =>
            v ||
            list.find((x) => x.status === "online")?.id ||
            list[0]?.id ||
            "",
        );
      })
      .catch(() => current && setReaders([]));
    return () => {
      current = false;
    };
    // The reader list is read once per sale.
  }, []);
  const act = (task: () => Promise<unknown>) => {
    setBusy(true);
    setError("");
    void task()
      .catch((e: Error) => setError(e.message))
      .finally(() => setBusy(false));
  };
  if (!readers) return null;
  return (
    <section className="pos-terminal" aria-label={t("terminalTitle")}>
      <h3>{t("terminalTitle")}</h3>
      {error && <Notice tone="danger">{error}</Notice>}
      {readers.length > 0 && (
        <>
          <label>
            {t("terminalReader")}
            <select value={reader} onChange={(e) => setReader(e.target.value)}>
              {readers.map((x) => (
                <option key={x.id} value={x.id}>
                  {x.status === "online"
                    ? x.label
                    : `${x.label} · ${t("terminalOffline")}`}
                </option>
              ))}
            </select>
          </label>
          {waiting && <p role="status">{t("terminalWaiting")}</p>}
          <div className="pos-terminal-actions">
            <button
              className="pos-pay"
              disabled={busy || !reader}
              onClick={() =>
                act(async () => {
                  await r.terminal("terminal_collect", reader);
                  setWaiting(true);
                })
              }
            >
              {t("terminalCollect")}
            </button>
            {waiting && (
              <button
                disabled={busy}
                onClick={() =>
                  act(async () => {
                    await r.terminal("terminal_cancel", reader);
                    setWaiting(false);
                  })
                }
              >
                {t("terminalCancel")}
              </button>
            )}
          </div>
        </>
      )}
      {canPair && (
        <form
          className="pos-terminal-pair"
          onSubmit={(e) => {
            e.preventDefault();
            act(async () => {
              await r.pairReader(code, label);
              setCode("");
              setLabel("");
              setReaders(await r.readers());
            });
          }}
        >
          <label>
            {t("terminalCode")}
            <input
              value={code}
              onChange={(e) => setCode(e.target.value)}
              required
              maxLength={64}
            />
          </label>
          <label>
            {t("terminalLabel")}
            <input
              value={label}
              onChange={(e) => setLabel(e.target.value)}
              required
              maxLength={100}
            />
          </label>
          <button type="submit" disabled={busy}>
            {t("terminalPair")}
          </button>
        </form>
      )}
    </section>
  );
}
