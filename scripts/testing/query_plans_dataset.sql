-- Synthetic dataset M for the query plan guard (scripts/query_plans.py), one shop :t.
-- 20,000 root products + 5,000 variants, a German translation per root product, 5,110
-- categories four levels deep below catalog-root, two category assignments per root product,
-- 5,000 customers and 20,000 orders cloned from the one order the guard placed through the API,
-- and 50,000 records of each kind a business model leads: rentals, reservations, access rights,
-- shares of partners and metered periods, with 100,000 agreements of four models behind them.
-- Only for the guard's own disposable database; never loaded into a shared or production database.
\set ON_ERROR_STOP 1
SELECT set_config('rac.system','on',false);
-- Triggers (history, knowledge intake) are skipped for the bulk rows; the category projection is
-- filled by its own placement function afterwards, as the migration backfill does.
SET session_replication_role = replica;

INSERT INTO products(tenant,id,name,category,description,price,tax_rate,stock,price_decimal,tax_rate_decimal,product_number,created_at,active)
SELECT :'t','p'||lpad(i::text,6,'0'),
  (ARRAY['Oak','Linen','Steel','Wool','Glass','Clay','Walnut','Cotton'])[1+i%8]||' '||(ARRAY['Chair','Lamp','Table','Vase','Throw','Shelf','Mug','Rug','Bench','Mirror'])[1+(i/8)%10]||' '||i,
  (ARRAY['furniture','lighting','objects','textiles'])[1+i%4],
  'Synthetic product '||i||' made from '||(ARRAY['oak','linen','steel','wool'])[1+i%4]||' for everyday living.',
  (10+(i%500))::float8,19,(i*7)%120,(10+(i%500))::numeric,19,'SKU-'||lpad(i::text,6,'0'),
  now()-make_interval(secs=>i), i%50<>0
FROM generate_series(1,20000) i;

INSERT INTO products(tenant,id,name,category,description,price,tax_rate,stock,price_decimal,tax_rate_decimal,product_number,parent_id,options)
SELECT :'t','p'||lpad(f::text,6,'0')||'-'||v,'Variant '||v||' of '||f,'furniture','Variant',20,19,5,20,19,'SKU-'||lpad(f::text,6,'0')||'-'||v,
  'p'||lpad(f::text,6,'0'),jsonb_build_object('size',v::text)
FROM generate_series(1,2500) f, generate_series(1,2) v;

INSERT INTO product_translations(tenant,product_id,language_id,name,description)
SELECT :'t','p'||lpad(i::text,6,'0'),'de',
  (ARRAY['Eiche','Leinen','Stahl','Wolle','Glas','Ton','Nussbaum','Baumwolle'])[1+i%8]||' '||(ARRAY['Stuhl','Leuchte','Tisch','Vase','Decke','Regal','Becher','Teppich','Bank','Spiegel'])[1+(i/8)%10]||' '||i,
  'Synthetisches Produkt '||i||' für den Alltag.'
FROM generate_series(1,20000) i;

INSERT INTO categories(tenant,id,parent_id,position,data)
SELECT :'t','c1-'||a,'catalog-root',a,jsonb_build_object('active',true,'visible',true,'type','page','translations',jsonb_build_object('en',jsonb_build_object('name','Department '||a),'de',jsonb_build_object('name','Abteilung '||a)))
FROM generate_series(1,10) a;
INSERT INTO categories(tenant,id,parent_id,position,data)
SELECT :'t','c2-'||a||'-'||b,'c1-'||a,b,jsonb_build_object('active',true,'visible',true,'type','page','translations',jsonb_build_object('en',jsonb_build_object('name','Range '||a||'.'||b),'de',jsonb_build_object('name','Sortiment '||a||'.'||b)))
FROM generate_series(1,10) a, generate_series(1,10) b;
INSERT INTO categories(tenant,id,parent_id,position,data)
SELECT :'t','c3-'||a||'-'||b||'-'||c,'c2-'||a||'-'||b,c,jsonb_build_object('active',c%7<>0,'visible',true,'type','page','translations',jsonb_build_object('en',jsonb_build_object('name','Group '||a||'.'||b||'.'||c),'de',jsonb_build_object('name','Gruppe '||a||'.'||b||'.'||c)))
FROM generate_series(1,10) a, generate_series(1,10) b, generate_series(1,10) c;
INSERT INTO categories(tenant,id,parent_id,position,data)
SELECT :'t','c4-'||a||'-'||b||'-'||c||'-'||d,'c3-'||a||'-'||b||'-'||c,d,jsonb_build_object('active',true,'visible',true,'type','page','translations',jsonb_build_object('en',jsonb_build_object('name','Leaf '||a||'.'||b||'.'||c||'.'||d),'de',jsonb_build_object('name','Blatt '||a||'.'||b||'.'||c||'.'||d)))
FROM generate_series(1,10) a, generate_series(1,10) b, generate_series(1,10) c, generate_series(1,4) d;

INSERT INTO product_categories(tenant,product_id,category_id)
SELECT :'t','p'||lpad(i::text,6,'0'),'c4-'||(1+i%10)||'-'||(1+(i/10)%10)||'-'||(1+(i/100)%10)||'-'||(1+(i/1000)%4)
FROM generate_series(1,20000) i ON CONFLICT DO NOTHING;
INSERT INTO product_categories(tenant,product_id,category_id)
SELECT :'t','p'||lpad(i::text,6,'0'),'c3-'||(1+(i*7)%10)||'-'||(1+(i*3/10)%10)||'-'||(1+(i/13)%10)
FROM generate_series(1,20000) i ON CONFLICT DO NOTHING;

INSERT INTO customers(tenant,email,password_hash,profile,created_at,id,customer_number)
SELECT :'t','buyer'||i||'@example.test','x',jsonb_build_object('firstName','First'||i,'lastName','Last'||(i%977),'name','First'||i||' Last'||(i%977)),
  now()-make_interval(mins=>i*7),'cust'||i,'C-M'||lpad(i::text,7,'0')
FROM generate_series(1,5000) i;

CREATE TEMP TABLE seed AS SELECT o.data od, c.data cd FROM orders o JOIN carts c ON c.tenant=o.tenant AND c.id=o.cart_id WHERE o.tenant=:'t' LIMIT 1;
INSERT INTO carts(id,tenant,token,data,status,created_at)
SELECT 'm-cart-'||i,:'t','m-token-'||i,(SELECT cd FROM seed),'ordered',now()-make_interval(mins=>i*30)
FROM generate_series(1,20000) i;
INSERT INTO orders(id,tenant,cart_id,idempotency_key,fingerprint,data,created_at)
SELECT 'm-order-'||i,:'t','m-cart-'||i,'m-key-'||i,'fp'||i,
  jsonb_set(jsonb_set(jsonb_set(jsonb_set(jsonb_set((SELECT od FROM seed),'{id}',to_jsonb('m-order-'||i)),
   '{orderNumber}',to_jsonb('M-'||lpad(i::text,7,'0'))),
   '{orderCustomer}',CASE WHEN i%20=0 THEN jsonb_build_object('guest',true,'email','guest'||i||'@example.test','name','Guest '||i,'customerId',null)
     ELSE jsonb_build_object('guest',false,'email','buyer'||(1+i%5000)||'@example.test','firstName','First'||(1+i%5000),'lastName','Last'||((1+i%5000)%977),'customerId','cust'||(1+i%5000)) END),
   '{state}',to_jsonb((ARRAY['placed','completed','completed','completed','cancelled','in_progress'])[1+i%6])),
   '{payment,state}',to_jsonb((ARRAY['authorized','paid','paid','paid','refunded','open'])[1+i%6])),
  now()-make_interval(mins=>i*30)
FROM generate_series(1,20000) i;

-- Records of the business models. Rental, reservation and share i belong to agreement i, access right and metered
-- period i to agreement 50,000+i, and one name in fifty is that of a bound agreement instead of an order's.
INSERT INTO kernel_model_locks(tenant,id,model_id,version,digest,project_lock_digest,canonical_json)
SELECT :'t',m||'@1.0.0',m,'1.0.0','d','p','{}' FROM unnest(ARRAY['tool-rental','bikes','offer-lines','music']) m;
INSERT INTO kernel_quotes(tenant,id,offer_id,offer_version,principal_id,digest,valuation_output,currency,total_minor,expires_at)
SELECT :'t','m-q'||i,'o',1,'p','d','{}','EUR',100,now() FROM generate_series(1,100000) i;
INSERT INTO kernel_agreements(tenant,id,quote_id,offer_id,offer_version,offer_digest,model_lock_id,model_lock_digest,quote_digest,agreement_digest,terms,idempotency_key)
SELECT :'t','m-a'||i,'m-q'||i,'o',1,'d',
  CASE WHEN i>50000 THEN 'music@1.0.0' WHEN i%100=0 THEN 'bikes@1.0.0' WHEN i%166=1 THEN 'offer-lines@1.0.0' ELSE 'tool-rental@1.0.0' END,'d','d','d',
  jsonb_build_object('positions',jsonb_build_array(jsonb_build_object('resource','drill','text',repeat('x',300)))),
  CASE WHEN i%50=3 THEN '' ELSE 'checkout:order:' END||'m-rec-'||i
FROM generate_series(1,100000) i;
INSERT INTO kernel_agreement_names(tenant,name,agreement_id,model_id,rank)
SELECT DISTINCT ON (n.name) a.tenant,n.name,a.id,split_part(a.model_lock_id,'@',1),n.rank
FROM kernel_agreements a CROSS JOIN LATERAL public.kernel_names_of_agreement(a.id,a.idempotency_key) n
WHERE a.tenant=:'t' ORDER BY n.name,n.rank,a.id ON CONFLICT DO NOTHING;
INSERT INTO capacity_pools(tenant,resource_key,total_capacity,unit) SELECT :'t','m-drill-'||i,50,'piece' FROM generate_series(0,39) i;
INSERT INTO capacity_allocations(tenant,id,resource_key,order_id,starts_at,ends_at,quantity,state,created_at)
SELECT :'t','m-w'||i,'m-drill-'||(i%40),'m-rec-'||i,1700000000+i*600,1700000000+i*600+86400,1,'committed',now()-make_interval(mins=>i)
FROM generate_series(1,50000) i;
INSERT INTO order_rentals(tenant,id,order_id,resource_key,allocation_id,state,created_at,starts_at,ends_at)
SELECT :'t','m-r'||i,'m-rec-'||i,'m-drill-'||(i%40),'m-w'||i,(ARRAY['reserved','handed_over','returned','closed'])[1+i%4],
  now()-make_interval(mins=>i),1700000000+i*600,1700000000+i*600+86400
FROM generate_series(1,50000) i;
INSERT INTO order_settlement_splits(tenant,order_id,currency,currency_scale,gross_minor,shares,released_parties,refunded_minor,revision,created_at)
SELECT :'t','m-rec-'||i,'EUR',2,1000,'[{"partyId":"a","role":"seller","obligationId":"a","shareMinor":700},{"partyId":"b","role":"platform","obligationId":"b","shareMinor":300}]','[]',0,1,now()-make_interval(mins=>i) FROM generate_series(1,50000) i;
INSERT INTO order_entitlements(tenant,id,order_id,subject_id,holder_id,state,created_at)
SELECT :'t','m-e'||i,'m-rec-'||(50000+i),'song','h'||i,'active',now()-make_interval(mins=>i) FROM generate_series(1,50000) i;
INSERT INTO usage_measurements(tenant,subscription_id,external_event_id,source,meter_unit,quantity,period_key)
SELECT :'t','m-rec-'||(50000+s),p||'-1','app','calls',5,to_char(date '2025-01-01'+make_interval(months=>p),'YYYY-MM')
FROM generate_series(1,2500) s, generate_series(1,20) p;
INSERT INTO usage_periods(tenant,period_key,subscription_id,rated)
SELECT tenant,period_key,subscription_id,false FROM usage_measurements WHERE tenant=:'t';

SET session_replication_role = origin;
SELECT public.category_tree_place(:'t','catalog-root');
-- A statistics target of 1000 samples 300,000 rows: every table of M is read completely, so the
-- statistics are the same on every run. VACUUM also sets the visibility map and flushes the GIN
-- pending lists, which autovacuum would otherwise do at a random moment and so change plan costs.
SET default_statistics_target = 1000;
VACUUM (ANALYZE);
