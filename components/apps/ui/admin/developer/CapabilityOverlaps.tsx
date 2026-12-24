/** Lists apps and operations that offer the same thing, with the reason and everyone involved. An overlap is a candidate for review, never an error. */
import type { Overlap } from "./system-index-model";
import { useSystemIndexText } from "./system-index-i18n";

export default function CapabilityOverlaps({
  overlaps,
}: {
  overlaps: Overlap[];
}) {
  const { t, reason } = useSystemIndexText();
  return (
    <ul>
      {overlaps.map((overlap) => (
        <li key={`${overlap.reason}:${overlap.subject}`}>
          <strong>{reason(overlap.reason, overlap.subject)}</strong>
          <ul>
            {overlap.participants.map((p) => (
              <li key={`${p.module}:${p.id}`}>
                <code>{p.module}</code>{" "}
                {p.active ? p.id : t("participantInactive", { name: p.id })}
              </li>
            ))}
          </ul>
        </li>
      ))}
    </ul>
  );
}
