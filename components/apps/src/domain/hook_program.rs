//! Readable hook programs: which toolchain a build has to come from, what a measured build proves and when a
//! component counts as compiled from the program that is stored next to it.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use veyndo_app_model::commerce_hooks::Program;
use veyndo_core::hash;

/// The pinned toolchain, written by `scripts/hooks/toolchain.mjs`.
#[derive(Deserialize)]
pub struct Toolchain {
    pub typescript: String,
    pub digest: String,
    pub files: BTreeMap<String, String>,
    /// The declarations a program is type-checked against.
    pub host: String,
}

/// The toolchain this release accepts components from.
pub fn toolchain() -> &'static Toolchain {
    static PINNED: OnceLock<Toolchain> = OnceLock::new();
    PINNED.get_or_init(|| {
        serde_json::from_str(include_str!("hook_toolchain.json"))
            .expect("hook_toolchain.json is written by scripts/hooks/toolchain.mjs")
    })
}

/// Identity of a build: the program and the toolchain decide the component, nothing else does.
pub fn subject(program: &Program) -> String {
    hash(&format!("{}\n{}", toolchain().digest, program.source))
}

/// Whether the container could reach a network, as a probe inside of it found out.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Network {
    pub denied: bool,
    pub connect_outcome: String,
}

/// Versions the container itself reported.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Tools {
    pub node: Option<String>,
    pub typescript: Option<String>,
}

/// What the runner measured while it built a program.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measured {
    pub driver: String,
    pub image: String,
    pub image_id: String,
    pub container_exit_code: i32,
    pub duration_ms: u64,
    pub toolchain: String,
    #[serde(default)]
    pub limit_exceeded: Option<String>,
    #[serde(default)]
    pub typecheck_exit_code: Option<i32>,
    #[serde(default)]
    pub log: String,
    #[serde(default)]
    pub refused: Option<String>,
    #[serde(default)]
    pub network: Network,
    #[serde(default)]
    pub tools: Tools,
    #[serde(default)]
    pub component: Option<String>,
}

/// Why a build yields no component, and whose turn it is to change something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// The author of the program can correct it; otherwise the installation has to.
    pub author: bool,
    pub detail: String,
}

/// Longest compiler output handed back to an author.
const LOG_LIMIT: usize = 4000;

fn bounded(text: &str) -> String {
    text.chars().take(LOG_LIMIT).collect()
}

impl Measured {
    /// The component of a sound build, or the reason there is none.
    pub fn component(&self) -> Result<&str, Problem> {
        let environment = |detail: String| Problem {
            author: false,
            detail,
        };
        let program = |detail: String| Problem {
            author: true,
            detail,
        };
        if let Some(limit) = &self.limit_exceeded {
            return Err(program(format!(
                "the build exceeded its {limit} limit in the container"
            )));
        }
        if self.container_exit_code != 0 {
            return Err(environment(format!(
                "the build container ended with exit code {}: {}",
                self.container_exit_code,
                bounded(&self.log)
            )));
        }
        if !self.network.denied {
            return Err(environment(
                "the build container could reach a network".into(),
            ));
        }
        let pinned = toolchain();
        if self.toolchain != pinned.digest
            || self.tools.typescript.as_deref() != Some(pinned.typescript.as_str())
        {
            return Err(environment(
                "the runner used another hook toolchain than this server accepts; run both from the same release"
                    .into(),
            ));
        }
        if self.typecheck_exit_code != Some(0) {
            return Err(program(bounded(&self.log)));
        }
        if let Some(reason) = &self.refused {
            return Err(program(bounded(reason)));
        }
        self.component
            .as_deref()
            .filter(|component| !component.is_empty())
            .ok_or_else(|| environment("the build produced no component".into()))
    }
}

/// The measured result of a finished job.
pub fn measured(result: &Value) -> Option<Measured> {
    serde_json::from_value(result.clone()).ok()
}

#[cfg(test)]
mod tests {
    use super::{Measured, Problem, subject, toolchain};
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::path::Path;
    use veyndo_app_model::commerce_hooks::Program;

    fn build(change: impl FnOnce(&mut Value)) -> Measured {
        let mut raw = json!({"driver":"local-docker","image":"node","imageId":"sha256:1","containerExitCode":0,
            "durationMs":1,"toolchain":toolchain().digest,"typecheckExitCode":0,
            "network":{"denied":true,"connectOutcome":"ENETUNREACH"},
            "tools":{"node":"v24","typescript":toolchain().typescript},"component":"(component)"});
        change(&mut raw);
        serde_json::from_value(raw).unwrap()
    }

    #[test]
    fn a_build_counts_only_when_everything_was_measured() {
        assert_eq!(build(|_| ()).component(), Ok("(component)"));
        for (field, value, author, reason) in [
            ("containerExitCode", json!(137), false, "137"),
            ("network", json!({"denied":false}), false, "network"),
            ("network", json!({}), false, "network"),
            ("toolchain", json!("other"), false, "toolchain"),
            ("tools", json!({"typescript":"0.1"}), false, "toolchain"),
            ("limitExceeded", json!("time"), true, "time"),
            (
                "refused",
                json!("hook.ts(3): 0.05 is not whole"),
                true,
                "hook.ts(3)",
            ),
            ("component", json!(null), false, "no component"),
            ("component", json!(""), false, "no component"),
        ] {
            let Problem {
                author: whose,
                detail,
            } = build(|raw| raw[field] = value).component().unwrap_err();
            assert_eq!(whose, author, "{field}");
            assert!(detail.contains(reason), "{field}: {detail}");
        }
        let broken = build(|raw| {
            raw["typecheckExitCode"] = json!(2);
            raw["log"] = json!("hook.ts(2,1): error TS2304");
        });
        assert_eq!(
            broken.component(),
            Err(Problem {
                author: true,
                detail: "hook.ts(2,1): error TS2304".into()
            })
        );
    }

    #[test]
    fn the_pinned_toolchain_is_the_one_in_this_repository() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut all = String::new();
        for (name, digest) in &toolchain().files {
            let found = format!(
                "{:x}",
                Sha256::digest(std::fs::read(root.join(name)).unwrap())
            );
            assert_eq!(
                &found, digest,
                "{name}: run node scripts/hooks/toolchain.mjs --write"
            );
            all.push_str(&format!("{name} {digest}\n"));
        }
        assert_eq!(toolchain().digest, veyndo_core::hash(&all));
    }

    #[test]
    fn another_program_is_another_build() {
        let program = |source: &str| Program {
            language: "typescript".into(),
            source: source.into(),
        };
        assert_ne!(subject(&program("a")), subject(&program("b")));
        assert_eq!(subject(&program("a")), subject(&program("a")));
    }
}
