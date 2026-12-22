-- One tenant-scoped CRM entry per email, including historical guest checkouts.
WITH contacts AS (
  (SELECT email, jsonb_build_object(
    'id',id,'customerNumber',customer_number,'email',email,'profile',profile,
    'company',company,'customerGroup',group_name,'active',active,'revision',revision,
    'defaultBillingAddressId',default_billing_address_id,
    'defaultShippingAddressId',default_shipping_address_id,
    'createdAt',created_at::text,'guest',false) AS contact
  FROM customers WHERE tenant=$1 AND email>$2
    AND ($3='' OR (lower(email||' '||coalesce(profile->>'name','')||' '||coalesce(company,'')) LIKE '%'||replace(replace(replace(lower($3),'\','\\'),'%','\%'),'_','\_')||'%'
      AND strpos(lower(email||' '||coalesce(profile->>'name','')||' '||coalesce(company,'')),lower($3))>0))
  ORDER BY email LIMIT $4)
  UNION ALL
  (SELECT email,contact FROM (SELECT DISTINCT ON (data->'orderCustomer'->>'email')
    data->'orderCustomer'->>'email' AS email,
    jsonb_build_object('id',null,'customerNumber',null,
      'email',data->'orderCustomer'->>'email',
      'profile',(CASE WHEN jsonb_typeof(data->'billingAddress')='object' THEN data->'billingAddress' ELSE '{}'::jsonb END)||data->'orderCustomer',
      'company',data->'billingAddress'->>'company',
      'customerGroup',coalesce(data->>'customerGroup','consumer'),
      'active',false,'revision',null,'guest',true,'createdAt',created_at::text,
      'billingAddress',data->'billingAddress','shippingAddress',data->'shippingAddress') AS contact
  FROM orders o WHERE tenant=$1 AND data->'orderCustomer'->>'guest'='true' AND data->'orderCustomer'->>'erasedAt' IS NULL
    AND data->'orderCustomer'->>'email'>$2
    -- A search first narrows the guest emails through `order_guest_contact_text` (orders/0006);
    -- the exact filter on each email's latest order below still decides.
    AND ($3='' OR data->'orderCustomer'->>'email' IN (SELECT g.data->'orderCustomer'->>'email' FROM orders g
      WHERE g.tenant=$1 AND g.data->'orderCustomer'->>'guest'='true'
      AND lower(coalesce(g.data->'orderCustomer'->>'email','')||' '||coalesce(((CASE WHEN jsonb_typeof(g.data->'billingAddress')='object' THEN g.data->'billingAddress' ELSE '{}'::jsonb END)||(g.data->'orderCustomer'))->>'name','')||' '||coalesce(g.data->'billingAddress'->>'company',''))
        LIKE '%'||replace(replace(replace(lower($3),'\','\\'),'%','\%'),'_','\_')||'%'))
    AND NOT EXISTS(SELECT 1 FROM customers c WHERE c.tenant=o.tenant AND c.email=o.data->'orderCustomer'->>'email')
  ORDER BY email,created_at DESC,id DESC) latest
  WHERE $3='' OR strpos(lower(email||' '||coalesce(contact->'profile'->>'name','')||' '||coalesce(contact->>'company','')),lower($3))>0
  ORDER BY email LIMIT $4)
)
SELECT contact AS "contact!" FROM contacts
ORDER BY email LIMIT $4;
