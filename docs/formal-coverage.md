# Proof coverage of the commerce domain functions

Generated from `proof/domain-inventory.json` by `scripts/formal/domain_inventory.py --write`;
`scripts/formal.py --check` fails when a function in `domain/` of `core`, `pricing`, `inventory`, `checkout`, `payments`, `orders` is in neither state below.

**binds-proved-rule** means the function decides through extracted, Lean-proved kernel rules; the input mapping around the call is reviewed Rust, not proved. **unproved** functions carry one of the reasons listed at the end. Nothing here proves SQL, HTTP or providers.

`components/core` has no `domain/` module; its functions are infrastructure (store, cache, HTTP limits) and are not counted here. A `domain/` module added to it is checked like the others.

Money runs on whole minor units (`Minor`, `Money`) and exact decimals and rationals (`Decimal`, `Ratio`); the calculator computes exactly and rounds each amount once, half away from zero, per currency exponent. JSON numbers cross one boundary conversion (`Decimal::from_wire`/`to_wire`). Proved and bound: line totals (`line_total`), rounding of a quotient to the minor unit (`rounded_quotient`, also the calculator's cash-interval rounding in `Rounding::price`), sums (`amount_sum`), net = gross - tax (`net_amount`), discount within its base (`discount_cap`), and the quote-total theorems over any list of lines.

| Component | Functions | Binds a proved rule | Unproved |
| --- | ---: | ---: | ---: |
| core | 0 | 0 | 0 |
| pricing | 126 | 9 | 117 |
| inventory | 10 | 1 | 9 |
| checkout | 42 | 3 | 39 |
| payments | 162 | 3 | 159 |
| orders | 198 | 5 | 193 |
| **all** | **538** | **21** | **517** |

## Functions that bind proved rules

| Function | Rules |
| --- | --- |
| `components/checkout/src/domain/admin_order.rs::admit_payment` | `admin_payment_admissible` |
| `components/checkout/src/domain/cart_quote.rs::quote_with` | `amount_sum`, `net_amount` |
| `components/checkout/src/domain/review_binding.rs::validate` | `checkout_review_admissible`, `revision_admissible` |
| `components/inventory/src/domain/lines.rs::InventoryLines::new` | `reservation_admissible` |
| `components/orders/src/domain/access_unlock.rs::paid` | `download_admissible` |
| `components/orders/src/domain/order_transitions.rs::payment` | `manual_payment_admissible` |
| `components/orders/src/domain/order_workflow.rs::admitted_edge` | `order_transition_admissible` |
| `components/orders/src/domain/order_workflow.rs::guard` | `cancellation_admissible`, `completion_admissible`, `order_edit_admissible` |
| `components/orders/src/domain/order_workflow.rs::workflow` | `delivery_split_admissible` |
| `components/payments/src/domain/receipt_guard.rs::receipt_matches` | `receipt_admissible` |
| `components/payments/src/domain/refunds.rs::checked_total` | `refund_admissible` |
| `components/payments/src/domain/state.rs::transition` | `payment_transition_admissible` |
| `components/pricing/src/domain/decimal.rs::quotient` | `rounded_quotient` |
| `components/pricing/src/domain/discount.rs::allocate` | `discount_cap` |
| `components/pricing/src/domain/external_order.rs::PaidOrder::validate` | `external_paid_total_admissible` |
| `components/pricing/src/domain/external_order.rs::SourceAmount::valid` | `external_amount_admissible` |
| `components/pricing/src/domain/money.rs::Currency::new` | `currency_scale_admissible` |
| `components/pricing/src/domain/money.rs::Minor::times` | `line_total` |
| `components/pricing/src/domain/money.rs::unsigned_sum` | `amount_sum` |
| `components/pricing/src/domain/pricing.rs::Rounding::price` | `line_total`, `rounded_quotient` |
| `components/pricing/src/domain/quote.rs::QuoteTotals::new` | `net_amount` |

## Unproved functions by reason

### money-representation (64)

Money representation and exact arithmetic outside the bool/u64 subset: minor-unit types, decimal parsing and text, exact rationals in i128, the exact calculator's rule mix, the wire conversion of JSON numbers. Rounding, products and sums inside it are the proved rules; the rest is unit and property tested.

- `components/checkout/src/domain/cart_quote.rs`: `configuration_price`
- `components/checkout/src/domain/tax_lines.rs`: `tax_products`
- `components/orders/src/domain/returns.rs`: `paid_for`, `price_left`, `price_of`
- `components/orders/src/domain/shown_facts.rs`: `Price::stated`
- `components/payments/src/domain/amounts.rs`: `format_amount`, `parse_amount`
- `components/payments/src/domain/payouts.rs`: `decimal`
- `components/payments/src/domain/refunds.rs`: `used`
- `components/payments/src/domain/settlements.rs`: `captured`
- `components/pricing/src/domain/decimal.rs`: `Decimal::checked_add`, `Decimal::cmp`, `Decimal::deserialize`, `Decimal::eq`, `Decimal::fmt`, `Decimal::from_wire`, `Decimal::normalized`, `Decimal::parse`, `Decimal::partial_cmp`, `Decimal::serialize`, `Decimal::text`, `Decimal::to_wire`, `Ratio::abs`, `Ratio::checked_add`, `Ratio::checked_div`, `Ratio::checked_mul`, `Ratio::checked_sub`, `Ratio::cmp`, `Ratio::deserialize`, `Ratio::negated`, `Ratio::new`, `Ratio::partial_cmp`, `Ratio::reduced`, `Ratio::rounded`, `Ratio::significant`, `Ratio::significant_away`, `Ratio::significant_with`, `gcd`, `power`, `wide`
- `components/pricing/src/domain/money.rs`: `Currency::factor`, `Minor::decimal`, `Minor::from_decimal`, `Minor::from_unsigned`, `Minor::ratio`, `Minor::serialize`, `Minor::significant`, `Minor::unsigned`, `Money::checked_add`, `Money::decimal`, `Money::from_decimal`, `Money::new`, `Money::parse`, `Money::rounded`
- `components/pricing/src/domain/pricing.rs`: `Rounding::new`, `Rounding::plain`, `calculate`, `merged_rules`, `percent`, `proportional_tax_rules`
- `components/pricing/src/domain/quote.rs`: `LinePriceUpdate::new`, `QuoteTax::at_scale`, `QuoteTotals::of_lines`

### document-shape (68)

Reads, writes or projects JSON/serde documents; data mapping, not a decision rule.

- `components/checkout/src/domain/admin_order.rs`: `order`
- `components/checkout/src/domain/cart_quote.rs`: `explain_quote`, `quote`
- `components/checkout/src/domain/draft_selection.rs`: `DraftSelection::from_cart_and_order`, `deserialize_minor_opt`
- `components/checkout/src/domain/quote_view.rs`: `QuoteView::first_line`, `QuoteView::method`, `digital`, `flags`, `quote_view`
- `components/orders/src/domain/company_model.rs`: `order_prefix`, `public`, `resolve`
- `components/orders/src/domain/goods_back.rs`: `named`, `offer`, `sellable`
- `components/orders/src/domain/import_product.rs`: `projection`
- `components/orders/src/domain/import_relations.rs`: `identity`, `product`
- `components/orders/src/domain/kernel_steps.rs`: `LineKind::line`, `chain`, `order_blueprint`
- `components/orders/src/domain/older_orders.rs`: `state`, `unstated`
- `components/orders/src/domain/open_obligations.rs`: `describe`
- `components/orders/src/domain/order_fields.rs`: `order_fields`
- `components/orders/src/domain/order_patches.rs`: `TrackingUrl::of`, `strip_cart_token`
- `components/orders/src/domain/order_workflow.rs`: `WorkflowOrder::deliveries`, `coming_back`
- `components/orders/src/domain/returns.rs`: `agreed_parcels`, `by_line`, `put_back`, `read`, `returns`, `sold_lines`, `store`, `withhold`
- `components/orders/src/domain/shown_facts.rs`: `Payment::settled`, `Shown::settles`, `parcels`, `shown`
- `components/payments/src/domain/attempt.rs`: `Attempt::ctx`, `context_of`
- `components/payments/src/domain/dispute_evidence.rs`: `suggest`
- `components/payments/src/domain/disputes.rs`: `answered`, `reported`
- `components/payments/src/domain/instructions.rs`: `snapshot`
- `components/payments/src/domain/mandate.rs`: `compact`, `detached`, `jcs`, `merchant_signing_input`, `terms`, `unsigned`
- `components/payments/src/domain/money_moves.rs`: `captures`, `receipts`
- `components/payments/src/domain/receipt_ref.rs`: `reference`
- `components/payments/src/domain/renewals.rs`: `attempt_context`, `order`, `ordered_products`, `renewed`
- `components/payments/src/domain/risk.rs`: `facts`, `receipt_signals`
- `components/payments/src/domain/settlements.rs`: `summary`
- `components/payments/src/domain/subscriptions.rs`: `AgreedPlan::recorded`
- `components/payments/src/domain/unclear.rs`: `Asked::question`
- `components/pricing/src/domain/catalog.rs`: `public_extra`
- `components/pricing/src/domain/quote.rs`: `QuoteTax::from`

### text-and-locale (19)

Text, labels, locale or formatting; no commerce invariant to prove.

- `components/checkout/src/domain/cart_quote.rs`: `line_label`
- `components/orders/src/domain/company_model.rs`: `address`, `default_order_prefix`, `order_number`
- `components/orders/src/domain/entitlements.rs`: `right_of_line`
- `components/orders/src/domain/import_product.rs`: `text`
- `components/orders/src/domain/kernel_steps.rs`: `LineKind::place`
- `components/orders/src/domain/open_obligations.rs`: `is_unfinished`, `refusal`
- `components/orders/src/domain/order_machine.rs`: `labels`
- `components/orders/src/domain/receipt_terms.rs`: `written`
- `components/orders/src/domain/sold_parts.rs`: `DeliveryDays::booked`
- `components/payments/src/domain/diagnostics.rs`: `code`, `response`
- `components/payments/src/domain/dispute_evidence.rs`: `clip`, `text`
- `components/payments/src/domain/payouts.rs`: `field`, `order_of_split`
- `components/pricing/src/domain/validation.rs`: `ValidationError::fmt`

### rendering (13)

Renders documents (receipt text or PDF); output layout, not a decision rule.

- `components/orders/src/domain/logo_image.rs`: `normalize`
- `components/orders/src/domain/receipt_instructions.rs`: `lines`
- `components/orders/src/domain/receipt_pdf.rs`: `render`, `winansi`, `wrapped`
- `components/orders/src/domain/receipt_terms.rs`: `line`
- `components/orders/src/domain/receipt_text.rs`: `lines`, `pos_message`, `positions`, `seller_details`, `text`, `totals`
- `components/payments/src/domain/payouts.rs`: `csv`

### validation-of-strings (48)

Validates identifiers, URLs, names or other strings and collections; outside the bool/u64 subset, covered by unit and HTTP tests.

- `components/checkout/src/domain/session_review.rs`: `key`
- `components/inventory/src/domain/supply.rs`: `Config::validate`
- `components/orders/src/domain/company_model.rs`: `valid_order_prefix`, `validate`
- `components/orders/src/domain/returns.rs`: `named`, `named_once`
- `components/payments/src/domain/amounts.rs`: `wire_currency`
- `components/payments/src/domain/details_model.rs`: `Amount::validate`, `Details::validate`, `date`, `status`
- `components/payments/src/domain/disputes.rs`: `Evidence::validate`, `Reported::validate`, `date`, `opaque`, `timestamp`, `within`
- `components/payments/src/domain/instructions.rs`: `Instructions::validate`, `validated`
- `components/payments/src/domain/payouts.rs`: `Balance::validate`, `Payout::validate`, `SettlementSplit::validate`, `currency`, `time`
- `components/payments/src/domain/return_urls.rs`: `build`, `urls`
- `components/payments/src/domain/risk.rs`: `Decision::parse`, `Policy::validate`, `app_id`, `code`, `condition`, `reasons`, `reference`, `score_of`
- `components/payments/src/domain/service_config.rs`: `approval_transport`, `approval_url`, `validate_service`
- `components/payments/src/domain/subscriptions.rs`: `Plan::validate`, `decline`
- `components/pricing/src/domain/customer/address.rs`: `Address::validate`
- `components/pricing/src/domain/customer/contact.rs`: `Contact::validate`, `valid_birthday`
- `components/pricing/src/domain/offer.rs`: `ChargeKind::validate`, `CommitmentKind::validate`, `OfferLineRef::validate`, `SubjectRef::validate`, `TermWindow::validate`
- `components/pricing/src/domain/provenance.rs`: `PriceExplanation::validate`

### decision-outside-subset (176)

A pure decision over strings, enums or collections that the bool/u64 extractor cannot express; reviewed and unit tested, not extracted.

- `components/checkout/src/domain/buyer.rs`: `acting_actor`, `economic_party`
- `components/checkout/src/domain/cart_quote.rs`: `normalized_quantity`
- `components/checkout/src/domain/session_payment.rs`: `attempt`, `has_saved_funding`, `provider`, `test_environment`
- `components/checkout/src/domain/session_review.rs`: `Review::admit_cart`, `Review::check_prepared_payment`, `Review::check_quote`, `Review::check_replay`, `receipt`
- `components/checkout/src/domain/tax_lines.rs`: `conditional`, `taxed_alike`
- `components/checkout/src/domain/travel.rs`: `counted`, `decided`, `invoiced`, `journeys`, `requires_shipping`, `taxed`, `travels`, `undelivered`
- `components/inventory/src/domain/allocations.rs`: `CapacityPool::available_for`, `CapacityPool::reserve`, `CapacityPool::transition`
- `components/inventory/src/domain/reorder.rs`: `admit`, `within_ceiling`
- `components/orders/src/domain/access_unlock.rs`: `ended`, `unlocks`
- `components/orders/src/domain/entitlements.rs`: `Entitlement::activate_on_payment`, `Entitlement::grant_pending`, `Entitlement::is_valid_at`, `Entitlement::redeem`, `Entitlement::renew`, `Entitlement::revoke`
- `components/orders/src/domain/goods_back.rs`: `refunds`
- `components/orders/src/domain/kernel_steps.rs`: `LineKind::next_index`, `LineKind::of_commitment`, `LineKind::of_fulfilment`, `LineKind::of_obligation`, `LineKind::of_step`, `delivery_lines`, `is_start_of_loan`, `settled_by_word`
- `components/orders/src/domain/obligations.rs`: `Obligation::cancel_or_reverse`, `Obligation::record_fulfilment`
- `components/orders/src/domain/older_orders.rs`: `delivered`, `travels_or_waits`
- `components/orders/src/domain/order_machine.rs`: `OrderMachine::validate`
- `components/orders/src/domain/order_transitions.rs`: `CounterSale::paid`, `CounterSale::was_paid`, `can_be_handed_over`, `cancellation_blocker`, `delivery`, `fulfillment_blocker`, `paid_at_register`, `take_along`, `waiting`
- `components/orders/src/domain/order_workflow.rs`: `WorkflowDelivery::settled`, `WorkflowOrder::external`, `external`, `finishes`, `may_change`, `open_way`, `settles_payment`, `terminal`
- `components/orders/src/domain/receipt_text.rs`: `packed`
- `components/orders/src/domain/reconciliation.rs`: `ReconciliationPlan::evaluate`
- `components/orders/src/domain/record_steps.rs`: `access_after`, `has_use_left`, `is_valid_at`, `rental_after`
- `components/orders/src/domain/rentals.rs`: `RentalLifecycle::hand_over`, `RentalLifecycle::inspect_and_release`, `RentalLifecycle::record_return`, `RentalLifecycle::resource_available`
- `components/orders/src/domain/returns.rs`: `accepted_again`, `at_home`, `bring_back`, `coming_of`, `drained`, `elsewhere`, `given_back`, `is_shipped`, `kept_contract`, `never_travels`, `of_a_part`, `out_by_parcel`, `promised`, `receive`, `restock`, `settled_parcel`, `still_out`, `sums`, `take`, `take_from`, `total`, `under_contract`, `unshipped`, `wholly_withdrawn`, `with_buyer`, `withdrawn_articles`, `without_goods`
- `components/orders/src/domain/shown_facts.rs`: `over`
- `components/orders/src/domain/sold_parts.rs`: `needed_at`, `time_of`
- `components/payments/src/domain/agent_policy.rs`: `decide`, `effective`
- `components/payments/src/domain/attempt.rs`: `AttemptContext::accepts_credential`, `AttemptContext::can`
- `components/payments/src/domain/capture_intent.rs`: `intent`
- `components/payments/src/domain/delegated.rs`: `admit`, `check_echo`
- `components/payments/src/domain/disputes.rs`: `event_kind`, `needs_response`, `rank`, `terminal`, `transition`
- `components/payments/src/domain/instructions.rs`: `admit`
- `components/payments/src/domain/mandate.rs`: `check_payment_mandate`, `disclose`, `first_use`, `verified`, `verify_checkout_mandate`, `verify_merchant_authorization`
- `components/payments/src/domain/money_moves.rs`: `added`, `moved`
- `components/payments/src/domain/payouts.rs`: `BeneficiaryShare::is_of_the_shop`, `BeneficiaryShare::is_paid_out`, `Course::is_released`, `SettlementSplit::after_refund`, `SettlementSplit::after_repayment`, `SettlementSplit::is_paid`, `SettlementSplit::owed_back_after`, `SettlementSplit::payout`, `SettlementSplit::refunded_parts`, `SettlementSplit::release_payout`, `SettlementSplit::split_refund`, `SettlementSplit::standings`
- `components/payments/src/domain/receipt_ref.rs`: `ProviderReceipt::confirmed`, `identity`, `is`
- `components/payments/src/domain/refunds.rs`: `capture`
- `components/payments/src/domain/risk.rs`: `combine`, `decline_action`, `hits`, `holds`, `provider_decision`, `score`, `verdict`
- `components/payments/src/domain/settlements.rs`: `closed`, `multi`
- `components/payments/src/domain/subscriptions.rs`: `advance`, `command`, `entitlement_directive`, `exhausted`, `last_day`, `outcome`, `retry_at`
- `components/payments/src/domain/unclear.rs`: `absent`, `by_state`, `heard`, `known`, `moves_money`, `next`, `read`, `unknown_to_provider`
- `components/pricing/src/domain/cart.rs`: `Item::requires_stock_reservation`
- `components/pricing/src/domain/context.rs`: `language_chain`, `select_tier`
- `components/pricing/src/domain/metering.rs`: `UsagePeriodLedger::close`, `UsagePeriodLedger::record`
- `components/pricing/src/domain/offer.rs`: `CommitmentKind::requires_stock_reservation`, `CommitmentKind::requires_term_window`, `CommitmentKind::travels`, `OfferLineRef::requires_stock_reservation`

### constructor-or-accessor (84)

Builds or reads a value without a decision of its own.

- `components/checkout/src/domain/buyer.rs`: `account`
- `components/checkout/src/domain/cart_quote.rs`: `parts`
- `components/checkout/src/domain/session_review.rs`: `Review::session`
- `components/inventory/src/domain/allocations.rs`: `CapacityPool::new`
- `components/inventory/src/domain/lines.rs`: `InventoryLines::ids`, `InventoryLines::quantities`
- `components/orders/src/domain/kernel_ledger.rs`: `OrderLedgerEvent::amount_minor`, `OrderLedgerEvent::unit`, `cash_account`, `disputed_account`, `receivable_account`, `revenue_account`
- `components/orders/src/domain/kernel_steps.rs`: `LineKind::closing_step`, `LineKind::composed_type`, `LineKind::line_name`, `LineKind::opening_step`, `line_of`, `start_of_loan`, `step`
- `components/orders/src/domain/obligations.rs`: `FulfilmentKind::from`, `Obligation::from_items`
- `components/orders/src/domain/rentals.rs`: `RentalLifecycle::new`
- `components/orders/src/domain/returns.rs`: `Line::article`, `Return::beside_the_contract`, `Return::pieces`, `Return::received`, `Return::sellable`, `in_parcels`, `listed`
- `components/orders/src/domain/sold_parts.rs`: `DeliveryDays::counted`, `OfferPart::of`, `OfferTerms::name`, `OfferTerms::usage`, `booked`, `booked_with`
- `components/payments/src/domain/agent_policy.rs`: `Policy::default`
- `components/payments/src/domain/delegated.rs`: `Presented::of`, `digest`
- `components/payments/src/domain/disputes.rs`: `Evidence::is_empty`
- `components/payments/src/domain/payouts.rs`: `standard`, `use_reference`
- `components/payments/src/domain/risk.rs`: `Decision::as_str`, `failed`
- `components/payments/src/domain/settlements.rs`: `ObligationLedger::from_attempt`
- `components/payments/src/domain/subscriptions.rs`: `cancelled`, `one`, `retries`, `yes`
- `components/pricing/src/domain/cart.rs`: `Item::resolved_subject`, `default_channel`
- `components/pricing/src/domain/customer/mod.rs`: `country_default`
- `components/pricing/src/domain/decimal.rs`: `Decimal::integer`, `Decimal::is_zero`, `Decimal::new`, `Decimal::ratio`, `Decimal::scale`, `Decimal::units`, `Ratio::denominator`, `Ratio::integer`, `Ratio::is_negative`, `Ratio::is_zero`, `Ratio::numerator`
- `components/pricing/src/domain/metering.rs`: `UsagePeriodLedger::new`
- `components/pricing/src/domain/money.rs`: `Currency::code`, `Currency::eur`, `Currency::scale`, `Currency::try_from`, `Minor::minor`, `Minor::new`, `Minor::same_scale`, `Minor::scale`, `Minor::zero`, `Money::amount`, `Money::currency`, `Money::minor`
- `components/pricing/src/domain/offer.rs`: `SubjectRef::catalog_product`, `SubjectRef::external`, `SubjectRef::is_external`
- `components/pricing/src/domain/pricing.rs`: `PriceInput::default`, `decimals`, `hundred`, `interval`, `yes`
- `components/pricing/src/domain/validation.rs`: `ValidationError::new`

### catalogue-data (12)

Returns fixed catalogue data (states, providers, schema); reviewed data, no rule.

- `components/orders/src/domain/creation_schema.rs`: `schema`
- `components/orders/src/domain/kernel_ledger.rs`: `OrderLedgerEvent::name`
- `components/orders/src/domain/kernel_steps.rs`: `LineKind::commitment`, `LineKind::name`, `LineKind::steps`
- `components/orders/src/domain/order_machine.rs`: `default_machine`
- `components/payments/src/domain/risk.rs`: `Policy::default`, `Thresholds::default`, `day`, `review`, `yes`
- `components/payments/src/domain/state.rs`: `code`

### signed-arithmetic (33)

Signed (i64) quantity or amount arithmetic outside the u64 subset; unit tested.

- `components/orders/src/domain/access_unlock.rs`: `costs_something`, `holds_the_rest`
- `components/orders/src/domain/kernel_ledger.rs`: `OrderLedgerEvent::legs`, `paid_minor`
- `components/orders/src/domain/obligations.rs`: `Obligation::remaining_quantity`
- `components/orders/src/domain/order_transitions.rs`: `refund`
- `components/orders/src/domain/order_workflow.rs`: `paid_back`, `refundable_minor`, `waived`
- `components/orders/src/domain/record_steps.rs`: `time_from_start`
- `components/orders/src/domain/refund_shares.rs`: `refunded_by_loss`, `shares`
- `components/orders/src/domain/returns.rs`: `Return::value_minor`, `credited_minor`, `divide`, `returned_minor`
- `components/payments/src/domain/disputes.rs`: `held`, `refundable`
- `components/payments/src/domain/payouts.rs`: `Course::owed_to`, `SettlementSplit::by_bps`, `Transaction::validate`, `totals`
- `components/payments/src/domain/settlements.rs`: `ObligationLedger::authorized_hold_minor`, `ObligationLedger::open_balance_minor`, `state`
- `components/payments/src/domain/unclear.rs`: `wait`
- `components/pricing/src/domain/context.rs`: `fix_quantity`
- `components/pricing/src/domain/money.rs`: `Minor::at_scale`, `Minor::checked_add`, `Minor::checked_sub`, `Minor::sum`
- `components/pricing/src/domain/offer.rs`: `TermWindow::duration_secs`
- `components/pricing/src/domain/provenance.rs`: `PriceExplanation::metered_estimate_minor`

## Notes on single functions

- `components/checkout/src/domain/cart_quote.rs::quote_with`: Line totals are the calculator's proved line_total in whole minor units; the quote adds them with amount_sum and splits net and tax with net_amount. The Lean quote-total theorems state these sums for any list of lines.
- `components/checkout/src/domain/tax_lines.rs::tax_products`: The net-preserving rate factor (100 + rate) / (100 + product rate) is exact; a converted snapshot price is kept at fifteen significant digits so its binary64 number reads back as that decimal.
- `components/inventory/src/domain/lines.rs::InventoryLines::new`: The new order holds nothing yet (held = 0); the reservation run theorems cover any later reserve/release sequence gated by the same rule.
- `components/orders/src/domain/goods_back.rs::offer`: The steps shown at an order. Each step is checked again by the function that runs it.
- `components/orders/src/domain/kernel_steps.rs::is_start_of_loan`: String comparison of the name of a step.
- `components/orders/src/domain/order_machine.rs::OrderMachine::validate`: Graph validation of a configured machine (identifiers, labels, no edge out of a terminal state, reachability). The order run theorems do not rely on it: admitted_edge rechecks the listed target and the terminal source.
- `components/orders/src/domain/order_transitions.rs::delivery`: Delivery state strings; terminal orders are refused before it runs by guard (order_edit_admissible).
- `components/orders/src/domain/order_transitions.rs::paid_at_register`: Payment state and provider strings of a register sale.
- `components/orders/src/domain/order_transitions.rs::take_along`: Payment and delivery state strings of a register sale; the parcels that wait become delivered.
- `components/orders/src/domain/order_workflow.rs::finishes`: String membership; it selects the targets the proved completion_admissible decides.
- `components/orders/src/domain/order_workflow.rs::may_change`: Reads two rights of the request; the workspace_roles and modular_commerce_p03 suites fail without it.
- `components/orders/src/domain/order_workflow.rs::open_way`: Shortest way over the steps of the lifecycle; admitted_edge (order_transition_admissible) admits each step, and the change itself asks again.
- `components/orders/src/domain/order_workflow.rs::terminal`: String membership; its result is the terminal input of the proved order_edit_admissible and order_transition_admissible.
- `components/orders/src/domain/returns.rs::bring_back`: Counts pieces per article and parcel with saturating or checked subtraction; unit tested.
- `components/orders/src/domain/returns.rs::restock`: One decision per return: the entry must still be undecided, and no more pieces than came back.
- `components/payments/src/domain/payouts.rs::BeneficiaryShare::is_of_the_shop`: String comparison of the role of a share.
- `components/payments/src/domain/payouts.rs::BeneficiaryShare::is_paid_out`: String comparison of the role of a share and a positive amount.
- `components/payments/src/domain/payouts.rs::Course::is_released`: Whether a party is in the list of those who were paid.
- `components/payments/src/domain/payouts.rs::Course::owed_to`: A debt below zero read the other way round.
- `components/payments/src/domain/payouts.rs::SettlementSplit::after_repayment`: A repayment above zero and at most what the partner owes; unit tested, and the suite modular_commerce_p03 sends two at once.
- `components/payments/src/domain/payouts.rs::SettlementSplit::by_bps`: Shares in 1/10000 of an amount, each rounded down in i128; the shop keeps the rest. The sum is checked by SettlementSplit::validate, which is unit tested.
- `components/pricing/src/domain/decimal.rs::Decimal::from_wire`: The one boundary conversion from a JSON number: the shortest decimal that reads back as the number (Rust f64 display digits); unit and property tested.
- `components/pricing/src/domain/decimal.rs::quotient`: Refuses operands outside the rule's range instead of letting it saturate; Ratio::rounded rounds every exact amount into minor units through it.
- `components/pricing/src/domain/discount.rs::allocate`: The cap is proved; the proportional integer allocation loop and its rounding are unit tested, not proved.
- `components/pricing/src/domain/money.rs::Minor::times`: Sign and overflow refusal around the proved product; the calculator's line totals and every quantity multiplication of a minor amount use it.
- `components/pricing/src/domain/money.rs::unsigned_sum`: Refuses an overflowing sum instead of letting the proved sum saturate.
- `components/pricing/src/domain/pricing.rs::Rounding::plain`: One rounding to the precision through Ratio::rounded, i.e. the proved rounded_quotient (bound in decimal.rs::quotient).
- `components/pricing/src/domain/pricing.rs::Rounding::price`: Cash rounding in whole minor units: rounded_quotient of the amount by the interval, times the interval by line_total (Lean cash_round_nearest_multiple); operands outside the rules' range are refused. The plain rounding before it is Rounding::plain.
- `components/pricing/src/domain/pricing.rs::calculate`: Exact Ratio arithmetic over decimals and rationals; every amount is rounded once, half away from zero, through Rounding::plain (proved rounded_quotient) and Rounding::price (proved rounded_quotient and line_total), the line total is the proved line_total (Minor::times). The rule mix and gross/net mapping are property tested (tests/properties.rs, tests/decimal_ties.rs), not extracted.
- `components/pricing/src/domain/quote.rs::LinePriceUpdate::new`: The unit price is total / quantity rounded once through Ratio::rounded (proved rounded_quotient).
- `components/pricing/src/domain/quote.rs::QuoteTotals::new`: Net quotes add the tax with the proved sum (through unsigned_sum), gross quotes take the proved net; negative amounts are refused.
