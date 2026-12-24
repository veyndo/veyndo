/** What the contract of an app states, value by value: which tools need no question, which apps call each other, how a version is taken back. */
import { shown } from "../../../../../apps/ui/admin/developer/sharing/sharing-model";

/** The place of a field has no blanks, so a narrow window breaks it anywhere. */
const BREAKS = { overflowWrap: "anywhere" } as const;

export default function ContractFields({
  label,
  values,
}: {
  label: string;
  values: [string, unknown][];
}) {
  return (
    <dl className="api-response" style={BREAKS} tabIndex={0} aria-label={label}>
      {values.map(([at, value]) => (
        <div key={at}>
          <dt>
            <code>{at}</code>
          </dt>
          <dd>{shown(value)}</dd>
        </div>
      ))}
    </dl>
  );
}
