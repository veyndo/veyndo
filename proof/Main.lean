import Commerce.Generated
import Lean.Data.Json
open Lean CommerceKernel

def evalRequest (j : Json) : Except String Json := do
  let name ← (j.getObjVal? "function") >>= Json.getStr?
  let args ← j.getObjVal? "args"
  match name with
  | "scope_admissible" => pure (toJson (scope_admissible ((← (args.getObjVal? "authenticated") >>= Json.getBool?)) ((← (args.getObjVal? "known_scope") >>= Json.getBool?)) ((← (args.getObjVal? "owner") >>= Json.getBool?)) ((← (args.getObjVal? "explicit") >>= Json.getBool?)) ((← (args.getObjVal? "explicit_grant") >>= Json.getBool?)) ((← (args.getObjVal? "default_grant") >>= Json.getBool?))))
  | "platform_admissible" => pure (toJson (platform_admissible ((← (args.getObjVal? "personal") >>= Json.getBool?)) ((← (args.getObjVal? "granted") >>= Json.getBool?)) ((← (args.getObjVal? "active") >>= Json.getBool?))))
  | "shop_request_admissible" => pure (toJson (shop_request_admissible ((← (args.getObjVal? "active") >>= Json.getBool?)) ((← (args.getObjVal? "paused") >>= Json.getBool?)) ((← (args.getObjVal? "read_only") >>= Json.getBool?)) ((← (args.getObjVal? "settlement") >>= Json.getBool?))))
  | "consent_admissible" => pure (toJson (consent_admissible ((← (args.getObjVal? "enabled") >>= Json.getBool?)) ((← (args.getObjVal? "current") >>= Json.getBool?)) ((← (args.getObjVal? "fresh") >>= Json.getBool?)) ((← (args.getObjVal? "chosen") >>= Json.getBool?))))
  | "legal_checkout_admissible" => pure (toJson (legal_checkout_admissible ((← (args.getObjVal? "strict") >>= Json.getBool?)) ((← (args.getObjVal? "current") >>= Json.getBool?)) ((← (args.getObjVal? "accepted") >>= Json.getBool?)) ((← (args.getObjVal? "digital") >>= Json.getBool?)) ((← (args.getObjVal? "immediate") >>= Json.getBool?))))
  | "channel_access_admissible" => pure (toJson (channel_access_admissible ((← (args.getObjVal? "active") >>= Json.getBool?)) ((← (args.getObjVal? "is_private") >>= Json.getBool?)) ((← (args.getObjVal? "merchant") >>= Json.getBool?)) ((← (args.getObjVal? "preview") >>= Json.getBool?)) ((← (args.getObjVal? "mutating") >>= Json.getBool?))))
  | "native_asset_bypass" => pure (toJson (native_asset_bypass ((← (args.getObjVal? "native_asset") >>= Json.getBool?)) ((← (args.getObjVal? "hosted") >>= Json.getBool?))))
  | "auth_factor_admissible" => pure (toJson (auth_factor_admissible ((← (args.getObjVal? "required") >>= Json.getBool?)) ((← (args.getObjVal? "verified") >>= Json.getBool?))))
  | "persistent_key_admissible" => pure (toJson (persistent_key_admissible ((← (args.getObjVal? "personal") >>= Json.getBool?)) ((← (args.getObjVal? "administrator") >>= Json.getBool?))))
  | "merchant_scope_admissible" => pure (toJson (merchant_scope_admissible ((← (args.getObjVal? "has_credential") >>= Json.getBool?)) ((← (args.getObjVal? "same_shop") >>= Json.getBool?))))
  | "workspace_length_admissible" => pure (toJson (workspace_length_admissible ((← (args.getObjVal? "length") >>= Json.getNat?))))
  | "planning_request_admissible" => pure (toJson (planning_request_admissible ((← (args.getObjVal? "read_only") >>= Json.getBool?)) ((← (args.getObjVal? "planning_post") >>= Json.getBool?))))
  | "agent_preview_admissible" => pure (toJson (agent_preview_admissible ((← (args.getObjVal? "active") >>= Json.getBool?)) ((← (args.getObjVal? "private_preview") >>= Json.getBool?)) ((← (args.getObjVal? "personal") >>= Json.getBool?)) ((← (args.getObjVal? "same_owner") >>= Json.getBool?)) ((← (args.getObjVal? "current") >>= Json.getBool?))))
  | "decision_admissible" => pure (toJson (decision_admissible ((← (args.getObjVal? "context") >>= Json.getBool?)) ((← (args.getObjVal? "versions") >>= Json.getBool?)) ((← (args.getObjVal? "identical") >>= Json.getBool?)) ((← (args.getObjVal? "complete") >>= Json.getBool?)) ((← (args.getObjVal? "satisfied") >>= Json.getBool?))))
  | "delegation_admissible" => pure (toJson (delegation_admissible ((← (args.getObjVal? "contained") >>= Json.getBool?)) ((← (args.getObjVal? "ceiling") >>= Json.getNat?)) ((← (args.getObjVal? "reserved") >>= Json.getNat?)) ((← (args.getObjVal? "requested") >>= Json.getNat?))))
  | "app_flow_admissible" => pure (toJson (app_flow_admissible ((← (args.getObjVal? "allowed") >>= Json.getBool?)) ((← (args.getObjVal? "read_only") >>= Json.getBool?)) ((← (args.getObjVal? "is_public") >>= Json.getBool?))))
  | "app_read_admissible" => pure (toJson (app_read_admissible ((← (args.getObjVal? "read_only") >>= Json.getBool?)) ((← (args.getObjVal? "mutating") >>= Json.getBool?))))
  | "app_review_admissible" => pure (toJson (app_review_admissible ((← (args.getObjVal? "distinct") >>= Json.getBool?)) ((← (args.getObjVal? "not_future") >>= Json.getBool?)) ((← (args.getObjVal? "age") >>= Json.getNat?))))
  | "app_tool_admissible" => pure (toJson (app_tool_admissible ((← (args.getObjVal? "enabled") >>= Json.getBool?)) ((← (args.getObjVal? "authorized") >>= Json.getBool?))))
  | "app_core_reference_admissible" => pure (toJson (app_core_reference_admissible ((← (args.getObjVal? "product") >>= Json.getBool?)) ((← (args.getObjVal? "private_data") >>= Json.getBool?))))
  | "app_service_transport_admissible" => pure (toJson (app_service_transport_admissible ((← (args.getObjVal? "clean_url") >>= Json.getBool?)) ((← (args.getObjVal? "https") >>= Json.getBool?)) ((← (args.getObjVal? "http") >>= Json.getBool?)) ((← (args.getObjVal? "loopback") >>= Json.getBool?)) ((← (args.getObjVal? "private_origin") >>= Json.getBool?))))
  | "app_package_authorized" => pure (toJson (app_package_authorized ((← (args.getObjVal? "pinned") >>= Json.getBool?)) ((← (args.getObjVal? "bundled") >>= Json.getBool?))))
  | "wasm_resources_admissible" => pure (toJson (wasm_resources_admissible ((← (args.getObjVal? "tables") >>= Json.getNat?)) ((← (args.getObjVal? "memories") >>= Json.getNat?)) ((← (args.getObjVal? "elements") >>= Json.getNat?)) ((← (args.getObjVal? "pages") >>= Json.getNat?))))
  | "app_surface_admissible" => pure (toJson (app_surface_admissible ((← (args.getObjVal? "current_package") >>= Json.getBool?)) ((← (args.getObjVal? "allowed_action") >>= Json.getBool?))))
  | "app_callback_admissible" => pure (toJson (app_callback_admissible ((← (args.getObjVal? "capability") >>= Json.getBool?)) ((← (args.getObjVal? "current_role") >>= Json.getBool?))))
  | "app_submission_admissible" => pure (toJson (app_submission_admissible ((← (args.getObjVal? "private_inbox") >>= Json.getBool?)) ((← (args.getObjVal? "live_scope") >>= Json.getBool?)) ((← (args.getObjVal? "current_cart") >>= Json.getBool?))))
  | "app_configuration_release_admissible" => pure (toJson (app_configuration_release_admissible ((← (args.getObjVal? "extension") >>= Json.getBool?)) ((← (args.getObjVal? "product") >>= Json.getBool?)) ((← (args.getObjVal? "company") >>= Json.getBool?)) ((← (args.getObjVal? "operational") >>= Json.getBool?))))
  | "native_lifecycle_admissible" => pure (toJson (native_lifecycle_admissible ((← (args.getObjVal? "native") >>= Json.getBool?)) ((← (args.getObjVal? "rights") >>= Json.getBool?)) ((← (args.getObjVal? "guards") >>= Json.getBool?))))
  | "source_activation_admissible" => pure (toJson (source_activation_admissible ((← (args.getObjVal? "imported") >>= Json.getBool?)) ((← (args.getObjVal? "reviewed") >>= Json.getBool?)) ((← (args.getObjVal? "active") >>= Json.getBool?))))
  | "job_completion_admissible" => pure (toJson (job_completion_admissible ((← (args.getObjVal? "cancel_requested") >>= Json.getBool?)) ((← (args.getObjVal? "succeeded") >>= Json.getBool?))))
  | "rule_authenticated" => pure (toJson (rule_authenticated ((← (args.getObjVal? "customer_present") >>= Json.getBool?)) ((← (args.getObjVal? "required") >>= Json.getBool?))))
  | "rule_boolean_comparison" => pure (toJson (rule_boolean_comparison ((← (args.getObjVal? "equal") >>= Json.getBool?)) ((← (args.getObjVal? "empty") >>= Json.getBool?)) ((← (args.getObjVal? "eq") >>= Json.getBool?)) ((← (args.getObjVal? "neq") >>= Json.getBool?)) ((← (args.getObjVal? "is_empty") >>= Json.getBool?))))
  | "rule_xor_count" => pure (toJson (rule_xor_count ((← (args.getObjVal? "hits") >>= Json.getNat?))))
  | "flow_delay_admissible" => pure (toJson (flow_delay_admissible ((← (args.getObjVal? "seconds") >>= Json.getNat?))))
  | "destination_tax_admissible" => pure (toJson (destination_tax_admissible ((← (args.getObjVal? "condition") >>= Json.getBool?)) ((← (args.getObjVal? "country") >>= Json.getBool?)) ((← (args.getObjVal? "state") >>= Json.getBool?)) ((← (args.getObjVal? "postal") >>= Json.getBool?)) ((← (args.getObjVal? "date") >>= Json.getBool?))))
  | "customer_group_net" => pure (toJson (customer_group_net ((← (args.getObjVal? "configured") >>= Json.getBool?)) ((← (args.getObjVal? "business") >>= Json.getBool?))))
  | "resource_quota_admissible" => pure (toJson (resource_quota_admissible ((← (args.getObjVal? "limit") >>= Json.getNat?))))
  | "notification_retry_admissible" => pure (toJson (notification_retry_admissible ((← (args.getObjVal? "rate_limited") >>= Json.getBool?)) ((← (args.getObjVal? "attempts") >>= Json.getNat?))))
  | "discount_cap" => pure (toJson (discount_cap ((← (args.getObjVal? "total") >>= Json.getNat?)) ((← (args.getObjVal? "requested") >>= Json.getNat?))))
  | "stock_admissible" => pure (toJson (stock_admissible ((← (args.getObjVal? "stock") >>= Json.getNat?)) ((← (args.getObjVal? "quantity") >>= Json.getNat?))))
  | "reservation_admissible" => pure (toJson (reservation_admissible ((← (args.getObjVal? "ordered") >>= Json.getNat?)) ((← (args.getObjVal? "held") >>= Json.getNat?)) ((← (args.getObjVal? "requested") >>= Json.getNat?))))
  | "refund_admissible" => pure (toJson (refund_admissible ((← (args.getObjVal? "captured") >>= Json.getNat?)) ((← (args.getObjVal? "refunded") >>= Json.getNat?)) ((← (args.getObjVal? "requested") >>= Json.getNat?))))
  | "capture_admissible" => pure (toJson (capture_admissible ((← (args.getObjVal? "authorized") >>= Json.getNat?)) ((← (args.getObjVal? "captured") >>= Json.getNat?)) ((← (args.getObjVal? "reserved") >>= Json.getNat?)) ((← (args.getObjVal? "requested") >>= Json.getNat?))))
  | "revision_admissible" => pure (toJson (revision_admissible ((← (args.getObjVal? "current") >>= Json.getNat?)) ((← (args.getObjVal? "expected") >>= Json.getNat?))))
  | "replay_admissible" => pure (toJson (replay_admissible ((← (args.getObjVal? "same_cart") >>= Json.getBool?)) ((← (args.getObjVal? "cart_open") >>= Json.getBool?)) ((← (args.getObjVal? "same_fingerprint") >>= Json.getBool?))))
  | "checkout_contact_admissible" => pure (toJson (checkout_contact_admissible ((← (args.getObjVal? "simulated") >>= Json.getBool?)) ((← (args.getObjVal? "email_present") >>= Json.getBool?)) ((← (args.getObjVal? "billing_present") >>= Json.getBool?))))
  | "checkout_review_admissible" => pure (toJson (checkout_review_admissible ((← (args.getObjVal? "revision_matches") >>= Json.getBool?)) ((← (args.getObjVal? "expected_total") >>= Json.getNat?)) ((← (args.getObjVal? "actual_total") >>= Json.getNat?)) ((← (args.getObjVal? "methods_confirmed") >>= Json.getBool?))))
  | "currency_context_admissible" => pure (toJson (currency_context_admissible ((← (args.getObjVal? "enabled") >>= Json.getBool?)) ((← (args.getObjVal? "configured") >>= Json.getBool?)) ((← (args.getObjVal? "fresh") >>= Json.getBool?))))
  | "currency_scale_admissible" => pure (toJson (currency_scale_admissible ((← (args.getObjVal? "scale") >>= Json.getNat?))))
  | "pos_cash_admissible" => pure (toJson (pos_cash_admissible ((← (args.getObjVal? "authorized") >>= Json.getBool?)) ((← (args.getObjVal? "tender") >>= Json.getNat?)) ((← (args.getObjVal? "total") >>= Json.getNat?)) ((← (args.getObjVal? "reviewed") >>= Json.getBool?))))
  | "b2b_budget_admissible" => pure (toJson (b2b_budget_admissible ((← (args.getObjVal? "limit") >>= Json.getNat?)) ((← (args.getObjVal? "spent") >>= Json.getNat?)) ((← (args.getObjVal? "requested") >>= Json.getNat?))))
  | "b2b_approval_admissible" => pure (toJson (b2b_approval_admissible ((← (args.getObjVal? "different") >>= Json.getBool?)) ((← (args.getObjVal? "authorized") >>= Json.getBool?)) ((← (args.getObjVal? "pending") >>= Json.getBool?)) ((← (args.getObjVal? "current") >>= Json.getBool?))))
  | "pos_discount_admissible" => pure (toJson (pos_discount_admissible ((← (args.getObjVal? "actor") >>= Json.getBool?)) ((← (args.getObjVal? "currency") >>= Json.getBool?)) ((← (args.getObjVal? "reason") >>= Json.getBool?)) ((← (args.getObjVal? "minor") >>= Json.getNat?)) ((← (args.getObjVal? "goods") >>= Json.getNat?))))
  | "external_amount_admissible" => pure (toJson (external_amount_admissible ((← (args.getObjVal? "gross") >>= Json.getNat?)) ((← (args.getObjVal? "tax") >>= Json.getNat?)) ((← (args.getObjVal? "rate") >>= Json.getNat?))))
  | "external_paid_total_admissible" => pure (toJson (external_paid_total_admissible ((← (args.getObjVal? "paid") >>= Json.getBool?)) ((← (args.getObjVal? "calculated") >>= Json.getNat?)) ((← (args.getObjVal? "declared") >>= Json.getNat?))))
  | "admin_payment_admissible" => pure (toJson (admin_payment_admissible ((← (args.getObjVal? "is_admin") >>= Json.getBool?)) ((← (args.getObjVal? "manual") >>= Json.getBool?)) ((← (args.getObjVal? "simulated") >>= Json.getBool?))))
  | "offer_honoured" => pure (toJson (offer_honoured ((← (args.getObjVal? "expired") >>= Json.getBool?)) ((← (args.getObjVal? "same_cart") >>= Json.getBool?)) ((← (args.getObjVal? "same_revision") >>= Json.getBool?)) ((← (args.getObjVal? "same_total") >>= Json.getBool?))))
  | "amount_sum" => pure (toJson (amount_sum ((← (args.getObjVal? "left") >>= Json.getNat?)) ((← (args.getObjVal? "right") >>= Json.getNat?))))
  | "net_amount" => pure (toJson (net_amount ((← (args.getObjVal? "gross") >>= Json.getNat?)) ((← (args.getObjVal? "tax") >>= Json.getNat?))))
  | "line_total" => pure (toJson (line_total ((← (args.getObjVal? "unit") >>= Json.getNat?)) ((← (args.getObjVal? "quantity") >>= Json.getNat?))))
  | "rounded_quotient" => pure (toJson (rounded_quotient ((← (args.getObjVal? "numerator") >>= Json.getNat?)) ((← (args.getObjVal? "denominator") >>= Json.getNat?))))
  | "order_edit_admissible" => pure (toJson (order_edit_admissible ((← (args.getObjVal? "terminal") >>= Json.getBool?))))
  | "order_transition_admissible" => pure (toJson (order_transition_admissible ((← (args.getObjVal? "edge_listed") >>= Json.getBool?)) ((← (args.getObjVal? "target_listed") >>= Json.getBool?)) ((← (args.getObjVal? "source_terminal") >>= Json.getBool?))))
  | "completion_admissible" => pure (toJson (completion_admissible ((← (args.getObjVal? "terminal") >>= Json.getBool?)) ((← (args.getObjVal? "payment_ready") >>= Json.getBool?)) ((← (args.getObjVal? "deliveries_ready") >>= Json.getBool?))))
  | "cancellation_admissible" => pure (toJson (cancellation_admissible ((← (args.getObjVal? "terminal") >>= Json.getBool?)) ((← (args.getObjVal? "external_payment") >>= Json.getBool?)) ((← (args.getObjVal? "refund_required") >>= Json.getBool?)) ((← (args.getObjVal? "deliveries_open") >>= Json.getBool?))))
  | "manual_payment_admissible" => pure (toJson (manual_payment_admissible ((← (args.getObjVal? "terminal") >>= Json.getBool?)) ((← (args.getObjVal? "external_payment") >>= Json.getBool?)) ((← (args.getObjVal? "current_pending") >>= Json.getBool?)) ((← (args.getObjVal? "target_paid") >>= Json.getBool?))))
  | "download_admissible" => pure (toJson (download_admissible ((← (args.getObjVal? "order_blocked") >>= Json.getBool?)) ((← (args.getObjVal? "paid") >>= Json.getBool?)) ((← (args.getObjVal? "simulated_authorized") >>= Json.getBool?))))
  | "receipt_admissible" => pure (toJson (receipt_admissible ((← (args.getObjVal? "expected") >>= Json.getNat?)) ((← (args.getObjVal? "received") >>= Json.getNat?)) ((← (args.getObjVal? "same_currency") >>= Json.getBool?)) ((← (args.getObjVal? "confirmed") >>= Json.getBool?))))
  | "reservation_release_admissible" => pure (toJson (reservation_release_admissible ((← (args.getObjVal? "uncaptured") >>= Json.getBool?)) ((← (args.getObjVal? "authorized") >>= Json.getBool?)) ((← (args.getObjVal? "void_confirmed") >>= Json.getBool?))))
  | "payment_transition_admissible" => pure (toJson (payment_transition_admissible ((← (args.getObjVal? "current") >>= Json.getNat?)) ((← (args.getObjVal? "next") >>= Json.getNat?))))
  | "delivery_split_admissible" => pure (toJson (delivery_split_admissible ((← (args.getObjVal? "is_open") >>= Json.getBool?)) ((← (args.getObjVal? "terminal") >>= Json.getBool?)) ((← (args.getObjVal? "available") >>= Json.getNat?)) ((← (args.getObjVal? "moving") >>= Json.getNat?))))
  | "carrier_booking_admissible" => pure (toJson (carrier_booking_admissible ((← (args.getObjVal? "is_open") >>= Json.getBool?)) ((← (args.getObjVal? "closed") >>= Json.getBool?)) ((← (args.getObjVal? "labelled") >>= Json.getBool?)) ((← (args.getObjVal? "occupied") >>= Json.getBool?)) ((← (args.getObjVal? "same") >>= Json.getBool?))))
  | "ai_price_admissible" => pure (toJson (ai_price_admissible ((← (args.getObjVal? "price") >>= Json.getNat?)) ((← (args.getObjVal? "minimum") >>= Json.getNat?)) ((← (args.getObjVal? "maximum") >>= Json.getNat?)) ((← (args.getObjVal? "margin") >>= Json.getBool?)) ((← (args.getObjVal? "discount") >>= Json.getBool?)) ((← (args.getObjVal? "brand") >>= Json.getBool?)) ((← (args.getObjVal? "available") >>= Json.getBool?))))
  | "ai_autonomy_admissible" => pure (toJson (ai_autonomy_admissible ((← (args.getObjVal? "enabled") >>= Json.getBool?)) ((← (args.getObjVal? "authorized") >>= Json.getBool?)) ((← (args.getObjVal? "price_only") >>= Json.getBool?)) ((← (args.getObjVal? "daily_budget") >>= Json.getBool?)) ((← (args.getObjVal? "within_delta") >>= Json.getBool?))))
  | "claim_render_admissible" => pure (toJson (claim_render_admissible ((← (args.getObjVal? "confirmed") >>= Json.getBool?)) ((← (args.getObjVal? "public_source") >>= Json.getBool?)) ((← (args.getObjVal? "current_source") >>= Json.getBool?)) ((← (args.getObjVal? "valid_time") >>= Json.getBool?)) ((← (args.getObjVal? "exact_text") >>= Json.getBool?))))
  | "experiment_result_admissible" => pure (toJson (experiment_result_admissible ((← (args.getObjVal? "final_look") >>= Json.getBool?)) ((← (args.getObjVal? "enough_units") >>= Json.getBool?)) ((← (args.getObjVal? "positive_bound") >>= Json.getBool?))))
  | "sovereign_request_admissible" => pure (toJson (sovereign_request_admissible ((← (args.getObjVal? "sovereign") >>= Json.getBool?)) ((← (args.getObjVal? "own_provider") >>= Json.getBool?)) ((← (args.getObjVal? "self_hosted") >>= Json.getBool?))))
  | _ => throw "Unknown policy"

def main : IO Unit := do
  let input ← IO.getStdin
  let output ← IO.getStdout
  repeat
    let line ← input.getLine
    if line.isEmpty then break
    let result := Json.parse line >>= evalRequest
    match result with
    | .ok value => output.putStrLn value.compress
    | .error reason => throw (IO.userError reason)
