-- Commerce contracts for the extracted production policies.
import Commerce.Generated
namespace CommerceKernel

/-- A discount never exceeds the goods total. -/
theorem discount_bounded (total requested : Nat) : discount_cap total requested ≤ total := by
  simp only [discount_cap]; exact Nat.min_le_left _ _

/-- A discount never exceeds the requested amount. -/
theorem discount_requested (total requested : Nat) : discount_cap total requested ≤ requested := by
  simp only [discount_cap]; exact Nat.min_le_right _ _

/-- Exact conservation after a capped discount. -/
theorem discount_conservation (total requested : Nat) :
    total - discount_cap total requested + discount_cap total requested = total := by
  exact Nat.sub_add_cancel (discount_bounded total requested)

/-- Every admitted quantity is positive and within stock. -/
theorem stock_positive_bounded (stock quantity : Nat)
    (h : stock_admissible stock quantity = true) : 0 < quantity ∧ quantity ≤ stock := by
  simpa [stock_admissible] using h

/-- Admitted reservations cannot underflow and conserve stock. -/
theorem stock_conservation (stock quantity : Nat)
    (h : stock_admissible stock quantity = true) : stock - quantity + quantity = stock := by
  exact Nat.sub_add_cancel (stock_positive_bounded stock quantity h).2

/-- Prior plus requested refunds stay within the captured amount. -/
theorem refund_bounded (captured refunded requested : Nat)
    (h : refund_admissible captured refunded requested = true) :
    0 < requested ∧ refunded + requested ≤ captured := by
  simp only [refund_admissible, Bool.and_eq_true, decide_eq_true_eq, and_assoc] at h
  omega

/-- Zero refunds cannot pass the production decision. -/
theorem refund_zero_denied (captured refunded : Nat) :
    refund_admissible captured refunded 0 = false := by simp [refund_admissible]

/-- Successful writes require an exact positive persisted revision. -/
theorem revision_exact (current expected : Nat)
    (h : revision_admissible current expected = true) : 0 < current ∧ current = expected := by
  simpa [revision_admissible] using h

/-- An idempotency replay cannot target another cart. -/
theorem replay_same_cart (sameCart cartOpen sameFingerprint : Bool)
    (h : replay_admissible sameCart cartOpen sameFingerprint = true) : sameCart = true := by
  cases sameCart <;> simp_all [replay_admissible]

/-- Changed open purchases cannot reuse another fingerprint's result. -/
theorem replay_open_fingerprint (sameCart sameFingerprint : Bool)
    (h : replay_admissible sameCart true sameFingerprint = true) : sameFingerprint = true := by
  cases sameCart <;> cases sameFingerprint <;> simp_all [replay_admissible]

/-- Financial checkout cannot bypass contact and billing. -/
theorem financial_contact_required (email billing : Bool)
    (h : checkout_contact_admissible false email billing = true) : email = true ∧ billing = true := by
  cases email <;> cases billing <;> simp_all [checkout_contact_admissible]

/-- The cap also preserves every valid requested discount exactly. -/
theorem discount_exact (total requested : Nat) : discount_cap total requested = min total requested := by
  rfl

/-- Valid stock reservations are accepted, not merely safe when accepted. -/
theorem stock_exact (stock quantity : Nat) :
    stock_admissible stock quantity = true ↔ 0 < quantity ∧ quantity ≤ stock := by
  simp [stock_admissible]

/-- Exact refund admission includes completeness for valid refunds. -/
theorem refund_exact (captured refunded requested : Nat) :
    refund_admissible captured refunded requested = true ↔
    0 < requested ∧ refunded + requested ≤ captured := by
  simp only [refund_admissible, Bool.and_eq_true, decide_eq_true_eq, and_assoc]
  omega

/-- Correct positive revisions are always admitted. -/
theorem revision_exact_behavior (current expected : Nat) :
    revision_admissible current expected = true ↔ 0 < current ∧ current = expected := by
  simp [revision_admissible]

/-- Exact replay behavior preserves valid same-cart retries. -/
theorem replay_exact (sameCart cartOpen fingerprint : Bool) :
    replay_admissible sameCart cartOpen fingerprint = true ↔
    sameCart = true ∧ (cartOpen = false ∨ fingerprint = true) := by
  cases sameCart <;> cases cartOpen <;> cases fingerprint <;> simp [replay_admissible]

/-- Contact admission preserves both financial and explicitly simulated behavior. -/
theorem checkout_contact_exact (simulated email billing : Bool) :
    checkout_contact_admissible simulated email billing = true ↔
    simulated = true ∨ (email = true ∧ billing = true) := by
  cases simulated <;> cases email <;> cases billing <;> simp [checkout_contact_admissible]

/-- Review accepts exactly an unchanged revision/amount and confirmed methods; no vacuous rejection. -/
theorem checkout_review_exact (revision methods : Bool) (expected actual : Nat) :
    checkout_review_admissible revision expected actual methods = true ↔
    revision = true ∧ expected = actual ∧ methods = true := by
  simp [checkout_review_admissible, and_assoc]

/-- Every supported precision, and only supported precision, passes the production boundary. -/
theorem currency_scale_exact (scale : Nat) :
    currency_scale_admissible scale = true ↔ scale ≤ 6 := by simp [currency_scale_admissible]

/-- Arbitrarily large input precision cannot pass. -/
theorem currency_scale_overflow_denied (scale : Nat) (h : 6 < scale) :
    currency_scale_admissible scale = false := by simp [currency_scale_admissible]; omega

theorem currency_context_exact (enabled configured fresh : Bool) :
    currency_context_admissible enabled configured fresh = true ↔ enabled = true ∧ configured = true ∧ fresh = true := by
  cases enabled <;> cases configured <;> cases fresh <;> simp [currency_context_admissible]

theorem currency_context_stale_denied (enabled configured : Bool) :
    currency_context_admissible enabled configured false = false := by simp [currency_context_admissible]

/-- Cash is admitted only for an authorized, reviewed sale with sufficient, bounded tender. -/
theorem pos_cash_exact (authorized reviewed : Bool) (tender total : Nat) :
    pos_cash_admissible authorized tender total reviewed = true ↔
    authorized = true ∧ reviewed = true ∧ total ≤ tender ∧ tender ≤ 1000000000000 := by
  cases authorized <;> cases reviewed <;> simp [pos_cash_admissible, and_assoc]

/-- An admitted cash sale cannot underflow its change or lose value. -/
theorem pos_cash_conserves (authorized reviewed : Bool) (tender total : Nat)
    (h : pos_cash_admissible authorized tender total reviewed = true) : tender - total + total = tender := by
  exact Nat.sub_add_cancel ((pos_cash_exact authorized reviewed tender total).mp h).2.2.1

/-- Unauthenticated cash settlement is impossible in the extracted decision. -/
theorem pos_cash_unauthorized_denied (reviewed : Bool) (tender total : Nat) :
    pos_cash_admissible false tender total reviewed = false := by simp [pos_cash_admissible]

theorem b2b_budget_exact (limit spent requested : Nat) :
    b2b_budget_admissible limit spent requested = true ↔ spent ≤ limit ∧ requested ≤ limit - spent := by
  simp [b2b_budget_admissible]

theorem b2b_budget_conserves (limit spent requested : Nat)
    (h : b2b_budget_admissible limit spent requested = true) : spent + requested ≤ limit := by
  have safe := (b2b_budget_exact limit spent requested).mp h
  omega

theorem b2b_approval_exact (different authorized pending current : Bool) :
    b2b_approval_admissible different authorized pending current = true ↔
    different = true ∧ authorized = true ∧ pending = true ∧ current = true := by
  cases different <;> cases authorized <;> cases pending <;> cases current <;> simp [b2b_approval_admissible]

theorem b2b_self_approval_denied (authorized pending current : Bool) :
    b2b_approval_admissible false authorized pending current = false := by simp [b2b_approval_admissible]

theorem mandate_budget_exact (limited : Bool) (limit spent requested : Nat) :
    mandate_budget_admissible limited limit spent requested = true ↔
    0 < requested ∧ (limited = false ∨ (spent ≤ limit ∧ requested ≤ limit - spent)) := by
  cases limited <;> simp [mandate_budget_admissible]

/-- The budget suffices: what a limited mandate has bound plus the new amount stays within its limit. -/
theorem mandate_budget_conserves (limit spent requested : Nat)
    (h : mandate_budget_admissible true limit spent requested = true) : spent + requested ≤ limit := by
  have safe := (mandate_budget_exact true limit spent requested).mp h
  have fits := safe.2.resolve_left (by decide)
  omega

/-- Two reservations one after the other stay within the limit together. Serialized sums are an adapter premise. -/
theorem mandate_budget_sequence_bounded (limit spent first second : Nat)
    (_ : mandate_budget_admissible true limit spent first = true)
    (b : mandate_budget_admissible true limit (spent + first) second = true) :
    spent + first + second ≤ limit :=
  mandate_budget_conserves limit (spent + first) second b

/-- When two amounts do not fit together, the second is refused after the first. -/
theorem mandate_budget_second_denied (limit spent first second : Nat) (h : limit < spent + first + second) :
    mandate_budget_admissible true limit (spent + first) second = false := by
  cases d : mandate_budget_admissible true limit (spent + first) second with
  | false => rfl
  | true => exact absurd (mandate_budget_conserves limit (spent + first) second d) (Nat.not_le_of_gt h)

theorem mandate_approval_exact (other_person same_action granted in_time unused : Bool) :
    mandate_approval_admissible other_person same_action granted in_time unused = true ↔
    other_person = true ∧ same_action = true ∧ granted = true ∧ in_time = true ∧ unused = true := by
  cases other_person <;> cases same_action <;> cases granted <;> cases in_time <;> cases unused <;>
    simp [mandate_approval_admissible]

/-- The approval is unused: once an action has consumed it, it lets no other through. -/
theorem mandate_approval_used_denied (other_person same_action granted in_time : Bool) :
    mandate_approval_admissible other_person same_action granted in_time false = false := by
  simp [mandate_approval_admissible]

theorem mandate_approval_own_denied (same_action granted in_time unused : Bool) :
    mandate_approval_admissible false same_action granted in_time unused = false := by
  simp [mandate_approval_admissible]

/-- Exact guard only; percentage arithmetic, SQL and hardware adapters remain tested boundaries. -/
theorem pos_discount_exact (actor currency reason : Bool) (minor goods : Nat) :
    pos_discount_admissible actor currency reason minor goods = true ↔
    actor = true ∧ currency = true ∧ reason = true ∧ minor ≤ goods := by
  cases actor <;> cases currency <;> cases reason <;> simp [pos_discount_admissible, and_assoc]

theorem pos_discount_exceeds_denied (actor currency reason : Bool) (minor goods : Nat)
    (h : goods < minor) : pos_discount_admissible actor currency reason minor goods = false := by
  simp [pos_discount_admissible, Nat.not_le_of_gt h]

/-- Exact admission of bounded source money. It does not validate a jurisdiction's tax law. -/
theorem external_amount_exact (gross tax rate : Nat) :
    external_amount_admissible gross tax rate = true ↔
    gross ≤ 1000000000000 ∧ tax ≤ gross ∧ rate ≤ 100000 ∧ (rate ≠ 0 ∨ tax = 0) := by
  simp [external_amount_admissible, and_assoc]

theorem external_amount_tax_bounded (gross tax rate : Nat)
    (h : external_amount_admissible gross tax rate = true) : tax ≤ gross := by
  exact ((external_amount_exact gross tax rate).mp h).2.1

theorem external_paid_total_exact (paid : Bool) (calculated declared : Nat) :
    external_paid_total_admissible paid calculated declared = true ↔
    paid = true ∧ 0 < calculated ∧ calculated = declared := by
  cases paid <;> simp [external_paid_total_admissible, and_assoc]

theorem external_unpaid_denied (calculated declared : Nat) :
    external_paid_total_admissible false calculated declared = false := by
  simp [external_paid_total_admissible]

/-- Pure admin payment admission; async SQL/provider/authentication code remains outside this proof. -/
theorem admin_payment_exact (is_admin manual simulated : Bool) :
    admin_payment_admissible is_admin manual simulated = true ↔
    is_admin = false ∨ manual = true ∨ simulated = true := by
  cases is_admin <;> cases manual <;> cases simulated <;> simp [admin_payment_admissible]

theorem admin_external_payment_denied : admin_payment_admissible true false false = false := by
  rfl

/-- A second admitted reservation consumes only the stock remaining after the first. -/
theorem stock_sequence_bounded (stock first second : Nat)
    (a : stock_admissible stock first = true)
    (b : stock_admissible (stock - first) second = true) : first + second ≤ stock := by
  have ha := stock_positive_bounded stock first a
  have hb := stock_positive_bounded (stock - first) second b
  omega

theorem stock_sequence_conservation (stock first second : Nat)
    (a : stock_admissible stock first = true)
    (b : stock_admissible (stock - first) second = true) :
    stock - first - second + first + second = stock := by
  have h := stock_sequence_bounded stock first second a b
  omega

/-- Reserved/past refunds count before the next refund, including boundary-sized sums. -/
theorem refund_sequence_bounded (captured refunded first second : Nat)
    (a : refund_admissible captured refunded first = true)
    (b : refund_admissible captured (refunded + first) second = true) :
    0 < first ∧ refunded + first + second ≤ captured := by
  exact ⟨(refund_bounded captured refunded first a).1, (refund_bounded captured (refunded + first) second b).2⟩

theorem refund_lowered_capture_denied (captured refunded requested : Nat)
    (h : captured < refunded) : refund_admissible captured refunded requested = false := by
  simp [refund_admissible, Nat.not_le_of_gt h]

/-- Applies to B2B spending and the shared token/cost allocation guard. Serialized state is an adapter premise. -/
theorem budget_sequence_bounded (limit spent first second : Nat)
    (a : b2b_budget_admissible limit spent first = true)
    (b : b2b_budget_admissible limit (spent + first) second = true) :
    first ≤ limit - spent ∧ spent + first + second ≤ limit := by
  exact ⟨((b2b_budget_exact limit spent first).mp a).2, b2b_budget_conserves limit (spent + first) second b⟩

theorem budget_sequence_conservation (limit spent first second : Nat)
    (a : b2b_budget_admissible limit spent first = true)
    (b : b2b_budget_admissible limit (spent + first) second = true) :
    limit - (spent + first + second) + spent + first + second = limit := by
  have h := (budget_sequence_bounded limit spent first second a b).2
  omega

theorem budget_lowered_limit_denied (limit spent requested : Nat)
    (h : limit < spent) : b2b_budget_admissible limit spent requested = false := by
  simp [b2b_budget_admissible, Nat.not_le_of_gt h]

theorem budget_zero_at_exhaustion (limit : Nat) :
    b2b_budget_admissible limit limit 0 = true := by
  simp [b2b_budget_admissible]

theorem discount_monotone_requested (total first second : Nat) (h : first ≤ second) :
    discount_cap total first ≤ discount_cap total second := by
  simp only [discount_cap]
  omega

theorem discount_idempotent (total requested : Nat) :
    discount_cap total (discount_cap total requested) = discount_cap total requested := by
  simp [discount_cap]

/-- Capture budgets include completed captures and unresolved reservations. -/
theorem capture_exact (authorized captured reserved requested : Nat) :
    capture_admissible authorized captured reserved requested = true ↔
    captured ≤ authorized ∧ reserved ≤ authorized - captured ∧ 0 < requested ∧
    requested ≤ (authorized - captured) - reserved := by
  simp [capture_admissible, and_assoc]

theorem capture_bounded (authorized captured reserved requested : Nat)
    (h : capture_admissible authorized captured reserved requested = true) :
    0 < requested ∧ captured + reserved + requested ≤ authorized := by
  rw [capture_exact] at h
  omega

theorem capture_zero_denied (authorized captured reserved : Nat) :
    capture_admissible authorized captured reserved 0 = false := by
  simp [capture_admissible]

/-- A signed offer is honoured exactly when it has not expired and cart, revision and total are unchanged. -/
theorem offer_honoured_exact (expired cart revision total : Bool) :
    offer_honoured expired cart revision total = true ↔
    expired = false ∧ cart = true ∧ revision = true ∧ total = true := by
  cases expired <;> cases cart <;> cases revision <;> cases total <;> simp [offer_honoured]

/-- An expired offer is never honoured, whatever the cart looks like. -/
theorem offer_expired_denied (cart revision total : Bool) :
    offer_honoured true cart revision total = false := by simp [offer_honoured]

/-- A changed total is never honoured, even before expiry. -/
theorem offer_changed_total_denied (expired cart revision : Bool) :
    offer_honoured expired cart revision false = false := by
  cases expired <;> cases cart <;> cases revision <;> simp [offer_honoured]

/-- A changed cart revision is never honoured, even before expiry. -/
theorem offer_changed_revision_denied (expired cart total : Bool) :
    offer_honoured expired cart false total = false := by
  cases expired <;> cases cart <;> cases total <;> simp [offer_honoured]

/-- Below the largest representable amount the sum of two amounts is their exact sum. -/
theorem amount_sum_exact (a b : Nat) (h : a + b ≤ 18446744073709551615) :
    amount_sum a b = a + b := by
  simp only [amount_sum]; exact Nat.min_eq_left h

/-- A sum never wraps around: it stays within the representable range. -/
theorem amount_sum_bounded (a b : Nat) : amount_sum a b ≤ 18446744073709551615 := by
  simp only [amount_sum]; exact Nat.min_le_right _ _

/-- Adding an amount never makes a representable total smaller. -/
theorem amount_sum_not_below (a b : Nat) (h : a ≤ 18446744073709551615) :
    a ≤ amount_sum a b := by
  simp only [amount_sum]; exact Nat.le_min.mpr ⟨Nat.le_add_right a b, h⟩

/-- The order in which two amounts are added does not matter. -/
theorem amount_sum_comm (a b : Nat) : amount_sum a b = amount_sum b a := by
  simp only [amount_sum, Nat.add_comm]

/-- Net plus tax equals gross whenever the tax is part of the gross amount. -/
theorem net_plus_tax_is_gross (gross tax : Nat) (h : tax ≤ gross) :
    net_amount gross tax + tax = gross := by
  simp only [net_amount]; exact Nat.sub_add_cancel h

/-- A net amount never exceeds its gross amount and is never negative. -/
theorem net_not_above_gross (gross tax : Nat) : net_amount gross tax ≤ gross := by
  simp only [net_amount]; exact Nat.sub_le _ _


/-! ### Per-order stock bound and reservation sequences -/

/-- Exact per-order bound: a reservation is admitted iff it is positive and fits beside what the order already holds. -/
theorem reservation_exact (ordered held requested : Nat) :
    reservation_admissible ordered held requested = true ↔ 0 < requested ∧ held + requested ≤ ordered := by
  simp only [reservation_admissible, Bool.and_eq_true, decide_eq_true_eq]
  omega

theorem reservation_zero_denied (ordered held : Nat) : reservation_admissible ordered held 0 = false := by
  simp [reservation_admissible]

/-- A reservation that would make the order hold more than it ordered is refused. -/
theorem reservation_over_denied (ordered held requested : Nat) (h : ordered < held + requested) :
    reservation_admissible ordered held requested = false := by
  cases hr : reservation_admissible ordered held requested
  · rfl
  · have := (reservation_exact ordered held requested).mp hr
    omega

/-- One order's inventory events: reserve a quantity of one product, or release everything it holds. -/
inductive ReservationEvent where
  | reserve (quantity : Nat)
  | release

/-- Stock on hand and the quantity the order holds. Refused reservations change nothing;
release returns exactly what is held and is idempotent, as the persisted ledger does. -/
def reservationStep (ordered : Nat) (s : Nat × Nat) : ReservationEvent → Nat × Nat
  | .reserve q =>
    if stock_admissible s.1 q && reservation_admissible ordered s.2 q then (s.1 - q, s.2 + q) else s
  | .release => (s.1 + s.2, 0)

def reservationRun (ordered : Nat) (s : Nat × Nat) (events : List ReservationEvent) : Nat × Nat :=
  events.foldl (reservationStep ordered) s

theorem reservation_step_bounded (ordered : Nat) (s : Nat × Nat) (e : ReservationEvent)
    (h : s.2 ≤ ordered) : (reservationStep ordered s e).2 ≤ ordered := by
  cases e with
  | reserve q =>
    simp only [reservationStep]
    split
    · rename_i hq
      simp only [Bool.and_eq_true] at hq
      have := (reservation_exact ordered s.2 q).mp hq.2
      simp only
      omega
    · exact h
  | release => simp [reservationStep]

/-- Across any sequence of reservations and releases, an order holds at most what it ordered. -/
theorem reservation_run_bounded (ordered : Nat) (events : List ReservationEvent) :
    ∀ s : Nat × Nat, s.2 ≤ ordered → (reservationRun ordered s events).2 ≤ ordered := by
  induction events with
  | nil => intro s h; simpa [reservationRun] using h
  | cons e rest ih =>
    intro s h
    exact ih (reservationStep ordered s e) (reservation_step_bounded ordered s e h)

theorem reservation_step_conserves (ordered : Nat) (s : Nat × Nat) (e : ReservationEvent) :
    (reservationStep ordered s e).1 + (reservationStep ordered s e).2 = s.1 + s.2 := by
  cases e with
  | reserve q =>
    simp only [reservationStep]
    split
    · rename_i hq
      simp only [Bool.and_eq_true] at hq
      have := (stock_exact s.1 q).mp hq.1
      simp only
      omega
    · rfl
  | release => simp [reservationStep]

/-- Stock plus what the order holds is conserved by every sequence; nothing is created or lost. -/
theorem reservation_run_conserves (ordered : Nat) (events : List ReservationEvent) :
    ∀ s : Nat × Nat, (reservationRun ordered s events).1 + (reservationRun ordered s events).2 = s.1 + s.2 := by
  induction events with
  | nil => intro s; rfl
  | cons e rest ih =>
    intro s
    have := ih (reservationStep ordered s e)
    simp only [reservationRun, List.foldl_cons] at this ⊢
    rw [this, reservation_step_conserves]

/-- Releasing twice changes nothing more than releasing once. -/
theorem reservation_release_idempotent (ordered : Nat) (s : Nat × Nat) :
    reservationStep ordered (reservationStep ordered s .release) .release = reservationStep ordered s .release := by
  simp [reservationStep]

/-- Any sequence followed by a release restores the stock to what it was plus what the order held at the start. -/
theorem reservation_release_restores (ordered : Nat) (s : Nat × Nat) (events : List ReservationEvent) :
    (reservationRun ordered s (events ++ [.release])).1 = s.1 + s.2 ∧
    (reservationRun ordered s (events ++ [.release])).2 = 0 := by
  have h := reservation_run_conserves ordered events s
  simp only [reservationRun, List.foldl_append, List.foldl_cons, List.foldl_nil, reservationStep] at h ⊢
  exact ⟨h, trivial⟩

/-! ### Payment and revision rules over sequences -/

/-- Refund requests applied in order; refused requests change nothing. -/
def refundRun (captured refunded : Nat) (requests : List Nat) : Nat :=
  requests.foldl (fun r q => if refund_admissible captured r q then r + q else r) refunded

/-- However many refunds are requested, the refunded total never exceeds the captured amount. -/
theorem refund_run_bounded (captured : Nat) (requests : List Nat) :
    ∀ refunded, refunded ≤ captured → refundRun captured refunded requests ≤ captured := by
  induction requests with
  | nil => intro r h; simpa [refundRun] using h
  | cons q rest ih =>
    intro r h
    apply ih
    dsimp only
    split
    · rename_i hq
      have := (refund_exact captured r q).mp hq
      omega
    · exact h

/-- Capture requests applied in order without in-flight reservations. -/
def captureRun (authorized captured : Nat) (requests : List Nat) : Nat :=
  requests.foldl (fun c q => if capture_admissible authorized c 0 q then c + q else c) captured

/-- However many captures are requested, the captured total never exceeds the authorization. -/
theorem capture_run_bounded (authorized : Nat) (requests : List Nat) :
    ∀ captured, captured ≤ authorized → captureRun authorized captured requests ≤ authorized := by
  induction requests with
  | nil => intro c h; simpa [captureRun] using h
  | cons q rest ih =>
    intro c h
    apply ih
    dsimp only
    split
    · rename_i hq
      simp only [capture_admissible, Bool.and_eq_true, decide_eq_true_eq] at hq
      omega
    · exact h

/-- Revision-checked writes applied in order: an admitted write advances the revision by one. -/
def revisionStep (current expected : Nat) : Nat :=
  if revision_admissible current expected then current + 1 else current

/-- Revision-checked writes applied in order: an admitted write advances the revision by one. -/
def revisionRun (current : Nat) (expected : List Nat) : Nat :=
  expected.foldl revisionStep current

/-- Revisions never move backwards over any sequence of writes. -/
theorem revision_run_monotone (expected : List Nat) :
    ∀ current, current ≤ revisionRun current expected := by
  induction expected with
  | nil => intro c; simp [revisionRun]
  | cons e rest ih =>
    intro c
    have step : c ≤ revisionStep c e := by
      unfold revisionStep; split <;> omega
    exact Nat.le_trans step (ih (revisionStep c e))

/-- A revision that is already behind is refused after any later sequence of writes: no lost update. -/
theorem revision_reuse_denied (current stale : Nat) (expected : List Nat) (h : stale < current) :
    revision_admissible (revisionRun current expected) stale = false := by
  have := revision_run_monotone expected current
  cases hr : revision_admissible (revisionRun current expected) stale
  · rfl
  · have := (revision_exact_behavior _ _).mp hr
    omega

/-- A checkout review taken at an older cart revision is refused after any later cart writes. -/
theorem checkout_review_stale_denied (current stale expectedTotal actualTotal : Nat) (methods : Bool)
    (edits : List Nat) (h : stale < current) :
    checkout_review_admissible (decide (revisionRun current edits = stale)) expectedTotal actualTotal methods = false := by
  have := revision_run_monotone edits current
  have hne : revisionRun current edits ≠ stale := by omega
  simp [checkout_review_admissible, hne]

/-! ### Money in whole minor units: line totals, scaling, rounding and quote totals -/

/-- Below the largest representable amount a line total is the exact product. -/
theorem line_total_exact (unit quantity : Nat) (h : unit * quantity ≤ 18446744073709551615) :
    line_total unit quantity = unit * quantity := by
  simp only [line_total]; exact Nat.min_eq_left h

/-- A line total never wraps around. -/
theorem line_total_bounded (unit quantity : Nat) : line_total unit quantity ≤ 18446744073709551615 := by
  simp only [line_total]; exact Nat.min_le_right _ _

/-- No units cost nothing; one unit costs its unit price. -/
theorem line_total_zero (unit : Nat) : line_total unit 0 = 0 := by
  simp [line_total]

theorem line_total_one (unit : Nat) (h : unit ≤ 18446744073709551615) : line_total unit 1 = unit := by
  simp only [line_total, Nat.mul_one]; exact Nat.min_eq_left h

/-- Splitting a quantity splits its line total: `unit * (a + b) = unit * a + unit * b`. -/
theorem line_total_split (unit a b : Nat) (h : unit * (a + b) ≤ 18446744073709551615) :
    line_total unit (a + b) = line_total unit a + line_total unit b := by
  have ha : unit * a ≤ unit * (a + b) := Nat.mul_le_mul_left _ (Nat.le_add_right a b)
  have hb : unit * b ≤ unit * (a + b) := Nat.mul_le_mul_left _ (Nat.le_add_left b a)
  rw [line_total_exact _ _ h, line_total_exact _ _ (Nat.le_trans ha h),
    line_total_exact _ _ (Nat.le_trans hb h), Nat.mul_add]

/-- A larger quantity never gives a smaller line total. -/
theorem line_total_monotone (unit a b : Nat) (h : a ≤ b) : line_total unit a ≤ line_total unit b := by
  have hm := Nat.mul_le_mul_left unit h
  simp only [line_total]
  generalize unit * a = x at hm ⊢
  generalize unit * b = y at hm ⊢
  omega

/-- In range, the rounded quotient is `(n + d / 2) / d`. -/
theorem rounded_quotient_eq (n d : Nat) (hd : 0 < d) (h : n + d / 2 ≤ 18446744073709551615) :
    rounded_quotient n d = (n + d / 2) / d := by
  have hm : max d 1 = d := Nat.max_eq_left hd
  simp only [rounded_quotient, hm, Nat.min_eq_left h]

/-- Rounding is to the nearest whole minor unit: `|r * d - n| ≤ d / 2`, written without
subtraction as two inequalities on doubled values. -/
theorem rounded_quotient_nearest (n d : Nat) (hd : 0 < d) (h : n + d / 2 ≤ 18446744073709551615) :
    2 * (rounded_quotient n d * d) ≤ 2 * n + d ∧ 2 * n ≤ 2 * (rounded_quotient n d * d) + d := by
  rw [rounded_quotient_eq n d hd h]
  have below : (n + d / 2) / d * d ≤ n + d / 2 := Nat.div_mul_le_self _ _
  have above : n + d / 2 < ((n + d / 2) / d + 1) * d := by
    have := Nat.lt_mul_div_succ (n + d / 2) hd
    rw [Nat.mul_comm] at this; exact this
  rw [Nat.add_mul, Nat.one_mul] at above
  generalize (n + d / 2) / d * d = p at below above ⊢
  omega

/-- A tie rounds up (away from zero for a magnitude): `k + 1/2` becomes `k + 1`. -/
theorem rounded_quotient_half_up (k h : Nat) (hh : 0 < h)
    (hr : k * (2 * h) + h + h ≤ 18446744073709551615) :
    rounded_quotient (k * (2 * h) + h) (2 * h) = k + 1 := by
  have hd : 0 < 2 * h := by omega
  have half : 2 * h / 2 = h := by omega
  rw [rounded_quotient_eq _ _ hd (by rw [half]; exact hr), half]
  have : k * (2 * h) + h + h = (2 * h) * (k + 1) := by
    rw [Nat.mul_add, Nat.mul_one, Nat.mul_comm]; omega
  rw [this, Nat.mul_div_cancel_left _ hd]

/-- Cash rounding to an interval of `step` minor units, as the calculator does it: the
amount's quotient by the interval rounded to the nearest whole step (halves up), times the
interval, is exactly that multiple and within half an interval of the amount. -/
theorem cash_round_nearest_multiple (n step : Nat) (hs : 0 < step)
    (h : n + step / 2 ≤ 18446744073709551615)
    (hp : rounded_quotient n step * step ≤ 18446744073709551615) :
    line_total (rounded_quotient n step) step = rounded_quotient n step * step ∧
      2 * line_total (rounded_quotient n step) step ≤ 2 * n + step ∧
      2 * n ≤ 2 * line_total (rounded_quotient n step) step + step := by
  rw [line_total_exact _ _ hp]
  exact ⟨rfl, rounded_quotient_nearest n step hs h⟩

/-- Scaling and rounding back: an amount scaled up by a factor and rounded at that factor is unchanged. -/
theorem scaled_round_trip (amount factor : Nat) (hf : 0 < factor)
    (h : amount * factor + factor / 2 ≤ 18446744073709551615) :
    rounded_quotient (line_total amount factor) factor = amount := by
  have hp : amount * factor ≤ 18446744073709551615 := by omega
  rw [line_total_exact _ _ hp, rounded_quotient_eq _ _ hf h]
  have hl : factor / 2 < factor := Nat.div_lt_self hf (by decide)
  rw [Nat.add_comm, Nat.mul_comm, Nat.add_mul_div_left _ _ hf, Nat.div_eq_of_lt hl, Nat.zero_add]

/-- Rounding never decreases when the amount grows. -/
theorem rounded_quotient_monotone (a b d : Nat) (h : a ≤ b) :
    rounded_quotient a d ≤ rounded_quotient b d := by
  simp only [rounded_quotient]
  exact Nat.div_le_div_right (by omega)

/-- The tax contained in a gross amount at `rate` per `base` (e.g. 19 per 100), rounded to the
nearest minor unit, never exceeds the gross amount; so net plus that tax is the gross amount. -/
theorem included_tax_within_gross (gross rate base : Nat) (hb : 0 < base)
    (h : gross * rate + (base + rate) / 2 ≤ 18446744073709551615) :
    rounded_quotient (line_total gross rate) (base + rate) ≤ gross ∧
      net_amount gross (rounded_quotient (line_total gross rate) (base + rate))
        + rounded_quotient (line_total gross rate) (base + rate) = gross := by
  have hp : gross * rate ≤ 18446744073709551615 := by omega
  have hd : 0 < base + rate := by omega
  have within : rounded_quotient (line_total gross rate) (base + rate) ≤ gross := by
    rw [line_total_exact _ _ hp, rounded_quotient_eq _ _ hd h]
    apply Nat.le_of_lt_succ
    rw [Nat.div_lt_iff_lt_mul hd, Nat.succ_mul, Nat.mul_add]
    generalize gross * base = gb
    generalize gross * rate = gr at h ⊢
    have : (base + rate) / 2 < base + rate := Nat.div_lt_self hd (by decide)
    omega
  exact ⟨within, net_plus_tax_is_gross _ _ within⟩

/-- The quote's goods total: its line totals added with the proved sum, in order. -/
def linesTotal (lines : List Nat) : Nat := lines.foldl amount_sum 0

theorem lines_fold_exact (lines : List Nat) (start : Nat)
    (h : start + lines.sum ≤ 18446744073709551615) :
    lines.foldl amount_sum start = start + lines.sum := by
  induction lines generalizing start with
  | nil => simp
  | cons line rest ih =>
    simp only [List.foldl_cons, List.sum_cons] at h ⊢
    rw [amount_sum_exact _ _ (by omega), ih _ (by omega)]
    omega

/-- In range, the goods total is exactly the sum of the line totals. -/
theorem lines_total_exact (lines : List Nat) (h : lines.sum ≤ 18446744073709551615) :
    linesTotal lines = lines.sum := by
  have := lines_fold_exact lines 0 (by simpa using h)
  simpa [linesTotal] using this

/-- The same lines in any order give the same goods total. -/
theorem lines_total_order_free (a b : List Nat) (p : a.Perm b) (h : a.sum ≤ 18446744073709551615) :
    linesTotal a = linesTotal b := by
  rw [lines_total_exact a h, lines_total_exact b (by rw [← p.sum_nat]; exact h), p.sum_nat]

/-- A net quote (tax added on top): payable = (lines + line tax) + gross shipping, and that is
the lines plus net shipping plus all tax (line tax and shipping tax). -/
theorem net_quote_total (lines : List Nat) (tax shipping shippingTax : Nat)
    (hs : shippingTax ≤ shipping)
    (h : lines.sum + tax + shipping ≤ 18446744073709551615) :
    amount_sum (amount_sum (linesTotal lines) tax) shipping
      = lines.sum + net_amount shipping shippingTax + (tax + shippingTax) := by
  rw [lines_total_exact lines (by omega), amount_sum_exact lines.sum tax (by omega),
    amount_sum_exact _ _ (by omega)]
  simp only [net_amount]; omega

/-- A gross quote (tax contained): payable = lines + shipping, and that is the net lines plus
net shipping plus all tax, whenever each tax is part of its gross amount. -/
theorem gross_quote_total (lines : List Nat) (tax shipping shippingTax : Nat)
    (ht : tax ≤ lines.sum) (hs : shippingTax ≤ shipping)
    (h : lines.sum + shipping ≤ 18446744073709551615) :
    amount_sum (linesTotal lines) shipping
      = net_amount lines.sum tax + net_amount shipping shippingTax + (tax + shippingTax) := by
  rw [lines_total_exact lines (by omega), amount_sum_exact _ _ h]
  simp only [net_amount]; omega

/-- A quote total is never below its goods total: adding shipping or tax never lowers it. -/
theorem quote_total_not_below_lines (lines : List Nat) (extra : Nat)
    (h : lines.sum ≤ 18446744073709551615) :
    linesTotal lines ≤ amount_sum (linesTotal lines) extra := by
  apply amount_sum_not_below; rw [lines_total_exact lines h]; exact h

/-- The same input gives the same quote total: the total is a function of the lines,
tax and shipping only (no hidden state), so equal inputs give equal totals. -/
theorem quote_total_deterministic (a b : List Nat) (tax shipping : Nat) (p : a.Perm b)
    (h : a.sum ≤ 18446744073709551615) :
    amount_sum (amount_sum (linesTotal a) tax) shipping
      = amount_sum (amount_sum (linesTotal b) tax) shipping := by
  rw [lines_total_order_free a b p h]

end CommerceKernel
