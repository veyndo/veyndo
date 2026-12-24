# Merged edits

A person's edits and a proposal are merged by the server (`components/core/src/document_merge.rs`) for every kind of document. These parts only show its answer and send the person's choices back; the browser never merges.

- `merge.ts`: the server's answer (documents, conflicts, protected parts), the decisions sent back and how a place in a document reads. The identity table is the server's (`fixtures/document-identity.json`).
- `MergeConflicts.tsx`: the one view of places both sides changed, with both values, for every kind of document. `sides` names the two: a person and a proposal, a saved version and a draft, the live shop and its sandbox, the shop now and before a release, or the shop and the origin of its business. A price, a tax or a term says that it is never merged.
- `MergeReview.tsx`: the documents of one proposal that were changed since, with their conflicts and the protected parts that stay.
- `DocumentValues.tsx`: a readable path and value. A conflict with the empty pointer is about the whole document and is named by its kind.
- `useMergeDecision.ts`: sends a request, keeps the documents of a `merge_conflict` answer until the person decided, and sends the same request with the decisions.

Used by App Studio's proposal review, the shop designer (design proposals, agent changes and drafts saved elsewhere), the Studio chat, the personal workspace, the flow review and the releases of a sandbox.

The words are in `shared/i18n/merge-i18n.ts` in English, German, French and Spanish. Decisions name the revision the person looked at; the server asks again when the document changed since.
