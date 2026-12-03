-- An unposted sale has no journal yet, so its figures may still be corrected.
-- Once posted, the document is frozen and corrections go through reversal + re-issue.
CREATE OR REPLACE FUNCTION guard_sales_update() RETURNS TRIGGER AS $$
BEGIN
    IF NEW.status IS DISTINCT FROM OLD.status AND NEW.status <> 'voided' THEN
        RAISE EXCEPTION 'Sales can only transition to voided';
    END IF;

    IF NEW.customer_id IS DISTINCT FROM OLD.customer_id
       OR NEW.date_and_time IS DISTINCT FROM OLD.date_and_time
       OR NEW.sales_channel IS DISTINCT FROM OLD.sales_channel
       OR NEW.staff_responsible IS DISTINCT FROM OLD.staff_responsible
       OR NEW.receipt_number IS DISTINCT FROM OLD.receipt_number
       OR NEW.location_id IS DISTINCT FROM OLD.location_id
    THEN
        RAISE EXCEPTION 'Posted sales are immutable; use a reversal instead';
    END IF;

    IF (NEW.total_cents IS DISTINCT FROM OLD.total_cents
        OR NEW.discount IS DISTINCT FROM OLD.discount
        OR NEW.total_resolved IS DISTINCT FROM OLD.total_resolved)
       AND OLD.journal_entry_id IS NOT NULL
       AND NEW.journal_entry_id IS NOT DISTINCT FROM OLD.journal_entry_id
       AND NEW.reversal_entry_id IS NOT DISTINCT FROM OLD.reversal_entry_id
    THEN
        RAISE EXCEPTION 'Changing sale totals requires a new journal entry';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Mirror the same rule for lines: an unposted sale may be corrected in place,
-- a posted one may only have lines voided.
CREATE OR REPLACE FUNCTION guard_sale_item_update() RETURNS TRIGGER AS $$
DECLARE
    sale_posted BOOLEAN;
BEGIN
    SELECT journal_entry_id IS NOT NULL INTO sale_posted
      FROM sales WHERE id = NEW.sale_id;

    IF COALESCE(sale_posted, FALSE) AND (
        NEW.product_id IS DISTINCT FROM OLD.product_id
        OR NEW.quantity IS DISTINCT FROM OLD.quantity
        OR NEW.discount IS DISTINCT FROM OLD.discount
        OR NEW.total_cents IS DISTINCT FROM OLD.total_cents
        OR NEW.total_resolved IS DISTINCT FROM OLD.total_resolved
        OR NEW.gross_cents IS DISTINCT FROM OLD.gross_cents
        OR NEW.net_cents IS DISTINCT FROM OLD.net_cents
        OR NEW.tax_cents IS DISTINCT FROM OLD.tax_cents
        OR NEW.unit_cost_cents IS DISTINCT FROM OLD.unit_cost_cents
        OR NEW.cost_total_cents IS DISTINCT FROM OLD.cost_total_cents
    ) THEN
        RAISE EXCEPTION 'Posted sale lines are immutable; void the line and insert a replacement';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
