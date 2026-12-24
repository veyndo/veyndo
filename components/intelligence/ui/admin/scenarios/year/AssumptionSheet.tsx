/** The assumption sheet of a year: what a person claims about customers, with its range and its source. It holds no result. */
import { useState } from "react";
import {
  Select,
  Stack,
  TextInput,
  VisuallyHidden,
} from "../../../../../../frontend/src/kit/ui";
import { useYearFormat } from "./year-format";
import { useYearName, useYearText } from "./year-i18n";
import type { Assumption, Bounds, Source, YearOffer } from "./year-types";
import "../../../../../../frontend/src/shared/glass/glass.css";

const sources: Source["kind"][] = ["example", "stated", "measured"];
const columns = [
  "assumption",
  "value",
  "unit",
  "low",
  "high",
  "source",
] as const;

/** Whether the numbers of a line are in order and inside what the server takes. */
const inRange = (line: Assumption, limit?: Bounds) =>
  line.low <= line.value &&
  line.value <= line.high &&
  (!limit || (limit.min <= line.low && line.high <= limit.max));
/** A measured value says where it was measured. */
const sourced = ({ source }: Assumption) =>
  source.kind !== "measured" || !!source.note.trim();
/** Whether a sheet can be run as it stands. */
export const complete = (lines: Assumption[], bounds: Bounds[]) =>
  lines.every(
    (line) =>
      sourced(line) &&
      inRange(
        line,
        bounds.find((entry) => entry.name === line.name),
      ),
  );

/** What is typed stays as typed; only a whole number leaves the cell. */
function Cell({
  label,
  value,
  onChange,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
}) {
  const [typed, setTyped] = useState<string>();
  return (
    <TextInput
      type="number"
      aria-label={label}
      style={{ minInlineSize: "5.5rem" }}
      value={typed ?? value}
      onBlur={() => setTyped(undefined)}
      onChange={(event) => {
        const text = event.target.value;
        setTyped(text);
        if (/^\d+$/.test(text)) onChange(Number(text));
      }}
    />
  );
}

export default function AssumptionSheet({
  lines,
  bounds = [],
  offer,
  named,
  onChange,
}: {
  lines: Assumption[];
  bounds?: Bounds[];
  offer?: YearOffer;
  /** How a line reads; without it by the word for its name. */
  named?: (name: string) => string;
  /** Without it the sheet can only be read. */
  onChange?: (lines: Assumption[]) => void;
}) {
  const t = useYearText();
  const word = useYearName();
  const { number, measure } = useYearFormat();
  const change = (name: string, part: Partial<Assumption>) =>
    onChange?.(
      lines.map((line) => (line.name === name ? { ...line, ...part } : line)),
    );
  // Whoever changes a number answers for it; the software no longer does.
  const state = (line: Assumption, part: Partial<Assumption>) =>
    change(line.name, {
      ...part,
      ...(line.source.kind === "example"
        ? { source: { ...line.source, kind: "stated" as const } }
        : {}),
    });
  return (
    // Hidden labels are placed absolutely: they scroll with the table only inside a positioned box, else they widen the page.
    <div style={{ overflowX: "auto", position: "relative" }}>
      <table className="vy-pat-table">
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column} scope="col">
                {t(column)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {lines.map((line) => {
            const limit = bounds.find((entry) => entry.name === line.name);
            const name = named ? named(line.name) : word(line.name);
            const own = (column: "value" | "low" | "high") =>
              onChange ? (
                <Cell
                  label={`${name}: ${t(column)}`}
                  value={line[column]}
                  onChange={(next) => state(line, { [column]: next })}
                />
              ) : (
                number(line[column])
              );
            return (
              <tr key={line.name}>
                <th scope="row">
                  {name}
                  {onChange && limit && !inRange(line, limit) && (
                    <p role="alert" className="vy-field-error">
                      {t("outOfRange", { min: limit.min, max: limit.max })}
                    </p>
                  )}
                  {onChange && !sourced(line) && (
                    <p role="alert" className="vy-field-error">
                      {t("needsNote")}
                    </p>
                  )}
                </th>
                <td>{own("value")}</td>
                <td>{measure(line.unit, offer)}</td>
                <td>{own("low")}</td>
                <td>{own("high")}</td>
                <td>
                  {onChange ? (
                    <Stack gap="1" style={{ minInlineSize: "12rem" }}>
                      <Select
                        aria-label={`${name}: ${t("source")}`}
                        value={line.source.kind}
                        onChange={(event) =>
                          change(line.name, {
                            source: {
                              ...line.source,
                              kind: event.target.value as Source["kind"],
                            },
                          })
                        }
                      >
                        {sources.map((kind) => (
                          <option key={kind} value={kind}>
                            {t(`source_${kind}`)}
                          </option>
                        ))}
                      </Select>
                      <TextInput
                        aria-label={`${name}: ${t("note")}`}
                        placeholder={t("note")}
                        maxLength={200}
                        value={line.source.note}
                        onChange={(event) =>
                          change(line.name, {
                            source: {
                              ...line.source,
                              note: event.target.value,
                            },
                          })
                        }
                      />
                    </Stack>
                  ) : (
                    <>
                      {word(line.source.kind, "source_")}
                      {line.source.note && (
                        <>
                          <VisuallyHidden>{t("note")}</VisuallyHidden>
                          {": "}
                          {line.source.note}
                        </>
                      )}
                    </>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
