-- Demo data needs costs before inventory can be valued and taxes charged.
-- Gated by fastsales.seed_data so a real deployment keeps its own figures.
DO $$
BEGIN
    IF COALESCE(current_setting('fastsales.seed_data', true), 'true') = 'true' THEN
        UPDATE products
           SET cost_cents = GREATEST(ROUND(price_cents * 0.65)::BIGINT, 0)
         WHERE cost_cents = 0
           AND product_type = 'physical_good';

        UPDATE products
           SET tax_code_id = (SELECT id FROM tax_codes WHERE code = 'GH_STANDARD')
         WHERE tax_code_id IS NULL
           AND product_type = 'physical_good';

        UPDATE stock_levels sl
           SET value_cents = sl.quantity * GREATEST(p.cost_cents, 0)
          FROM products p
         WHERE p.id = sl.product_id
           AND sl.value_cents = 0;
    END IF;
END
$$;
