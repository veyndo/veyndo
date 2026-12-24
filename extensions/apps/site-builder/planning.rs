//! App-owned nested page format shared by merchant planning and external coding agents.
use serde_json::Value;
use serde_json::json;

/// The JSON contract of the page fields a planning agent edits.
pub fn contract() -> Value {
    let layouts: serde_json::Map<String, Value> = super::block_validation::LAYOUTS
        .iter()
        .map(|(kind, sections)| (format!("layout-{kind}"), json!(sections)))
        .collect();
    json!({
        "slug":"1–100 lowercase ASCII letters, digits or hyphens",
        "content":{
            "blocks":{
                "maxItems":24,
                "required":["id","kind"],
                "additionalProperties":false,
                "properties":{
                    "id":"unique within page; ^[a-z][a-z0-9_]{0,31}$; underscores allowed, hyphens not allowed",
                    "kind":["hero","text","products","image","form","articles","app","native","part","global","columns"],
                    "text":"optional locale-to-string/null map; enabled shop locale keys (e.g. it-IT), at most 100 locales, 2000 UTF-8 bytes per value; null means inherit",
                    "rich":"optional locale-to-array map (not Tiptap root directly), at most 100 locales and 40 blocks per locale; basic blocks are {type:paragraph/heading/list,text:string} (max 4000 UTF-8 bytes); media blocks are {type:image/video,url:HTTPS}; omit when plain text suffices",
                    "image":"optional owned public product-media path or HTTPS URL; omit if unavailable",
                    "products":"optional array of at most 24 product IDs from the current shop/channel; each ID at most 100 bytes",
                    "productMode":["all","selected"],
                    "fields":"optional array of at most 12 form fields: {id,kind,required:boolean,label:locale-to-string map}; id unique in block matching ^[a-z][a-z0-9_]{0,31}$; kind text/email/textarea/checkbox/number; label 1–100 enabled locales, max 100 UTF-8 bytes per label",
                    "extension":"only kind=app requires {app,surface}, both identifiers matching ^[a-z][a-z0-9_]{0,31}$; installed enabled app other than site_builder; omit for all other kinds",
                    "style":"optional {base,tablet,mobile} section styles: padding 0..160, align start/center/end, columns 1..4, width full/half/third/two-thirds, tone default/muted/accent/inverted, hidden, ratio auto/square/portrait/landscape/wide, focalX/focalY 0..100, motion none/fade/rise/zoom",
                    "link":"optional button {kind:product/page/category/url,target,label?}; product and category IDs observed only",
                    "cells":"only kind=columns: 1–6 columns {id, span?:{base,tablet,mobile}:1..6 of 6, blocks:[ordinary sections, no native/columns/form]}; prefer nestSections/unnestSection commands",
                    "global":"only kind=global: the slug global-… of an existing reusable section page; omit otherwise",
                    "part":"only kind=part requires {id,version,config}; id and version from partSchemas, config valid against its JSON Schema with observed product IDs; preserve existing part blocks unless asked; omit for all other kinds",
                    "protected":"set by people only: a section with protected=true is returned unchanged and in place; never add or remove the mark"
                }
            }
        },
        "partSchemas": super::part_schemas::catalogue(),
        "nativeSections": {
            "rule":"Only these layout pages may contain kind=native, each with exactly its own native sections, every one once. Native sections are the built-in controls of the page: move them by their block positions, never remove or repeat them.",
            "layouts": layouts
        },
        "theme":{"optionalProperties":{"accent":"#RRGGBB","background":"#RRGGBB","foreground":"#RRGGBB","font":["sans","serif","mono"],"radius":"integer 0..32","spacing":"integer 12..96","columns":"integer 1..4"},"additionalProperties":false},
        "example":{"content":{"blocks":[{"id":"collection_intro","kind":"hero","text":{"it-IT":"La nostra collezione"}},{"id":"selected_products","kind":"products","products":["replace_with_observed_product_id"],"productMode":"selected"}]},"theme":{}},
        "selection":"Use only observed shop/channel/product IDs and enabled locales. Examples show shape, not permission to invent IDs or translations. Preserve fields not requested. Saving a page never publishes the sandbox."
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_sections_move_without_removing_required_commerce_controls() {
        let mut page = json!({"slug":"layout-product","theme":{},"content":{"blocks":[
            {"id":"reviews","kind":"native"},
            {"id":"details","kind":"native"},
            {"id":"banner","kind":"text"},
            {"id":"purchase","kind":"native"},
            {"id":"assistance","kind":"native"}
        ]}});
        assert!(super::super::validate("pages", &page).is_ok());
        page["slug"] = json!("layout-category");
        assert!(super::super::validate("pages", &page).is_err());
        page["slug"] = json!("layout-product");
        page["content"]["blocks"].as_array_mut().unwrap().remove(3);
        assert!(super::super::validate("pages", &page).is_err());
    }

    #[test]
    fn every_surface_is_a_page_with_its_own_controls_and_any_part() {
        let rentals = json!({"id":"rentals","kind":"part","part":{"id":"record-list","version":1,"config":{"recordKind":"rentals"}}});
        for (kind, sections) in super::super::block_validation::LAYOUTS.iter() {
            let native = sections
                .iter()
                .map(|id| json!({"id":id,"kind":"native"}))
                .rev();
            let blocks: Vec<Value> = [rentals.clone()].into_iter().chain(native).collect();
            let mut page =
                json!({"slug":format!("layout-{kind}"),"theme":{},"content":{"blocks":blocks}});
            assert!(super::super::validate("pages", &page).is_ok(), "{kind}");
            page["content"]["blocks"].as_array_mut().unwrap().pop();
            assert!(
                super::super::validate("pages", &page).is_err() || sections.len() == 1,
                "{kind}"
            );
            page["content"]["blocks"] = json!([{"id":"tasks_of_others","kind":"native"}]);
            assert!(super::super::validate("pages", &page).is_err(), "{kind}");
        }
        let elsewhere = json!({"slug":"layout-other","theme":{},"content":{"blocks":[{"id":"offers","kind":"native"}]}});
        assert!(super::super::validate("pages", &elsewhere).is_err());
    }

    #[test]
    fn contract_example_passes_native_shape_admission() {
        let mut page = contract()["example"].clone();
        page["slug"] = json!("collection");
        assert!(super::super::validate("pages", &page).is_ok());
    }

    #[test]
    fn rejected_block_identifies_field_without_echoing_payload() {
        let mut page = json!({"slug":"collection","theme":{},"content":{"blocks":[{"id":"hero-it","kind":"hero","text":{"it-IT":"Collezione"}}]}});
        let error = super::super::validate("pages", &page).unwrap_err();
        assert!(error.1.starts_with("content.blocks[0].id:"));
        assert!(!error.1.contains("hero-it"));
        page["content"]["blocks"][0]["id"] = json!("hero_it");
        assert!(super::super::validate("pages", &page).is_ok());
        let duplicate = page["content"]["blocks"][0].clone();
        page["content"]["blocks"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        assert!(
            super::super::validate("pages", &page)
                .unwrap_err()
                .1
                .starts_with("content.blocks[1].id:")
        );
    }

    #[test]
    fn block_constraints_remain_enforced_with_specific_paths() {
        let base = json!({"slug":"collection","theme":{},"content":{"blocks":[{"id":"content","kind":"text"}]}});
        let cases = [
            ("kind", json!("script")),
            ("extension", json!({"app":"other","surface":"banner"})),
            ("text", json!({"it-IT":"x".repeat(2001)})),
            ("productMode", json!("automatic")),
            ("products", json!(vec!["p"; 25])),
            (
                "rich",
                json!({"it-IT":[{"type":"image","url":"javascript:alert(1)"}]}),
            ),
            ("image", json!("javascript:alert(1)")),
            (
                "fields",
                json!(vec![
                    json!({"id":"a","kind":"text","required":false,"label":{"it-IT":"A"}});
                    13
                ]),
            ),
        ];
        for (field, value) in cases {
            let mut page = base.clone();
            page["content"]["blocks"][0][field] = value;
            let error = super::super::validate("pages", &page).unwrap_err();
            assert!(
                error.1.starts_with(&format!("content.blocks[0].{field}:")),
                "{}",
                error.1
            );
        }
    }
}
