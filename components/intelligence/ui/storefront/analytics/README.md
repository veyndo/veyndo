# Storefront analytics composition

The host imports the consent-aware [Google Analytics app interface](../../../../../extensions/apps/google-analytics/storefront/ShopAnalytics.tsx). Its implementation and provider code live together in the app package. The shared SDK contract is `extensions/sdk/analytics.js` with `extensions/sdk/analytics.d.ts`.

Cross-system consent, storefront and checkout tests are in `frontend/tests/unit/`; see [testing](../../../../../docs/testing.md).
