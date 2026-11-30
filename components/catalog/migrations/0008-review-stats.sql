-- Product review aggregates per product family (expand, R2 read-side scaling).
--
-- * `product_review_stats` holds the count and rating sum of the approved reviews of one family
--   (a root product and its variants), so product detail reads one row instead of aggregating
--   every review of the shop.
-- * A row trigger on `product_reviews` applies each insert, delete, approval change or rating
--   change to the family row in the writer's transaction; reviews are rare, so the per-family row
--   lock is cheap. A trigger on `products` recomputes both families when a product changes parent.
-- * `product_review_stats_rebuild(tenant, after, limit)` recomputes one shop in bounded keyset
--   batches of families: it locks the family rows first, then aggregates in a later statement, so
--   a concurrent review write is counted exactly once.
-- * The backfill runs in this migration's transaction under the trigger's lock on the table.
-- * Contract: none needed; the projection stays.
CREATE TABLE public.product_review_stats (
    tenant text NOT NULL,
    family_id text NOT NULL,
    reviews bigint DEFAULT 0 NOT NULL,
    rating_sum bigint DEFAULT 0 NOT NULL,
    CONSTRAINT product_review_stats_pkey PRIMARY KEY (tenant, family_id)
);

ALTER TABLE ONLY public.product_review_stats FORCE ROW LEVEL SECURITY;
ALTER TABLE public.product_review_stats ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.product_review_stats AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.product_review_stats USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- The family of a product: its parent, or itself when it is a root (or unknown).
CREATE FUNCTION public.product_review_family(p_tenant text, p_product text) RETURNS text
    LANGUAGE sql STABLE
    AS $$ SELECT coalesce((SELECT p.parent_id FROM public.products p WHERE p.tenant = p_tenant AND p.id = p_product), p_product) $$;

-- Recomputes the given families of one shop from their approved reviews; rows are locked first.
CREATE FUNCTION public.product_review_stats_recount(p_tenant text, p_families text[]) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
 INSERT INTO public.product_review_stats(tenant, family_id) SELECT p_tenant, f FROM unnest(p_families) f
 ON CONFLICT DO NOTHING;
 PERFORM 1 FROM public.product_review_stats WHERE tenant = p_tenant AND family_id = ANY(p_families)
 ORDER BY family_id FOR UPDATE;
 -- A new statement: its snapshot includes every review committed before the locks were granted.
 UPDATE public.product_review_stats s SET reviews = coalesce(c.reviews, 0), rating_sum = coalesce(c.rating_sum, 0)
 FROM unnest(p_families) f LEFT JOIN LATERAL (
  SELECT count(*) AS reviews, sum(r.rating) AS rating_sum FROM public.product_reviews r
  WHERE r.tenant = p_tenant AND r.approved AND r.product_id = ANY(ARRAY(
   SELECT p.id FROM public.products p WHERE p.tenant = p_tenant AND (p.id = f OR p.parent_id = f)
   UNION SELECT f))
 ) c ON true
 WHERE s.tenant = p_tenant AND s.family_id = f;
END $$;

CREATE FUNCTION public.product_review_stats_capture() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP = 'UPDATE' AND NEW.tenant = OLD.tenant AND NEW.product_id = OLD.product_id
    AND NEW.approved = OLD.approved AND NEW.rating = OLD.rating THEN
  RETURN NULL;
 END IF;
 IF TG_OP IN ('UPDATE', 'DELETE') AND OLD.approved THEN
  INSERT INTO public.product_review_stats AS s(tenant, family_id, reviews, rating_sum)
  VALUES (OLD.tenant, public.product_review_family(OLD.tenant, OLD.product_id), -1, -OLD.rating)
  ON CONFLICT (tenant, family_id) DO UPDATE SET reviews = s.reviews - 1, rating_sum = s.rating_sum - OLD.rating;
 END IF;
 IF TG_OP IN ('UPDATE', 'INSERT') AND NEW.approved THEN
  INSERT INTO public.product_review_stats AS s(tenant, family_id, reviews, rating_sum)
  VALUES (NEW.tenant, public.product_review_family(NEW.tenant, NEW.product_id), 1, NEW.rating)
  ON CONFLICT (tenant, family_id) DO UPDATE SET reviews = s.reviews + 1, rating_sum = s.rating_sum + NEW.rating;
 END IF;
 RETURN NULL;
END $$;

CREATE TRIGGER product_review_stats_capture AFTER INSERT OR DELETE OR UPDATE ON public.product_reviews FOR EACH ROW EXECUTE FUNCTION public.product_review_stats_capture();

CREATE FUNCTION public.product_review_stats_regroup() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF EXISTS (SELECT 1 FROM public.product_reviews r WHERE r.tenant = NEW.tenant AND r.product_id = NEW.id) THEN
  PERFORM public.product_review_stats_recount(NEW.tenant,
   ARRAY(SELECT DISTINCT f FROM unnest(ARRAY[coalesce(OLD.parent_id, OLD.id), coalesce(NEW.parent_id, NEW.id)]) f));
 END IF;
 RETURN NULL;
END $$;

CREATE TRIGGER product_review_stats_regroup AFTER UPDATE OF parent_id ON public.products FOR EACH ROW
 WHEN (OLD.parent_id IS DISTINCT FROM NEW.parent_id) EXECUTE FUNCTION public.product_review_stats_regroup();

-- One bounded rebuild batch: the next `p_limit` root products after `p_after`; returns the last
-- family id, or NULL when the shop is complete.
CREATE FUNCTION public.product_review_stats_rebuild(p_tenant text, p_after text, p_limit integer) RETURNS text
    LANGUAGE plpgsql
    AS $$
DECLARE families text[];
BEGIN
 families := ARRAY(SELECT p.id FROM public.products p WHERE p.tenant = p_tenant AND p.parent_id IS NULL
  AND p.id > coalesce(p_after, '') ORDER BY p.id LIMIT p_limit);
 IF cardinality(families) = 0 THEN RETURN NULL; END IF;
 PERFORM public.product_review_stats_recount(p_tenant, families);
 RETURN CASE WHEN cardinality(families) < p_limit THEN NULL ELSE families[cardinality(families)] END;
END $$;

-- Backfill: every family with approved reviews (under the trigger's lock on product_reviews).
INSERT INTO public.product_review_stats(tenant, family_id, reviews, rating_sum)
SELECT r.tenant, coalesce(p.parent_id, r.product_id), count(*), sum(r.rating)
FROM public.product_reviews r LEFT JOIN public.products p ON p.tenant = r.tenant AND p.id = r.product_id
WHERE r.approved GROUP BY 1, 2;
