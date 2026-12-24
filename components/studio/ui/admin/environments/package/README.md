# admin/environments/package

Pack the business of the shop as files, and take the signed package of another installation over into a sandbox. The rules are in [business packages](../../../../../../docs/business-package.md).

## Modules

- [`BusinessPackages.tsx`](BusinessPackages.tsx): The card on the environments page with both directions and what the shop took over.
- [`PackBusiness.tsx`](PackBusiness.tsx), [`PackedUnits.tsx`](PackedUnits.tsx): Name the business, look at every part, decide each open place and download the files.
- [`TakeBusiness.tsx`](TakeBusiness.tsx), [`PackageReview.tsx`](PackageReview.tsx): Read the files, check them against a sandbox, approve permissions, contracts, page sources, prices and addresses, and import.
- [`BroughtPages.tsx`](BroughtPages.tsx): The Glass pages a business brought into the shop, with their sources, build, measurement and the step that puts them online.
- [`ContractFields.tsx`](ContractFields.tsx): The contract of an app value by value, on both sides.
- [`ArrivingParts.tsx`](ArrivingParts.tsx): What becomes of each part in a shop that has some of the business already, with a choice at every place both sides changed.
- [`zip.ts`](zip.ts), [`package-files.ts`](package-files.ts): Write and read archives in the browser, and find the files of one package in them.
- [`package-model.ts`](package-model.ts), [`package-i18n.ts`](package-i18n.ts): The answers of the server and the vocabulary in four languages.

## Verification

The suite `business_package_screens` packs and takes over a business through this screen in Chromium, `business_upgrade_screens` its next versions. `business_package` and `business_upgrade` cover the rules of the server. `frontend/tests/unit/business-packages.test.tsx` covers the parts of the browser.
