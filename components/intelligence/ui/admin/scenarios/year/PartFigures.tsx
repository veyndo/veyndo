/** What was calculated for each part of an offer: a column for every part of a choice, and one for every part that comes later. Each number opens its records. */
import { useState } from "react";
import { Button, Card, Stack } from "../../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import YearEvidence from "./YearEvidence";
import { useYearFormat } from "./year-format";
import { useYearName, useYearText } from "./year-i18n";
import type { PartFigures as Counted, YearSettings } from "./year-types";
import "../../../../../../frontend/src/shared/glass/glass.css";

export default function PartFigures({
  request,
  id,
  settings,
  parts,
}: {
  request: RequestFn;
  id: string;
  settings: YearSettings;
  parts: Counted[];
}) {
  const t = useYearText();
  const word = useYearName();
  const { value } = useYearFormat();
  const [opened, setOpened] = useState<{ part: string; figure: string }>();
  const { choices = [], later = [] } = settings.offer;
  const tables = [
    ...choices.map((group) => ({ way: "chosen", of: group })),
    { way: "later", of: later },
  ].map(({ way, of }) =>
    of.flatMap(({ part }) =>
      parts.filter((one) => one.way === way && one.part === part),
    ),
  );
  return (
    <Card title={t("byPart")} level={4}>
      <Stack gap="4">
        <p>{t("byPartHint")}</p>
        {tables
          .filter((columns) => columns.length)
          .map((columns) => (
            <div
              key={columns.map(({ part }) => part).join()}
              style={{ overflowX: "auto" }}
            >
              <table className="vy-pat-table">
                <thead>
                  <tr>
                    <th scope="col">{t("figure")}</th>
                    {columns.map(({ part }) => (
                      <th key={part} scope="col">
                        {part}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {columns[0]!.figures.map(({ name }) => (
                    <tr key={name}>
                      <th scope="row">{word(name, "figure_")}</th>
                      {columns.map(({ part, figures }) => {
                        const figure = figures.find((one) => one.name === name);
                        const shown =
                          opened?.part === part && opened.figure === name;
                        return (
                          <td key={part}>
                            {figure && (
                              <Button
                                size="sm"
                                tone="ghost"
                                aria-label={`${part}, ${word(name, "figure_")}: ${value(settings, figure.unit, figure.value)}, ${t("show", { count: figure.bookings })}`}
                                aria-expanded={shown}
                                disabled={!figure.bookings}
                                onClick={() =>
                                  setOpened(
                                    shown ? undefined : { part, figure: name },
                                  )
                                }
                              >
                                {value(settings, figure.unit, figure.value)}
                              </Button>
                            )}
                          </td>
                        );
                      })}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ))}
        {opened && (
          <YearEvidence
            key={`${opened.part}/${opened.figure}`}
            request={request}
            year={id}
            figure={opened.figure}
            part={opened.part}
            offer={settings.offer}
            onClose={() => setOpened(undefined)}
          />
        )}
      </Stack>
    </Card>
  );
}
