/** Shows a brief that started no build: the entry of this shop or the offer of another one that already does it, or the reason why App Studio cannot build it. */
import { useContext } from "react";
import { Button, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import { useBriefAnswerText } from "./brief-answer-i18n";
import { OfferNavigation } from "./sharing/OfferNavigation";
import type { AppStudio } from "./useAppStudio";
export default function AppBriefAnswer({ studio }: { studio: AppStudio }) {
  const t = useBriefAnswerText();
  const openOffer = useContext(OfferNavigation);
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
  const { entry } = answer,
    shared = entry.availability === "shared";
  return (
    <Notice title={t(shared ? "offered" : "exists")} action={close}>
      <p>{t("existsHint", { name: entry.title || entry.id })}</p>
      {!shared && (
        <p>
          <code>{entry.id}</code>
        </p>
      )}
      {shared && <p>{t("sharedHint")}</p>}
      {entry.availability === "inactive" && <p>{t("inactive")}</p>}
      {entry.availability === "installable" && <p>{t("installable")}</p>}
      <Stack direction="row" gap="2" wrap>
        {shared && (
          <Button
            type="button"
            tone="primary"
            onClick={() => openOffer(entry.id.replace(/^shared\./, ""))}
          >
            {t("openOffer")}
          </Button>
        )}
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
