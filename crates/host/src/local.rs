//! Bind typed, in-process calculations to the same module graph and verified locks as applications.
//! These functions accept caller-owned data only. There is no tenant context, database, external
//! effect, dynamic code loading or forwarding to a server operation on this path.
use crate::{
    Catalog, Check, Module, OperationRef,
    module::{CapabilityModule, CompositionRing, register as register_module},
    plan,
    registry::{CapabilitySpec, ModuleRelease},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Read, Write};

const MAX_INPUT: u64 = 1_048_576;
type Execute = Box<dyn Fn(&Context<'_>, Value) -> Check<Value> + Send + Sync>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contract {
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub output_schema: Value,
}

/// Dispatch is confined to the resolved edges of a single installation. There is deliberately
/// no access to the full registry or to an authenticated server context from a pure function.
pub struct Context<'a> {
    pub instance: &'a str,
    pub unit: Option<&'a str>,
    ports: &'a BTreeMap<String, String>,
    installed: &'a Installed<'a>,
}

impl Context<'_> {
    pub fn call(&self, port: &str, input: Value) -> Check<Value> {
        let target = self
            .ports
            .get(port)
            .ok_or_else(|| format!("{}: port {port} is not bound", self.instance))?;
        self.installed.call(target, input)
    }
}

struct Binding {
    release: ModuleRelease,
    ready: fn() -> Check<()>,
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
        if name.contains('-')
            || catalog
                .values()
                .any(|m| m.id == name || m.operations.contains_key(name))
        {
            return Err(format!("invalid or duplicate local operation {name}"));
        }
        let release = ModuleRelease {
            provider: name.into(),
            publisher: "embedded".into(),
            capability: CapabilitySpec {
                id: name.into(),
                version: contract.version.into(),
                description: contract.description.into(),
                input_schema: contract.input_schema,
                output_schema: contract.output_schema,
                units: Default::default(),
                consumes: Default::default(),
                tasks: vec![],
            },
            artifact_digest: source_hash.into(),
        };
        self.insert(
            catalog,
            release,
            || Ok(()),
            move |_, input| calculate(input),
        )
    }

    /// The build adapter supplies the exact bytes used to construct this implementation
    /// (for example include_bytes! of the source of a self-contained native provider).
    /// Trust comes from the embedding build. A digest alone does not authenticate code.
    pub fn register_release<I: DeserializeOwned + 'static, O: Serialize + 'static>(
        &mut self,
        catalog: &mut Catalog,
        release: ModuleRelease,
        artifact: &[u8],
        ready: fn() -> Check<()>,
        calculate: impl Fn(&Context<'_>, I) -> Check<O> + Send + Sync + 'static,
    ) -> Check<()> {
        if artifact.is_empty()
            || ModuleRelease::artifact_digest(artifact) != release.artifact_digest
        {
            return Err(format!("{}: artifact digest mismatch", release.provider));
        }
        self.insert(catalog, release, ready, calculate)
    }

    fn insert<I: DeserializeOwned + 'static, O: Serialize + 'static>(
        &mut self,
        catalog: &mut Catalog,
        release: ModuleRelease,
        ready: fn() -> Check<()>,
        calculate: impl Fn(&Context<'_>, I) -> Check<O> + Send + Sync + 'static,
    ) -> Check<()> {
        release.validate()?;
        let name = release.provider.clone();
        let c = &release.capability;
        if self.functions.contains_key(&name)
            || catalog
                .values()
                .any(|m| m.release.is_none() && (m.id == c.id || m.operations.contains_key(&c.id)))
        {
            return Err(format!("duplicate provider or operation {name}"));
        }
        if catalog.values().any(|m| {
            m.id == c.id
                && m.version == c.version
                && m.operations
                    .get(&c.id)
                    .is_none_or(|op| op.schema_hash != c.schema_hash())
        }) {
            return Err(format!(
                "{}: conflicting schemas at version {}",
                c.id, c.version
            ));
        }
        let reference = OperationRef {
            has_output: true,
            requires_approval: false,
            schema_hash: c.schema_hash(),
            permissions: vec![],
            requires: vec![],
        };
        let module = Module {
            id: c.id.clone(),
            version: c.version.clone(),
            bindings: BTreeMap::new(),
            operations: BTreeMap::from([(c.id.clone(), reference)]),
            ports: c.consumes.keys().cloned().collect(),
            routes: vec![],
            events: vec![],
            migrations: vec![],
            migration_digests: Default::default(),
            surfaces: vec![],
            studio: vec![],
            tables: vec![],
            tests: vec![],
            contract_hash: release.contract_digest(),
            source_hash: release.artifact_digest.clone(),
            release: Some(release.clone()),
            ring: crate::module::CompositionRing::Primitives,
            package: None,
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
                name: &name,
                descriptor: module,
            },
        )?;
        let execute: Execute = Box::new(move |ctx, input| {
            let input =
                serde_json::from_value(input).map_err(|e| format!("{}: {e}", ctx.instance))?;
            serde_json::to_value(calculate(ctx, input)?).map_err(|e| e.to_string())
        });
        self.functions.insert(
            name,
            Binding {
                release,
                ready,
                execute,
            },
        );
        Ok(())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.functions.contains_key(name)
    }

    pub fn install(&self, catalog: &Catalog, frozen: plan::Frozen) -> Check<Installed<'_>> {
        self.bind(catalog, plan::verified(catalog, frozen)?)
    }

    /// Re-resolve against the embedding binary even when an in-memory lock was supplied.
    pub fn bind_verified(
        &self,
        catalog: &Catalog,
        lock: &plan::ProjectLock,
    ) -> Check<Installed<'_>> {
        self.install(catalog, plan::Frozen::from_lock(lock.clone()))
    }

    pub(crate) fn bind(&self, catalog: &Catalog, lock: plan::ProjectLock) -> Check<Installed<'_>> {
        let mut functions = BTreeMap::new();
        for (key, provider) in &lock.providers {
            let owner = provider.provider_name(key);
            let Some(release) = &catalog[owner].release else {
                if self.contains(owner) {
                    return Err(format!("{owner}: missing release manifest"));
                }
                continue;
            };
            let binding = self
                .functions
                .get(owner)
                .ok_or_else(|| format!("{owner}: missing executable provider"))?;
            let c = &release.capability;
            let name = plan::operation(&c.id, provider.instance.as_ref());
            if binding.release != *release
                || !provider.matches(
                    &c.version,
                    &release.contract_digest(),
                    &release.artifact_digest,
                )
                || !lock.selected.operations.contains(&name)
            {
                return Err(format!("contract mismatch for {owner}"));
            }
            let ports = provider
                .bound
                .keys()
                .map(|target| {
                    let p = &lock.providers[target];
                    (
                        p.capability.clone(),
                        plan::operation(&p.capability, p.instance.as_ref()),
                    )
                })
                .collect();
            let contract = Tool {
                name: name.clone(),
                version: &binding.release.capability.version,
                description: &binding.release.capability.description,
                input_schema: &binding.release.capability.input_schema,
                output_schema: &binding.release.capability.output_schema,
                unit: provider.instance.as_ref().and_then(|i| i.unit.clone()),
            };
            functions.insert(
                name,
                Function {
                    key: key.clone(),
                    contract,
                    binding,
                    ports,
                },
            );
        }
        Ok(Installed {
            functions,
            draining: false,
        })
    }
}

/// Public discovery uses the same operation name and unit as execution.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool<'a> {
    pub name: String,
    pub version: &'a str,
    pub description: &'a str,
    pub input_schema: &'a Value,
    pub output_schema: &'a Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

struct Function<'a> {
    key: String,
    contract: Tool<'a>,
    binding: &'a Binding,
    ports: BTreeMap<String, String>,
}

pub struct Installed<'a> {
    functions: BTreeMap<String, Function<'a>>,
    draining: bool,
}
impl Installed<'_> {
    pub fn contracts(&self) -> impl Iterator<Item = &Tool<'_>> {
        self.functions.values().map(|function| &function.contract)
    }

    /// A pure synchronous call holds a shared borrow until it finishes. The exclusive
    /// transition therefore waits for all calls, including nested port invocations.
    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn uninstall(mut self) {
        self.drain();
    }

    fn binding(&self, name: &str) -> Check<&Function<'_>> {
        if self.draining {
            return Err("installation draining".into());
        }
        self.functions
            .get(name)
            .ok_or_else(|| format!("{name}: no installed local operation"))
    }

    pub fn readiness(&self, name: &str) -> Check<()> {
        let mut pending = vec![name];
        let mut probed = BTreeSet::new();
        while let Some(target) = pending.pop() {
            if probed.insert(target) {
                let f = self.binding(target)?;
                (f.binding.ready)()?;
                pending.extend(f.ports.values().map(String::as_str));
            }
        }
        Ok(())
    }

    pub fn call(&self, name: &str, input: Value) -> Check<Value> {
        self.readiness(name)?;
        let f = self.binding(name)?;
        let context = Context {
            instance: &f.key,
            unit: f.contract.unit.as_deref(),
            ports: &f.ports,
            installed: self,
        };
        (f.binding.execute)(&context, input)
    }
    pub(crate) fn one(&self, name: &str) -> Check<()> {
        self.binding(name)?;
        let mut data = Vec::new();
        std::io::stdin()
            .take(MAX_INPUT + 1)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > MAX_INPUT {
            return Err("input exceeds 1 MiB".into());
        }
        let result = self.call(
            name,
            serde_json::from_slice(&data).map_err(|e| e.to_string())?,
        )?;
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
