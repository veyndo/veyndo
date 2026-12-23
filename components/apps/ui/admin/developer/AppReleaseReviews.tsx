/** The five separate reviews of one stored build: where each stands, who judged it by which instruction, what it found and its evidence. */
import { useCallback, useEffect, useRef, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Notice,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useReleaseReviewsText } from "./release-reviews-i18n";
import {
  measuring,
  type Overview,
  type ReviewAnswer,
  type ReviewRole,
  type ReviewState,
  type Standing,
} from "./release-reviews-model";
import type { Build } from "./useAppStudio";

const TONES = {
  passed: "positive",
  notApplicable: "neutral",
  failed: "danger",
  running: "neutral",
  missing: "warning",
} as const satisfies Record<ReviewState, string>;
const AGAIN_MS = 2000;

/** One area of a review: its state, who judged it, what was found and the evidence. */
export function ReviewArea({
  standpoint,
  unfinished,
  disabled,
  onRepeat,
}: {
  standpoint: Standing;
  unfinished?: string;
  disabled: boolean;
  /** Absent where the five areas are only reviewed together. */
  onRepeat?: () => void;
}) {
  const { t, role, scope, state, judge, finding } = useReleaseReviewsText();
  const { review } = standpoint;
  const problem = unfinished ?? standpoint.error;
  return (
    <Stack as="li" gap="2">
      <Stack direction="row" align="center" gap="2" wrap>
        <strong>{role(standpoint.role)}</strong>
        <Badge tone={TONES[standpoint.state]}>{state(standpoint.state)}</Badge>
        <small>{scope(standpoint.role)}</small>
      </Stack>
      {standpoint.state === "running" && <p>{t("runnerMissing")}</p>}
      {problem && <Notice tone="danger">{problem}</Notice>}
      {review && (
        <>
          <small>
            {judge(review.judgedBy)} ·{" "}
            {t("reviewer", {
              name: review.reviewer,
              instruction: review.instruction,
            })}
          </small>
          {review.findings.length > 0 ? (
            <ul>
              {review.findings.map((found, i) => (
                <li key={i}>
                  <Badge tone={found.blocking ? "danger" : "neutral"}>
                    {finding(found.rule)}
                  </Badge>{" "}
                  <code>{found.subject}</code>
                  {found.detail && <> {found.detail}</>}
                </li>
              ))}
            </ul>
          ) : (
            <small>{t("nothing")}</small>
          )}
          {review.judgedBy === "model" && standpoint.state === "failed" && (
            <p>{t("objection")}</p>
          )}
          <details>
            <summary>{t("evidence")}</summary>
            <pre>{JSON.stringify(review.evidence, null, 2)}</pre>
          </details>
        </>
      )}
      {onRepeat && (review || problem) && (
        <Stack direction="row">
          <Button type="button" disabled={disabled} onClick={onRepeat}>
            {t("again", { role: role(standpoint.role) })}
          </Button>
        </Stack>
      )}
    </Stack>
  );
}

type Props = {
  build: Pick<Build, "id" | "digest">;
  request: RequestFn;
  disabled: boolean;
  /** Told where the version stands, whenever its reviews were read. */
  onRead?: (overview: Overview) => void;
};
/** The reviews of one version in a list of versions; they are read once somebody opens them. */
export function VersionReviews(props: Props) {
  const { t } = useReleaseReviewsText();
  const [open, setOpen] = useState(false);
  return (
    <details onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{t("show")}</summary>
      {open && <AppReleaseReviews {...props} />}
    </details>
  );
}
export default function AppReleaseReviews({
  build,
  request,
  disabled,
  onRead,
}: Props) {
  const { t } = useReleaseReviewsText();
  const [answer, setAnswer] = useState<ReviewAnswer>(),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const turn = useRef(0),
    read = useRef(onRead);
  read.current = onRead;
  const path = `/api/developer/builds/${build.id}/reviews` as const;
  const ask = useCallback(
    async (body?: { digest: string; role?: ReviewRole }) => {
      const mine = ++turn.current;
      setBusy(!!body);
      setError("");
      try {
        const next: ReviewAnswer = await request(path, body);
        if (mine !== turn.current) return;
        setAnswer(next);
        read.current?.(next.overview);
      } catch (e) {
        if (mine === turn.current) setError((e as Error).message);
      } finally {
        if (mine === turn.current) setBusy(false);
      }
    },
    [path, request],
  );
  useEffect(() => {
    setAnswer(undefined);
    void ask();
    return () => {
      turn.current++;
    };
  }, [ask]);
  const waits = measuring(answer) && !busy;
  useEffect(() => {
    if (!waits) return;
    const timer = setTimeout(() => void ask(), AGAIN_MS);
    return () => clearTimeout(timer);
  }, [waits, answer, ask]);
  const overview = answer?.overview;
  const author =
    overview?.author === "person" ? t("personAuthor") : overview?.author;
  return (
    <Card title={t("title")} level={3}>
      <Stack gap="4">
        <p>{t("hint")}</p>
        {author && <small>{t("author", { name: author })}</small>}
        {error && <Notice tone="danger">{error}</Notice>}
        {overview && (
          <Notice tone={overview.releasable ? "positive" : "warning"}>
            {t(overview.releasable ? "releasable" : "held")}
          </Notice>
        )}
        {overview && (
          <Stack as="ul" gap="4">
            {overview.reviews.map((standpoint) => (
              <ReviewArea
                key={standpoint.role}
                standpoint={standpoint}
                unfinished={
                  answer.unfinished.find((u) => u.role === standpoint.role)
                    ?.reason
                }
                disabled={disabled || busy}
                onRepeat={() =>
                  void ask({ digest: build.digest, role: standpoint.role })
                }
              />
            ))}
          </Stack>
        )}
        <Stack direction="row">
          <Button
            type="button"
            tone="primary"
            disabled={disabled || busy || waits}
            onClick={() => void ask({ digest: build.digest })}
          >
            {t(busy ? "running" : "run")}
          </Button>
        </Stack>
      </Stack>
    </Card>
  );
}
