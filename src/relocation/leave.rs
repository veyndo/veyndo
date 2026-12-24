//! The side a shop leaves: freeze it, seal its archive for one target, let go of it once the target has it, and delete the last copy when its time is over.
use super::archive::{self, Chain, Manifest};
use super::envelope::{self, Sealer, code, hex, same};
use super::report::{Deletion, Kept, Report, counted};
use super::{Holder, audit, set_shop_status, shop_status, tables};
use crate::foundation::App;
use crate::store::move_rows as rows;
use futures_util::TryStreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use veyndo_core::store::shop_moves::{self as moves, Move, NewMove, OUT};
use veyndo_core::{Error, Result, StatusCode, bad, conflict, hash, uid};
use veyndo_kernel::replay::ReplayReport;
use veyndo_kernel::store::PgKernelStore;

/// One stored piece of the file.
pub(super) const PART: usize = 4 * 1024 * 1024;

/// What the owner decides at the start.
pub(super) struct Start<'a> {
    pub shop: &'a str,
    pub owner: &'a str,
    pub target_key: &'a str,
    pub retention_days: i32,
}

/// Freezes the shop and begins the move. The caller has asked the owner for the second factor.
pub(super) async fn start(a: &App, s: Start<'_>) -> Result<String> {
    let key = envelope::public_key(s.target_key)?;
    if key == envelope::public_key(&super::target_key()?.public())? {
        return Err(bad(
            "This is the key of this installation; use the key of the target",
        ));
    }
    let id = uid();
    let mut tx = a.db.begin_privileged().await?;
    let status = shop_status(&mut tx, s.shop).await?;
    let before = match status.as_deref() {
        Some(before @ ("active" | "paused")) => before,
        None => return Err(bad("Only a live shop can move, not a test environment")),
        Some(_) => return Err(conflict("The shop is already moving or is not in use")),
    };
    // Stops here when a table of the database has no class.
    tables::order(&mut tx).await?;
    moves::insert(
        &mut tx,
        NewMove {
            tenant: s.shop,
            id: &id,
            direction: OUT,
            state: "freezing",
            target_key: s.target_key.trim(),
            digest: None,
            size: 0,
            status_before: before,
            owner_account: None,
            retention_days: s.retention_days,
            report: json!({}),
            created_by: s.owner,
        },
    )
    .await?;
    set_shop_status(&mut tx, s.shop, "leaving").await?;
    audit(
        &mut tx,
        s.owner,
        "shop.move_started",
        s.shop,
        &json!({"move": id, "targetKey": s.target_key.trim(), "retentionDays": s.retention_days}),
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

async fn locked(tx: &mut sqlx::PgConnection, shop: &str, id: &str) -> Result<Move> {
    moves::lock(tx, shop, id, OUT)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "Move not found".into()))
}

/// Takes the move back as long as no target can open the shop.
pub(super) async fn cancel(a: &App, shop: &str, owner: &str, id: &str) -> Result<()> {
    let mut tx = a.db.begin_privileged().await?;
    let m = locked(&mut tx, shop, id).await?;
    if !["freezing", "packing", "ready", "failed"].contains(&m.state.as_str()) {
        return Err(conflict(
            "The shop has been handed over; this can no longer be taken back",
        ));
    }
    shop_status(&mut tx, shop).await?;
    set_shop_status(&mut tx, shop, &m.status_before).await?;
    moves::drop_parts(&mut tx, &m).await?;
    moves::advance(&mut tx, &m, "cancelled", None).await?;
    audit(
        &mut tx,
        owner,
        "shop.move_cancelled",
        shop,
        &json!({"move": id}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Lets go of the shop: the target has answered with the code from inside the archive. From here on this installation takes no write for it, and only now does it name the code that opens the shop there.
pub(super) async fn confirm(
    a: &App,
    shop: &str,
    owner: &str,
    id: &str,
    answer: &str,
) -> Result<()> {
    let key = super::platform_key()?;
    let mut tx = a.db.begin_privileged().await?;
    let m = locked(&mut tx, shop, id).await?;
    if m.state == "confirmed" {
        return Ok(());
    }
    if m.state != "ready" {
        return Err(conflict("The archive is not ready to be handed over"));
    }
    if !same(answer, &code(&key, "arrival", shop, id)) {
        return Err(bad(
            "This is not the arrival code of this move; the target shows it once the shop has arrived there",
        ));
    }
    shop_status(&mut tx, shop).await?;
    set_shop_status(&mut tx, shop, "moved").await?;
    for sandbox in Report::of(&m).sandboxes() {
        set_shop_status(&mut tx, &sandbox, "moved").await?;
    }
    moves::drop_parts(&mut tx, &m).await?;
    moves::confirmed(&mut tx, &m).await?;
    moves::advance(&mut tx, &m, "confirmed", None).await?;
    audit(
        &mut tx,
        owner,
        "shop.moved",
        shop,
        &json!({"move": id, "archive": m.digest, "retentionDays": m.retention_days}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// The code that opens the shop at the target; it exists for the owner only once this side has let go.
pub(super) fn opening_code(m: &Move) -> Result<Option<String>> {
    if !["confirmed", "deleting", "deleted"].contains(&m.state.as_str()) {
        return Ok(None);
    }
    Ok(Some(code(
        &super::platform_key()?,
        "opening",
        &m.tenant,
        &m.id,
    )))
}

/// Waits until nothing that began before the freeze can still write. `true` when the next step can begin.
pub(super) async fn freeze(a: &App, m: &Move) -> Result<bool> {
    let mut tx = a.db.begin_privileged().await?;
    match shop_status(&mut tx, &m.tenant).await?.as_deref() {
        // Nothing new starts; what has begun, such as a payment at its provider, ends and is recorded.
        Some("leaving") => {
            let leased: Vec<String> = tables::leased();
            if rows::leases(&mut tx, &m.tenant, &leased).await?.is_empty() {
                set_shop_status(&mut tx, &m.tenant, "moving").await?;
            }
            tx.commit().await?;
            Ok(false)
        }
        Some("moving") => {
            let passed = match m.fence {
                Some(fence) => moves::fence_passed(&mut tx, fence).await?,
                // The number is taken after the new status is visible to everyone.
                None => {
                    moves::set_fence(&mut tx, m).await?;
                    false
                }
            };
            if passed {
                moves::advance(&mut tx, m, "packing", None).await?;
            }
            tx.commit().await?;
            Ok(passed)
        }
        _ => Err(conflict("The shop is no longer frozen")),
    }
}

/// The report of what the kernel history rebuilds, short enough to compare on both sides.
pub(super) fn replayed(report: &ReplayReport) -> Value {
    json!({"events": report.events, "tables": report.tables, "matches": report.matches})
}

/// The first row the history of the kernel does not explain.
pub(super) fn unexplained(report: &ReplayReport) -> Option<String> {
    (!report.matches).then(|| {
        report.differences.first().map_or_else(
            || "the history of the kernel does not explain its rows".into(),
            |d| {
                format!(
                    "the history of the kernel does not explain {} {}{} ({})",
                    d.entity_kind.as_str(),
                    d.entity_id,
                    d.field
                        .as_deref()
                        .map(|f| format!(", field {f}"))
                        .unwrap_or_default(),
                    d.reason
                )
            },
        )
    })
}

async fn manifest(a: &App, m: &Move) -> Result<(Manifest, Report)> {
    let key = super::platform_key()?;
    let mut tx = a.db.begin_privileged().await?;
    let name = veyndo_core::store::tenants::name(&mut *tx, &m.tenant)
        .await?
        .unwrap_or_default();
    let report = PgKernelStore::replay_in_conn(&mut tx, &m.tenant, None)
        .await
        .map_err(|e| Error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if let Some(reason) = unexplained(&report) {
        return Err(conflict(&format!("The shop cannot leave yet: {reason}")));
    }
    a.db.renew_privileged(&mut tx).await?;
    let manifest = Manifest {
        shop: m.tenant.clone(),
        id: m.id.clone(),
        name,
        status: m.status_before.clone(),
        schema: rows::schema(&mut tx).await?,
        languages: veyndo_shop::store::languages::all(&mut tx).await?,
        tables: tables::order(&mut tx).await?,
        statement: rows::statement(&mut tx, &m.tenant).await?,
        access: rows::access(&mut tx, &m.tenant).await?,
        replay: replayed(&report),
        arrival_code: code(&key, "arrival", &m.tenant, &m.id),
        opening_digest: hash(&code(&key, "opening", &m.tenant, &m.id)),
    };
    let known = Report {
        access: Some(manifest.access.clone()),
        owed: Some(counted(&manifest.statement)),
        replay: Some(manifest.replay.clone()),
        ..Report::default()
    };
    tx.commit().await?;
    Ok((manifest, known))
}

/// The sealed file on its way into the database, one stored piece at a time.
struct File<'a> {
    a: &'a App,
    m: &'a Move,
    holder: &'a Holder,
    sealer: Sealer,
    waiting: Vec<u8>,
    seq: i32,
    size: i64,
    digest: Sha256,
}

impl File<'_> {
    async fn write(&mut self, text: &str) -> Result<()> {
        self.sealer.push(text.as_bytes(), &mut self.waiting)?;
        while self.waiting.len() >= PART {
            let rest = self.waiting.split_off(PART);
            let part = std::mem::replace(&mut self.waiting, rest);
            self.store(&part).await?;
        }
        Ok(())
    }
    async fn store(&mut self, part: &[u8]) -> Result<()> {
        self.holder.still()?;
        let mut tx = self.a.db.begin_privileged().await?;
        moves::put_part(&mut tx, self.m, self.seq, part).await?;
        tx.commit().await?;
        self.digest.update(part);
        self.seq += 1;
        self.size += part.len() as i64;
        Ok(())
    }
}

/// Writes the archive: the manifest, then every row of the shop in the order the target needs.
pub(super) async fn pack(a: &App, m: &Move, holder: &Holder) -> Result<()> {
    let target = envelope::public_key(&m.target_key)?;
    let (manifest, mut report) = manifest(a, m).await?;
    let mut tx = a.db.begin_privileged().await?;
    moves::drop_parts(&mut tx, m).await?;
    tx.commit().await?;
    let mut fresh = [0u8; 32];
    fresh[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut fresh).map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "No random numbers available".into(),
        )
    })?;
    let (header, sealer) = Sealer::new(&m.tenant, &m.id, &target, fresh)?;
    let mut file = File {
        a,
        m,
        holder,
        sealer,
        waiting: header,
        seq: 0,
        size: 0,
        digest: Sha256::new(),
    };
    file.write(&archive::manifest_line(&manifest)?).await?;
    let mut summary = BTreeMap::new();
    for table in &manifest.tables {
        let rule = tables::moving(table).ok_or_else(|| bad(format!("{table} does not move")))?;
        file.write(&archive::table_line(table)).await?;
        let mut chain = Chain::new(table);
        let mut tx = a.db.begin_privileged().await?;
        {
            let mut found = std::pin::pin!(rows::read(
                &mut tx,
                m.tenant.clone(),
                table.clone(),
                rule.reach(),
                rule.without(),
                rule.numbers.keys().cloned().collect(),
                rule.origin.clone(),
            ));
            while let Some(row) = found.try_next().await? {
                file.write(&archive::row_line(&mut chain, &row.numbers, &row.content))
                    .await?;
            }
        }
        tx.commit().await?;
        file.write(&archive::table_end(&chain)).await?;
        summary.insert(
            table.clone(),
            Kept {
                rows: chain.rows,
                digest: chain.digest(),
            },
        );
    }
    file.write(archive::END).await?;
    let File {
        sealer,
        mut waiting,
        seq,
        size,
        digest,
        ..
    } = file;
    sealer.finish(&mut waiting)?;
    let digest = hex(&digest.chain_update(&waiting).finalize());
    report.tables = Some(summary);
    let mut tx = a.db.begin_privileged().await?;
    for (i, part) in waiting.chunks(PART).enumerate() {
        moves::put_part(&mut tx, m, seq + i as i32, part).await?;
    }
    let size = size + waiting.len() as i64;
    moves::packed(&mut tx, m, &digest, size, &report.value()?).await?;
    if moves::advance(&mut tx, m, "ready", None).await? {
        audit(
            &mut tx,
            &m.created_by,
            "shop.move_packed",
            &m.tenant,
            &json!({"move": m.id, "archive": digest}),
        )
        .await?;
        tx.commit().await?;
    }
    Ok(())
}

/// Deletes the locked copy after its time and proves it: how many rows went from each table, and that none is left.
pub(super) async fn delete(a: &App, m: &Move, holder: &Holder) -> Result<()> {
    let mut shops = Report::of(m).sandboxes();
    shops.push(m.tenant.clone());
    let mut files = 0;
    for shop in &shops {
        files += veyndo_catalog::service::media_objects::forget_shop(shop).await?;
        veyndo_intelligence::knowledge::vectors::forget_shop(shop)
            .await
            .map_err(|e| Error(StatusCode::SERVICE_UNAVAILABLE, e))?;
        crate::sharing::index::forget_shop(a, shop)
            .await
            .map_err(|e| Error(StatusCode::SERVICE_UNAVAILABLE, e))?;
    }
    let mut tx = a.db.begin_privileged().await?;
    crate::store::kernel_events::announce(&mut tx, false).await?;
    let tables = super::empty(a, &mut tx, &shops, Some(holder)).await?;
    let deletion = Deletion {
        shops,
        tables,
        rows_left: 0,
        object_copies: files,
    };
    let proof = json!(deletion);
    let report = Report {
        deletion: Some(deletion),
        ..Report::default()
    };
    moves::report(&mut tx, m, &report.value()?).await?;
    moves::deleted(&mut tx, m).await?;
    moves::advance(&mut tx, m, "deleted", None).await?;
    audit(
        &mut tx,
        &m.created_by,
        "shop.move_deleted",
        &m.tenant,
        &proof,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
