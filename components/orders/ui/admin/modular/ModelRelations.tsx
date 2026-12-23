/** Which part of a composition starts only once another part is fulfilled. */
import { Checkbox, Stack } from "../../../../../frontend/src/kit/ui";
import { useModularText } from "./modular-i18n";

export type ModelRelation = { kind: "depends_on"; from: string; to: string };

/** The stated relations whose parts are both still selected. */
export const between = (relations: ModelRelation[], parts: string[]) =>
  relations.filter(
    ({ from, to }) => parts.includes(from) && parts.includes(to),
  );

export default function ModelRelations({
  parts,
  relations,
  disabled,
  onChange,
}: {
  parts: { id: string; label: string }[];
  relations: ModelRelation[];
  disabled: boolean;
  onChange: (relations: ModelRelation[]) => void;
}) {
  const { m } = useModularText();
  if (parts.length < 2) return null;
  const same = (relation: ModelRelation, from: string, to: string) =>
    relation.from === from && relation.to === to;
  return (
    <div>
      <p>{m("relationsHint")}</p>
      {parts.map((part) => (
        <fieldset key={part.id}>
          <legend>{m("startsAfter", { model: part.label })}</legend>
          <Stack gap="2">
            {parts
              .filter((other) => other.id !== part.id)
              .map((other) => (
                <Checkbox
                  key={other.id}
                  label={other.label}
                  disabled={
                    disabled ||
                    relations.some((r) => same(r, part.id, other.id))
                  }
                  checked={relations.some((r) => same(r, other.id, part.id))}
                  onChange={(event) =>
                    onChange(
                      event.target.checked
                        ? [
                            ...relations,
                            { kind: "depends_on", from: other.id, to: part.id },
                          ]
                        : relations.filter((r) => !same(r, other.id, part.id)),
                    )
                  }
                />
              ))}
          </Stack>
        </fieldset>
      ))}
    </div>
  );
}
