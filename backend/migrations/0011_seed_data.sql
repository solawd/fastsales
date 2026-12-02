-- Seed demo master data. Set SEED_DATA=false (or PostgreSQL GUC
-- fastsales.seed_data=false) before running migrations to skip it.
DO $seed$
DECLARE
    should_seed BOOLEAN := COALESCE(
        NULLIF(current_setting('fastsales.seed_data', true), ''),
        'true'
    )::BOOLEAN;
    main_location UUID := '11111111-1111-4111-8111-111111111111';
    airport_location UUID := '22222222-2222-4222-8222-222222222222';
    warehouse_location UUID := '33333333-3333-4333-8333-333333333333';
    admin_staff UUID := '550e8400-e29b-41d4-a716-446655440000';
BEGIN
    IF NOT should_seed THEN
        RAISE NOTICE 'FastSales seed data disabled (fastsales.seed_data=false)';
        RETURN;
    END IF;

    INSERT INTO locations (id, name, code, location_type, address, is_active)
    VALUES
        (airport_location, 'Airport Shop', 'AIRPORT', 'shop', 'Airport City, Accra', TRUE),
        (warehouse_location, 'Central Warehouse', 'WAREHOUSE', 'warehouse', 'Industrial Area, Accra', TRUE)
    ON CONFLICT DO NOTHING;

    INSERT INTO staff (
        id, staff_id, first_name, last_name, mobile_number, photo_link, username, password_hash, role, location_id
    )
    SELECT
        'cccccccc-0001-4000-8000-000000000001',
        'seed-pos-0001',
        'Pat',
        'Cashier',
        '0200000000',
        '',
        'pos',
        '$argon2id$v=19$m=19456,t=2,p=1$dlh4ed3fixpTdkmT0KSXNg$Kewxw8lR+xnhQb4fMq2pl1FBypI1IyGxaOf96JEoHdo',
        'pos',
        main_location
    WHERE NOT EXISTS (
        SELECT 1 FROM staff WHERE username = 'pos' OR staff_id = 'seed-pos-0001'
    )
    ON CONFLICT DO NOTHING;

    INSERT INTO customers (id, first_name, last_name, middle_name, mobile_number, date_of_birth, email)
    VALUES
        ('bbbbbbbb-0001-4000-8000-000000000001', 'Ama', 'Mensah', NULL, '0244000001', '1990-04-12', 'ama.mensah@example.com'),
        ('bbbbbbbb-0002-4000-8000-000000000002', 'Kofi', 'Boateng', 'Kojo', '0244000002', '1987-09-03', 'kofi.boateng@example.com'),
        ('bbbbbbbb-0003-4000-8000-000000000003', 'Adjoa', 'Owusu', NULL, '0244000003', '1995-01-28', 'adjoa.owusu@example.com')
    ON CONFLICT DO NOTHING;

    INSERT INTO products (id, name, description, price_cents, stock, product_type)
    VALUES
        ('aaaaaaaa-0001-4000-8000-000000000001', 'Classic Coffee Mug', 'Ceramic 500ml coffee mug', 1800, 0, 'physical_good'),
        ('aaaaaaaa-0002-4000-8000-000000000002', 'Cotton T-Shirt', 'Unisex medium cotton t-shirt', 7500, 0, 'physical_good'),
        ('aaaaaaaa-0003-4000-8000-000000000003', 'Notebook', 'A5 ruled notebook, 200 pages', 1200, 0, 'physical_good'),
        ('aaaaaaaa-0004-4000-8000-000000000004', 'Phone Charger', 'USB-C fast charger', 4500, 0, 'physical_good'),
        ('aaaaaaaa-0005-4000-8000-000000000005', 'Delivery Service', 'Same-day local delivery', 2500, 0, 'service')
    ON CONFLICT DO NOTHING;

    INSERT INTO product_details (id, product_id, detail_name, detail_value)
    VALUES
        ('dddddddd-0001-4000-8000-000000000001', 'aaaaaaaa-0001-4000-8000-000000000001', 'Capacity', '500ml'),
        ('dddddddd-0002-4000-8000-000000000002', 'aaaaaaaa-0002-4000-8000-000000000002', 'Size', 'M'),
        ('dddddddd-0003-4000-8000-000000000003', 'aaaaaaaa-0002-4000-8000-000000000002', 'Material', '100% cotton')
    ON CONFLICT DO NOTHING;

    INSERT INTO stock_levels (location_id, product_id, quantity)
    VALUES
        (main_location, 'aaaaaaaa-0001-4000-8000-000000000001', 20),
        (airport_location, 'aaaaaaaa-0001-4000-8000-000000000001', 8),
        (main_location, 'aaaaaaaa-0002-4000-8000-000000000002', 12),
        (airport_location, 'aaaaaaaa-0002-4000-8000-000000000002', 6),
        (main_location, 'aaaaaaaa-0003-4000-8000-000000000003', 30),
        (airport_location, 'aaaaaaaa-0003-4000-8000-000000000003', 10),
        (main_location, 'aaaaaaaa-0004-4000-8000-000000000004', 15),
        (airport_location, 'aaaaaaaa-0004-4000-8000-000000000004', 5)
    ON CONFLICT (location_id, product_id) DO NOTHING;

    INSERT INTO stock_movements (
        id, movement_type, reason, performed_by, performed_by_name, from_location_id, to_location_id, sale_id
    )
    VALUES
        ('eeeeeeee-0001-4000-8000-000000000001', 'initial', 'Initial seed stock',
            (SELECT id FROM staff WHERE id = admin_staff), 'Default Admin', NULL, main_location, NULL),
        ('eeeeeeee-0002-4000-8000-000000000002', 'initial', 'Initial seed stock',
            (SELECT id FROM staff WHERE id = admin_staff), 'Default Admin', NULL, airport_location, NULL)
    ON CONFLICT DO NOTHING;

    INSERT INTO stock_movement_items (id, movement_id, product_id, product_name, quantity)
    VALUES
        ('ffffffff-0001-4000-8000-000000000001', 'eeeeeeee-0001-4000-8000-000000000001', 'aaaaaaaa-0001-4000-8000-000000000001', 'Classic Coffee Mug', 22),
        ('ffffffff-0002-4000-8000-000000000002', 'eeeeeeee-0001-4000-8000-000000000001', 'aaaaaaaa-0002-4000-8000-000000000002', 'Cotton T-Shirt', 13),
        ('ffffffff-0003-4000-8000-000000000003', 'eeeeeeee-0001-4000-8000-000000000001', 'aaaaaaaa-0003-4000-8000-000000000003', 'Notebook', 33),
        ('ffffffff-0004-4000-8000-000000000004', 'eeeeeeee-0001-4000-8000-000000000001', 'aaaaaaaa-0004-4000-8000-000000000004', 'Phone Charger', 15),
        ('ffffffff-0005-4000-8000-000000000005', 'eeeeeeee-0002-4000-8000-000000000002', 'aaaaaaaa-0001-4000-8000-000000000001', 'Classic Coffee Mug', 8),
        ('ffffffff-0006-4000-8000-000000000006', 'eeeeeeee-0002-4000-8000-000000000002', 'aaaaaaaa-0002-4000-8000-000000000002', 'Cotton T-Shirt', 6),
        ('ffffffff-0007-4000-8000-000000000007', 'eeeeeeee-0002-4000-8000-000000000002', 'aaaaaaaa-0003-4000-8000-000000000003', 'Notebook', 10),
        ('ffffffff-0008-4000-8000-000000000008', 'eeeeeeee-0002-4000-8000-000000000002', 'aaaaaaaa-0004-4000-8000-000000000004', 'Phone Charger', 5)
    ON CONFLICT DO NOTHING;

    INSERT INTO sales (
        id, customer_id, date_and_time, total_cents, discount, total_resolved,
        sales_channel, staff_responsible, company_branch, car_number, receipt_number, location_id
    )
    VALUES
        (
            '99999999-0001-4000-8000-000000000001',
            'bbbbbbbb-0001-4000-8000-000000000001',
            now() - INTERVAL '3 hours',
            11100, 0, 11100, 'web',
            COALESCE((SELECT id FROM staff WHERE username = 'pos' LIMIT 1), admin_staff),
            'Main Store', '', 'SEED-SALE-0001', main_location
        ),
        (
            '99999999-0002-4000-8000-000000000002',
            'bbbbbbbb-0002-4000-8000-000000000002',
            now() - INTERVAL '1 hour',
            6100, 0, 6100, 'web',
            COALESCE((SELECT id FROM staff WHERE username = 'pos' LIMIT 1), admin_staff),
            'Main Store', '', 'SEED-SALE-0002', main_location
        )
    ON CONFLICT DO NOTHING;

    INSERT INTO sale_items (
        id, sale_id, product_id, customer_id, date_of_sale, quantity, discount,
        total_cents, total_resolved, note, product_name, price_per_item, location_id
    )
    VALUES
        ('88888888-0001-4000-8000-000000000001', '99999999-0001-4000-8000-000000000001',
            'aaaaaaaa-0001-4000-8000-000000000001', 'bbbbbbbb-0001-4000-8000-000000000001',
            now() - INTERVAL '3 hours', 2, 0, 3600, 3600, 'Seed sale',
            'Classic Coffee Mug', 1800, main_location),
        ('88888888-0001-4000-8000-000000000002', '99999999-0001-4000-8000-000000000001',
            'aaaaaaaa-0002-4000-8000-000000000002', 'bbbbbbbb-0001-4000-8000-000000000001',
            now() - INTERVAL '3 hours', 1, 0, 7500, 7500, 'Seed sale',
            'Cotton T-Shirt', 7500, main_location),
        ('88888888-0002-4000-8000-000000000001', '99999999-0002-4000-8000-000000000002',
            'aaaaaaaa-0003-4000-8000-000000000003', 'bbbbbbbb-0002-4000-8000-000000000002',
            now() - INTERVAL '1 hour', 3, 0, 3600, 3600, 'Seed sale',
            'Notebook', 1200, main_location),
        ('88888888-0002-4000-8000-000000000002', '99999999-0002-4000-8000-000000000002',
            'aaaaaaaa-0005-4000-8000-000000000005', 'bbbbbbbb-0002-4000-8000-000000000002',
            now() - INTERVAL '1 hour', 1, 0, 2500, 2500, 'Seed sale',
            'Delivery Service', 2500, main_location)
    ON CONFLICT DO NOTHING;

    INSERT INTO stock_movements (
        id, movement_type, reason, performed_by, performed_by_name, from_location_id, to_location_id, sale_id
    )
    VALUES
        ('eeeeeeee-0003-4000-8000-000000000003', 'sale', 'Sale SEED-SALE-0001',
            COALESCE((SELECT id FROM staff WHERE username = 'pos' LIMIT 1), admin_staff),
            'Pat Cashier', main_location, NULL, '99999999-0001-4000-8000-000000000001'),
        ('eeeeeeee-0004-4000-8000-000000000004', 'sale', 'Sale SEED-SALE-0002',
            COALESCE((SELECT id FROM staff WHERE username = 'pos' LIMIT 1), admin_staff),
            'Pat Cashier', main_location, NULL, '99999999-0002-4000-8000-000000000002')
    ON CONFLICT DO NOTHING;

    INSERT INTO stock_movement_items (id, movement_id, product_id, product_name, quantity)
    VALUES
        ('ffffffff-0009-4000-8000-000000000009', 'eeeeeeee-0003-4000-8000-000000000003',
            'aaaaaaaa-0001-4000-8000-000000000001', 'Classic Coffee Mug', 2),
        ('ffffffff-0010-4000-8000-000000000010', 'eeeeeeee-0003-4000-8000-000000000003',
            'aaaaaaaa-0002-4000-8000-000000000002', 'Cotton T-Shirt', 1),
        ('ffffffff-0011-4000-8000-000000000011', 'eeeeeeee-0004-4000-8000-000000000004',
            'aaaaaaaa-0003-4000-8000-000000000003', 'Notebook', 3)
    ON CONFLICT DO NOTHING;

    RAISE NOTICE 'FastSales seed data applied';
END
$seed$;
