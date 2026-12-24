# admin/customers

Customer directory, account/address editing and the personal agents shoppers link, through merchant APIs.

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`CustomersManager.tsx`](CustomersManager.tsx): CRM list and editable customer profile with linked order history.
- [`EraseCustomer.tsx`](EraseCustomer.tsx): erases the person behind an account after a confirmation; [what goes and what stays](../../../../../docs/european-operation.md#erase-a-customer).
- [`CustomerDirectory.tsx`](CustomerDirectory.tsx): Registered and guest contacts share native directory filters and permission-aware grid controls.
- [`GuestContact.tsx`](GuestContact.tsx): Read-only checkout snapshots distinguish guest contacts from authenticated customer accounts.
- [`PersonalAgentsRoute.tsx`](PersonalAgentsRoute.tsx): Studio "Personal agents": the shop's registry of personal agents shoppers may link (OAuth clients with an optional required signature identity) and every shopper link with its scopes, approval mode and purchases; customer emails only with PII permission.
- [`customer-columns.tsx`](customer-columns.tsx): The columns of a customer list, shared by the customer directory and saved views.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`CustomersRoute.tsx`](CustomersRoute.tsx) adapt the Studio context to the area's views.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.

`CustomerCreate.tsx` creates a native CRM profile with atomic default addresses and a stable request key; it issues no credentials. The shared native customer picker is used by both manual orders and B2B. [Guide](../../../../../docs/admin-workflows.md).
