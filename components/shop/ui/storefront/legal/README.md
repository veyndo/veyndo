# Responsibilities

PrivacyProvider validates server receipts, supplies the policy through `frontend/src/shared/legal/legal-policy.ts` and controls a keyboard-accessible consent dialog. CheckoutLegal supplies an explicit acknowledgement committed immediately before purchase. LegalDocument renders escaped inherited shop documents and ConsumerRequestForm captures two-step declarations without granting access to an order. ConfirmErasure is the page behind the link of an erasure mail; it erases a guest only after a click.

Regression coverage: frontend/tests/unit/legal-privacy.test.tsx and scripts/legal_privacy.py; connected provider tests in scripts/email_tests.py. See docs/european-operation.md for legal sources, configuration and proof limits.
