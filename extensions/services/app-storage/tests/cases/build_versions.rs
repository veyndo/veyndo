//! Independent immutable version snapshots: digest compatibility, scoped archive/history and concurrent non-overwrite.
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use veyndo_app_storage::{
    Error, Scope,
    build_versions::{self, Build, Lineage},
};
#[path = "build_staging.rs"]
mod staging;
const IMPORTED: Lineage<'static> = Lineage {
    origin: "agent",
    parent: None,
    document: None,
};
pub(super) async fn save(
    pool: &PgPool,
    tenant: &str,
    app: &str,
    id: &str,
    version: &str,
    extra: bool,
) -> Result<String, Error> {
    let mut tx = pool.begin().await?;
    let manifest = json!({"id":app,"version":version,"extra":extra});
    let digest = build_versions::save(
        &mut tx,
        &Build {
            scope: Scope { tenant, app },
            id,
            environment: "version-private",
            version,
            manifest: &manifest,
            prompt: "synthetic instruction",
            provider: "fixture",
            model: None,
            summary: &json!({"de":"Entwurf"}),
            lineage: IMPORTED,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(digest)
}
pub async fn run(pool: &PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let own = Scope {
        tenant: "version-own",
        app: "example",
    };
    let digest = save(pool, own.tenant, own.app, "version-one", "1.0.0", false).await?;
    let manifest = json!({"id":"example","version":"1.0.0","extra":false});
    use sha2::{Digest, Sha256};
    assert_eq!(
        digest,
        format!("{:x}", Sha256::digest(manifest.to_string().as_bytes()))
    );
    save(
        pool,
        "version-foreign",
        "example",
        "version-foreign-one",
        "1.0.0",
        false,
    )
    .await?;
    save(
        pool,
        own.tenant,
        "another",
        "version-other-app",
        "1.0.0",
        false,
    )
    .await?;
    assert!(matches!(
        save(pool, own.tenant, own.app, "changed", "1.0.0", true).await,
        Err(Error::Conflict(_))
    ));
    lineage(pool).await?;
    let mut tx = pool.begin().await?;
    let rows = build_versions::list(&mut tx, own.tenant, false).await?;
    assert_eq!(rows.len(), 2);
    let row = rows
        .iter()
        .find(|r| r.get::<String, _>("id") == "version-one")
        .unwrap();
    assert_eq!(row.get::<Value, _>("manifest"), manifest);
    assert_eq!(row.get::<String, _>("digest"), digest);
    assert_eq!(build_versions::archive(&mut tx, own, true).await?, 1);
    assert_eq!(build_versions::archive(&mut tx, own, true).await?, 0);
    assert_eq!(
        build_versions::list(&mut tx, own.tenant, false)
            .await?
            .len(),
        1
    );
    assert_eq!(
        build_versions::list(&mut tx, own.tenant, true).await?.len(),
        1
    );
    assert_eq!(
        build_versions::list(&mut tx, "version-foreign", false)
            .await?
            .len(),
        1
    );
    tx.commit().await?;
    assert!(matches!(
        save(pool, own.tenant, own.app, "archived-reuse", "1.0.0", true).await,
        Err(Error::Conflict(_))
    ));
    let mut tx = pool.begin().await?;
    assert_eq!(build_versions::archive(&mut tx, own, false).await?, 1);
    let result = build_versions::save(
        &mut tx,
        &Build {
            scope: own,
            id: "bad",
            environment: "version-private",
            version: "2",
            manifest: &json!({"id":"foreign","version":"2"}),
            prompt: "fixture",
            provider: "fixture",
            model: None,
            summary: &json!({}),
            lineage: IMPORTED,
        },
    )
    .await;
    assert!(matches!(result, Err(Error::Invalid(_))));
    tx.rollback().await?;
    let mut tx = pool.begin().await?;
    assert_eq!(
        build_versions::list(&mut tx, own.tenant, true).await?.len(),
        1
    );
    tx.rollback().await?;
    let mut tasks = vec![];
    for (id, extra) in [("race-build-a", false), ("race-build-b", true)] {
        let pool = pool.clone();
        tasks.push(tokio::spawn(async move {
            save(&pool, "version-race", "example", id, "1.0.0", extra).await
        }));
    }
    let left = tasks.remove(0).await?;
    let right = tasks.remove(0).await?;
    assert_ne!(left.is_ok(), right.is_ok());
    for result in [left, right] {
        if let Err(e) = result {
            assert!(matches!(e, Error::Conflict(_)));
        }
    }
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM developer_builds WHERE tenant='version-race'")
            .fetch_one(pool)
            .await?;
    assert_eq!(count, 1);
    for i in 0..105 {
        save(
            pool,
            "version-page",
            "example",
            &format!("page-{i}"),
            &format!("1.0.{i}"),
            false,
        )
        .await?;
    }
    let mut tx = pool.begin().await?;
    assert_eq!(
        build_versions::list(&mut tx, "version-page", false)
            .await?
            .len(),
        100
    );
    assert_eq!(
        build_versions::archive(
            &mut tx,
            Scope {
                tenant: "version-page",
                app: "example"
            },
            true
        )
        .await?,
        105
    );
    assert_eq!(
        build_versions::list(&mut tx, "version-page", true)
            .await?
            .len(),
        100
    );
    tx.rollback().await?;
    staging::run(pool).await?;
    println!(
        "PASS version snapshots: legacy digest, tenant/app scope, bounded history, immutable archived identities, restore/rollback and concurrent save"
    );
    Ok(())
}

/// The origin of a version is found by digest, as the newest one or as the last model version before it, only
/// within its shop and app.
async fn lineage(pool: &PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let own = Scope {
        tenant: "version-lineage",
        app: "example",
    };
    let documents = json!({"base":null,"input":{"id":"example"},"output":{"id":"example"}});
    let mut digests: Vec<String> = vec![];
    for (version, origin) in [("1.0.0", "model"), ("1.0.1", "person")] {
        // One transaction each: the order of versions is their creation time.
        let mut tx = pool.begin().await?;
        let digest = build_versions::save(
            &mut tx,
            &Build {
                scope: own,
                id: &format!("lineage-{version}"),
                environment: "version-private",
                version,
                manifest: &json!({"id":"example","version":version}),
                prompt: "synthetic instruction",
                provider: "fixture",
                model: None,
                summary: &json!({}),
                lineage: Lineage {
                    origin,
                    parent: digests.last().map(String::as_str),
                    document: (origin == "model").then_some(&documents),
                },
            },
        )
        .await?;
        tx.commit().await?;
        digests.push(digest);
    }
    let mut tx = pool.begin().await?;
    let latest = build_versions::ancestor(&mut tx, own, None).await?.unwrap();
    assert_eq!(latest.get::<String, _>("digest"), digests[1]);
    assert_eq!(
        latest.get::<Option<String>, _>("origin").as_deref(),
        Some("person")
    );
    assert!(latest.get::<Option<Value>, _>("lineage").is_none());
    let first = build_versions::ancestor(&mut tx, own, Some(&digests[0]))
        .await?
        .unwrap();
    assert_eq!(first.get::<Value, _>("lineage"), documents);
    let model = build_versions::model_before(&mut tx, own, "lineage-1.0.1")
        .await?
        .unwrap();
    assert_eq!(model.get::<Value, _>("manifest")["version"], "1.0.0");
    assert!(
        build_versions::model_before(&mut tx, own, "lineage-1.0.0")
            .await?
            .is_none()
    );
    let proposal = build_versions::proposal(&mut tx, own.tenant, "lineage-1.0.0")
        .await?
        .unwrap();
    assert_eq!(proposal.get::<Value, _>("lineage"), documents);
    assert_eq!(build_versions::versions(&mut tx, own).await?.len(), 2);
    for foreign in [
        Scope {
            tenant: "version-foreign",
            ..own
        },
        Scope {
            app: "another",
            ..own
        },
    ] {
        assert!(
            build_versions::ancestor(&mut tx, foreign, Some(&digests[0]))
                .await?
                .is_none()
        );
        assert!(
            build_versions::model_before(&mut tx, foreign, "lineage-1.0.1")
                .await?
                .is_none()
        );
        assert!(
            build_versions::versions(&mut tx, foreign)
                .await?
                .iter()
                .all(|v| v != "1.0.1")
        );
    }
    assert!(
        build_versions::proposal(&mut tx, "version-foreign", "lineage-1.0.0")
            .await?
            .is_none()
    );
    let rows = build_versions::list(&mut tx, own.tenant, false).await?;
    let child = rows
        .iter()
        .find(|r| r.get::<String, _>("version") == "1.0.1")
        .unwrap();
    assert_eq!(
        child.get::<Option<String>, _>("parent_digest"),
        Some(digests[0].clone())
    );
    tx.commit().await?;
    Ok(())
}
