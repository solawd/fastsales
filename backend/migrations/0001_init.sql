CREATE TABLE IF NOT EXISTS products (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    price_cents BIGINT NOT NULL,
    stock BIGINT NOT NULL,
    product_type TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS product_details (
    id UUID PRIMARY KEY NOT NULL,
    product_id UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    detail_name TEXT NOT NULL,
    detail_value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS customers (
    id UUID PRIMARY KEY,
    first_name TEXT NOT NULL,
    last_name TEXT NOT NULL,
    middle_name TEXT,
    mobile_number TEXT NOT NULL,
    date_of_birth DATE NOT NULL,
    email TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sales (
    id UUID PRIMARY KEY,
    product_id UUID NOT NULL,
    customer_id UUID NOT NULL,
    date_of_sale TIMESTAMPTZ NOT NULL,
    quantity BIGINT NOT NULL,
    discount BIGINT NOT NULL,
    total_cents BIGINT NOT NULL,
    total_resolved BIGINT NOT NULL,
    note TEXT
);

CREATE TABLE IF NOT EXISTS staff (
    id UUID PRIMARY KEY NOT NULL,
    staff_id TEXT UNIQUE NOT NULL,
    first_name TEXT NOT NULL,
    last_name TEXT NOT NULL,
    mobile_number TEXT NOT NULL,
    photo_link TEXT NOT NULL,
    username TEXT NOT NULL,
    password_hash TEXT NOT NULL
);

INSERT INTO staff (
    id,
    staff_id,
    first_name,
    last_name,
    mobile_number,
    photo_link,
    username,
    password_hash
) VALUES (
    '550e8400-e29b-41d4-a716-446655440000',
    'staff-0001',
    'Default',
    'Admin',
    '0000000000',
    '',
    'admin',
    '$argon2id$v=19$m=19456,t=2,p=1$oCHxIpzb3utwH9Su3ATNJg$vRV/UtfIN3f6iKEHrgKgQhoJXM5CoTIFXf9wD9uvrSE'
) ON CONFLICT DO NOTHING;
