//! Which published version of a business model a shop sells. Its settings name it. A model they do not name is sold in the version its offer has, and before it has an offer in the highest one. The storefront, the offers, the cart and the agents of buyers follow this one answer.
use super::published::is_built_in;
use super::{
    BusinessModelProfile, BusinessModelRef, PgKernelStore, Result, build_custom_profile_version,
    map_kernel_err, order_store, sale,
};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_kernel::binding::OfferVersion;

/// The version the settings name.
fn named<'a>(active: &'a [BusinessModelRef], model: &str) -> Option<&'a str> {
    let named = active.iter().find(|sold| sold.id == model);
    named.map(|sold| sold.version.as_str())
}

/// The version on sale by model, for the ones the settings name.
pub(super) fn versions(active: &[BusinessModelRef]) -> BTreeMap<String, String> {
    active
        .iter()
        .map(|sold| (sold.id.clone(), sold.version.clone()))
        .collect()
}

/// Whether the settings leave this version on sale: they name it, or no version of the model.
pub(super) fn sells(active: &[BusinessModelRef], model: &str, version: &str) -> bool {
    named(active, model).is_none_or(|sold| sold == version)
}

/// A version that is sold without the settings naming it, which a pre-release is not.
fn regular(version: &str) -> Option<semver::Version> {
    let version = semver::Version::parse(version).ok()?;
    semver::VersionReq::STAR
        .matches(&version)
        .then_some(version)
}

/// The highest version the shop published.
pub(super) fn newest(defs: &[order_store::StoredModelDefinition], model: &str) -> Option<String> {
    defs.iter()
        .filter(|def| def.model_id == model)
        .filter_map(|def| semver::Version::parse(&def.version).ok())
        .max()
        .map(|version| version.to_string())
}

/// Whether the shop published a model of this name itself.
pub(super) fn is_own(defs: &[order_store::StoredModelDefinition], model: &str) -> bool {
    defs.iter().any(|def| def.model_id == model)
}

/// What decides the version on sale.
#[derive(Debug, Default)]
pub(super) struct Sales {
    active: Vec<BusinessModelRef>,
    /// The version the one offer of a model sells, or sold last. Each version of a composition has an offer of its own.
    offered: BTreeMap<String, String>,
}

impl Sales {
    pub(super) fn new(active: &[BusinessModelRef], offers: &[OfferVersion]) -> Self {
        let mut offered = BTreeMap::new();
        for sale in [false, true] {
            for offer in offers.iter().filter(|offer| offer.active || !sale) {
                let sold = offer.model_lock_id.split_once('@');
                if let Some((model, version)) = sold
                    && offer.id == sale::offer_id(model)
                {
                    offered.insert(model.to_owned(), version.to_owned());
                }
            }
        }
        Self {
            active: active.to_vec(),
            offered,
        }
    }

    pub(super) async fn read(
        conn: &mut PgConnection,
        tenant: &str,
        defs: &[order_store::StoredModelDefinition],
        active: &[BusinessModelRef],
    ) -> Result<Self> {
        let models: BTreeSet<&String> = defs.iter().map(|def| &def.model_id).collect();
        let ids: Vec<String> = models.into_iter().map(|id| sale::offer_id(id)).collect();
        let offers = PgKernelStore::versions_of_offers_in_conn(conn, tenant, &ids)
            .await
            .map_err(map_kernel_err)?;
        Ok(Self::new(active, &offers))
    }

    /// The version on sale of a model the shop published itself. None when the settings name the built-in version of the
    /// model or the shop published only pre-releases, which are sold when the settings name one.
    pub(super) fn version(
        &self,
        defs: &[order_store::StoredModelDefinition],
        model: &str,
    ) -> Option<String> {
        let own = || defs.iter().filter(|def| def.model_id == model);
        let published = |version: &&str| own().any(|def| def.version == *version);
        let named = named(&self.active, model);
        if named.is_some_and(|version| is_built_in(model, version) && !published(&version)) {
            return None;
        }
        let offered = self.offered.get(model).map(String::as_str);
        named
            .filter(published)
            .or(offered.filter(published))
            .map(str::to_owned)
            .or_else(|| {
                own()
                    .filter_map(|def| regular(&def.version))
                    .max()
                    .map(|version| version.to_string())
            })
    }

    /// The profile of the version on sale; none for a model the shop sells as the built-in one.
    pub(super) fn profile(
        &self,
        defs: &[order_store::StoredModelDefinition],
        model: &str,
    ) -> Result<Option<BusinessModelProfile>> {
        match self.version(defs, model) {
            Some(version) => build_custom_profile_version(defs, model, &format!("={version}")),
            None => Ok(None),
        }
    }

    /// Whether publishing this version puts it on sale: the settings name it, or they name none and nothing newer is sold.
    pub(super) fn takes_over(
        &self,
        defs: &[order_store::StoredModelDefinition],
        model: &str,
        version: &str,
    ) -> bool {
        if named(&self.active, model).is_some() {
            return sells(&self.active, model, version);
        }
        let sold = self.version(defs, model);
        let sold = sold.and_then(|sold| semver::Version::parse(&sold).ok());
        regular(version).is_some_and(|new| sold.is_none_or(|sold| new >= sold))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn published(model: &str, version: &str) -> order_store::StoredModelDefinition {
        order_store::StoredModelDefinition {
            model_id: model.into(),
            version: version.into(),
            compiled_digest: String::new(),
            definition: serde_json::Value::Null,
            published_at: Default::default(),
        }
    }

    /// A shop whose settings name `active` and which sells `offers`: the offer, the lock it sells and whether it is on sale.
    fn sales(active: &[(&str, &str)], offers: &[(&str, &str, bool)]) -> Sales {
        let active: Vec<_> = active
            .iter()
            .map(|(model, version)| BusinessModelRef {
                id: (*model).into(),
                version: (*version).into(),
            })
            .collect();
        let offers: Vec<_> = (1..)
            .zip(offers)
            .map(|(number, (id, lock, active))| OfferVersion {
                tenant: "shop".into(),
                id: format!("offer:{id}"),
                model_lock_id: (*lock).into(),
                offer_version: number,
                digest: String::new(),
                parameters: BTreeMap::new(),
                active: *active,
            })
            .collect();
        Sales::new(&active, &offers)
    }

    #[test]
    fn the_settings_name_the_version_on_sale() {
        let defs = [published("fleet", "2.0.0"), published("fleet", "1.0.0")];
        let sold = |sales: &Sales| sales.version(&defs, "fleet");
        let named = sales(&[("fleet", "1.0.0")], &[("fleet", "fleet@2.0.0", true)]);
        assert_eq!(sold(&named).as_deref(), Some("1.0.0"));
        assert!(sells(&named.active, "fleet", "1.0.0"));
        assert!(!sells(&named.active, "fleet", "2.0.0"));
        assert!(sells(&named.active, "bicycles", "2.0.0"));
        // A version nobody published is no reason to sell nothing.
        let gone = sales(&[("fleet", "3.0.0")], &[]);
        assert_eq!(sold(&gone).as_deref(), Some("2.0.0"));

        let early = [published("fleet", "2.0.0-rc.1")];
        assert_eq!(sales(&[], &[]).version(&early, "fleet"), None);
        let named = sales(&[("fleet", "2.0.0-rc.1")], &[]).version(&early, "fleet");
        assert_eq!(named.as_deref(), Some("2.0.0-rc.1"));
        // The shop has an own version of a built-in model and sells the built-in one.
        let own = [published("rental", "9.0.0")];
        let sold = |sales: Sales| sales.version(&own, "rental");
        assert_eq!(sold(sales(&[], &[])).as_deref(), Some("9.0.0"));
        assert_eq!(sold(sales(&[("rental", "1.0.0")], &[])), None);
    }

    #[test]
    fn a_model_the_settings_do_not_name_is_sold_as_its_offer_says() {
        let defs = ["3.0.0", "2.0.0", "1.0.0"].map(|version| published("fleet", version));
        for (offers, sold) in [
            (&[][..], "3.0.0"),
            (&[("fleet", "fleet@1.0.0", true)], "1.0.0"),
            // The version on sale counts, not the last one.
            (
                &[
                    ("fleet", "fleet@1.0.0", true),
                    ("fleet", "fleet@2.0.0", false),
                ],
                "1.0.0",
            ),
            // A withdrawn offer keeps the version it had.
            (&[("fleet", "fleet@2.0.0", false)], "2.0.0"),
            // Compositions and records of sales do not say what the model is sold as.
            (&[("fleet@1.0.0", "fleet@1.0.0", true)], "3.0.0"),
        ] {
            let version = sales(&[], offers).version(&defs, "fleet");
            assert_eq!(version.as_deref(), Some(sold), "{offers:?}");
        }
    }

    #[test]
    fn a_published_version_goes_on_sale_unless_a_newer_or_another_one_is_sold() {
        let defs = ["2.0.0", "1.0.0", "3.0.0-rc.1"].map(|version| published("fleet", version));
        let on_sale: &[_] = &[("fleet", "fleet@1.0.0", true)];
        for (active, offers, version, expected) in [
            (None, &[][..], "2.0.0", true),
            (None, &[], "1.0.0", false),
            (None, on_sale, "2.0.0", true),
            (None, on_sale, "1.0.0", true),
            (None, on_sale, "3.0.0-rc.1", false),
            (Some("1.0.0"), on_sale, "2.0.0", false),
            (Some("1.0.0"), &[], "1.0.0", true),
            (Some("3.0.0-rc.1"), on_sale, "3.0.0-rc.1", true),
        ] {
            let active: Vec<_> = active.iter().map(|version| ("fleet", *version)).collect();
            let sales = sales(&active, offers);
            let taken = sales.takes_over(&defs, "fleet", version);
            assert_eq!(taken, expected, "{active:?} {offers:?} {version}");
        }
    }

    #[test]
    fn the_newest_version_is_the_highest_one_and_not_the_last_text() {
        let defs = [
            published("fleet", "10.0.0"),
            published("fleet", "9.0.0"),
            published("rental", "11.0.0"),
        ];
        assert_eq!(newest(&defs, "fleet").as_deref(), Some("10.0.0"));
        assert_eq!(newest(&defs, "booking"), None);
    }
}
