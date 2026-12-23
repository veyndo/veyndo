//! Stock as capacity: every product an order took has a pool, and every order holds an allocation in it per product.
//!
//! The product row stays the projection buyers and merchants read and is written first. A pool keeps how much is available
//! as of its last movement, so a count the merchant made in between becomes part of its capacity. At any time capacity
//! minus what orders hold equals the stock of the product; [`PgKernelStore::stock_pools_in_conn`] recounts it.
use super::{Kind, PgKernelStore, record};
use crate::references::reference;
use crate::traits::{KernelError, canonical_sha256};
use sqlx::PgConnection;

/// How much of a product moved, and what its row shows afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockLine {
    pub product: String,
    pub quantity: i64,
    pub left: i64,
}

/// A pool as its allocations recount it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockPool {
    pub pool: String,
    pub product: String,
    /// Capacity minus what orders hold.
    pub available: i64,
}

/// The owner and kind of the pools of products.
pub(super) const OWNER: &str = "catalog";
pub(super) const KIND: &str = "product";
/// What the names of their pools and allocations start with.
const PREFIX: &str = "stock:";

/// What anybody else learns who reserves or frees goods as if they were a time or a place.
const ORDERS_ONLY: &str =
    "Goods are taken and given back by orders only; place or cancel an order instead";

const HELD_DIFFERENTLY: &str = "This order holds these goods in another quantity already";

pub(super) fn orders_only() -> KernelError {
    KernelError::conflict(ORDERS_ONLY)
}

/// Refuses a pool whose capacity follows the stock of a product to everybody but orders and counts.
pub(super) fn not_stock(owner: &str, kind: &str) -> Result<(), KernelError> {
    if (owner, kind) == (OWNER, KIND) {
        return Err(orders_only());
    }
    Ok(())
}

/// Whether a pool somebody sets up would take the name of the pool of a product.
pub(super) fn is_named_like_stock(pool: &str) -> bool {
    pool.starts_with(PREFIX)
}

/// A name the kernel accepts. IDs from a merchant's own system can hold spaces or an address; those are named by digest.
fn named(name: String) -> Result<String, KernelError> {
    if reference("stock", &name).is_ok() {
        return Ok(name);
    }
    let digest = canonical_sha256(&name).map_err(KernelError::internal)?;
    Ok(format!("{PREFIX}{digest}"))
}

fn pool_of(product: &str) -> Result<String, KernelError> {
    named(format!("{PREFIX}{product}"))
}

/// The allocation an order holds for a product.
pub fn stock_allocation(order: &str, product: &str) -> Result<String, KernelError> {
    named(format!("{PREFIX}{order}:{product}"))
}

fn failed(what: &str, error: sqlx::Error) -> KernelError {
    KernelError::internal(format!("{what} failed: {error}"))
}

/// The columns of a batch of lines, in the order of their pools, so that two orders lock the same pools the same way.
#[derive(Default)]
struct Batch {
    pools: Vec<String>,
    products: Vec<String>,
    quantities: Vec<i64>,
    left: Vec<i64>,
}

fn batch(lines: &[StockLine]) -> Result<Batch, KernelError> {
    let mut rows = lines
        .iter()
        .map(|line| Ok((pool_of(&line.product)?, line)))
        .collect::<Result<Vec<_>, KernelError>>()?;
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut batch = Batch::default();
    for (pool, line) in rows {
        batch.pools.push(pool);
        batch.products.push(line.product.clone());
        batch.quantities.push(line.quantity);
        batch.left.push(line.left);
    }
    Ok(batch)
}

impl PgKernelStore {
    /// An order took stock: its pools exist from here on and hold one allocation of the order each, committed to its
    /// agreement. `holder` is the principal the goods are kept for. An allocation that was released although the order still
    /// has its goods is taken again; whoever does that recounts the pool afterwards.
    pub async fn take_stock_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        (order, agreement, holder): (&str, Option<&str>, &str),
        lines: &[StockLine],
    ) -> Result<(), KernelError> {
        if lines.is_empty() {
            return Ok(());
        }
        let batch = batch(lines)?;
        let pools = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_resource_pools AS pool (tenant, id, owner, kind, resource_id, capacity, unit, metadata)
            SELECT $1, line.pool, $6, $7, line.product, line.available + line.quantity, 'unit',
                   jsonb_build_object('available', line.available)
            FROM unnest($2::text[], $3::text[], $4::bigint[], $5::bigint[]) AS line(pool, product, quantity, available)
            ON CONFLICT (tenant, id) DO UPDATE SET
                capacity = pool.capacity + EXCLUDED.capacity
                           - COALESCE((pool.metadata->>'available')::bigint, EXCLUDED.capacity),
                metadata = pool.metadata || EXCLUDED.metadata,
                revision = pool.revision + 1
            RETURNING id AS "id!"
            "#,
            tenant,
            &batch.pools,
            &batch.products,
            &batch.quantities,
            &batch.left,
            OWNER,
            KIND
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| failed("take stock", e))?;
        record(
            &mut *conn,
            tenant,
            Kind::ResourcePool,
            &pools,
            "stock.taken",
        )
        .await?;
        let ids = batch
            .products
            .iter()
            .map(|product| stock_allocation(order, product))
            .collect::<Result<Vec<_>, KernelError>>()?;
        let (state, event) = match agreement {
            Some(_) => ("committed", "allocation.committed"),
            None => ("held", "allocation.held"),
        };
        let taken = sqlx::query_scalar!(
            r#"
            INSERT INTO public.kernel_allocations (
                tenant, id, pool_id, holder_principal_id, agreement_id, state, quantity, idempotency_key
            )
            SELECT $1, line.id, line.pool, $5, $6, $7, line.quantity, line.id
            FROM unnest($2::text[], $3::text[], $4::bigint[]) AS line(id, pool, quantity)
            ON CONFLICT (tenant, id) DO UPDATE SET
                agreement_id = EXCLUDED.agreement_id,
                state = EXCLUDED.state,
                expires_at = NULL,
                revision = public.kernel_allocations.revision + 1
            WHERE public.kernel_allocations.state = 'released' AND public.kernel_allocations.quantity = EXCLUDED.quantity
            RETURNING id AS "id!"
            "#,
            tenant,
            &ids,
            &batch.pools,
            &batch.quantities,
            holder,
            agreement,
            state
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| failed("allocate stock", e))?;
        if taken.len() != ids.len() {
            return Err(KernelError::conflict(HELD_DIFFERENTLY));
        }
        record(conn, tenant, Kind::Allocation, &taken, event).await
    }

    /// An order gave stock back: an allocation it needs no more is released, and one it gave a part of keeps the rest. What
    /// it took before the kernel kept stock has no allocation and counts as newly found.
    pub async fn return_stock_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        order: &str,
        lines: &[StockLine],
    ) -> Result<(), KernelError> {
        let ids = lines
            .iter()
            .map(|line| stock_allocation(order, &line.product))
            .collect::<Result<Vec<_>, KernelError>>()?;
        let quantities: Vec<i64> = lines.iter().map(|line| line.quantity).collect();
        let returned = sqlx::query!(
            r#"
            WITH line AS (
                SELECT * FROM unnest($2::text[], $3::bigint[]) AS line(id, quantity) WHERE quantity > 0
            ), held AS MATERIALIZED (
                SELECT a.id, a.quantity, LEAST(a.quantity, line.quantity) AS part
                FROM public.kernel_allocations a JOIN line ON line.id = a.id
                WHERE a.tenant = $1 AND a.state <> 'released' ORDER BY a.id FOR UPDATE OF a
            )
            UPDATE public.kernel_allocations a
            SET quantity = CASE WHEN held.part < held.quantity THEN held.quantity - held.part ELSE a.quantity END,
                state = CASE WHEN held.part < held.quantity THEN a.state ELSE 'released' END,
                revision = a.revision + 1
            FROM held
            WHERE a.tenant = $1 AND a.id = held.id
            RETURNING a.id AS "id!", a.pool_id AS "pool!", held.part AS "quantity!", a.state = 'released' AS "whole!"
            "#,
            tenant,
            &ids,
            &quantities
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| failed("release stock", e))?;
        for (whole, event) in [(true, "allocation.released"), (false, "allocation.reduced")] {
            let changed: Vec<String> = returned
                .iter()
                .filter(|row| row.whole == whole)
                .map(|row| row.id.clone())
                .collect();
            record(&mut *conn, tenant, Kind::Allocation, &changed, event).await?;
        }
        let mut moved = lines.to_vec();
        for line in &mut moved {
            let pool = pool_of(&line.product)?;
            line.quantity = returned
                .iter()
                .find(|row| row.pool == pool)
                .map_or(0, |row| row.quantity);
        }
        Self::settle_pools(conn, tenant, &moved, "stock.returned").await
    }

    /// Somebody counted: the stock of these products is `left`, whatever it was before.
    pub async fn count_stock_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        lines: &[StockLine],
    ) -> Result<(), KernelError> {
        let counted: Vec<StockLine> = lines
            .iter()
            .map(|line| StockLine {
                quantity: 0,
                ..line.clone()
            })
            .collect();
        Self::settle_pools(conn, tenant, &counted, "stock.counted").await
    }

    /// The books were found to differ: bring the pools of these products in line with `left` and with what their allocations
    /// hold, whatever they counted before.
    pub async fn recount_stock_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        lines: &[StockLine],
    ) -> Result<(), KernelError> {
        let batch = batch(lines)?;
        let settled = sqlx::query_scalar!(
            r#"
            WITH known AS MATERIALIZED (
                SELECT p.id, line.available
                FROM public.kernel_resource_pools p
                JOIN unnest($2::text[], $3::bigint[]) AS line(pool, available) ON line.pool = p.id
                WHERE p.tenant = $1 ORDER BY p.id FOR UPDATE OF p
            ), counted AS (
                SELECT known.id, known.available, known.available + COALESCE(SUM(a.quantity), 0)::bigint AS capacity
                FROM known LEFT JOIN public.kernel_allocations a
                  ON a.tenant = $1 AND a.pool_id = known.id AND a.state <> 'released'
                GROUP BY known.id, known.available
            )
            UPDATE public.kernel_resource_pools p
            SET capacity = counted.capacity,
                metadata = p.metadata || jsonb_build_object('available', counted.available),
                revision = p.revision + 1
            FROM counted
            WHERE p.tenant = $1 AND p.id = counted.id
              AND (p.capacity, (p.metadata->>'available')::bigint) IS DISTINCT FROM (counted.capacity, counted.available)
            RETURNING p.id AS "id!"
            "#,
            tenant,
            &batch.pools,
            &batch.left
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| failed("recount stock pools", e))?;
        record(
            conn,
            tenant,
            Kind::ResourcePool,
            &settled,
            "stock.recounted",
        )
        .await
    }

    /// Bring existing pools in line with their products. `quantity` came back from an order; any other difference to the
    /// last movement was counted and changes the capacity.
    async fn settle_pools(
        conn: &mut PgConnection,
        tenant: &str,
        lines: &[StockLine],
        event: &str,
    ) -> Result<(), KernelError> {
        let batch = batch(lines)?;
        let settled = sqlx::query_scalar!(
            r#"
            WITH line AS (
                SELECT * FROM unnest($2::text[], $3::bigint[], $4::bigint[]) AS line(pool, quantity, available)
            ), known AS MATERIALIZED (
                SELECT p.id, p.capacity, COALESCE((p.metadata->>'available')::bigint, line.available - line.quantity) AS before,
                       line.quantity, line.available
                FROM public.kernel_resource_pools p JOIN line ON line.pool = p.id
                WHERE p.tenant = $1 ORDER BY p.id FOR UPDATE OF p
            )
            UPDATE public.kernel_resource_pools p
            SET capacity = known.capacity + known.available - known.quantity - known.before,
                metadata = p.metadata || jsonb_build_object('available', known.available),
                revision = p.revision + 1
            FROM known
            WHERE p.tenant = $1 AND p.id = known.id AND (known.before, known.quantity) <> (known.available, 0)
            RETURNING p.id AS "id!"
            "#,
            tenant,
            &batch.pools,
            &batch.quantities,
            &batch.left
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| failed("settle stock pools", e))?;
        record(conn, tenant, Kind::ResourcePool, &settled, event).await
    }

    /// A page of product pools after `after`, each recounted from its allocations.
    pub async fn stock_pools_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        after: &str,
        limit: i64,
    ) -> Result<Vec<StockPool>, KernelError> {
        Ok(sqlx::query!(
            r#"
            SELECT p.id AS "pool!", p.resource_id AS "product!",
                   p.capacity - COALESCE((
                       SELECT SUM(a.quantity) FROM public.kernel_allocations a
                       WHERE a.tenant = p.tenant AND a.pool_id = p.id AND a.state <> 'released'
                   ), 0)::bigint AS "available!"
            FROM public.kernel_resource_pools p
            WHERE p.tenant = $1 AND p.owner = $2 AND p.kind = $3 AND p.id > $4
            ORDER BY p.id LIMIT $5
            "#,
            tenant,
            OWNER,
            KIND,
            after,
            limit
        )
        .fetch_all(conn)
        .await
        .map_err(|e| failed("recount stock pools", e))?
        .into_iter()
        .map(|row| StockPool {
            pool: row.pool,
            product: row.product,
            available: row.available,
        })
        .collect())
    }

    /// How much of each of these allocations is still held, by allocation. One that does not exist or was released is left
    /// out.
    pub async fn held_quantities_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        ids: &[String],
    ) -> Result<std::collections::BTreeMap<String, i64>, KernelError> {
        Ok(sqlx::query!(
            r#"
            SELECT id AS "id!", quantity AS "quantity!" FROM public.kernel_allocations
            WHERE tenant = $1 AND id = ANY($2) AND state <> 'released'
            "#,
            tenant,
            ids
        )
        .fetch_all(conn)
        .await
        .map_err(|e| failed("read held stock", e))?
        .into_iter()
        .map(|row| (row.id, row.quantity))
        .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_product_and_order_has_a_name_the_kernel_accepts() {
        assert_eq!(pool_of("hoodie-l").unwrap(), "stock:hoodie-l");
        assert_eq!(
            stock_allocation("o-1", "hoodie-l").unwrap(),
            "stock:o-1:hoodie-l"
        );
        for odd in ["Blue Mug 2", "sales@example.com", &"x".repeat(400)] {
            let pool = pool_of(odd).unwrap();
            assert!(reference("pool", &pool).is_ok(), "{pool}");
            assert_eq!(pool, pool_of(odd).unwrap());
        }
        assert_ne!(pool_of("a b").unwrap(), pool_of("a  b").unwrap());
    }

    #[test]
    fn the_pool_of_a_product_is_told_from_any_other() {
        assert_eq!(not_stock(OWNER, KIND).unwrap_err().code, "conflict");
        for (owner, kind) in [("merchant", "capacity"), (OWNER, "room"), ("app", KIND)] {
            assert!(not_stock(owner, kind).is_ok(), "{owner} {kind}");
        }
        assert!(is_named_like_stock(&pool_of("hoodie-l").unwrap()));
        assert!(!is_named_like_stock("pool:stock-room"));
    }

    #[test]
    fn lines_follow_the_order_of_their_pools() {
        let line = |product: &str| StockLine {
            product: product.into(),
            quantity: 1,
            left: 3,
        };
        let batch = batch(&[line("c"), line("a"), line("b")]).unwrap();
        assert_eq!(batch.pools, ["stock:a", "stock:b", "stock:c"]);
        assert_eq!(batch.products, ["a", "b", "c"]);
    }
}
