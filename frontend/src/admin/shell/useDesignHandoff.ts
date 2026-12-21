/** Ephemeral design navigation survives route remounts without putting reference URLs or Glass proposals in browser storage or another identity. */
import { useState } from "react";
type Reference = { workspace: string; environment?: string; url: string };
export type ProposalHandoff = {
  workspace: string;
  environment?: string;
  region: string;
  instruction: string;
  activeDigest?: string | null;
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
  };
}
