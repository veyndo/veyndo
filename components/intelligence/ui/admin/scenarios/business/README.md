# Simulated businesses

The part of the simulator in which several roles run a business together in the
selected private sandbox. `BusinessSimulator` starts, follows and stops a run,
`BusinessForm` holds its settings and `BusinessReport` shows who did what, what
the shop answered, which records changed and what is left in the books.

- The server names the businesses, their roles and whether the signed-in person
  may hand a role its rights. The screen never decides about rights itself.
- `business-i18n.ts` has a word for every role, operation, record, state and
  account in EN, DE, FR and ES. A unit test reads the server's own list of roles
  and operations and fails when one has no word.
- `business-names.ts` turns recorded names such as `order-2/partner` or
  `acct:receivable:order-1:EUR` into text and formats amounts of the run.
- `business-types.ts` holds what the server answers.
- Layout comes from `kit/ui` and the classes of the simulator.
