/** What a request from the generated page applies to: its section, or the open choice between a section and the whole page. */
import { Button, Notice } from "../../../../frontend/src/kit/ui";
import type { GlassProposal } from "./useGlassProposal";
import { useWysiwygText } from "./wysiwyg-i18n";

export default function ProposalNotice({
  proposal,
  section,
  onWholePage,
  onDismiss,
}: {
  proposal: GlassProposal;
  /** The name of the selected section. */
  section: string;
  onWholePage: () => void;
  onDismiss: () => void;
}) {
  const x = useWysiwygText();
  const { region, target, stale } = proposal;
  return (
    <section
      className="designer-proposal"
      aria-label={x("proposalTitle")}
      data-target={target}
    >
      <strong>{x("proposalTitle")}</strong>
      <p role="status">
        {target === "section"
          ? x("proposalSection", { section })
          : target === "page"
            ? x("proposalPage")
            : x("proposalChoose", { region })}
      </p>
      {stale && <Notice tone="warning">{x("proposalStale")}</Notice>}
      <div className="designer-proposal-actions">
        {target === "choose" && (
          <Button type="button" onClick={onWholePage}>
            {x("proposalWholePage")}
          </Button>
        )}
        <Button type="button" tone="ghost" onClick={onDismiss}>
          {x("proposalDismiss")}
        </Button>
      </div>
    </section>
  );
}
