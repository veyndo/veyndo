/** WebAssembly helpers a compiled hook uses. Only the ones a program needs are written into its component. */

/** Each helper names the helpers it calls itself. A trap helper is named after the rule that stopped the hook, so the name reaches the author. */
const HELPERS = {
  whole_minor_units_required: { text: `(func $whole_minor_units_required (result f64) unreachable)` },
  amount_out_of_range: { text: `(func $amount_out_of_range (result f64) unreachable)` },
  index_out_of_range: { text: `(func $index_out_of_range (result i32) unreachable)` },
  value_is_missing: { text: `(func $value_is_missing (result i32) unreachable)` },
  remainder_needs_whole_numbers: { text: `(func $remainder_needs_whole_numbers (result f64) unreachable)` },
  record_field_missing_or_other_kind: { text: `(func $record_field_missing_or_other_kind (result i32) unreachable)` },
  record_number_is_not_whole: { text: `(func $record_number_is_not_whole (result f64) unreachable)` },
  new: { text: `(func $new (param $size i32) (result i32) (call $realloc (i32.const 0) (i32.const 0) (i32.const 8) (local.get $size)))` },
  safe: {
    needs: ["amount_out_of_range"],
    text: `(func $safe (param $v i64) (result f64)
 (if (result f64) (i32.or (i64.gt_s (local.get $v) (i64.const 9007199254740991)) (i64.lt_s (local.get $v) (i64.const -9007199254740991)))
  (then (call $amount_out_of_range)) (else (f64.convert_i64_s (local.get $v)))))`,
  },
  present: {
    needs: ["value_is_missing"],
    text: `(func $present (param $v i32) (result i32) (if (result i32) (local.get $v) (then (local.get $v)) (else (call $value_is_missing))))`,
  },
  at: {
    needs: ["index_out_of_range"],
    text: `(func $at (param $list i32) (param $i f64) (result i32) (local $n i32)
 (if (i32.eqz (i32.and (f64.ge (local.get $i) (f64.const 0)) (f64.lt (local.get $i) (f64.convert_i32_u (i32.load offset=4 (local.get $list)))))) (then (return (call $index_out_of_range))))
 (local.set $n (i32.trunc_f64_u (local.get $i)))
 (if (f64.ne (f64.convert_i32_u (local.get $n)) (local.get $i)) (then (return (call $index_out_of_range))))
 (i32.add (i32.load (local.get $list)) (i32.shl (local.get $n) (i32.const 3))))`,
  },
  round: {
    text: `(func $round (param $v f64) (result f64)
 (if (result f64) (f64.ge (f64.sub (local.get $v) (f64.floor (local.get $v))) (f64.const 0.5)) (then (f64.ceil (local.get $v))) (else (f64.floor (local.get $v)))))`,
  },
  rem: {
    needs: ["remainder_needs_whole_numbers"],
    text: `(func $rem (param $a f64) (param $b f64) (result f64)
 (if (i32.or (i32.or (f64.ne (f64.trunc (local.get $a)) (local.get $a)) (f64.ne (f64.trunc (local.get $b)) (local.get $b)))
   (i32.or (f64.gt (f64.abs (local.get $a)) (f64.const 9007199254740991)) (i32.or (f64.gt (f64.abs (local.get $b)) (f64.const 9007199254740991)) (f64.eq (local.get $b) (f64.const 0)))))
  (then (return (call $remainder_needs_whole_numbers))))
 (f64.convert_i64_s (i64.rem_s (i64.trunc_f64_s (local.get $a)) (i64.trunc_f64_s (local.get $b)))))`,
  },
  bytes_eq: {
    text: `(func $bytes_eq (param $a i32) (param $b i32) (param $n i32) (result i32)
 (loop $next
  (if (i32.eqz (local.get $n)) (then (return (i32.const 1))))
  (if (i32.ne (i32.load8_u (local.get $a)) (i32.load8_u (local.get $b))) (then (return (i32.const 0))))
  (local.set $a (i32.add (local.get $a) (i32.const 1))) (local.set $b (i32.add (local.get $b) (i32.const 1)))
  (local.set $n (i32.sub (local.get $n) (i32.const 1))) (br $next)) (unreachable))`,
  },
  str_eq: {
    needs: ["bytes_eq"],
    text: `(func $str_eq (param $a i32) (param $b i32) (result i32)
 (if (i32.or (i32.eqz (local.get $a)) (i32.eqz (local.get $b))) (then (return (i32.eq (local.get $a) (local.get $b)))))
 (if (i32.ne (i32.load offset=4 (local.get $a)) (i32.load offset=4 (local.get $b))) (then (return (i32.const 0))))
 (call $bytes_eq (i32.load (local.get $a)) (i32.load (local.get $b)) (i32.load offset=4 (local.get $a))))`,
  },
  starts: {
    needs: ["bytes_eq"],
    text: `(func $starts (param $a i32) (param $b i32) (result i32)
 (if (i32.lt_u (i32.load offset=4 (local.get $a)) (i32.load offset=4 (local.get $b))) (then (return (i32.const 0))))
 (call $bytes_eq (i32.load (local.get $a)) (i32.load (local.get $b)) (i32.load offset=4 (local.get $b))))`,
  },
  ends: {
    needs: ["bytes_eq"],
    text: `(func $ends (param $a i32) (param $b i32) (result i32)
 (if (i32.lt_u (i32.load offset=4 (local.get $a)) (i32.load offset=4 (local.get $b))) (then (return (i32.const 0))))
 (call $bytes_eq (i32.sub (i32.add (i32.load (local.get $a)) (i32.load offset=4 (local.get $a))) (i32.load offset=4 (local.get $b))) (i32.load (local.get $b)) (i32.load offset=4 (local.get $b))))`,
  },
  contains: {
    needs: ["bytes_eq"],
    text: `(func $contains (param $a i32) (param $b i32) (result i32) (local $i i32) (local $last i32)
 (if (i32.lt_u (i32.load offset=4 (local.get $a)) (i32.load offset=4 (local.get $b))) (then (return (i32.const 0))))
 (local.set $last (i32.sub (i32.load offset=4 (local.get $a)) (i32.load offset=4 (local.get $b))))
 (loop $next
  (if (call $bytes_eq (i32.add (i32.load (local.get $a)) (local.get $i)) (i32.load (local.get $b)) (i32.load offset=4 (local.get $b))) (then (return (i32.const 1))))
  (local.set $i (i32.add (local.get $i) (i32.const 1)))
  (br_if $next (i32.le_u (local.get $i) (local.get $last)))) (i32.const 0))`,
  },
  text_copy: {
    needs: ["new"],
    text: `(func $text_copy (param $from i32) (result i32) (local $to i32)
 (local.set $to (call $new (i32.const 8))) (i64.store (local.get $to) (i64.load align=4 (local.get $from))) (local.get $to))`,
  },
  money: {
    needs: ["new", "safe", "text_copy"], slots: ["minor", "currency", "scale"],
    text: `(func $money (param $from i32) (result i32) (local $to i32)
 (local.set $to (call $new (i32.const @SIZE@)))
 (f64.store offset=@minor@ (local.get $to) (call $safe (i64.load (local.get $from))))
 (i32.store offset=@currency@ (local.get $to) (call $text_copy (i32.add (local.get $from) (i32.const 8))))
 (f64.store offset=@scale@ (local.get $to) (f64.convert_i32_u (i32.load8_u offset=16 (local.get $from)))) (local.get $to))`,
  },
  cart: {
    needs: ["new", "money", "text_copy"], slots: ["items", "subtotal", "id", "quantity", "price"], globals: ["(global $cart_object (mut i32) (i32.const 0))"],
    text: `(func $cart (result i32) (local $list i32) (local $n i32) (local $i i32) (local $from i32) (local $slots i32) (local $item i32)
 (if (global.get $cart_object) (then (return (global.get $cart_object))))
 (global.set $cart_object (call $new (i32.const @SIZE@)))
 (local.set $from (i32.load (i32.const 256))) (local.set $n (i32.load (i32.const 260)))
 (local.set $list (call $new (i32.const 8))) (local.set $slots (call $new (i32.shl (local.get $n) (i32.const 3))))
 (i32.store (local.get $list) (local.get $slots)) (i32.store offset=4 (local.get $list) (local.get $n))
 (block $done (loop $next
  (br_if $done (i32.ge_u (local.get $i) (local.get $n)))
  (local.set $item (call $new (i32.const @SIZE@)))
  (i32.store offset=@id@ (local.get $item) (call $text_copy (local.get $from)))
  (f64.store offset=@quantity@ (local.get $item) (f64.convert_i32_u (i32.load offset=8 (local.get $from))))
  (i32.store offset=@price@ (local.get $item) (call $money (i32.add (local.get $from) (i32.const 16))))
  (i32.store (local.get $slots) (local.get $item))
  (local.set $slots (i32.add (local.get $slots) (i32.const 8))) (local.set $from (i32.add (local.get $from) (i32.const 40)))
  (local.set $i (i32.add (local.get $i) (i32.const 1))) (br $next)))
 (i32.store offset=@items@ (global.get $cart_object) (local.get $list))
 (i32.store offset=@subtotal@ (global.get $cart_object) (call $money (i32.const 264))) (global.get $cart_object))`,
  },
  product: {
    needs: ["new", "money", "text_copy"], slots: ["id", "stock", "price"], host: "product",
    text: `(func $product (param $id i32) (result i32) (local $area i32) (local $to i32)
 (local.set $area (call $new (i32.const 48)))
 (call $host_product (i32.load (local.get $id)) (i32.load offset=4 (local.get $id)) (local.get $area))
 (if (i32.eqz (i32.load8_u (local.get $area))) (then (return (i32.const 0))))
 (local.set $to (call $new (i32.const @SIZE@)))
 (i32.store offset=@id@ (local.get $to) (call $text_copy (i32.add (local.get $area) (i32.const 8))))
 (f64.store offset=@stock@ (local.get $to) (f64.convert_i32_u (i32.load offset=16 (local.get $area))))
 (i32.store offset=@price@ (local.get $to) (call $money (i32.add (local.get $area) (i32.const 24)))) (local.get $to))`,
  },
  record: {
    needs: ["new"], host: "record",
    text: `(func $record (param $entity i32) (param $id i32) (result i32) (local $area i32)
 (local.set $area (call $new (i32.const 32)))
 (call $host_record (i32.load (local.get $entity)) (i32.load offset=4 (local.get $entity)) (i32.load (local.get $id)) (i32.load offset=4 (local.get $id)) (local.get $area))
 (if (result i32) (i32.load8_u (local.get $area)) (then (i32.add (local.get $area) (i32.const 24))) (else (i32.const 0))))`,
  },
  // Address of the value of one member of a JSON object without spaces, or 0. Strings and nested values are skipped as a whole.
  json: {
    needs: ["bytes_eq"],
    text: `(func $json (param $doc i32) (param $key i32) (result i32) (local $p i32) (local $end i32) (local $start i32) (local $depth i32) (local $c i32) (local $found i32)
 (local.set $p (i32.add (i32.load (local.get $doc)) (i32.const 1))) (local.set $end (i32.add (i32.load (local.get $doc)) (i32.load offset=4 (local.get $doc))))
 (loop $next
  (if (i32.ge_u (local.get $p) (local.get $end)) (then (return (i32.const 0))))
  (local.set $c (i32.load8_u (local.get $p)))
  (if (i32.eq (local.get $c) (i32.const 34)) (then
   (local.set $start (i32.add (local.get $p) (i32.const 1)))
   (loop $chars
    (local.set $p (i32.add (local.get $p) (i32.const 1)))
    (if (i32.eq (i32.load8_u (local.get $p)) (i32.const 92)) (then (local.set $p (i32.add (local.get $p) (i32.const 1))) (br $chars)))
    (br_if $chars (i32.ne (i32.load8_u (local.get $p)) (i32.const 34))))
   (if (i32.and (i32.eqz (local.get $depth)) (i32.eq (i32.load8_u offset=1 (local.get $p)) (i32.const 58))) (then
    (if (i32.eq (i32.sub (local.get $p) (local.get $start)) (i32.load offset=4 (local.get $key))) (then
     (if (call $bytes_eq (local.get $start) (i32.load (local.get $key)) (i32.load offset=4 (local.get $key))) (then (return (i32.add (local.get $p) (i32.const 2))))))))))
  (else
   (if (i32.or (i32.eq (local.get $c) (i32.const 123)) (i32.eq (local.get $c) (i32.const 91))) (then (local.set $depth (i32.add (local.get $depth) (i32.const 1)))))
   (if (i32.or (i32.eq (local.get $c) (i32.const 125)) (i32.eq (local.get $c) (i32.const 93))) (then
    (if (i32.eqz (local.get $depth)) (then (return (i32.const 0)))) (local.set $depth (i32.sub (local.get $depth) (i32.const 1)))))))
  (local.set $p (i32.add (local.get $p) (i32.const 1))) (br $next)) (unreachable))`,
  },
  // A JSON string with the escapes serde writes: quotes, backslashes and control characters.
  json_text: {
    needs: ["new"],
    text: `(func $json_text (param $p i32) (result i32) (local $out i32) (local $w i32) (local $q i32) (local $c i32)
 (local.set $q (local.get $p))
 (loop $scan
  (local.set $q (i32.add (local.get $q) (i32.const 1)))
  (if (i32.eq (i32.load8_u (local.get $q)) (i32.const 92)) (then (local.set $q (i32.add (local.get $q) (i32.const 1))) (br $scan)))
  (br_if $scan (i32.ne (i32.load8_u (local.get $q)) (i32.const 34))))
 (local.set $out (call $new (i32.const 8)))
 (local.set $w (call $new (i32.sub (local.get $q) (local.get $p)))) (i32.store (local.get $out) (local.get $w))
 (local.set $p (i32.add (local.get $p) (i32.const 1)))
 (block $done (loop $copy
  (br_if $done (i32.ge_u (local.get $p) (local.get $q)))
  (local.set $c (i32.load8_u (local.get $p)))
  (if (i32.eq (local.get $c) (i32.const 92)) (then
   (local.set $p (i32.add (local.get $p) (i32.const 1))) (local.set $c (i32.load8_u (local.get $p)))
   (if (i32.eq (local.get $c) (i32.const 110)) (then (local.set $c (i32.const 10))))
   (if (i32.eq (local.get $c) (i32.const 114)) (then (local.set $c (i32.const 13))))
   (if (i32.eq (local.get $c) (i32.const 116)) (then (local.set $c (i32.const 9))))
   (if (i32.eq (local.get $c) (i32.const 98)) (then (local.set $c (i32.const 8))))
   (if (i32.eq (local.get $c) (i32.const 102)) (then (local.set $c (i32.const 12))))
   (if (i32.eq (local.get $c) (i32.const 117)) (then
    (local.set $c (i32.add (i32.shl (i32.and (i32.load8_u offset=3 (local.get $p)) (i32.const 15)) (i32.const 4))
     (i32.and (i32.add (i32.load8_u offset=4 (local.get $p)) (i32.mul (i32.shr_u (i32.load8_u offset=4 (local.get $p)) (i32.const 6)) (i32.const 9))) (i32.const 15))))
    (local.set $p (i32.add (local.get $p) (i32.const 4)))))))
  (i32.store8 (local.get $w) (local.get $c)) (local.set $w (i32.add (local.get $w) (i32.const 1)))
  (local.set $p (i32.add (local.get $p) (i32.const 1))) (br $copy)))
 (i32.store offset=4 (local.get $out) (i32.sub (local.get $w) (i32.load (local.get $out)))) (local.get $out))`,
  },
  // A plain JSON decimal as whole units of the last kept decimal. Digits that would be lost stop the hook.
  json_amount: {
    needs: ["record_number_is_not_whole"],
    text: `(func $json_amount (param $p i32) (param $scale i32) (result f64) (local $v i64) (local $c i32) (local $minus i32) (local $point i32)
 (if (i32.eq (i32.load8_u (local.get $p)) (i32.const 45)) (then (local.set $minus (i32.const 1)) (local.set $p (i32.add (local.get $p) (i32.const 1)))))
 (block $done (loop $next
  (local.set $c (i32.load8_u (local.get $p)))
  (if (i32.eq (local.get $c) (i32.const 46)) (then (local.set $point (i32.const 1)))
  (else
   (br_if $done (i32.gt_u (i32.sub (local.get $c) (i32.const 48)) (i32.const 9)))
   (if (i32.and (local.get $point) (i32.eqz (local.get $scale)))
    (then (if (i32.ne (local.get $c) (i32.const 48)) (then (return (call $record_number_is_not_whole)))))
    (else
     (local.set $v (i64.add (i64.mul (local.get $v) (i64.const 10)) (i64.extend_i32_u (i32.sub (local.get $c) (i32.const 48)))))
     (if (i64.gt_u (local.get $v) (i64.const 900719925474099)) (then (return (call $record_number_is_not_whole))))
     (if (local.get $point) (then (local.set $scale (i32.sub (local.get $scale) (i32.const 1)))))))))
  (local.set $p (i32.add (local.get $p) (i32.const 1))) (br $next)))
 (if (i32.eq (i32.or (local.get $c) (i32.const 32)) (i32.const 101)) (then (return (call $record_number_is_not_whole))))
 (block $scaled (loop $more (br_if $scaled (i32.eqz (local.get $scale))) (local.set $v (i64.mul (local.get $v) (i64.const 10))) (local.set $scale (i32.sub (local.get $scale) (i32.const 1))) (br $more)))
 (if (result f64) (local.get $minus) (then (f64.neg (f64.convert_i64_s (local.get $v)))) (else (f64.convert_i64_s (local.get $v)))))`,
  },
  record_text: {
    needs: ["json", "json_text", "record_field_missing_or_other_kind"],
    text: `(func $record_text (param $r i32) (param $key i32) (result i32) (local $p i32)
 (local.set $p (call $json (local.get $r) (local.get $key)))
 (if (i32.eqz (local.get $p)) (then (return (call $record_field_missing_or_other_kind))))
 (if (i32.ne (i32.load8_u (local.get $p)) (i32.const 34)) (then (return (call $record_field_missing_or_other_kind))))
 (call $json_text (local.get $p)))`,
  },
  record_whole: {
    needs: ["json", "json_amount", "record_field_missing_or_other_kind"],
    text: `(func $record_whole (param $r i32) (param $key i32) (result f64) (local $p i32) (local $c i32)
 (local.set $p (call $json (local.get $r) (local.get $key)))
 (if (i32.eqz (local.get $p)) (then (drop (call $record_field_missing_or_other_kind))))
 (local.set $c (i32.load8_u (local.get $p)))
 (if (i32.and (i32.ne (local.get $c) (i32.const 45)) (i32.gt_u (i32.sub (local.get $c) (i32.const 48)) (i32.const 9))) (then (drop (call $record_field_missing_or_other_kind))))
 (call $json_amount (local.get $p) (i32.const 0)))`,
  },
  record_flag: {
    needs: ["json", "record_field_missing_or_other_kind"],
    text: `(func $record_flag (param $r i32) (param $key i32) (result i32) (local $p i32) (local $c i32)
 (local.set $p (call $json (local.get $r) (local.get $key)))
 (if (i32.eqz (local.get $p)) (then (return (call $record_field_missing_or_other_kind))))
 (local.set $c (i32.load8_u (local.get $p)))
 (if (i32.eq (local.get $c) (i32.const 116)) (then (return (i32.const 1))))
 (if (i32.eq (local.get $c) (i32.const 102)) (then (return (i32.const 0))))
 (call $record_field_missing_or_other_kind))`,
  },
  record_has: {
    needs: ["json"],
    text: `(func $record_has (param $r i32) (param $key i32) (result i32) (local $p i32)
 (local.set $p (call $json (local.get $r) (local.get $key)))
 (if (i32.eqz (local.get $p)) (then (return (i32.const 0)))) (i32.ne (i32.load8_u (local.get $p)) (i32.const 110)))`,
  },
  input_text: {
    needs: ["json", "json_text", "new"],
    text: `(func $input_text (param $doc i32) (param $key i32) (result i32) (local $p i32)
 (local.set $p (call $json (local.get $doc) (local.get $key)))
 (if (local.get $p) (then (if (i32.eq (i32.load8_u (local.get $p)) (i32.const 34)) (then (return (call $json_text (local.get $p)))))))
 (call $new (i32.const 8)))`,
  },
  // The host sends the delivery cost as a decimal amount; the program sees minor units.
  input_shipping: {
    needs: ["json", "json_amount", "new"],
    text: `(func $input_shipping (param $doc i32) (param $costs i32) (param $total i32) (result f64) (local $p i32) (local $inner i32)
 (local.set $p (call $json (local.get $doc) (local.get $costs)))
 (if (i32.eqz (local.get $p)) (then (return (f64.const 0))))
 (if (i32.ne (i32.load8_u (local.get $p)) (i32.const 123)) (then (return (f64.const 0))))
 (local.set $inner (call $new (i32.const 8))) (i32.store (local.get $inner) (local.get $p))
 (i32.store offset=4 (local.get $inner) (i32.sub (i32.add (i32.load (local.get $doc)) (i32.load offset=4 (local.get $doc))) (local.get $p)))
 (local.set $p (call $json (local.get $inner) (local.get $total)))
 (if (i32.eqz (local.get $p)) (then (return (f64.const 0))))
 (call $json_amount (local.get $p) (i32.load8_u (i32.const 280))))`,
  },
};

/** Helpers that only stop a hook. */
export const TRAPS = Object.entries(HELPERS).filter(([, helper]) => helper.text.endsWith("unreachable)")).map(([name]) => name);

/** The requested helpers and everything they need, in a stable order. */
export function closure(names) {
  const wanted = new Set();
  const add = (name) => {
    if (wanted.has(name)) return;
    wanted.add(name);
    (HELPERS[name].needs ?? []).forEach(add);
  };
  names.forEach(add);
  return Object.entries(HELPERS).filter(([name]) => wanted.has(name)).map(([, helper]) => helper);
}

/** The typed component around a compiled program. It has the interface of extensions/sdk/wit/commerce.wit and nothing else. */
export function component({ guest, heap, host }) {
  const lower = (name) => `
  (alias export $context "${name}" (func $${name}-func))
  (core func $read-${name} (canon lower (func $${name}-func) (memory $mem) (realloc $alloc)))`;
  const used = ["cart", "product", "record"].filter((name) => name === "cart" || host.has(name));
  return `(component
  (import "veyndo:commerce/context@1.0.0" (instance $context
    (type $money-local (record (field "minor" s64) (field "currency" string) (field "scale" u8)))
    (export "money" (type $money (eq $money-local)))
    (type $item-local (record (field "id" string) (field "quantity" u32) (field "price" $money)))
    (export "cart-item" (type $item (eq $item-local)))
    (type $items (list $item))
    (type $cart-local (record (field "items" $items) (field "subtotal" $money)))
    (export "cart-snapshot" (type $cart (eq $cart-local)))
    (type $product-local (record (field "id" string) (field "stock" u32) (field "price" $money)))
    (export "product-snapshot" (type $product (eq $product-local)))
    (type $maybe-product (option $product))
    (type $record-local (record (field "id" string) (field "revision" u64) (field "fields-json" string)))
    (export "app-record" (type $record (eq $record-local)))
    (type $maybe-record (option $record))
    (export "cart" (func (result $cart)))
    (export "product" (func (param "id" string) (result $maybe-product)))
    (export "record" (func (param "entity" string) (param "id" string) (result $maybe-record)))))
  (alias export $context "money" (type $money))
  (core module $memory
    (memory (export "memory") 1 16)
    (global $heap (mut i32) (i32.const ${heap}))
    (func (export "realloc") (param i32 i32 i32 i32) (result i32) (local $p i32) (local $need i32)
      (local.set $p (global.get $heap))
      (global.set $heap (i32.and (i32.add (i32.add (local.get $p) (local.get 3)) (i32.const 7)) (i32.const -8)))
      (local.set $need (i32.sub (i32.shr_u (i32.add (global.get $heap) (i32.const 65535)) (i32.const 16)) (memory.size)))
      (if (i32.gt_s (local.get $need) (i32.const 0)) (then (if (i32.eq (memory.grow (local.get $need)) (i32.const -1)) (then (unreachable)))))
      (local.get $p)))
  (core instance $mem (instantiate $memory))
  (alias core export $mem "memory" (core memory $mem))
  (alias core export $mem "realloc" (core func $alloc))${used.map(lower).join("")}
  (core instance $host (export "memory" (memory $mem)) (export "realloc" (func $alloc))${used.map((name) => ` (export "${name}" (func $read-${name}))`).join("")})
  (core module $guest
${guest})
  (core instance $code (instantiate $guest (with "host" (instance $host))))
  (type $kind (enum "price" "shipping" "discount" "validation"))
  (type $outcome (record (field "adjustment" $money) (field "accepted" bool) (field "reason-code" string)))
  (func $evaluate (param "hook" $kind) (param "input" string) (result $outcome)
    (canon lift (core func $code "evaluate") (memory $mem) (realloc $alloc)))
  (instance $hooks (export "kind" (type $kind)) (export "outcome" (type $outcome)) (export "evaluate" (func $evaluate)))
  (export "veyndo:commerce/hooks@1.0.0" (instance $hooks)))
`;
}
