/** The named inputs of the open flow or rule with the value each has in this shop; one without a value says what that means. */
import { useState } from "react";
import {
  Button,
  Field,
  Notice,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { namedInputs, type ShopInput } from "./shop-inputs";
import { useShopInputText } from "./shop-inputs-i18n";
export default function ShopInputs({
  request,
  definition,
  inputs,
  disabled,
  run,
}: {
  request: RequestFn;
  definition: unknown;
  inputs: ShopInput[];
  disabled: boolean;
  run: (fn: () => Promise<void>) => Promise<void>;
}) {
  const { t, kindName } = useShopInputText();
  const [edited, setEdited] = useState<Record<string, string>>({});
  const named = [...namedInputs(definition)];
  if (!named.length) return null;
  return (
    <Stack as="section" aria-label={t("title")}>
      <h3>{t("title")}</h3>
      <p className="muted">{t("hint")}</p>
      {named.map(([name, kind]) => {
        const input = inputs.find((row) => row.id === name);
        const value = edited[name] ?? input?.data.value ?? "";
        const save = () =>
          run(async () => {
            await request(
              `/api/automation/inputs/${name}`,
              {
                revision: input?.revision ?? 0,
                data: { kind, value: value.trim() || null },
              },
              "PUT",
            );
            setEdited(({ [name]: _saved, ...rest }) => rest);
          });
        return (
          <div key={name} className="field-row">
            <Field label={`${name} · ${kindName(kind)}`}>
              <TextInput
                value={value}
                disabled={disabled || !input}
                onChange={(event) =>
                  setEdited({ ...edited, [name]: event.target.value })
                }
              />
            </Field>
            {input ? (
              <Button
                type="button"
                aria-label={t("save", name)}
                disabled={disabled || value === (input.data.value ?? "")}
                onClick={() => void save()}
              >
                ✓
              </Button>
            ) : (
              <p className="muted">{t("unsaved")}</p>
            )}
            {input && !input.data.value && (
              <Notice tone="warning">{t("missing")}</Notice>
            )}
          </div>
        );
      })}
    </Stack>
  );
}
