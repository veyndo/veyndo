-- onX partner events from the system-scope outbox lane (expand). The `apps` outbox lane runs in system
-- scope and queues each order event for the shop's subscribed partners; like the core outbox tables,
-- partners and deliveries now admit `rac.system`, so that lane sees the shop's partners under the
-- separately authenticated SQL roles too. The restrictive signed-scope guard still binds every
-- tenant session. The previous release never reads a different policy. Contract: none.
ALTER POLICY onx_partner_scope ON public.onx_partners
    USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))))
    WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
ALTER POLICY onx_delivery_scope ON public.onx_deliveries
    USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))))
    WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
