//! The side a shop arrives on: take the sealed archive, check every row of it, write the shop in one transaction, compare it with what the source sealed, and open it with the code of the source.
use super::archive::{self, Chain, Entry, Manifest, Reader};
use super::envelope::{self, Opener, hex, same};
use super::leave::{PART, replayed, unexplained};
use super::pages::Brought;
use super::report::{Kept, Report, counted};
use super::tables::{self, Moving};
use super::{Holder, audit, set_shop_status, shop_status, target_key};
use crate::foundation::App;
use crate::store::move_rows as rows;
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::store::shop_moves::{self as moves, IN, Move, NewMove};
use veyndo_core::{Error, Result, StatusCode, bad, conflict, hash};
use veyndo_kernel::store::PgKernelStore;

/// Rows written by one statement: this many, or this much text.
const BATCH_ROWS: usize = 1000;
const BATCH_TEXT: usize = 2 * 1024 * 1024;

/// What the operator says about an archive before sending it.
pub(super) struct Announced<'a> {
    pub operator: &'a str,
    pub owner: &'a str,
    /// The first line of the file.
    pub header: &'a str,
    pub size: i64,
    /// The fingerprint the owner reads at the source.
    pub digest: &'a str,
}

/// Registers an arriving archive. The same archive again continues where it stopped and changes nothing once the shop is here.
pub(super) async fn announce(a: &App, new: Announced<'_>) -> Result<Move> {
    let Some((header, _)) = envelope::header(format!("{}\n", new.header.trim_end()).as_bytes())?
    else {
        return Err(bad("This file is not the archive of a shop"));
    };
    veyndo_core::validate_tenant(&header.shop)?;
    let digest = new.digest.trim().to_ascii_lowercase();
    if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(bad(
            "Enter the fingerprint of the archive as the source shows it (64 digits)",
        ));
    }
    if new.size <= 0 {
        return Err(bad("The archive is empty"));
    }
    if !target_key()?.public().starts_with(&header.target_key) || header.target_key.len() != 64 {
        return Err(bad(format!(
            "The archive is sealed for another installation (key {}), this one has {}",
            header.target_key,
            target_key()?.public()
        )));
    }
    let mut tx = a.db.begin_privileged().await?;
    if let Some(m) = moves::lock(&mut tx, &header.shop, &header.id, IN).await? {
        let same_file = m.digest.as_deref() == Some(digest.as_str()) && m.size == new.size;
        if ["checking", "arrived", "open"].contains(&m.state.as_str())
            || m.state == "receiving" && same_file
        {
            tx.commit().await?;
            return Ok(m);
        }
        moves::forget_arrival(&mut tx, &header.shop, &header.id).await?;
    }
    if veyndo_core::store::tenants::exists(&mut *tx, &header.shop).await? {
        return Err(conflict(&format!(
            "The shop {} already exists here",
            header.shop
        )));
    }
    moves::insert(
        &mut tx,
        NewMove {
            tenant: &header.shop,
            id: &header.id,
            direction: IN,
            state: "receiving",
            target_key: &header.target_key,
            digest: Some(&digest),
            size: new.size,
            status_before: "active",
            owner_account: Some(new.owner),
            retention_days: 30,
            report: json!({}),
            created_by: new.operator,
        },
    )
    .await?;
    let m = locked(&mut tx, &header.shop, &header.id).await?;
    tx.commit().await?;
    Ok(m)
}

async fn locked(conn: &mut PgConnection, shop: &str, id: &str) -> Result<Move> {
    moves::lock(conn, shop, id, IN)
        .await?
        .ok_or_else(|| Error(StatusCode::NOT_FOUND, "Move not found".into()))
}

/// Stores one piece of the file. Every piece but the last has the same length, so a transfer goes on after the pieces that are here.
pub(super) async fn receive(a: &App, shop: &str, id: &str, seq: i32, piece: &[u8]) -> Result<()> {
    let mut tx = a.db.begin_privileged().await?;
    let m = locked(&mut tx, shop, id).await?;
    if m.state != "receiving" {
        return Err(conflict("This archive has already been received"));
    }
    let start = i64::from(seq) * PART as i64;
    let expected = (m.size - start).min(PART as i64);
    if seq < 0 || expected <= 0 || piece.len() as i64 != expected {
        return Err(bad(format!(
            "Piece {seq} has {} bytes, expected are {}",
            piece.len(),
            expected.max(0)
        )));
    }
    moves::put_part(&mut tx, &m, seq, piece).await?;
    tx.commit().await?;
    Ok(())
}

/// Hands a completely received archive to the worker.
pub(super) async fn check(a: &App, shop: &str, id: &str) -> Result<()> {
    let mut tx = a.db.begin_privileged().await?;
    let m = locked(&mut tx, shop, id).await?;
    if ["checking", "arrived", "open"].contains(&m.state.as_str()) {
        return Ok(());
    }
    let (parts, size) = moves::received(&mut tx, &m).await?;
    if size != m.size {
        return Err(conflict(&format!(
            "The archive is not complete: {parts} pieces with {size} of {} bytes are here",
            m.size
        )));
    }
    moves::advance(&mut tx, &m, "checking", None).await?;
    tx.commit().await?;
    Ok(())
}

/// Opens the shop with the code the source names once it has let go of it.
pub(super) async fn open(a: &App, operator: &str, shop: &str, id: &str, code: &str) -> Result<()> {
    let mut tx = a.db.begin_privileged().await?;
    let m = locked(&mut tx, shop, id).await?;
    if m.state == "open" {
        return Ok(());
    }
    if m.state != "arrived" {
        return Err(conflict("The shop has not arrived yet"));
    }
    let given = hash(&code.trim().to_ascii_lowercase());
    if !same(
        &given,
        Report::of(&m).opening_digest.as_deref().unwrap_or("-"),
    ) {
        return Err(bad(
            "This is not the opening code of this move; the source shows it once the owner has entered the arrival code there",
        ));
    }
    shop_status(&mut tx, shop).await?;
    set_shop_status(&mut tx, shop, &m.status_before).await?;
    moves::opened(&mut tx, &m).await?;
    moves::advance(&mut tx, &m, "open", None).await?;
    audit(
        &mut tx,
        operator,
        "shop.move_opened",
        shop,
        &json!({"move": id, "archive": m.digest}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Throws an arrival away that will not be opened. A shop that has arrived goes with all its rows, so the operator names it.
pub(super) async fn discard(
    a: &App,
    operator: &str,
    shop: &str,
    id: &str,
    named: Option<&str>,
) -> Result<()> {
    let mut tx = a.db.begin_privileged().await?;
    let m = locked(&mut tx, shop, id).await?;
    match m.state.as_str() {
        "receiving" | "refused" => moves::forget_arrival(&mut tx, shop, id).await?,
        "arrived" => {
            if named != Some(shop) {
                return Err(bad(
                    "Confirm the shop ID before you delete the arrived shop",
                ));
            }
            crate::store::kernel_events::announce(&mut tx, false).await?;
            super::empty(a, &mut tx, &[shop.to_owned()], None).await?;
            moves::advance(&mut tx, &m, "refused", Some("Discarded by the operator")).await?;
        }
        _ => return Err(conflict("The shop is open here or is being checked")),
    }
    audit(
        &mut tx,
        operator,
        "shop.move_discarded",
        shop,
        &json!({"move": id, "state": m.state}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Reads the archive from its first piece to its last and hands every entry on.
struct Pages<'a> {
    a: &'a App,
    m: &'a Move,
    opener: Opener<'a>,
    reader: Reader,
    seq: i32,
    digest: Sha256,
}

impl<'a> Pages<'a> {
    fn new(a: &'a App, m: &'a Move, key: &'a envelope::TargetKey) -> Self {
        Self {
            a,
            m,
            opener: Opener::new(key),
            reader: Reader::default(),
            seq: 0,
            digest: Sha256::new(),
        }
    }
    /// The next entries; nothing after the last piece.
    async fn next(&mut self) -> Result<Option<Vec<Entry>>> {
        let mut tx = self.a.db.begin_privileged().await?;
        let part = moves::part(&mut tx, &self.m.tenant, &self.m.id, IN, self.seq).await?;
        tx.commit().await?;
        let Some(part) = part else {
            self.opener.finish()?;
            self.reader.finish()?;
            return Ok(None);
        };
        self.seq += 1;
        self.digest.update(&part);
        let text = self.opener.push(&part)?;
        Ok(Some(self.reader.push(&text)?))
    }
}

/// What the first reading finds out: whether the archive is whole, and which numbers and pages it holds.
struct Survey {
    manifest: Manifest,
    tables: BTreeMap<String, Kept>,
    /// Numbers of the shared counters by the table that owns them.
    numbers: BTreeMap<String, Vec<i64>>,
    /// The highest number of each counter that only moves on.
    counted: BTreeMap<(String, String), i64>,
    live_pages: BTreeSet<String>,
    digest: String,
}

/// A row in the archive: its columns, and the ones that hold a JSON `null`.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    row: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    null: Vec<String>,
}

fn parsed(text: &str) -> Result<Line> {
    serde_json::from_str(text).map_err(|_| bad("The archive holds a row that cannot be read"))
}

fn text(row: &Map<String, Value>, column: &str) -> Option<String> {
    row.get(column)?.as_str().map(str::to_owned)
}

fn number(row: &Map<String, Value>, column: &str) -> Option<i64> {
    row.get(column)?.as_i64()
}

/// The numbers beside a row, by column.
fn numbered(table: &str, text: &str) -> Result<BTreeMap<String, Option<i64>>> {
    serde_json::from_str(text)
        .map_err(|_| bad(format!("The numbers of a row of {table} cannot be read")))
}

async fn survey(a: &App, m: &Move, key: &envelope::TargetKey, holder: &Holder) -> Result<Survey> {
    let mut pages = Pages::new(a, m, key);
    let mut manifest = None;
    let mut found = BTreeMap::new();
    let mut numbers: BTreeMap<String, BTreeSet<i64>> = BTreeMap::new();
    let mut counted: BTreeMap<(String, String), i64> = BTreeMap::new();
    let mut live_pages = BTreeSet::new();
    let mut table = String::new();
    while let Some(entries) = pages.next().await? {
        holder.still()?;
        for entry in entries {
            match entry {
                Entry::Manifest(said) => {
                    fits(a, m, &said).await?;
                    manifest = Some(*said);
                }
                Entry::Begins(name) => table = name,
                Entry::Row {
                    numbers: given,
                    content,
                } => {
                    let rule = known(&table)?;
                    let given = numbered(&table, &given)?;
                    for (column, family) in &rule.numbers {
                        let Some(value) = given.get(column) else {
                            return Err(bad(format!("A row of {table} has no {column}")));
                        };
                        numbers.entry(family.clone()).or_default().extend(value);
                    }
                    if let Some(column) = &rule.counted {
                        let value = number(&parsed(&content)?.row, column).unwrap_or(0);
                        let top = counted.entry((table.clone(), column.clone())).or_default();
                        *top = (*top).max(value);
                    }
                    if table == "glass_deployments" {
                        live_pages.extend(text(&parsed(&content)?.row, "active_digest"));
                    }
                }
                Entry::Ends { rows, digest } => {
                    found.insert(table.clone(), Kept { rows, digest });
                }
            }
        }
    }
    Ok(Survey {
        manifest: manifest.ok_or_else(|| bad("The archive holds no manifest"))?,
        tables: found,
        numbers: numbers
            .into_iter()
            .map(|(family, values)| (family, values.into_iter().collect()))
            .collect(),
        counted,
        live_pages,
        digest: hex(&pages.digest.finalize()),
    })
}

fn known(table: &str) -> Result<&'static Moving> {
    tables::moving(table).ok_or_else(|| bad(format!("The table {table} does not move")))
}

/// Whether this installation can take the shop at all: the same schema, the same tables, the shop the operator announced.
async fn fits(a: &App, m: &Move, said: &Manifest) -> Result<()> {
    if said.shop != m.tenant || said.id != m.id {
        return Err(bad(
            "The archive holds another shop than its first line says",
        ));
    }
    if !["active", "paused"].contains(&said.status.as_str()) {
        return Err(bad("The archive holds a shop that was not in use"));
    }
    let mut tx = a.db.begin_privileged().await?;
    let here = rows::schema(&mut tx).await?;
    let order = tables::order(&mut tx).await?;
    tx.commit().await?;
    let version = |line: &String| line.split(' ').next().unwrap_or("").to_owned();
    if let Some(line) = said.schema.iter().find(|l| !here.contains(l)) {
        return Err(bad(format!(
            "The source has the migration {} and this installation has not; bring both to the same release",
            version(line)
        )));
    }
    if let Some(line) = here.iter().find(|l| !said.schema.contains(l)) {
        return Err(bad(format!(
            "This installation has the migration {} and the source had not; bring both to the same release",
            version(line)
        )));
    }
    if said.tables != order {
        return Err(bad(
            "The archive holds its tables in another order than this installation needs",
        ));
    }
    Ok(())
}

/// Why a row could not be written, with its table and the key that is taken.
async fn refused(a: &App, table: &str, batch: &str, error: sqlx::Error) -> Error {
    let Some((code, detail)) = rows::refusal(&error) else {
        return error.into();
    };
    match code.as_str() {
        "23505" => {
            let taken = async {
                let mut tx = a.db.begin_privileged().await?;
                rows::known(&mut tx, table, batch).await
            }
            .await
            .ok()
            .flatten();
            conflict(&format!(
                "Already known here: {}",
                taken.unwrap_or_else(|| format!("{table}, {detail}"))
            ))
        }
        "23503" | "23514" | "23502" | "42501" | "22P02" | "22023" => {
            conflict(&format!("A row of {table} does not fit: {detail}"))
        }
        _ => error.into(),
    }
}

/// Rows on their way into one table.
struct Batch<'a> {
    shop: &'a str,
    table: String,
    rule: &'static Moving,
    omit: Vec<String>,
    text: String,
    rows: usize,
}

impl Batch<'_> {
    fn add(&mut self, line: &Line) -> Result<()> {
        self.text.push(if self.rows == 0 { '[' } else { ',' });
        self.text
            .push_str(&serde_json::to_string(line).map_err(|e| bad(e.to_string()))?);
        self.rows += 1;
        Ok(())
    }
    fn full(&self) -> bool {
        self.rows >= BATCH_ROWS || self.text.len() >= BATCH_TEXT
    }
    async fn write(
        &mut self,
        conn: &mut PgConnection,
    ) -> std::result::Result<(), (String, sqlx::Error)> {
        if self.rows == 0 {
            return Ok(());
        }
        self.text.push(']');
        let text = std::mem::take(&mut self.text);
        self.rows = 0;
        rows::write(
            conn,
            self.shop,
            &self.table,
            &self.rule.reach(),
            &self.omit,
            &text,
        )
        .await
        .map(|_| ())
        .map_err(|e| (text, e))
    }
}

/// The new numbers of the counters every shop shares: as many as the archive uses, in the same order.
async fn renumbered(
    conn: &mut PgConnection,
    old: &BTreeMap<String, Vec<i64>>,
) -> Result<BTreeMap<String, Vec<i64>>> {
    let mut new = BTreeMap::new();
    for (family, values) in old {
        let after = values.last().copied().unwrap_or(0);
        let mut given = Vec::with_capacity(values.len());
        for chunk in values.chunks(50_000) {
            given.extend(rows::numbers(conn, family, "id", chunk.len() as i32, after).await?);
        }
        if given.len() != values.len() || !given.windows(2).all(|w| w[0] < w[1]) {
            return Err(Error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("The counter of {family} did not give rising numbers"),
            ));
        }
        new.insert(family.clone(), given);
    }
    Ok(new)
}

/// Writes the shop from the second reading of the archive. The transaction belongs to the caller.
struct Writer<'a> {
    a: &'a App,
    m: &'a Move,
    survey: &'a Survey,
    new: BTreeMap<String, Vec<i64>>,
    /// Rows of tables that arrive with other values first, until everything else is here.
    finals: Vec<(String, Vec<Line>)>,
    pages: Brought,
    settled: bool,
}

impl Writer<'_> {
    /// Puts the numbers and the values of this installation into a row.
    fn row(&self, table: &str, rule: &Moving, numbers: &str, content: &str) -> Result<Line> {
        let mut line = parsed(content)?;
        let given = numbered(table, numbers)?;
        for (column, family) in &rule.numbers {
            let value = match given.get(column).copied().flatten() {
                None => Value::Null,
                Some(old) => {
                    let place = self.survey.numbers[family]
                        .binary_search(&old)
                        .map_err(|_| bad(format!("A number of {table} is not in the archive")))?;
                    json!(self.new[family][place])
                }
            };
            line.row.insert(column.clone(), value);
        }
        for (column, value) in &rule.here {
            if !value.is_null() {
                line.row.insert(column.clone(), value.clone());
            }
        }
        Ok(line)
    }

    async fn begin<'b>(
        &mut self,
        tx: &mut PgConnection,
        shop: &'b str,
        table: String,
    ) -> Result<Option<Batch<'b>>> {
        let rule = known(&table)?;
        if rule.rebuilt {
            return Ok(None);
        }
        self.a.db.renew_privileged(tx).await?;
        if rule.last {
            self.settle(tx).await?;
        }
        if table != "tenants" {
            // Rows that arrived earlier may have made rows here; the ones of the source stand.
            rows::clear(tx, shop, &table, &rule.reach()).await?;
        }
        Ok(Some(Batch {
            shop,
            table,
            rule,
            omit: rule.omitted(),
            text: String::new(),
            rows: 0,
        }))
    }

    /// Every table that can change another one is here: write the last word of the source and check what was allowed to wait.
    async fn settle(&mut self, tx: &mut PgConnection) -> Result<()> {
        if std::mem::replace(&mut self.settled, true) {
            return Ok(());
        }
        for (table, rows_of) in std::mem::take(&mut self.finals) {
            let rule = known(&table)?;
            rows::clear(tx, &self.m.tenant, &table, &rule.reach()).await?;
            let mut batch = Batch {
                shop: &self.m.tenant,
                table: table.clone(),
                rule,
                omit: rule.omitted(),
                text: String::new(),
                rows: 0,
            };
            for row in &rows_of {
                batch.add(row)?;
            }
            self.flush(tx, &mut batch).await?;
        }
        if let Err(e) = rows::check_references(tx).await {
            return Err(refused(self.a, "the shop", "[]", e).await);
        }
        Ok(())
    }

    async fn flush(&self, tx: &mut PgConnection, batch: &mut Batch<'_>) -> Result<()> {
        self.a.db.renew_privileged(tx).await?;
        match batch.write(tx).await {
            Ok(()) => Ok(()),
            Err((text, e)) => Err(refused(self.a, &batch.table, &text, e).await),
        }
    }

    /// Keeps the pages that were live, with their source, until the merchant has them built again.
    fn page(&mut self, table: &str, content: &str) -> Result<()> {
        let row = parsed(content)?.row;
        match table {
            "glass_deployments" => self.pages.deployments.push(row.into()),
            "glass_experience_artifacts"
                if text(&row, "digest").is_some_and(|d| self.survey.live_pages.contains(&d)) =>
            {
                self.pages.artifacts.push(row.into());
            }
            _ => {}
        }
        Ok(())
    }

    async fn write(
        &mut self,
        tx: &mut PgConnection,
        key: &envelope::TargetKey,
        holder: &Holder,
    ) -> Result<()> {
        let m = self.m;
        let mut pages = Pages::new(self.a, m, key);
        let mut table = String::new();
        let mut batch: Option<Batch<'_>> = None;
        while let Some(entries) = pages.next().await? {
            holder.still()?;
            for entry in entries {
                match entry {
                    Entry::Manifest(_) => {}
                    Entry::Begins(name) => {
                        table.clone_from(&name);
                        batch = self.begin(tx, &m.tenant, name).await?;
                    }
                    Entry::Row { numbers, content } => {
                        let Some(open) = &mut batch else {
                            self.page(&table, &content)?;
                            continue;
                        };
                        let mut line = self.row(&table, open.rule, &numbers, &content)?;
                        if !open.rule.first.is_empty() {
                            match self.finals.last_mut() {
                                Some((name, kept)) if *name == table => kept.push(line.clone()),
                                _ => self.finals.push((table.clone(), vec![line.clone()])),
                            }
                            for (column, value) in &open.rule.first {
                                line.row.insert(column.clone(), value.clone());
                            }
                        }
                        open.add(&line)?;
                        if open.full() {
                            self.flush(tx, open).await?;
                        }
                    }
                    Entry::Ends { .. } => {
                        if let Some(mut open) = batch.take() {
                            self.flush(tx, &mut open).await?;
                        }
                    }
                }
            }
        }
        self.settle(tx).await
    }
}

/// Reads the shop back and compares it with the archive: every table, everything owed, and the history of the kernel.
async fn compare(a: &App, tx: &mut PgConnection, m: &Move, survey: &Survey) -> Result<()> {
    for (
        table,
        Kept {
            rows: count,
            digest,
        },
    ) in &survey.tables
    {
        let rule = known(table)?;
        if rule.rebuilt {
            continue;
        }
        a.db.renew_privileged(tx).await?;
        let mut chain = Chain::new(table);
        {
            let mut found = std::pin::pin!(rows::read(
                tx,
                m.tenant.clone(),
                table.clone(),
                rule.reach(),
                rule.without(),
                rule.numbers.keys().cloned().collect(),
                rule.origin.clone(),
            ));
            while let Some(row) = found.try_next().await? {
                chain.add(&row.content);
            }
        }
        if chain.rows != *count {
            return Err(conflict(&format!(
                "{table} has {} rows here and {count} in the archive",
                chain.rows
            )));
        }
        if chain.digest() != *digest {
            return Err(conflict(&format!(
                "{table} does not hold here what the archive says"
            )));
        }
    }
    a.db.renew_privileged(tx).await?;
    let statement = rows::statement(tx, &m.tenant).await?;
    if let Some(difference) = archive::difference(&survey.manifest.statement, &statement) {
        return Err(conflict(&format!(
            "The shop does not owe here what it owed at the source: {difference}"
        )));
    }
    a.db.renew_privileged(tx).await?;
    let report = PgKernelStore::replay_in_conn(tx, &m.tenant, None)
        .await
        .map_err(|e| Error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if let Some(reason) = unexplained(&report) {
        return Err(conflict(&format!("The shop cannot open: {reason}")));
    }
    if replayed(&report) != survey.manifest.replay {
        return Err(conflict(
            "The history of the kernel does not rebuild here what it rebuilt at the source",
        ));
    }
    Ok(())
}

/// Checks and writes the shop. Everything happens in one transaction, so a refusal leaves nothing behind.
pub(super) async fn arrive(a: &App, m: &Move, holder: &Holder) -> Result<()> {
    let key = target_key()?;
    let survey = survey(a, m, &key, holder).await?;
    let mut tx = a.db.begin_privileged().await?;
    crate::store::kernel_events::announce(&mut tx, false).await?;
    rows::defer_references(&mut tx).await?;
    for locale in &survey.manifest.languages {
        veyndo_shop::store::settings::register_language(&mut tx, locale).await?;
    }
    let mut writer = Writer {
        a,
        m,
        new: renumbered(&mut tx, &survey.numbers).await?,
        survey: &survey,
        finals: Vec::new(),
        pages: Brought::default(),
        settled: false,
    };
    writer.write(&mut tx, &key, holder).await?;
    for ((table, column), top) in &survey.counted {
        rows::numbers(&mut tx, table, column, 0, *top).await?;
    }
    compare(a, &mut tx, m, &survey).await?;
    if m.digest.as_deref() != Some(survey.digest.as_str()) {
        return Err(conflict(&format!(
            "The archive has the fingerprint {}, which is not the one the owner read at the source",
            survey.digest
        )));
    }
    a.db.renew_privileged(&mut tx).await?;
    if crate::project::process_includes("payments") {
        veyndo_payments::store::provider_accounts::await_reconnection(&mut tx, &m.tenant).await?;
    }
    if let Some(owner) = &m.owner_account {
        veyndo_identity::store::provisioning::add_owner(&mut tx, owner, &m.tenant).await?;
    }
    if !writer.pages.deployments.is_empty() {
        moves::keep_pages(&mut tx, m, &json!(writer.pages)).await?;
    }
    let said = &survey.manifest;
    let report = Report {
        name: Some(said.name.clone()),
        access: Some(said.access.clone()),
        owed: Some(counted(&said.statement)),
        replay: Some(said.replay.clone()),
        tables: Some(survey.tables.clone()),
        arrival_code: Some(said.arrival_code.clone()),
        opening_digest: Some(said.opening_digest.clone()),
        deletion: None,
    };
    moves::arrived(&mut tx, m, &said.status, &report.value()?).await?;
    moves::drop_parts(&mut tx, m).await?;
    if !moves::advance(&mut tx, m, "arrived", None).await? {
        return Err(conflict("The arrival was stopped"));
    }
    audit(
        &mut tx,
        &m.created_by,
        "shop.move_arrived",
        &m.tenant,
        &json!({"move": m.id, "archive": m.digest}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
