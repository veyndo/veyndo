//! Bind typed, in-process calculations to the same module graph and verified locks as applications.
//! These functions accept caller-owned data only. There is no tenant context, database, external
//! effect, dynamic code loading or forwarding to a server operation on this path.
use crate::{
    Catalog, Check, Module, OperationRef,
    module::{CapabilityModule, CompositionRing, register as register_module},
    plan,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{BufRead, Read, Write};

const MAX_INPUT: u64 = 1_048_576;
type Execute = Box<dyn Fn(Value) -> Check<Value> + Send + Sync>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contract {
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub output_schema: Value,
}

struct Binding {
    contract: Contract,
    source_hash: String,
    execute: Execute,
}

/// The embedding program supplies all implementations. Project files only select among them.
#[derive(Default)]
pub struct Registry {
    functions: BTreeMap<String, Binding>,
}

impl Registry {
    pub fn register<I: DeserializeOwned + 'static, O: Serialize + 'static>(
        &mut self,
        catalog: &mut Catalog,
        contract: Contract,
        source_hash: &str,
        calculate: fn(I) -> Check<O>,
    ) -> Check<()> {
        let name = contract.name;
        if name.split('.').count() < 2
            || !name.split('.').all(|segment| {
                segment.starts_with(|c: char| c.is_ascii_lowercase())
                    && segment
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            })
            || semver::Version::parse(contract.version).is_err()
            || source_hash.len() != 64
            || !source_hash.bytes().all(|c| c.is_ascii_hexdigit())
            || contract.description.is_empty()
            || !contract.input_schema.is_object()
            || !contract.output_schema.is_object()
        {
            return Err(format!("invalid local contract {name}"));
        }
        if self.functions.contains_key(name)
            || catalog.contains_key(name)
            || catalog
                .values()
                .any(|m| m.id == name || m.operations.contains_key(name))
        {
            return Err(format!("duplicate provider or operation {name}"));
        }
        let contract_hash = plan::digest(&contract);
        let reference = OperationRef {
            has_output: true,
            requires_approval: false,
            schema_hash: plan::digest(&(&contract.input_schema, &contract.output_schema)),
            permissions: vec![],
            requires: vec![],
        };
        let module = Module {
            id: name.into(),
            version: contract.version.into(),
            bindings: BTreeMap::new(),
            operations: BTreeMap::from([(name.into(), reference)]),
            ports: vec![],
            routes: vec![],
            events: vec![],
            migrations: vec![],
            surfaces: vec![],
            studio: vec![],
            tables: vec![],
            tests: vec![],
            contract_hash,
            source_hash: source_hash.into(),
            package: None,
            capability: None,
        };
        struct LocalModule<'a> {
            name: &'a str,
            descriptor: Module,
        }
        impl CapabilityModule for LocalModule<'_> {
            fn name(&self) -> &str {
                self.name
            }
            fn ring(&self) -> CompositionRing {
                CompositionRing::Primitives
            }
            fn descriptor(&self) -> Module {
                self.descriptor.clone()
            }
        }
        register_module(
            catalog,
            &LocalModule {
                name,
                descriptor: module,
            },
        )?;
        let execute = Box::new(move |input| {
            let input = serde_json::from_value(input).map_err(|e| format!("{name}: {e}"))?;
            serde_json::to_value(calculate(input)?).map_err(|e| e.to_string())
        });
        self.functions.insert(
            name.into(),
            Binding {
                contract,
                source_hash: source_hash.into(),
                execute,
            },
        );
        Ok(())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.functions.contains_key(name)
    }

    pub fn install(&self, catalog: &Catalog, frozen: plan::Frozen) -> Check<Installed<'_>> {
        self.bind(plan::verified(catalog, frozen)?)
    }

    pub(crate) fn bind(&self, lock: plan::ProjectLock) -> Check<Installed<'_>> {
        let mut functions = BTreeMap::new();
        for (name, binding) in &self.functions {
            if let Some(provider) = lock.providers.get(name) {
                if !provider.matches(
                    binding.contract.version,
                    &plan::digest(&binding.contract),
                    &binding.source_hash,
                ) || !lock.selected.operations.contains(name)
                {
                    return Err(format!("contract mismatch for {name}"));
                }
                functions.insert(name.as_str(), binding);
            }
        }
        Ok(Installed { functions })
    }
}

pub struct Installed<'a> {
    functions: BTreeMap<&'a str, &'a Binding>,
}
impl Installed<'_> {
    pub fn contracts(&self) -> impl Iterator<Item = &Contract> {
        self.functions.values().map(|binding| &binding.contract)
    }

    fn binding(&self, name: &str) -> Check<&Binding> {
        self.functions
            .get(name)
            .copied()
            .ok_or_else(|| format!("{name}: no installed local operation"))
    }

    pub fn call(&self, name: &str, input: Value) -> Check<Value> {
        (self.binding(name)?.execute)(input)
    }

    pub(crate) fn one(&self, name: &str) -> Check<()> {
        let binding = self.binding(name)?;
        let mut data = Vec::new();
        std::io::stdin()
            .take(MAX_INPUT + 1)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > MAX_INPUT {
            return Err("input exceeds 1 MiB".into());
        }
        let result = (binding.execute)(serde_json::from_slice(&data).map_err(|e| e.to_string())?)?;
        println!("{result}");
        Ok(())
    }

    /// The caller owns stdin/stdout. Commands are pure and each line is an independent call.
    pub(crate) fn stream(&self, mut reader: impl BufRead, mut writer: impl Write) -> Check<()> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            name: String,
            input: Value,
        }
        loop {
            let mut line = Vec::new();
            let count = reader
                .by_ref()
                .take(MAX_INPUT + 1)
                .read_until(b'\n', &mut line)
                .map_err(|e| e.to_string())?;
            if count == 0 {
                return Ok(());
            }
            if count as u64 > MAX_INPUT {
                return Err("line exceeds 1 MiB".into());
            }
            let response = match serde_json::from_slice::<Request>(&line)
                .map_err(|e| e.to_string())
                .and_then(|r| self.call(&r.name, r.input))
            {
                Ok(value) => serde_json::json!({"result":value}),
                Err(reason) => serde_json::json!({"error":reason}),
            };
            writeln!(writer, "{response}")
                .and_then(|_| writer.flush())
                .map_err(|e| e.to_string())?;
        }
    }
}

#[cfg(test)]
mod tests;
