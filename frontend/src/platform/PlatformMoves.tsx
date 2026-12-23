/** Operator view of moving shops: the key of this installation, taking an archive in, opening an arrived shop with the code of its source, and the shops that leave. */
import { useEffect, useRef, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Dialog,
  EmptyState,
  Field,
  Notice,
  TextInput,
  type Tone,
} from "../kit/ui";
import { useLocale } from "../shared/i18n/i18n";
import { useMoveText } from "../shared/i18n/move-i18n";
import { usePlatformOperationsText } from "../shared/i18n/platform-operations-i18n";
import {
  firstLine,
  sendArchive,
  type PlatformMove,
  type PlatformMoves as Moves,
} from "./move-api";
import { usePlatformResource } from "./operations-api";
import { PlatformError, platformRequest } from "./platform-api";
import { ResourceState } from "./PlatformOperations";

const PATH = "/api/platform/shop-moves";
/** States in which the server goes on by itself, so the view asks again. */
const RUNNING = ["checking", "freezing", "packing", "deleting"];
const TONES: Record<string, Tone> = {
  open: "positive",
  deleted: "positive",
  arrived: "positive",
  refused: "danger",
  failed: "danger",
  checking: "warning",
  receiving: "warning",
  freezing: "warning",
  packing: "warning",
};

function TakeIn({ token, onSent }: { token: string; onSent: () => void }) {
  const { m } = useMoveText();
  const o = usePlatformOperationsText();
  const [digest, setDigest] = useState(""),
    [ownerEmail, setOwnerEmail] = useState(""),
    [progress, setProgress] = useState<[number, number]>(),
    [error, setError] = useState("");
  const [chosen, setChosen] = useState<File>();
  const file = useRef<HTMLInputElement>(null);
  const send = async () => {
    if (!chosen) return;
    setError("");
    const header = await firstLine(chosen);
    if (!header) {
      setError(m("notAnArchive"));
      return;
    }
    setProgress([0, 1]);
    try {
      await sendArchive(
        token,
        {
          file: chosen,
          header,
          digest: digest.trim(),
          ownerEmail: ownerEmail.trim(),
        },
        (done, all) => setProgress([done, all]),
      );
      setDigest("");
      setChosen(undefined);
      if (file.current) file.current.value = "";
      onSent();
    } catch (e) {
      setError(
        e instanceof PlatformError && e.detail ? e.detail : o("loadFailed"),
      );
    } finally {
      setProgress(undefined);
    }
  };
  return (
    <Card title={m("takeIn")} level={2}>
      {error && <Notice tone="danger">{error}</Notice>}
      <form
        className="platform-form-grid"
        onSubmit={(e) => {
          e.preventDefault();
          void send();
        }}
      >
        <Field label={m("archive")} required>
          <TextInput
            ref={file}
            type="file"
            onChange={(e) => setChosen(e.target.files?.[0])}
          />
        </Field>
        <Field
          label={m("fingerprint")}
          hint={m("fingerprintFromSource")}
          required
        >
          <TextInput
            required
            autoComplete="off"
            spellCheck={false}
            value={digest}
            onChange={(e) => setDigest(e.target.value)}
          />
        </Field>
        <Field label={m("ownerEmail")} hint={m("ownerEmailHint")} required>
          <TextInput
            required
            type="email"
            autoComplete="off"
            value={ownerEmail}
            onChange={(e) => setOwnerEmail(e.target.value)}
          />
        </Field>
        <div className="platform-form-actions platform-start">
          <Button
            type="submit"
            tone="primary"
            busy={!!progress}
            disabled={!chosen}
          >
            {m("send")}
          </Button>
          {progress && (
            <span role="status">
              {m("progress", { done: progress[0], all: progress[1] })}
            </span>
          )}
        </div>
      </form>
    </Card>
  );
}

function Discard({
  shop,
  onDiscard,
  onClose,
}: {
  shop: string;
  onDiscard: () => void;
  onClose: () => void;
}) {
  const { m } = useMoveText(),
    o = usePlatformOperationsText();
  const [typed, setTyped] = useState("");
  return (
    <Dialog
      title={m("discard")}
      onClose={onClose}
      footer={
        <>
          <Button tone="ghost" onClick={onClose}>
            {o("cancel")}
          </Button>
          <Button
            tone="danger"
            disabled={typed.trim() !== shop}
            onClick={onDiscard}
          >
            {m("discard")}
          </Button>
        </>
      }
    >
      <Field label={o("confirmShop", { id: shop })} required>
        <TextInput
          value={typed}
          autoComplete="off"
          spellCheck={false}
          onChange={(e) => setTyped(e.target.value)}
        />
      </Field>
    </Dialog>
  );
}

function Arrived({
  move,
  busy,
  onOpen,
}: {
  move: PlatformMove;
  busy: boolean;
  onOpen: (code: string) => void;
}) {
  const { m, sectionOf } = useMoveText(),
    { number } = useLocale();
  const [code, setCode] = useState("");
  return (
    <>
      <Field label={m("showArrivalCode")} hint={m("showArrivalCodeHint")}>
        <TextInput
          readOnly
          spellCheck={false}
          value={move.arrivalCode ?? ""}
          onFocus={(e) => e.target.select()}
        />
      </Field>
      <dl className="platform-facts">
        {Object.entries(move.owed ?? {}).map(([section, count]) => (
          <div key={section}>
            <dt>{sectionOf(section)}</dt>
            <dd>{number(count)}</dd>
          </div>
        ))}
      </dl>
      <form
        className="platform-form-grid"
        onSubmit={(e) => {
          e.preventDefault();
          onOpen(code.trim());
        }}
      >
        <Field label={m("sourceCode")} hint={m("sourceCodeHint")} required>
          <TextInput
            required
            autoComplete="off"
            spellCheck={false}
            value={code}
            onChange={(e) => setCode(e.target.value)}
          />
        </Field>
        <div className="platform-form-actions platform-start">
          <Button type="submit" tone="primary" busy={busy}>
            {m("openShop")}
          </Button>
        </div>
      </form>
    </>
  );
}

function One({
  move,
  token,
  onChanged,
}: {
  move: PlatformMove;
  token: string;
  onChanged: () => void;
}) {
  const { m, stateOf, copyOf } = useMoveText(),
    o = usePlatformOperationsText(),
    { date } = useLocale();
  const [busy, setBusy] = useState(false),
    [discarding, setDiscarding] = useState(false),
    [error, setError] = useState("");
  const decide = async (step: "open" | "discard", body: object) => {
    setBusy(true);
    setError("");
    try {
      await platformRequest(
        token,
        `/api/platform/shop-moves/${encodeURIComponent(move.shop)}/${encodeURIComponent(move.id)}/${step}`,
        body,
      );
      onChanged();
    } catch (e) {
      setError(
        e instanceof PlatformError && e.detail ? e.detail : o("loadFailed"),
      );
    } finally {
      setBusy(false);
      setDiscarding(false);
    }
  };
  const copy = move.direction === "out" ? copyOf(move) : undefined;
  const removable =
    move.direction === "in" &&
    ["receiving", "refused", "arrived"].includes(move.state);
  return (
    <Card
      level={3}
      title={move.name ? `${move.name} (${move.shop})` : move.shop}
      actions={
        <Badge tone={TONES[move.state] ?? "neutral"}>
          {stateOf(move.state)}
        </Badge>
      }
    >
      <p className="platform-muted">
        {m(move.direction === "in" ? "arrives" : "leaves", {
          date: date(move.createdAt),
        })}
      </p>
      {copy && (
        <Notice tone={move.deletedAt ? "positive" : "neutral"}>{copy}</Notice>
      )}
      {move.error && (
        <Notice tone="danger">
          {m("reason")}: <span lang="en">{move.error}</span>
        </Notice>
      )}
      {error && (
        <Notice tone="danger">
          <span lang="en">{error}</span>
        </Notice>
      )}
      {move.direction === "in" && move.state === "arrived" && (
        <Arrived
          move={move}
          busy={busy}
          onOpen={(openingCode) => void decide("open", { openingCode })}
        />
      )}
      {removable && (
        <div className="platform-form-actions platform-start">
          <Button tone="danger" onClick={() => setDiscarding(true)}>
            {m("discard")}
          </Button>
        </div>
      )}
      {discarding && (
        <Discard
          shop={move.shop}
          onClose={() => setDiscarding(false)}
          onDiscard={() => void decide("discard", { confirmShopId: move.shop })}
        />
      )}
    </Card>
  );
}

export default function PlatformMoves({ token }: { token: string }) {
  const { m } = useMoveText();
  const r = usePlatformResource<Moves>(token, PATH);
  const { reload } = r;
  const waits = !!r.data?.moves.some((x) => RUNNING.includes(x.state));
  useEffect(() => {
    if (!waits) return;
    const timer = setInterval(reload, 3000);
    return () => clearInterval(timer);
  }, [waits, reload]);
  return (
    <>
      <p className="platform-muted">{m("movingHint")}</p>
      <ResourceState
        loading={r.loading}
        error={r.error}
        hasData={!!r.data}
        onRetry={reload}
      />
      {r.data && (
        <>
          <Card title={m("ownKey")} level={2}>
            <p className="platform-key">
              <code data-testid="installation-key">{r.data.targetKey}</code>
            </p>
            <p className="platform-muted">{m("ownKeyHint")}</p>
          </Card>
          <TakeIn token={token} onSent={reload} />
          {r.data.moves.length ? (
            r.data.moves.map((move) => (
              <One
                key={`${move.direction} ${move.shop} ${move.id}`}
                move={move}
                token={token}
                onChanged={reload}
              />
            ))
          ) : (
            <EmptyState title={m("noMoves")} />
          )}
        </>
      )}
    </>
  );
}
