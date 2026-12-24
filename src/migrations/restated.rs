//! Migrations that were divided into short steps before their release. The development branch had them in one transaction,
//! which kept purchases waiting while an index was built or old rows were read. Both forms lead to the same schema and
//! rows, so a database that recorded the first form has nothing left to do. A released file never comes here: it stays
//! as it is.
use veyndo_core::hash;

/// The migration and the SHA-256 of its first form.
const RESTATED: &[(&str, &str)] = &[
    (
        "core/0025-kernel-state-events",
        "406c22e09cfe5fc576ea3755e34456a8dcbc7104b963bcd6b8302bcc1431bf2f",
    ),
    (
        "intelligence/0025-knowledge-domains",
        "a8322f25aa22f0d925ea42b922920fa00c82ecb7fa49408b25544cb6f3ba6bcc",
    ),
    (
        "intelligence/0026-paused-agent-runs",
        "a36005575332d8f7721a05e640154e6d916930ff9c24695b95238403c327f053",
    ),
    (
        "payments/0026-split-pages",
        "0c7772ef37487f3624170ae1548ada4defddacdca21adc47efcab99791b1edd3",
    ),
    (
        "core/0029-kernel-deadlines",
        "95fc5e92e109c0421086a0ca2cd391ec5eeef4a025eb39a896c67ddeeb542d24",
    ),
    (
        "inventory/0030-capacity-holds",
        "6e2d9e6f85953892d3fc25f9ce455c2cbfcce8c5769372ae894347c805d10105",
    ),
    (
        "core/0031-kernel-aftermath",
        "771653a4bc02e49c6bc131f17bed896b1423bf3c7a63ba57c9089751948d474a",
    ),
    (
        "payments/0031-unclear-effects",
        "f3b4ec89a9538d811d0fa1832856e038f2558093569c4fd63028fd2b95e68f2f",
    ),
    (
        "core/0033-agreements-by-model",
        "3150c17358053bf94b64552d81fc157b742a135a91d7e79833559ee25d5e3eeb",
    ),
    (
        "core/0036-agreement-names-and-terms-history",
        "70a2ed1e0bc873c81b33ced16ad05092ed2857af634e7d187e0e3bbaa9b74357",
    ),
    (
        "pricing/0036-usage-periods",
        "573627a9e5975939122f23fb3203111bba374deca70da4b096fea08685bc07b6",
    ),
    (
        "core/0038-shop-moves",
        "94423da6c6e9afec671bba6fadeccace0ba7ccc2f66dcb3cd7f56476c6e4b9d7",
    ),
    (
        "core/0039-economic-time",
        "81ed0956c60decd15f923b551621c197459e9f821b42212472042cda112dbbbc",
    ),
    (
        "inventory/0039-economic-defaults",
        "71c7543912cf54a791ecc1dad0054badaac3f1d727e3464bd93ce37a765ef7f8",
    ),
    (
        "orders/0039-economic-defaults",
        "3e97154b8dd6267814d211f0369e48179fb0a18a78f2f9835aa3671d32b76ac2",
    ),
    (
        "payments/0039-economic-defaults",
        "654be75a9273ecabbdfa553d9dd439d9245897fc0c2c4692abc307152032a3eb",
    ),
    (
        "pricing/0039-economic-defaults",
        "d454c5d95aac2d835d9b4b2197917116a78c466ce1214d1e9bad96fdd6dd3c48",
    ),
    (
        "customers/0046-agent-link-limits",
        "7d0150a4165bf555c7f36bdbae37636f5cc7da8a65f6ff77ace19f7057557acf",
    ),
];

/// Whether a database that recorded this checksum has the migration.
pub(super) fn has(version: &str, recorded: &str, source: &str) -> bool {
    recorded == hash(source) || RESTATED.contains(&(version, recorded))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrations::schema;

    #[test]
    fn a_restated_migration_is_known_in_both_forms_and_in_no_other() {
        for (version, first) in RESTATED {
            let (_, source) = schema::MIGRATIONS
                .iter()
                .find(|(name, _)| name == version)
                .expect(version);
            assert_ne!(hash(source), *first, "{version}");
            assert!(has(version, first, source) && has(version, &hash(source), source));
            assert!(!has(version, "edited", source));
        }
        let (version, source) = schema::MIGRATIONS[0];
        assert!(!has(version, RESTATED[0].1, source));
    }

    #[test]
    fn a_released_migration_is_not_restated() {
        for line in include_str!("history.sha256").lines() {
            let (_, path) = line.split_once("  ").expect(line);
            let (folder, file) = path.split_once("/migrations/").expect(path);
            let version = format!(
                "{}/{}",
                folder.rsplit('/').next().unwrap(),
                file.trim_end_matches(".sql")
            );
            assert!(
                RESTATED.iter().all(|(name, _)| *name != version),
                "{version}"
            );
        }
    }
}
