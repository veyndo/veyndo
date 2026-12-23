/** The owner moves the shop to another installation: freeze and pack, hand the archive over, exchange the two codes, or take it back; after an arrival the steps that connect what stayed behind. */
import { useState, type FormEvent } from "react";
import {
  Badge,
  Button,
  Card,
  Dialog,
  Field,
  Notice,
  Spinner,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import {
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMoveText } from "../../../../../frontend/src/shared/i18n/move-i18n";
import type { Moves, ShopMove, Step } from "./move-types";

const PATH = "/api/shop-moves";
/** States in which the server goes on by itself, so the screen asks again. */
const RUNNING = ["freezing", "packing", "confirmed", "deleting"];
const UNDER_WAY = ["freezing", "packing", "ready"];

type Act = (work: () => Promise<unknown>) => Promise<boolean>;

function Start({
  busy,
  onStart,
}: {
  busy: boolean;
  onStart: (v: object) => Promise<boolean>;
}) {
  const { m } = useMoveText();
  const [targetKey, setTargetKey] = useState(""),
    [retentionDays, setRetentionDays] = useState("30"),
    [code, setCode] = useState(""),
    [asking, setAsking] = useState(false);
  const go = async () => {
    setAsking(false);
    const started = await onStart({
      targetKey: targetKey.trim(),
      retentionDays: Number(retentionDays),
      code: code.trim(),
    });
    setCode("");
    if (started) setTargetKey("");
  };
  return (
    <Stack
      as="form"
      gap="4"
      onSubmit={(e: FormEvent) => {
        e.preventDefault();
        setAsking(true);
      }}
    >
      <Field label={m("targetKey")} hint={m("targetKeyHint")} required>
        <TextInput
          required
          autoComplete="off"
          spellCheck={false}
          value={targetKey}
          onChange={(e) => setTargetKey(e.target.value)}
        />
      </Field>
      <Field label={m("retention")} required>
        <TextInput
          required
          type="number"
          min={1}
          max={365}
          value={retentionDays}
          onChange={(e) => setRetentionDays(e.target.value)}
        />
      </Field>
      <Field label={m("code")} hint={m("codeHint")} required>
        <TextInput
          required
          autoComplete="one-time-code"
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
      </Field>
      <Button type="submit" tone="primary" busy={busy}>
        {m("start")}
      </Button>
      {asking && (
        <Dialog
          title={m("startQuestion")}
          onClose={() => setAsking(false)}
          footer={
            <>
              <Button tone="ghost" onClick={() => setAsking(false)}>
                {m("notNow")}
              </Button>
              <Button tone="danger" onClick={() => void go()}>
                {m("start")}
              </Button>
            </>
          }
        >
          <p>{m("startConsequence")}</p>
        </Dialog>
      )}
    </Stack>
  );
}

function Archive({
  move,
  onDownload,
}: {
  move: ShopMove;
  onDownload: () => void;
}) {
  const { m, sectionOf } = useMoveText(),
    { number } = useLocale();
  return (
    <>
      <Stack as="dl">
        <div>
          <dt>{m("fingerprint")}</dt>
          <dd>
            <code>{move.digest}</code>
            <p>
              <small>{m("fingerprintHint")}</small>
            </p>
          </dd>
        </div>
        {Object.entries(move.owed ?? {}).map(([section, count]) => (
          <div key={section}>
            <dt>{sectionOf(section)}</dt>
            <dd>{number(count)}</dd>
          </div>
        ))}
      </Stack>
      <Button onClick={onDownload}>{m("download")}</Button>
    </>
  );
}

function HandOver({
  busy,
  onConfirm,
}: {
  busy: boolean;
  onConfirm: (code: string) => void;
}) {
  const { m } = useMoveText();
  const [code, setCode] = useState("");
  return (
    <Stack
      as="form"
      gap="4"
      onSubmit={(e: FormEvent) => {
        e.preventDefault();
        onConfirm(code.trim());
      }}
    >
      <Field label={m("arrivalCode")} hint={m("arrivalCodeHint")} required>
        <TextInput
          required
          autoComplete="off"
          spellCheck={false}
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
      </Field>
      <Notice tone="warning">{m("handOverConsequence")}</Notice>
      <Button type="submit" tone="danger" busy={busy}>
        {m("handOver")}
      </Button>
    </Stack>
  );
}

function Outcome({ move }: { move: ShopMove }) {
  const { m } = useMoveText(),
    { date, number } = useLocale();
  const tables = Object.values(move.deletion?.tables ?? {});
  return (
    <>
      {move.openingCode && (
        <Stack as="dl">
          <div>
            <dt>{m("openingCode")}</dt>
            <dd>
              <code>{move.openingCode}</code>
              <p>
                <small>{m("openingCodeHint")}</small>
              </p>
            </dd>
          </div>
        </Stack>
      )}
      {move.deletedAt ? (
        <Notice tone="positive">
          {m("deletion", {
            date: date(move.deletedAt),
            rows: number(tables.reduce((sum, rows) => sum + rows, 0)),
            tables: number(tables.length),
          })}
        </Notice>
      ) : (
        move.deleteAfter && (
          <Notice>{m("copyUntil", { date: date(move.deleteAfter) })}</Notice>
        )
      )}
      {move.error && (
        <Notice tone="danger">
          {m("reason")}: <span lang="en">{move.error}</span>
        </Notice>
      )}
    </>
  );
}

function Steps({
  steps,
  pages,
  busy,
  onPages,
}: {
  steps: Step[];
  pages: boolean;
  busy: boolean;
  onPages?: () => void;
}) {
  const { m, kindOf } = useMoveText();
  return (
    <Card title={m("stayed")} level={2}>
      <p>{m("stayedHint")}</p>
      <Stack as="ul">
        {steps.map((step) => (
          <Stack
            as="li"
            direction="row"
            align="center"
            wrap
            key={`${step.kind} ${step.ref}`}
          >
            <strong>{step.label}</strong>
            <small>{kindOf(step.kind)}</small>
            {step.done === null ? (
              <small>{m("ifNeeded")}</small>
            ) : (
              <Badge tone={step.done ? "positive" : "warning"}>
                {m(step.done ? "connected" : "missing")}
              </Badge>
            )}
          </Stack>
        ))}
      </Stack>
      {pages && onPages && (
        <Button busy={busy} onClick={onPages}>
          {m("buildPages")}
        </Button>
      )}
    </Card>
  );
}

export default function MoveSettings({
  request,
  onDownload,
}: {
  request: RequestFn;
  /** Loads a file with the credentials of this session. */
  onDownload: (path: string) => Promise<void>;
}) {
  const { m, stateOf } = useMoveText();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [built, setBuilt] = useState<number>();
  const [running, setRunning] = useState(false);
  const list = useRead<Moves>(request, PATH, {
    refetchMs: running ? 3000 : undefined,
  });
  const setRead = useSetRead(request);
  const move = list.data?.moves[0];
  const waits = !!move && RUNNING.includes(move.state) && !move.openingCode;
  if (waits !== running) setRunning(waits);
  const act: Act = async (work) => {
    setBusy(true);
    setError("");
    try {
      await work();
      setRead(PATH, await request(PATH));
      return true;
    } catch (e) {
      setError((e as Error).message);
      return false;
    } finally {
      setBusy(false);
    }
  };
  if (!list.data)
    return list.error ? (
      <Notice tone="danger">{(list.error as Error).message}</Notice>
    ) : (
      <Spinner label={m("title")} />
    );
  const { owner, status, arrival } = list.data;
  const under = move && UNDER_WAY.includes(move.state);
  const on = <Step extends "archive" | "cancel" | "confirm">(step: Step) =>
    `${PATH}/${move?.id ?? ""}/${step}` as const;
  return (
    <Stack gap="5" style={{ overflowWrap: "anywhere" }}>
      <h2>{m("title")}</h2>
      <p>{m("intro")}</p>
      {error && <Notice tone="danger">{error}</Notice>}
      {!owner && <Notice>{m("ownerOnly")}</Notice>}
      {move && (
        <Card
          level={2}
          title={stateOf(move.state)}
          actions={waits ? <Spinner label={stateOf(move.state)} /> : undefined}
        >
          {move.state === "ready" && (
            <Archive
              move={move}
              onDownload={() => void act(() => onDownload(on("archive")))}
            />
          )}
          <Outcome move={move} />
          {owner && move.state === "ready" && (
            <HandOver
              busy={busy}
              onConfirm={(arrivalCode) =>
                void act(() => request(on("confirm"), { arrivalCode }))
              }
            />
          )}
          {owner && under && (
            <Stack direction="row" align="center" wrap>
              <Button
                busy={busy}
                onClick={() => void act(() => request(on("cancel"), {}))}
              >
                {m("takeBack")}
              </Button>
              <small>{m("takeBackHint")}</small>
            </Stack>
          )}
        </Card>
      )}
      {owner && !under && status !== "moved" && (
        <Start busy={busy} onStart={(body) => act(() => request(PATH, body))} />
      )}
      {built !== undefined && (
        <Notice tone="positive">{m("pagesBuilt", { count: built })}</Notice>
      )}
      {arrival && (
        <Steps
          steps={arrival.steps}
          pages={arrival.pages}
          busy={busy}
          onPages={
            owner
              ? () =>
                  void act(async () => {
                    const made = await request(`${PATH}/pages`, {});
                    setBuilt(Object.keys(made.pages ?? {}).length);
                  })
              : undefined
          }
        />
      )}
    </Stack>
  );
}
