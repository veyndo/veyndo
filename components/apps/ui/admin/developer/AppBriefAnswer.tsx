/** Shows a brief that started no build: the entry of this shop that already does it, or the reason why App Studio cannot build it. */
import { Button, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import { useBriefAnswerText } from "./brief-answer-i18n";
import type { AppStudio } from "./useAppStudio";
export default function AppBriefAnswer({ studio }: { studio: AppStudio }) {
  const t = useBriefAnswerText();
  const answer = studio.briefAnswer;
  if (!answer) return null;
  const close = (
    <Button type="button" onClick={studio.dismissBriefAnswer}>
      {t("dismiss")}
    </Button>
  );
  if (answer.outcome === "not_possible")
    return (
      <Notice tone="warning" title={t("notPossible")} action={close}>
        <p>{answer.reason}</p>
        <p>{t("notPossibleHint")}</p>
      </Notice>
    );
  const { entry } = answer;
  const state = entry.availability ?? (entry.active ? "active" : "inactive");
  return (
    <Notice title={t("exists")} action={close}>
      <p>{t("existsHint", { name: entry.title || entry.id })}</p>
      <p>
        <code>{entry.id}</code>
      </p>
      {state === "inactive" && <p>{t("inactive")}</p>}
      {state === "installable" && <p>{t("installable")}</p>}
      <Stack direction="row">
        <Button
          type="button"
          disabled={studio.busy}
          onClick={() => void studio.run(answer.again)}
        >
          {t("regardless")}
        </Button>
      </Stack>
    </Notice>
  );
}
