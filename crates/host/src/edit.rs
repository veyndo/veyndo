//! Add or remove explicit project roots, resolving the resulting graph before replacing the file.
use crate::{
    Catalog, Check,
    plan::{self, ProjectSpec, Requirement},
};
use std::{fs, io::Write, path::Path};

const SPEC: &str = "veyndo.json";

pub(super) fn change(catalog: &Catalog, add: bool, names: &[String]) -> Check<()> {
    if names.is_empty() {
        return Err("select at least one capability".into());
    }
    let path = Path::new(SPEC);
    if !path.is_file() || path.is_symlink() {
        return Err("expected a regular veyndo.json".into());
    }
    let pending = path.with_extension("json.pending");
    let mut file =
        fs::File::create_new(&pending).map_err(|e| format!("{}: {e}", pending.display()))?;
    let result = (|| {
        let before = fs::read(path).map_err(|e| e.to_string())?;
        let mut spec: ProjectSpec = serde_json::from_slice(&before).map_err(|e| e.to_string())?;
        for name in names {
            let at = spec.capabilities.iter().position(|c| c.id == *name);
            if add {
                if at.is_some() {
                    return Err(format!("already selected: {name}"));
                }
                let (owner, module) = catalog
                    .iter()
                    .find(|(_, m)| m.id == *name)
                    .ok_or_else(|| format!("unknown capability {name}"))?;
                spec.capabilities.push(Requirement {
                    id: name.clone(),
                    version: format!("={}", module.version),
                    provider: Some(owner.clone()),
                });
            } else {
                spec.capabilities
                    .remove(at.ok_or_else(|| format!("{name} is not an explicit root"))?);
            }
        }
        let lock = plan::resolve(catalog, spec.clone())?;
        if !add {
            for name in names {
                if lock.order.iter().any(|owner| catalog[owner].id == *name) {
                    return Err(format!(
                        "{name} still required by another selected capability"
                    ));
                }
            }
        }
        let data = serde_json::to_string_pretty(&spec).map_err(|e| e.to_string())?;
        file.set_permissions(fs::metadata(path).map_err(|e| e.to_string())?.permissions())
            .map_err(|e| e.to_string())?;
        writeln!(file, "{data}")
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        if fs::read(path).map_err(|e| e.to_string())? != before {
            return Err("project changed during edit".into());
        }
        fs::rename(&pending, path).map_err(|e| e.to_string())?;
        println!(
            "{}",
            serde_json::to_string(&lock.selected).expect("serializable contributions")
        );
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(pending);
    }
    result
}
