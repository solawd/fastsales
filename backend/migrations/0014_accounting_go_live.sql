-- Go-live bookkeeping. The opening entry is posted by an admin through the API,
-- because cash and bank balances are business inputs a migration cannot know.

UPDATE accounting_settings
   SET go_live_date = COALESCE(go_live_date, CURRENT_DATE),
       updated_at = now()
 WHERE id;

UPDATE business_settings
   SET tax_enabled_from = COALESCE(tax_enabled_from, CURRENT_DATE)
 WHERE id;

-- Backfill any posted sale that predates the ledger so reconciliation can classify it.
UPDATE sales
   SET invoice_number = receipt_number
 WHERE invoice_number IS NULL AND receipt_number <> '';
