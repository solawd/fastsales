-- Prepares a seeded install to open its books on first boot: costs the demo sale lines
-- and stamps a go-live date. Posting itself is switched on by the backend only after the
-- opening entry and the demo sales have been journalled successfully, so a failure leaves
-- the ledger untouched.
DO $seed$
DECLARE
    should_seed BOOLEAN := COALESCE(
        NULLIF(current_setting('fastsales.seed_data', true), ''),
        'true'
    )::BOOLEAN;
BEGIN
    IF NOT should_seed THEN
        RETURN;
    END IF;

    -- Demo sale lines predate costing, so they carry zero cost. Without this the ledger
    -- would show a 100% margin on them and there would be no COGS to capitalise.
    UPDATE sale_items i
       SET unit_cost_cents = p.cost_cents,
           cost_total_cents = p.cost_cents * i.quantity
      FROM products p
     WHERE p.id = i.product_id
       AND i.cost_total_cents = 0;

    UPDATE accounting_settings s
       SET go_live_date = COALESCE(s.go_live_date, CURRENT_DATE),
           updated_at = now()
     WHERE s.id;

    RAISE NOTICE 'FastSales accounting seed prepared';
END
$seed$;
