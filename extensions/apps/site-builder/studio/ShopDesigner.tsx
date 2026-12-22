/** The native shop-design entry binds workspace data and content-language scope to the visual canvas. */
import type { RequestFn } from "../../../../frontend/src/shared/api/types";
import { ContentLanguage } from "../../../../frontend/src/shared/i18n/ContentLanguage";
import type { OfferCommitmentLineInput } from "./section-library";
import useDesigner from "./useDesigner";
import DesignerView from "./DesignerView";
export type DesignProposalInput = {
  region: string;
  /** The page (ID or address) and section (ID) the proposal names, when known. */
  page?: string;
  block?: string;
  instruction: string;
  activeDigest?: string | null;
  /** Whether the generated page the proposal was written on is still the active one. */
  isCurrent?: () => Promise<boolean>;
};
export type Props = {
  request: RequestFn;
  workspace: string;
  shopName?: string;
  initialReference?: string;
  initialProposal?: DesignProposalInput;
  onProposalConsumed?: () => void;
  rights: string[];
  sandbox: boolean;
  offerPlanLines?: OfferCommitmentLineInput[];
  onEnvironments: () => void;
  onTest?: (channel: string) => void;
  onSandbox?: (id: string, current?: () => boolean) => Promise<void>;
};
export default function ShopDesigner(props: Props) {
  const d = useDesigner(props.request, props.workspace);
  return d.context ? (
    <ContentLanguage
      locales={d.context.locales}
      mainLocale={d.context.mainLocale}
    >
      <DesignerView {...props} d={d} />
    </ContentLanguage>
  ) : (
    <section className="studio-page">
      <p role={d.error ? "alert" : "status"}>{d.error || "…"}</p>
      <button onClick={() => void d.load()}>↻</button>
    </section>
  );
}
