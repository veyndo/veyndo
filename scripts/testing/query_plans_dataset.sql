-- Synthetic dataset M for the query plan guard (scripts/query_plans.py), one shop :t.
-- 20,000 root products + 5,000 variants, a German translation per root product, 5,110
-- categories four levels deep below catalog-root, two category assignments per root product,
-- 5,000 customers and 20,000 orders cloned from the one order the guard placed through the API.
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

SET session_replication_role = origin;
SELECT public.category_tree_place(:'t','catalog-root');
-- A statistics target of 1000 samples 300,000 rows: every table of M is read completely, so the
-- statistics are the same on every run. VACUUM also sets the visibility map and flushes the GIN
-- pending lists, which autovacuum would otherwise do at a random moment and so change plan costs.
SET default_statistics_target = 1000;
VACUUM (ANALYZE);
