PRAGMA foreign_keys = OFF;

CREATE TABLE sales_new (
    id TEXT PRIMARY KEY,
    customer_id TEXT,
    date_and_time TEXT NOT NULL,
    total_cents INTEGER NOT NULL,
    discount INTEGER NOT NULL,
    total_resolved INTEGER NOT NULL,
    sales_channel TEXT NOT NULL,
    staff_responsible TEXT NOT NULL,
    company_branch TEXT NOT NULL,
    car_number TEXT,
    receipt_number TEXT NOT NULL,
    FOREIGN KEY (customer_id) REFERENCES customers(id)
);

INSERT INTO sales_new (id, customer_id, date_and_time, total_cents, discount, total_resolved, sales_channel, staff_responsible, company_branch, car_number, receipt_number)
SELECT id, customer_id, date_and_time, total_cents, discount, total_resolved, sales_channel, staff_responsible, company_branch, car_number, receipt_number 
FROM sales;

DROP TABLE sales;

ALTER TABLE sales_new RENAME TO sales;

PRAGMA foreign_keys = ON;
