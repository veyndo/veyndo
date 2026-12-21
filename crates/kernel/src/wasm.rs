//! Ring-1 isolated Wasmtime/WIT ValuationPort with deterministic fuel & memory limits.
use crate::traits::{
    PolicyError, PortRuntimeKind, ValuationPort, VersionedPortId, canonical_sha256,
};
use crate::valuation::{
    PricedLine, ReferenceLinearValuation, TaxBreakdown, ValuationInput, ValuationOutput,
};
use std::sync::Arc;
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};

mod wit {
    wasmtime::component::bindgen!({
        path: "../../extensions/sdk/wit/kernel-valuation.wit",
        world: "valuation-port",
    });
}

struct GuestState {
    limits: StoreLimits,
}

/// Safe resource budgets enforced on every untrusted Ring-1 Wasm valuation call.
#[derive(Clone, Copy, Debug)]
pub struct WasmResourceBudget {
    pub fuel_limit: u64,
    pub max_memory_bytes: usize,
    pub max_table_elements: usize,
}

impl Default for WasmResourceBudget {
    fn default() -> Self {
        Self {
            fuel_limit: 100_000,
            max_memory_bytes: 1024 * 1024,
            max_table_elements: 256,
        }
    }
}

/// Isolated Wasmtime Component evaluator implementing `ValuationPort` identically to native Rust modules.
pub struct WasmValuationPort {
    engine: Arc<Engine>,
    component: Component,
    port_id: VersionedPortId,
    budget: WasmResourceBudget,
}

impl WasmValuationPort {
    pub fn from_wat(
        port_name: &str,
        version: &str,
        wat_source: &str,
        budget: WasmResourceBudget,
    ) -> Result<Self, PolicyError> {
        let mut cfg = Config::new();
        cfg.wasm_component_model(true);
        cfg.consume_fuel(true);
        let engine =
            Engine::new(&cfg).map_err(|e| PolicyError(format!("wasmtime engine error: {e}")))?;
        let wasm_bytes = wat::parse_str(wat_source)
            .map_err(|e| PolicyError(format!("invalid WAT component source: {e}")))?;
        let component = Component::new(&engine, &wasm_bytes)
            .map_err(|e| PolicyError(format!("invalid Wasm component: {e}")))?;
        let digest = canonical_sha256(&(port_name, version, wat_source)).map_err(PolicyError)?;
        let port_id =
            VersionedPortId::new(port_name, version, PortRuntimeKind::WasmComponent, digest)
                .map_err(|e| PolicyError(e.0))?;
        Ok(Self {
            engine: Arc::new(engine),
            component,
            port_id,
            budget,
        })
    }

    pub fn from_bytes(
        port_name: &str,
        version: &str,
        wasm_bytes: &[u8],
        budget: WasmResourceBudget,
    ) -> Result<Self, PolicyError> {
        let mut cfg = Config::new();
        cfg.wasm_component_model(true);
        cfg.consume_fuel(true);
        let engine =
            Engine::new(&cfg).map_err(|e| PolicyError(format!("wasmtime engine error: {e}")))?;
        let component = Component::new(&engine, wasm_bytes)
            .map_err(|e| PolicyError(format!("invalid Wasm component bytes: {e}")))?;
        let digest = canonical_sha256(&(port_name, version, wasm_bytes)).map_err(PolicyError)?;
        let port_id =
            VersionedPortId::new(port_name, version, PortRuntimeKind::WasmComponent, digest)
                .map_err(|e| PolicyError(e.0))?;
        Ok(Self {
            engine: Arc::new(engine),
            component,
            port_id,
            budget,
        })
    }
}

impl ValuationPort for WasmValuationPort {
    fn port_id(&self) -> &VersionedPortId {
        &self.port_id
    }

    fn evaluate(&self, input: ValuationInput) -> Result<ValuationOutput, PolicyError> {
        if input.selection_key.trim().is_empty() {
            return Err(PolicyError("selection_key must not be empty".into()));
        }
        if input.unit_minor < 0 {
            return Err(PolicyError("unit_minor must be non-negative".into()));
        }
        if input.currency.len() != 3 || !input.currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(PolicyError(format!(
                "invalid currency '{}'",
                input.currency
            )));
        }
        let input_digest = canonical_sha256(&input).map_err(PolicyError)?;

        let mut store = Store::new(
            &self.engine,
            GuestState {
                limits: StoreLimitsBuilder::new()
                    .memory_size(self.budget.max_memory_bytes)
                    .table_elements(self.budget.max_table_elements)
                    .instances(4)
                    .memories(1)
                    .tables(1)
                    .build(),
            },
        );
        store.limiter(|s| &mut s.limits);
        store
            .set_fuel(self.budget.fuel_limit)
            .map_err(|e| PolicyError(format!("set_fuel failed: {e}")))?;

        let linker = Linker::new(&self.engine);
        let bindings = wit::ValuationPort::instantiate(&mut store, &self.component, &linker)
            .map_err(|e| PolicyError(format!("component instantiation failed: {e:#}")))?;

        let result = bindings
            .veyndo_kernel_evaluator()
            .call_evaluate_line(
                &mut store,
                &input.selection_key,
                input.unit_minor,
                input.quantity,
                input.usage_units,
                input.tax_bps,
                &input.currency,
            )
            .map_err(|e| PolicyError(format!("wasm evaluation aborted: {e:#}")))?;

        if !result.accepted {
            return Err(PolicyError(format!(
                "wasm policy rejected: {}",
                result.reason_code
            )));
        }
        let expected_line = ReferenceLinearValuation::compute_line(
            &input.selection_key,
            input.unit_minor,
            input.quantity,
            input.usage_units,
            input.tax_bps,
            &input.currency,
        )?;
        let lines: Vec<PricedLine> = result
            .lines
            .into_iter()
            .map(|l| PricedLine {
                line_id: l.line_id,
                unit: l.unit,
                unit_minor: l.unit_minor,
                quantity: l.quantity,
                total_minor: l.total_minor,
                tax_bps: l.tax_bps,
                tax_minor: l.tax_minor,
            })
            .collect();
        let base_minor = expected_line.1.base_minor;
        let tax_breakdown = lines
            .iter()
            .map(|l| TaxBreakdown {
                tax_bps: l.tax_bps,
                base_minor,
                tax_minor: l.tax_minor,
                currency: result.currency.clone(),
            })
            .collect();

        Ok(ValuationOutput {
            accepted: true,
            reason_code: result.reason_code,
            port_digest: self.port_id.digest.clone(),
            input_digest,
            lines,
            tax_breakdown,
            constraints: Vec::new(),
            currency: result.currency,
            total_minor: result.total_minor,
            tax_minor: result.tax_minor,
        })
    }
}

/// Pure WebAssembly Component (WAT) implementing `veyndo:kernel/evaluator@1.0.0` matching native linear tax math.
pub const LINEAR_EVALUATOR_WAT: &str = r#"
(component
  (core module $m
    (memory (export "memory") 1 4)
    (global $bump (mut i32) (i32.const 4096))
    (data (i32.const 64) "ok")

    (func (export "cabi_realloc") (param $orig i32) (param $old_size i32) (param $align i32) (param $new_size i32) (result i32)
      (local $ptr i32)
      (local $mask i32)
      (local.set $mask (i32.sub (local.get $align) (i32.const 1)))
      (local.set $ptr (i32.and (i32.add (global.get $bump) (local.get $mask)) (i32.xor (local.get $mask) (i32.const -1))))
      (global.set $bump (i32.add (local.get $ptr) (local.get $new_size)))
      (local.get $ptr)
    )

    ;; evaluate-line(sel_ptr, sel_len, unit_minor:i64, qty:i64, usage:i64, tax_bps:i32, cur_ptr, cur_len) -> res_ptr
    (func (export "evaluate-line")
      (param $sel_ptr i32) (param $sel_len i32)
      (param $unit_minor i64) (param $qty i64) (param $usage i64)
      (param $tax_bps i32) (param $cur_ptr i32) (param $cur_len i32)
      (result i32)
      (local $total_units i64)
      (local $net_minor i64)
      (local $tax_minor i64)
      (local $total_minor i64)
      (local $line_ptr i32)
      (local $res_ptr i32)

      (local.set $total_units (i64.add (local.get $qty) (local.get $usage)))
      (local.set $net_minor (i64.mul (local.get $unit_minor) (local.get $total_units)))
      (local.set $tax_minor (i64.div_s (i64.mul (local.get $net_minor) (i64.extend_i32_u (local.get $tax_bps))) (i64.const 10000)))
      (local.set $total_minor (i64.add (local.get $net_minor) (local.get $tax_minor)))

      ;; Allocate single priced-line element (56 bytes, 8-aligned at 1024)
      (local.set $line_ptr (i32.const 1024))
      ;; offset 0: line-id string (sel_ptr, sel_len)
      (i32.store (local.get $line_ptr) (local.get $sel_ptr))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 4)) (local.get $sel_len))
      ;; offset 8: unit string (cur_ptr, cur_len)
      (i32.store (i32.add (local.get $line_ptr) (i32.const 8)) (local.get $cur_ptr))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 12)) (local.get $cur_len))
      ;; offset 16: unit-minor: s64
      (i64.store (i32.add (local.get $line_ptr) (i32.const 16)) (local.get $unit_minor))
      ;; offset 24: quantity: u64
      (i64.store (i32.add (local.get $line_ptr) (i32.const 24)) (local.get $total_units))
      ;; offset 32: total-minor: s64
      (i64.store (i32.add (local.get $line_ptr) (i32.const 32)) (local.get $total_minor))
      ;; offset 40: tax-bps: u32
      (i32.store (i32.add (local.get $line_ptr) (i32.const 40)) (local.get $tax_bps))
      ;; offset 48: tax-minor: s64
      (i64.store (i32.add (local.get $line_ptr) (i32.const 48)) (local.get $tax_minor))

      ;; Allocate evaluation-result record (48 bytes, 8-aligned at 1280)
      (local.set $res_ptr (i32.const 1280))
      ;; offset 0: accepted = true (1)
      (i32.store8 (local.get $res_ptr) (i32.const 1))
      ;; offset 4: reason-code ("ok", len 2)
      (i32.store (i32.add (local.get $res_ptr) (i32.const 4)) (i32.const 64))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 8)) (i32.const 2))
      ;; offset 12: lines (ptr = 1024, len = 1)
      (i32.store (i32.add (local.get $res_ptr) (i32.const 12)) (local.get $line_ptr))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 16)) (i32.const 1))
      ;; offset 20: currency (cur_ptr, cur_len)
      (i32.store (i32.add (local.get $res_ptr) (i32.const 20)) (local.get $cur_ptr))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 24)) (local.get $cur_len))
      ;; offset 32: total-minor: s64
      (i64.store (i32.add (local.get $res_ptr) (i32.const 32)) (local.get $total_minor))
      ;; offset 40: tax-minor: s64
      (i64.store (i32.add (local.get $res_ptr) (i32.const 40)) (local.get $tax_minor))

      (local.get $res_ptr)
    )
  )
  (core instance $mi (instantiate $m))
  (alias core export $mi "memory" (core memory $mem))
  (alias core export $mi "cabi_realloc" (core func $realloc))

  (type $priced-line (record
    (field "line-id" string)
    (field "unit" string)
    (field "unit-minor" s64)
    (field "quantity" u64)
    (field "total-minor" s64)
    (field "tax-bps" u32)
    (field "tax-minor" s64)
  ))
  (type $eval-result (record
    (field "accepted" bool)
    (field "reason-code" string)
    (field "lines" (list $priced-line))
    (field "currency" string)
    (field "total-minor" s64)
    (field "tax-minor" s64)
  ))
  (func $evaluate-line
    (param "selection-key" string)
    (param "unit-minor" s64)
    (param "quantity" u64)
    (param "usage-units" u64)
    (param "tax-bps" u32)
    (param "currency" string)
    (result $eval-result)
    (canon lift (core func $mi "evaluate-line") (memory $mem) (realloc $realloc))
  )
  (instance $evaluator
    (export "priced-line" (type $priced-line))
    (export "evaluation-result" (type $eval-result))
    (export "evaluate-line" (func $evaluate-line))
  )
  (export "veyndo:kernel/evaluator@1.0.0" (instance $evaluator))
)
"#;

/// Runaway infinite-loop WAT component used to verify hard Wasmtime fuel trapping.
pub const FUEL_BOMB_EVALUATOR_WAT: &str = r#"
(component
  (core module $m
    (memory (export "memory") 1 4)
    (global $bump (mut i32) (i32.const 4096))
    (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32)
      (local $ptr i32)
      (local.set $ptr (global.get $bump))
      (global.set $bump (i32.add (local.get $ptr) (local.get 3)))
      (local.get $ptr)
    )
    (func (export "evaluate-line") (param i32 i32 i64 i64 i64 i32 i32 i32) (result i32)
      (loop $spin
        (br $spin)
      )
      (i32.const 0)
    )
  )
  (core instance $mi (instantiate $m))
  (alias core export $mi "memory" (core memory $mem))
  (alias core export $mi "cabi_realloc" (core func $realloc))
  (type $priced-line (record
    (field "line-id" string)
    (field "unit" string)
    (field "unit-minor" s64)
    (field "quantity" u64)
    (field "total-minor" s64)
    (field "tax-bps" u32)
    (field "tax-minor" s64)
  ))
  (type $eval-result (record
    (field "accepted" bool)
    (field "reason-code" string)
    (field "lines" (list $priced-line))
    (field "currency" string)
    (field "total-minor" s64)
    (field "tax-minor" s64)
  ))
  (func $evaluate-line
    (param "selection-key" string)
    (param "unit-minor" s64)
    (param "quantity" u64)
    (param "usage-units" u64)
    (param "tax-bps" u32)
    (param "currency" string)
    (result $eval-result)
    (canon lift (core func $mi "evaluate-line") (memory $mem) (realloc $realloc))
  )
  (instance $evaluator
    (export "priced-line" (type $priced-line))
    (export "evaluation-result" (type $eval-result))
    (export "evaluate-line" (func $evaluate-line))
  )
  (export "veyndo:kernel/evaluator@1.0.0" (instance $evaluator))
)
"#;

#[cfg(test)]
mod tests {
    use super::{
        FUEL_BOMB_EVALUATOR_WAT, LINEAR_EVALUATOR_WAT, ReferenceLinearValuation, ValuationInput,
        ValuationPort, WasmResourceBudget, WasmValuationPort,
    };

    #[test]
    fn wasm_and_rust_valuation_ports_produce_bit_identical_line_math() {
        let rust_port = ReferenceLinearValuation::new("eval.linear", "1.0.0");
        let wasm_port = WasmValuationPort::from_wat(
            "eval.linear",
            "1.0.0",
            LINEAR_EVALUATOR_WAT,
            WasmResourceBudget::default(),
        )
        .expect("compile linear WAT component");

        let input = ValuationInput {
            selection_key: "device-rental-monthly".into(),
            unit_minor: 1495,
            quantity: 3,
            usage_units: 7,
            tax_bps: 1900,
            currency: "EUR".into(),
            time_epoch_secs: 1_760_000_000,
            context: Default::default(),
        };

        let rust_out = rust_port.evaluate(input.clone()).expect("rust evaluate");
        let wasm_out = wasm_port.evaluate(input).expect("wasm evaluate");

        assert_eq!(rust_out.total_minor, wasm_out.total_minor);
        assert_eq!(rust_out.tax_minor, wasm_out.tax_minor);
        assert_eq!(rust_out.currency, wasm_out.currency);
        assert_eq!(rust_out.lines, wasm_out.lines);
        assert_eq!(rust_out.tax_breakdown, wasm_out.tax_breakdown);
        assert_eq!(rust_out.input_digest, wasm_out.input_digest);
    }

    #[test]
    fn runaway_wasm_evaluator_is_aborted_by_fuel_budget() {
        let bomb = WasmValuationPort::from_wat(
            "eval.bomb",
            "1.0.0",
            FUEL_BOMB_EVALUATOR_WAT,
            WasmResourceBudget {
                fuel_limit: 5_000,
                ..WasmResourceBudget::default()
            },
        )
        .expect("compile bomb WAT component");

        let err = bomb
            .evaluate(ValuationInput {
                selection_key: "item".into(),
                unit_minor: 100,
                quantity: 1,
                usage_units: 0,
                tax_bps: 0,
                currency: "EUR".into(),
                time_epoch_secs: 0,
                context: Default::default(),
            })
            .expect_err("infinite loop must trap on fuel limit");
        assert!(
            err.0.contains("wasm evaluation aborted"),
            "unexpected error: {err}"
        );
    }
}
