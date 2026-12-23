# admin/mandates

Who may spend how much on what and until when, what another person has to approve, and what was used. The rules live in
the kernel ([mandates, budgets and approvals](../../../../../docs/kernel-authority.md)); this area reads and changes them
through `/api/merchant/commerce/mandates`.

## Modules

- [`MandatesRoute.tsx`](MandatesRoute.tsx): every mandate, one with its uses, or the form.
- [`MandateFacts.tsx`](MandateFacts.tsx): what a mandate says in words, and the names of its people and terms.
- [`MandateUses.tsx`](MandateUses.tsx): what it was used for, page by page.
- [`MandateEditor.tsx`](MandateEditor.tsx): the form. It offers nobody a mandate for themselves.
- [`ReviewDialog.tsx`](ReviewDialog.tsx): the terms before and after a change; nothing is saved before it is confirmed.
- [`mandate-model.ts`](mandate-model.ts): the answers of the server, the form and the difference between two states.
- [`mandates-i18n.ts`](mandates-i18n.ts): the words in four languages.

## Rules

- The server decides who approves, what is left and why a mandate permits nothing. The area shows it and derives nothing.
- A change names the revision the person saw. The server refuses a stale one and everything that gives the person who
  saves more rights than before.
- [`studio-extension.ts`](studio-extension.ts) declares the route for
  [the registry](../../../../../frontend/src/admin/shell/registry/README.md); it needs `settings.write`.

## Verification

`frontend/tests/unit/mandates.test.tsx`, the suite `mandate_authority` and the browser journey `mandate-editor`.
