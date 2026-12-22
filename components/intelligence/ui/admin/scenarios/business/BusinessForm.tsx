/** Settings of a simulated business: which one, who takes part, how the roles decide and where the run ends. */
import { useState } from "react";
import {
  Button,
  Checkbox,
  Field,
  Select,
  Stack,
  TextArea,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import { useRead } from "../../../../../../frontend/src/admin/shell/useRead";
import type {
  Provider,
  RequestFn,
} from "../../../../../../frontend/src/admin/shell/studio-types";
import Icon from "../../../../../../frontend/src/shared/ui/Icon";
import { useBusinessName, useBusinessText } from "./business-i18n";
import type { BusinessOffer, Wish } from "./business-types";

/** The largest values the server accepts. */
const LIMITS = { seed: 4_294_967_295, steps: 120, minutes: 30 };

/** The settings a new form starts with. */
export const firstWish = (offers: BusinessOffer[]): Wish => ({
  title: "",
  business: offers[0]?.name ?? "",
  roles: takingPart(offers[0]),
  decision: "rules",
  seed: 1,
  stepLimit: 60,
  seconds: 600,
});

const takingPart = (offer?: BusinessOffer) =>
  (offer?.roles ?? []).filter((role) => role.allowed).map((role) => role.name);

/** A whole number between two bounds. What is typed stays as typed until it is one. */
function NumberInput({
  value,
  least = 1,
  most,
  onChange,
}: {
  value: number;
  least?: number;
  most: number;
  onChange: (value: number) => void;
}) {
  const [typed, setTyped] = useState<string>();
  return (
    <TextInput
      type="number"
      required
      min={least}
      max={most}
      value={typed ?? value}
      onBlur={() => setTyped(undefined)}
      onChange={(event) => {
        const text = event.target.value;
        const number = Number(text);
        setTyped(text);
        if (
          text &&
          Number.isInteger(number) &&
          number >= least &&
          number <= most
        )
          onChange(number);
      }}
    />
  );
}

export default function BusinessForm({
  request,
  offers,
  value,
  busy,
  onChange,
  onStart,
}: {
  request: RequestFn;
  offers: BusinessOffer[];
  value: Wish;
  busy: boolean;
  onChange: (value: Wish) => void;
  onStart: () => void;
}) {
  const t = useBusinessText();
  const word = useBusinessName();
  const asksModel = value.decision === "model";
  const providers = useRead<{ providers: Provider[] }>(
    request,
    asksModel ? "/api/agent/providers" : null,
  ).data?.providers;
  const offer = offers.find((entry) => entry.name === value.business);
  const change = (part: Partial<Wish>) => onChange({ ...value, ...part });
  const complete = !!offer?.roles.every(
    (role) =>
      !role.required || (role.allowed && value.roles.includes(role.name)),
  );
  const decide = (decision: Wish["decision"]) => {
    const {
      aiCallLimit: _calls,
      instruction: _instruction,
      inference: _inference,
      ...rest
    } = value;
    onChange(
      decision === "model"
        ? { ...rest, decision, aiCallLimit: value.stepLimit }
        : { ...rest, decision },
    );
  };
  return (
    <Stack
      as="form"
      gap="5"
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy && complete) onStart();
      }}
    >
      <div className="scenario-profiles" style={{ alignItems: "start" }}>
        <Field label={t("business")} hint={offer && word(`${offer.name}Hint`)}>
          <Select
            value={value.business}
            onChange={(event) =>
              change({
                business: event.target.value,
                roles: takingPart(
                  offers.find((entry) => entry.name === event.target.value),
                ),
              })
            }
          >
            {offers.map((entry) => (
              <option key={entry.name} value={entry.name}>
                {word(entry.name)}
              </option>
            ))}
          </Select>
        </Field>
        <Stack role="group" aria-label={t("roles")} gap="2">
          <strong>{t("roles")}</strong>
          {offer?.roles.map((role) => (
            <Checkbox
              key={role.name}
              label={
                role.allowed && !role.required
                  ? word(role.name)
                  : `${word(role.name)} (${t(role.allowed ? "required" : "notAllowed")})`
              }
              checked={value.roles.includes(role.name)}
              disabled={busy || role.required || !role.allowed}
              onChange={(event) =>
                change({
                  roles: offer.roles
                    .map((entry) => entry.name)
                    .filter((name) =>
                      name === role.name
                        ? event.target.checked
                        : value.roles.includes(name),
                    ),
                })
              }
            />
          ))}
        </Stack>
        <Field label={t("decision")}>
          <Select
            value={value.decision}
            onChange={(event) => decide(event.target.value as Wish["decision"])}
          >
            {(["rules", "model"] as const).map((name) => (
              <option key={name} value={name}>
                {t(name)}
              </option>
            ))}
          </Select>
        </Field>
        {asksModel && (
          <>
            <Field label={t("provider")}>
              <Select
                value={value.inference?.provider ?? ""}
                onChange={(event) =>
                  change({
                    inference: event.target.value
                      ? { provider: event.target.value }
                      : undefined,
                  })
                }
              >
                <option value="">{t("shopDefault")}</option>
                {providers
                  ?.filter(
                    (entry) => entry.configured && entry.id !== "platform",
                  )
                  .map((entry) => (
                    <option key={entry.id} value={entry.id}>
                      {entry.name}
                    </option>
                  ))}
              </Select>
            </Field>
            {!!value.inference && (
              <Field label={t("modelName")} hint={t("modelNameHint")}>
                <TextInput
                  maxLength={128}
                  value={value.inference.model ?? ""}
                  onChange={(event) =>
                    change({
                      inference: {
                        provider: value.inference!.provider,
                        ...(event.target.value
                          ? { model: event.target.value }
                          : {}),
                      },
                    })
                  }
                />
              </Field>
            )}
            <Field label={t("aiCallLimit")} hint={t("aiCallHint")}>
              <NumberInput
                most={LIMITS.steps}
                value={value.aiCallLimit ?? 1}
                onChange={(aiCallLimit) => change({ aiCallLimit })}
              />
            </Field>
          </>
        )}
        <Field label={t("seed")} hint={t("seedHint")}>
          <NumberInput
            least={0}
            most={LIMITS.seed}
            value={value.seed}
            onChange={(seed) => change({ seed })}
          />
        </Field>
        <Field label={t("stepLimit")}>
          <NumberInput
            most={LIMITS.steps}
            value={value.stepLimit}
            onChange={(stepLimit) => change({ stepLimit })}
          />
        </Field>
        <Field label={t("minutes")}>
          <NumberInput
            most={LIMITS.minutes}
            value={Math.max(1, Math.round(value.seconds / 60))}
            onChange={(minutes) => change({ seconds: minutes * 60 })}
          />
        </Field>
      </div>
      {asksModel && (
        <Field label={t("instruction")}>
          <TextArea
            rows={2}
            maxLength={2000}
            value={value.instruction ?? ""}
            onChange={(event) =>
              change({ instruction: event.target.value || undefined })
            }
          />
        </Field>
      )}
      <footer className="scenario-start">
        <p>{t("boundary")}</p>
        <Button tone="primary" type="submit" disabled={busy || !complete}>
          <Icon name="arrow" />
          {t(busy ? "starting" : "start")}
        </Button>
      </footer>
    </Stack>
  );
}
