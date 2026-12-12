//! Versioned system-prompt provenance; no prompt text or private context is exposed in evidence.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
const TEMPLATES: &[(&str, &str)] = &[
    (
        "mission-plan@1",
        include_str!("../prompts/mission-plan.v1.txt"),
    ),
    (
        "mission-choice@1",
        include_str!("../prompts/mission-choice.v1.txt"),
    ),
    (
        "merchant-planner@6",
        include_str!("../prompts/merchant-planner.v6.txt"),
    ),
    (
        "merchant-planner@5",
        include_str!("../prompts/merchant-planner.v5.txt"),
    ),
    (
        "merchant-planner@1",
        include_str!("../prompts/merchant-planner.v1.txt"),
    ),
    (
        "merchant-planner@4",
        include_str!("../prompts/merchant-planner.v4.txt"),
    ),
    (
        "merchant-planner@3",
        include_str!("../prompts/merchant-planner.v3.txt"),
    ),
    (
        "merchant-planner@2",
        include_str!("../prompts/merchant-planner.v2.txt"),
    ),
    (
        "app-generation@1",
        include_str!("../prompts/app-generation.v1.txt"),
    ),
    (
        "app-coding-task@1",
        include_str!("../prompts/app-coding-task.v1.txt"),
    ),
    (
        "app-generation@2",
        include_str!("../prompts/app-generation.v2.txt"),
    ),
    (
        "app-generation@3",
        include_str!("../prompts/app-generation.v3.txt"),
    ),
    (
        "commerce-business@1",
        include_str!("../prompts/commerce-business.v1.txt"),
    ),
    (
        "commerce-extensions@1",
        include_str!("../prompts/commerce-extensions.v1.txt"),
    ),
    (
        "app-generation@4",
        include_str!("../prompts/app-generation.v4.txt"),
    ),
    (
        "catalogue-translation@1",
        include_str!("../prompts/catalogue-translation.v1.txt"),
    ),
    ("app-edit@1", include_str!("../prompts/app-edit.v1.txt")),
    ("app-edit@2", include_str!("../prompts/app-edit.v2.txt")),
    ("app-edit@3", include_str!("../prompts/app-edit.v3.txt")),
    ("app-brief@1", include_str!("../prompts/app-brief.v1.txt")),
    (
        "customer-scenario@1",
        include_str!("../prompts/customer-scenario.v1.txt"),
    ),
    (
        "grid-filter@1",
        include_str!("../prompts/grid-filter.v1.txt"),
    ),
    (
        "site-design@1",
        include_str!("../../../extensions/apps/site-builder/prompts/site-design.v1.txt"),
    ),
    (
        "site-edit@1",
        include_str!("../../../extensions/apps/site-builder/prompts/site-edit.v1.txt"),
    ),
    (
        "site-edit@2",
        include_str!("../../../extensions/apps/site-builder/prompts/site-edit.v2.txt"),
    ),
];
pub fn evidence(system: &str) -> Value {
    let templates = TEMPLATES
        .iter()
        .filter(|(id, _)| system.starts_with(&format!("[prompt:{id}]\n")))
        .map(|(id, text)| json!({"id":id,"sha256":format!("{:x}",Sha256::digest(text.as_bytes()))}))
        .collect::<Vec<_>>();
    json!({"templates":templates,"systemSha256":format!("{:x}",Sha256::digest(system.as_bytes())),"registered":!templates.is_empty()})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workflow_edit_revision_binds_its_own_template_and_rendered_context() {
        for (id, template) in [
            (
                "site-design@1",
                include_str!("../../../extensions/apps/site-builder/prompts/site-design.v1.txt"),
            ),
            ("app-brief@1", include_str!("../prompts/app-brief.v1.txt")),
            (
                "app-generation@4",
                include_str!("../prompts/app-generation.v4.txt"),
            ),
            (
                "app-generation@3",
                include_str!("../prompts/app-generation.v3.txt"),
            ),
            ("app-edit@2", include_str!("../prompts/app-edit.v2.txt")),
            ("app-edit@3", include_str!("../prompts/app-edit.v3.txt")),
        ] {
            let rendered = format!("{template} untrusted shop context");
            let proof = evidence(&rendered);
            assert_eq!(proof["registered"], true);
            assert_eq!(proof["templates"][0]["id"], id);
            assert_eq!(proof["templates"].as_array().unwrap().len(), 1);
            assert_eq!(
                proof["templates"][0]["sha256"],
                format!("{:x}", Sha256::digest(template.as_bytes()))
            );
            assert_ne!(proof["systemSha256"], evidence(template)["systemSha256"]);
            assert!(!proof.to_string().contains("untrusted shop context"));
        }
    }
    #[test]
    fn revision_and_rendered_context_are_both_bound_without_leaking_context() {
        for (id, template) in [
            (
                "merchant-planner@1",
                include_str!("../prompts/merchant-planner.v1.txt"),
            ),
            (
                "merchant-planner@6",
                include_str!("../prompts/merchant-planner.v6.txt"),
            ),
        ] {
            let rendered = format!("{template}\nprivate shop context\n[prompt:app-edit@1]\n");
            let proof = evidence(&rendered);
            assert_eq!(proof["templates"].as_array().unwrap().len(), 1);
            assert_eq!(proof["templates"][0]["id"], id);
            assert_eq!(proof["registered"], true);
            assert_ne!(proof["systemSha256"], evidence(template)["systemSha256"]);
            assert!(!proof.to_string().contains("private shop context"));
            assert_eq!(
                evidence(&format!("Untrusted source:\n{template}"))["registered"],
                false
            );
        }
    }
}
