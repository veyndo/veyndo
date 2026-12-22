//! Extracted commerce policies; pure bool/u64 decisions used by native consumers.
pub fn discount_cap(total: u64, requested: u64) -> u64 {
    total.min(requested)
}
pub fn stock_admissible(stock: u64, quantity: u64) -> bool {
    quantity > 0 && quantity <= stock
}
/// An order holds at most what it ordered: what it already holds plus a new reservation stays within the ordered quantity.
pub fn reservation_admissible(ordered: u64, held: u64, requested: u64) -> bool {
    held <= ordered && requested > 0 && requested <= ordered.saturating_sub(held)
}
pub fn refund_admissible(captured: u64, refunded: u64, requested: u64) -> bool {
    refunded <= captured && requested > 0 && requested <= captured.saturating_sub(refunded)
}
/// Captures and in-flight reservations together cannot exceed the original authorization.
pub fn capture_admissible(authorized: u64, captured: u64, reserved: u64, requested: u64) -> bool {
    captured <= authorized
        && reserved <= authorized.saturating_sub(captured)
        && requested > 0
        && requested <= authorized.saturating_sub(captured).saturating_sub(reserved)
}
pub fn revision_admissible(current: u64, expected: u64) -> bool {
    current > 0 && current == expected
}
pub fn replay_admissible(same_cart: bool, cart_open: bool, same_fingerprint: bool) -> bool {
    same_cart && (!cart_open || same_fingerprint)
}
pub fn checkout_contact_admissible(
    simulated: bool,
    email_present: bool,
    billing_present: bool,
) -> bool {
    simulated || email_present && billing_present
}
pub fn checkout_review_admissible(
    revision_matches: bool,
    expected_total: u64,
    actual_total: u64,
    methods_confirmed: bool,
) -> bool {
    revision_matches && expected_total == actual_total && methods_confirmed
}
/// A quoted currency must be enabled, configured and have an admissible rate.
pub fn currency_context_admissible(enabled: bool, configured: bool, fresh: bool) -> bool {
    enabled && configured && fresh
}
// Supported explicit currency precision; larger scales must not overflow the decimal factor.
pub fn currency_scale_admissible(scale: u64) -> bool {
    scale <= 6
}
/// Cash change is bounded and nonnegative only under cashier authorization and a reviewed total.
pub fn pos_cash_admissible(authorized: bool, tender: u64, total: u64, reviewed: bool) -> bool {
    authorized && reviewed && total <= tender && tender <= 1000000000000
}
/// Spending cannot exceed a currency-bound unit budget, including existing allocations.
pub fn b2b_budget_admissible(limit: u64, spent: u64, requested: u64) -> bool {
    spent <= limit && requested <= limit.saturating_sub(spent)
}
/// An approval requires a different employee, current authority, pending state and exact revision.
pub fn b2b_approval_admissible(
    different: bool,
    authorized: bool,
    pending: bool,
    current: bool,
) -> bool {
    different && authorized && pending && current
}
/// An action binds a positive amount that a limited mandate still has left; an unlimited mandate has no sum to exceed.
pub fn mandate_budget_admissible(limited: bool, limit: u64, spent: u64, requested: u64) -> bool {
    requested > 0 && (!limited || spent <= limit && requested <= limit.saturating_sub(spent))
}
/// An approval counts once: someone else granted it for exactly this action, in time, and nothing has used it.
pub fn mandate_approval_admissible(
    other_person: bool,
    same_action: bool,
    granted: bool,
    in_time: bool,
    unused: bool,
) -> bool {
    other_person && same_action && granted && in_time && unused
}
pub fn pos_discount_admissible(
    actor: bool,
    currency: bool,
    reason: bool,
    minor: u64,
    goods: u64,
) -> bool {
    actor && currency && reason && minor <= goods
}
/// Source amounts are bounded; a zero rate cannot carry nonzero tax. No tax-law inference.
pub fn external_amount_admissible(gross: u64, tax: u64, rate: u64) -> bool {
    gross <= 1000000000000 && tax <= gross && rate <= 100000 && (rate != 0 || tax == 0)
}
/// Paid imports require a positive, exactly reconciled source total.
pub fn external_paid_total_admissible(paid: bool, calculated: u64, declared: u64) -> bool {
    paid && calculated > 0 && calculated == declared
}
pub fn admin_payment_admissible(is_admin: bool, manual: bool, simulated: bool) -> bool {
    !is_admin || manual || simulated
}
/// A signed offer is honoured only before it expires and only for the same cart, revision and total.
pub fn offer_honoured(
    expired: bool,
    same_cart: bool,
    same_revision: bool,
    same_total: bool,
) -> bool {
    !expired && same_cart && same_revision && same_total
}
/// The sum of two amounts in minor units; it never wraps around.
pub fn amount_sum(left: u64, right: u64) -> u64 {
    left.saturating_add(right)
}
/// The net part of a gross amount in minor units; it is never negative.
pub fn net_amount(gross: u64, tax: u64) -> u64 {
    gross.saturating_sub(tax)
}
/// The amount of `quantity` units at `unit` minor units each; it never wraps around.
pub fn line_total(unit: u64, quantity: u64) -> u64 {
    unit.saturating_mul(quantity)
}
/// `numerator / denominator` in whole minor units, rounded to the nearest one with halves
/// up (away from zero for a magnitude); a zero denominator counts as one.
pub fn rounded_quotient(numerator: u64, denominator: u64) -> u64 {
    numerator.saturating_add(denominator.max(1) / 2) / denominator.max(1)
}
