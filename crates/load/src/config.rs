//! Scenario, profile, dataset and SLO files: typed, validated, loaded by name from the fixture directory.
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SCENARIO_SCHEMA: &str = "veyndo-load-scenario/1";
pub const PROFILE_SCHEMA: &str = "veyndo-load-profile/1";
pub const DATASET_SCHEMA: &str = "veyndo-load-dataset/1";
pub const SLO_SCHEMA: &str = "veyndo-load-slos/1";

/// One HTTP operation the generator knows how to issue and validate.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Endpoint {
    ProductList,
    CategoryPage,
    ProductDetail,
    Search,
    /// Search with facet counts and the exact total (`facets: true`), from the listing projection.
    SearchFacets,
    /// A category page with facet counts, sorted by price, from the listing projection.
    CategoryFacets,
    /// One level below a random dataset category (`?parentId=`): the bounded subtree read.
    Navigation,
    /// The channel navigation from the root, without parameters (size-bounded by the server).
    NavigationRoot,
    CartCreate,
    CartAdd,
    CartChange,
    OrderPlace,
    HotSkuAdd,
    HotSkuOrder,
    MerchantProducts,
    MerchantOrders,
    /// The merchant dashboard (`/api/merchant/overview`): order totals, timeline and activity.
    MerchantOverview,
    ImportBatch,
}

/// What a dataset must provide before an endpoint can run against it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Categories,
    SearchTerms,
    MerchantToken,
    HotSku,
    ImportRequests,
}

impl Endpoint {
    /// Stable result key; also the key of the SLO file.
    pub fn label(self) -> &'static str {
        match self {
            Endpoint::ProductList => "product-list",
            Endpoint::CategoryPage => "category-page",
            Endpoint::ProductDetail => "product-detail",
            Endpoint::Search => "search",
            Endpoint::SearchFacets => "search-facets",
            Endpoint::CategoryFacets => "category-facets",
            Endpoint::Navigation => "navigation",
            Endpoint::NavigationRoot => "navigation-root",
            Endpoint::CartCreate => "cart-create",
            Endpoint::CartAdd => "cart-add",
            Endpoint::CartChange => "cart-change",
            Endpoint::OrderPlace => "order-place",
            Endpoint::HotSkuAdd => "hot-sku-add",
            Endpoint::HotSkuOrder => "hot-sku-order",
            Endpoint::MerchantProducts => "merchant-products",
            Endpoint::MerchantOrders => "merchant-orders",
            Endpoint::MerchantOverview => "merchant-overview",
            Endpoint::ImportBatch => "import-batch",
        }
    }

    /// Anonymous storefront reads: the only endpoints a production run may use.
    pub fn public_read(self) -> bool {
        matches!(
            self,
            Endpoint::ProductList
                | Endpoint::CategoryPage
                | Endpoint::ProductDetail
                | Endpoint::Search
                | Endpoint::SearchFacets
                | Endpoint::CategoryFacets
                | Endpoint::Navigation
                | Endpoint::NavigationRoot
        )
    }

    /// Reads, including merchant list reads; everything else changes server state.
    pub fn read_only(self) -> bool {
        self.public_read()
            || matches!(
                self,
                Endpoint::MerchantProducts | Endpoint::MerchantOrders | Endpoint::MerchantOverview
            )
    }

    /// Refusals here are the expected outcome of a sold-out race, not service errors.
    pub fn expects_refusals(self) -> bool {
        matches!(self, Endpoint::HotSkuAdd | Endpoint::HotSkuOrder)
    }

    pub fn needs(self) -> &'static [Need] {
        match self {
            Endpoint::CategoryPage => &[Need::Categories],
            Endpoint::Search | Endpoint::SearchFacets => &[Need::SearchTerms],
            Endpoint::CategoryFacets => &[Need::Categories],
            Endpoint::MerchantProducts | Endpoint::MerchantOrders | Endpoint::MerchantOverview => {
                &[Need::MerchantToken]
            }
            Endpoint::HotSkuAdd | Endpoint::HotSkuOrder => &[Need::HotSku],
            Endpoint::ImportBatch => &[Need::MerchantToken, Need::ImportRequests],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Each arrival issues one weighted step.
    Pick,
    /// Each arrival runs all steps in order as one buyer session; the first failure ends it.
    Journey,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
    pub endpoint: Endpoint,
    #[serde(default = "one")]
    pub weight: u32,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scenario {
    pub schema: String,
    pub name: String,
    pub description: String,
    pub read_only: bool,
    pub mode: Mode,
    pub steps: Vec<Step>,
}

impl Scenario {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != SCENARIO_SCHEMA {
            return Err(format!("{}: schema must be {SCENARIO_SCHEMA}", self.name));
        }
        if self.steps.is_empty() || self.steps.iter().any(|s| s.weight == 0) {
            return Err(format!("{}: needs steps with positive weights", self.name));
        }
        let writes = self.steps.iter().any(|s| !s.endpoint.read_only());
        if self.read_only == writes {
            return Err(format!(
                "{}: readOnly={} contradicts its endpoints",
                self.name, self.read_only
            ));
        }
        Ok(())
    }

    pub fn public_read(&self) -> bool {
        self.steps.iter().all(|s| s.endpoint.public_read())
    }

    pub fn needs(&self) -> Vec<Need> {
        let mut needs: Vec<Need> = Vec::new();
        for need in self.steps.iter().flat_map(|s| s.endpoint.needs()) {
            if !needs.contains(need) {
                needs.push(*need);
            }
        }
        needs
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Arrivals {
    /// Exponential inter-arrival times (seeded): bursts like real traffic.
    #[default]
    Poisson,
    /// Evenly spaced arrivals: easiest to reason about in short local runs.
    Uniform,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stream {
    pub scenario: String,
    /// Target arrivals per second once any ramp is complete.
    pub rate: f64,
    /// Arrivals per second at `startSeconds`; ramps linearly to `rate` over `rampSeconds`.
    pub ramp_from: Option<f64>,
    #[serde(default)]
    pub ramp_seconds: u64,
    #[serde(default)]
    pub start_seconds: u64,
    /// Stop after this many arrivals (hot SKU buyers), even before the profile ends.
    pub total: Option<u64>,
    #[serde(default)]
    pub arrivals: Arrivals,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Hook {
    pub at_seconds: u64,
    /// The command comes from `VEYNDO_LOAD_HOOK_<NAME>` so files never hold environment commands.
    pub name: String,
}

impl Hook {
    pub fn env_var(&self) -> String {
        let name: String = self
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect();
        format!("VEYNDO_LOAD_HOOK_{name}")
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Check {
    HotSku,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Profile {
    pub schema: String,
    pub name: String,
    pub description: String,
    pub duration_seconds: u64,
    pub streams: Vec<Stream>,
    #[serde(default)]
    pub hooks: Vec<Hook>,
    #[serde(default)]
    pub correctness: Vec<Check>,
}

/// Client `index` (from 1) of `of` clients that start one run together at `start_at` (Unix seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    pub index: u32,
    pub of: u32,
    pub start_at: f64,
}

impl Profile {
    pub fn validate(&self, scenarios: &BTreeMap<String, Scenario>) -> Result<(), String> {
        if self.schema != PROFILE_SCHEMA {
            return Err(format!("{}: schema must be {PROFILE_SCHEMA}", self.name));
        }
        if self.duration_seconds == 0 || self.streams.is_empty() {
            return Err(format!("{}: needs a duration and streams", self.name));
        }
        for stream in &self.streams {
            if !scenarios.contains_key(&stream.scenario) {
                return Err(format!(
                    "{}: unknown scenario {}",
                    self.name, stream.scenario
                ));
            }
            let rates = [Some(stream.rate), stream.ramp_from];
            if rates.iter().flatten().any(|r| !r.is_finite() || *r < 0.0) || stream.rate <= 0.0 {
                return Err(format!(
                    "{}: invalid rate for {}",
                    self.name, stream.scenario
                ));
            }
            if stream.start_seconds >= self.duration_seconds {
                return Err(format!(
                    "{}: {} starts after the end",
                    self.name, stream.scenario
                ));
            }
        }
        if self
            .hooks
            .iter()
            .any(|h| h.at_seconds >= self.duration_seconds)
        {
            return Err(format!("{}: hook after the end", self.name));
        }
        Ok(())
    }

    /// Highest total arrival rate any moment of the profile asks for (before scaling).
    /// Reduces the profile to one client's part: an equal share of every rate and of every fixed
    /// number of arrivals, so that all parts add up to the profile. Disruptions happen once.
    pub fn share(&mut self, share: Share) {
        let (index, of) = (u64::from(share.index), u64::from(share.of));
        if index > 1 {
            self.hooks.clear();
        }
        for stream in &mut self.streams {
            stream.rate /= of as f64;
            stream.ramp_from = stream.ramp_from.map(|rate| rate / of as f64);
            stream.total = stream
                .total
                .map(|total| total / of + u64::from(index <= total % of));
        }
    }

    pub fn peak_rate(&self) -> f64 {
        self.streams
            .iter()
            .map(|s| s.rate.max(s.ramp_from.unwrap_or(0.0)))
            .sum()
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pattern {
    pub prefix: String,
    pub width: usize,
    pub start: u64,
    pub count: u64,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Products {
    pub pattern: Option<Pattern>,
    #[serde(default)]
    pub sample: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HotSku {
    pub id: String,
    pub stock: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Merchant {
    pub token_env: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Import {
    /// JSONL of `/api/merchant/imports` request bodies, relative to the manifest.
    pub requests_file: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Dataset {
    pub schema: String,
    pub id: String,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    pub tenant: String,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default)]
    pub channel: Option<String>,
    pub products: Products,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub search_terms: Vec<String>,
    #[serde(default)]
    pub hot_sku: Option<HotSku>,
    #[serde(default)]
    pub merchant: Option<Merchant>,
    #[serde(default)]
    pub import: Option<Import>,
    /// Only local targets may use this dataset (built-in demo fixtures).
    #[serde(default)]
    pub local_only: bool,
}

fn default_locale() -> String {
    "de-DE".into()
}

impl Dataset {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != DATASET_SCHEMA {
            return Err(format!("{}: schema must be {DATASET_SCHEMA}", self.id));
        }
        let pattern = self.products.pattern.as_ref().is_some_and(|p| p.count > 0);
        if !pattern && self.products.sample.is_empty() {
            return Err(format!("{}: needs a product pattern or sample", self.id));
        }
        if self.tenant.is_empty() || self.id.is_empty() {
            return Err("dataset needs id and tenant".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Slo {
    pub label: String,
    pub p95: f64,
    pub p99: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Slos {
    pub schema: String,
    pub endpoints: BTreeMap<String, Slo>,
}

/// The fixture directory: `--fixtures`, `VEYNDO_LOAD_FIXTURES`, `./fixtures/load`, then the source tree.
pub fn fixture_dir(explicit: Option<&str>) -> PathBuf {
    if let Some(dir) = explicit {
        return PathBuf::from(dir);
    }
    if let Ok(dir) = std::env::var("VEYNDO_LOAD_FIXTURES") {
        return PathBuf::from(dir);
    }
    let local = PathBuf::from("fixtures/load");
    if local.is_dir() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/load")
}

pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// A name resolves inside `<fixtures>/<kind>/<name>.json`; anything with a separator is a path.
pub fn resolve(fixtures: &Path, kind: &str, name: &str) -> PathBuf {
    if name.contains('/') || name.ends_with(".json") {
        PathBuf::from(name)
    } else {
        fixtures.join(kind).join(format!("{name}.json"))
    }
}

pub fn scenarios(fixtures: &Path) -> Result<BTreeMap<String, Scenario>, String> {
    let mut all = BTreeMap::new();
    let dir = fixtures.join("scenarios");
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
    {
        let scenario: Scenario = read_json(&path)?;
        scenario.validate()?;
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if stem != scenario.name {
            return Err(format!(
                "{}: file name must equal scenario name",
                path.display()
            ));
        }
        all.insert(scenario.name.clone(), scenario);
    }
    Ok(all)
}

pub fn slos(fixtures: &Path) -> Result<Slos, String> {
    let slos: Slos = read_json(&fixtures.join("slos.json"))?;
    if slos.schema != SLO_SCHEMA {
        return Err(format!("slos.json: schema must be {SLO_SCHEMA}"));
    }
    Ok(slos)
}

/// Validates every committed scenario, profile, dataset and the SLO table.
pub fn check_all(fixtures: &Path) -> Result<Vec<String>, String> {
    let scenarios = scenarios(fixtures)?;
    let mut checked: Vec<String> = scenarios.keys().map(|k| format!("scenario {k}")).collect();
    for kind in ["profiles", "datasets"] {
        let dir = fixtures.join(kind);
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        paths.sort();
        for path in paths {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let name = if kind == "profiles" {
                let profile: Profile = read_json(&path)?;
                profile.validate(&scenarios)?;
                profile.name
            } else {
                let dataset: Dataset = read_json(&path)?;
                dataset.validate()?;
                stem.to_owned()
            };
            if stem != name {
                return Err(format!("{}: file name must equal its name", path.display()));
            }
            checked.push(format!("{} {name}", kind.trim_end_matches('s')));
        }
    }
    slos(fixtures)?;
    checked.push("slos".into());
    Ok(checked)
}
