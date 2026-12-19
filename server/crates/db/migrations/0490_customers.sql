-- Customers (PRD 2.0 §8.1, #495): contacts that work items can be linked
-- to, so the people an item is for are easy to find and filter by.
CREATE TABLE customers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    email TEXT NOT NULL DEFAULT '',
    company TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE work_item_customers (
    work_item_id TEXT NOT NULL REFERENCES work_items (id) ON DELETE CASCADE,
    customer_id TEXT NOT NULL REFERENCES customers (id) ON DELETE CASCADE,
    linked_at INTEGER NOT NULL,
    PRIMARY KEY (work_item_id, customer_id)
);

CREATE INDEX work_item_customers_customer ON work_item_customers (customer_id);
