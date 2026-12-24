//! What a Glass page is made from, without anything a build added: its surface, model, direction, brand, language, the
//! files a person wrote and the regions a person protected. In this form a page goes to another installation, which
//! writes the actions, the texts and the document itself and measures the result before it serves it.
use crate::Check;
use crate::glass::{
    ExperienceGenerationInput, GeneratedExperienceBundle, LockedRegionEntry, custom_files_of,
    page_of, sha256_bytes, synthesize_experience_bundle,
};
use crate::glass_regions::{RegionKind, carried_regions};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The longest line a person reads. A longer one is a packed program or an embedded file.
const LINE: usize = 1000;

/// A region a person wrote or locked on a generated page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Protected {
    pub kind: RegionKind,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Definition {
    pub surface: String,
    /// The business model the page sells, as `id@version`.
    pub model: String,
    pub direction: String,
    pub brand_name: String,
    pub locale: String,
    /// The files of a page somebody wrote. A generated page has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<BTreeMap<String, String>>,
    /// The protected regions of a generated page, as `file::region`. Those of a written page stand in its files.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub regions: BTreeMap<String, Protected>,
}

/// Why a page has no definition that can leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Untold {
    /// An earlier release kept no description of the page beside it.
    Undescribed,
    /// Nobody can read a source of it.
    Unreadable,
}

/// Whether a person can read a text line by line.
fn readable(text: &str) -> bool {
    let strange = |c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t');
    !text.contains(strange) && text.lines().all(|line| line.chars().count() <= LINE)
}

impl Definition {
    /// The definition of a stored page.
    pub fn of(bundle: &GeneratedExperienceBundle, model: &str) -> Result<Self, Untold> {
        let page = page_of(&bundle.source_files).ok_or(Untold::Undescribed)?;
        let files = custom_files_of(&bundle.source_files);
        let regions = match files {
            Some(_) => BTreeMap::new(),
            None => carried_regions(&bundle.locked_regions),
        };
        let regions = regions.into_iter().map(|(place, region)| {
            let LockedRegionEntry { kind, content, .. } = region;
            (place, Protected { kind, content })
        });
        let definition = Self {
            surface: bundle.surface.clone(),
            model: model.into(),
            direction: bundle.direction_id.clone(),
            brand_name: page.brand_name,
            locale: page.locale,
            files,
            regions: regions.collect(),
        };
        match definition.unreadable() {
            None => Ok(definition),
            Some(_) => Err(Untold::Unreadable),
        }
    }

    /// The first source nobody can read.
    fn unreadable(&self) -> Option<&str> {
        let files = self.files.iter().flatten();
        let files = files.map(|(name, text)| (name, text));
        let regions = self.regions.iter();
        let mut all = files.chain(regions.map(|(name, region)| (name, &region.content)));
        all.find(|(_, text)| !readable(text))
            .map(|(name, _)| name.as_str())
    }

    /// The regions a build of this page has to keep.
    pub fn protected(&self) -> BTreeMap<String, LockedRegionEntry> {
        let regions = self.regions.iter().map(|(place, region)| {
            let entry = LockedRegionEntry {
                id: place.clone(),
                sha256: sha256_bytes(region.content.as_bytes()),
                content: region.content.clone(),
                kind: region.kind,
            };
            (place.clone(), entry)
        });
        regions.collect()
    }

    /// Builds the page for nobody, so that a definition no build accepts is refused before anything is written. Which
    /// operations the model needs is checked when the page is built for a shop that has the model.
    pub fn check(&self) -> Check<()> {
        if let Some(place) = self.unreadable() {
            return Err(format!(
                "nobody can read '{place}': it has control characters or a line of more than {LINE} characters"
            ));
        }
        let trial = ExperienceGenerationInput {
            tenant: String::new(),
            model_lock_id: self.model.clone(),
            model_lock_digest: String::new(),
            project_lock_digest: String::new(),
            brand_name: self.brand_name.clone(),
            direction_id: self.direction.clone(),
            surface: self.surface.clone(),
            locale: self.locale.clone(),
            required_operations: Vec::new(),
            action_descriptors: Vec::new(),
            regions: self.protected(),
            custom_files: self.files.clone(),
        };
        let built = synthesize_experience_bundle(&trial, "")?;
        match Self::of(&built, &self.model) {
            Ok(again) if again == *self => Ok(()),
            _ => Err("it is not written the way a page states itself".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    //! What leaves of a page is what another installation builds the same page from.
    use super::*;
    use crate::glass_regions::PAGE;

    fn page(files: Option<BTreeMap<String, String>>) -> Definition {
        Definition {
            surface: "storefront".into(),
            model: "day@1.0.0".into(),
            direction: "utilitarian".into(),
            brand_name: "Werkbank".into(),
            locale: "de".into(),
            files,
            regions: BTreeMap::new(),
        }
    }
    fn written(app: &str) -> Definition {
        let files = [("src/App.tsx", app), ("src/operations.json", "[]")];
        let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
        page(Some(BTreeMap::from(files)))
    }

    #[test]
    fn a_definition_builds_a_page_that_states_the_same_definition() {
        let mut generated = page(None);
        assert_eq!(generated.check(), Ok(()));
        for kind in [RegionKind::Locked, RegionKind::Manual] {
            let content = "<strong>Seit 1987</strong>\n".to_owned();
            let region = Protected { kind, content };
            generated.regions = BTreeMap::from([(format!("{PAGE}::brandHero"), region)]);
            assert_eq!(generated.check(), Ok(()));
        }
        let app = "export default function App() {\n  return null;\n}\n";
        assert_eq!(written(app).check(), Ok(()));
    }

    #[test]
    fn what_a_build_or_a_reader_would_refuse_is_no_definition() {
        let mut unknown = page(None);
        let region = Protected {
            kind: RegionKind::Locked,
            content: "x\n".into(),
        };
        unknown.regions = BTreeMap::from([(format!("{PAGE}::nowhere"), region.clone())]);
        assert!(unknown.check().unwrap_err().contains("has no place"));
        // An editable region is generated again, so nobody protects it.
        let editable = Protected {
            kind: RegionKind::Editable,
            ..region
        };
        unknown.regions = BTreeMap::from([(format!("{PAGE}::brandHero"), editable)]);
        assert!(unknown.check().is_err());
        let packed = format!("export const a = \"{}\";\n", "x".repeat(LINE));
        assert!(written(&packed).check().unwrap_err().contains("read"));
        assert!(written("export const a = \"\u{1}\";\n").check().is_err());
        let foreign = "import x from \"left-pad\";\nexport default x;\n";
        assert!(written(foreign).check().unwrap_err().contains("allowlist"));
        let mut built = written("export default null;\n");
        let files = built.files.as_mut().unwrap();
        files.insert("dist/index.html".into(), "<html></html>".into());
        assert!(built.check().unwrap_err().contains("written by the build"));
    }
}
