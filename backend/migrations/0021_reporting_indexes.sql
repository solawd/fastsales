-- Reporting queries filter sale_items by location and join back to sales by id;
-- neither column has ever been indexed, so every report is a sequential scan.
CREATE INDEX IF NOT EXISTS sale_items_sale_idx ON sale_items(sale_id);
CREATE INDEX IF NOT EXISTS sale_items_location_date_idx ON sale_items(location_id, date_of_sale);
