/** Ephemeral design navigation survives route remounts without putting reference URLs or Glass proposals in browser storage or another identity. */
import { useState } from "react";
type Reference = { workspace: string; environment?: string; url: string };
export type ProposalHandoff = {
  workspace: string;
  environment?: string;
  region: string;
  /** The page (ID or address) and section (ID) the proposal names, when Glass knows them. */
  page?: string;
  block?: string;
  instruction: string;
  activeDigest?: string | null;
  /** The Glass surface the digest belongs to. */
  surface?: string;
  /** Written in the live shop and moved into a sandbox: the digest still belongs to the live shop. */
  fromLive?: boolean;
};
export function useDesignHandoff(workspace: string, credential: string) {
  const [value, setValue] = useState<{
    workspace: string;
    credential: string;
    reference?: Reference;
    proposal?: ProposalHandoff;
  }>();
  const sameScope =
    value?.workspace === workspace && value.credential === credential;
  return {
    designReference: sameScope ? value?.reference : undefined,
    setDesignReference: (reference?: Reference) =>
      setValue((prev) => ({
        workspace,
        credential,
        reference,
        proposal:
          prev?.workspace === workspace && prev.credential === credential
            ? prev.proposal
            : undefined,
      })),
    designProposal: sameScope ? value?.proposal : undefined,
    setDesignProposal: (proposal?: ProposalHandoff) =>
      setValue((prev) => ({
        workspace,
        credential,
        reference:
          prev?.workspace === workspace && prev.credential === credential
            ? prev.reference
            : undefined,
        proposal,
      })),
    /** Moves the pending live-shop proposal into the sandbox opened for it; another shop, account or sandbox keeps its own. */
    rebindProposal: (environment: string) =>
      setValue((prev) =>
        prev?.workspace === workspace &&
        prev.credential === credential &&
        prev.proposal?.workspace === workspace &&
        !prev.proposal.environment
          ? {
              ...prev,
              proposal: { ...prev.proposal, environment, fromLive: true },
            }
          : prev,
      ),
  };
}
