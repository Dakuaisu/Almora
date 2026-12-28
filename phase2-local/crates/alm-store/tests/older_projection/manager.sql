CREATE TABLE projection_scope (account_hex TEXT NOT NULL, role TEXT NOT NULL) STRICT;
INSERT INTO projection_scope VALUES ('747269616c', 'manager');
CREATE TABLE projection_checkpoint (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    checkpoint INTEGER NOT NULL CHECK (checkpoint >= 0),
    as_of_ms INTEGER NOT NULL CHECK (as_of_ms >= 0)
) STRICT;
INSERT INTO projection_checkpoint VALUES (1, 3, 1700000000003);
CREATE TABLE projected_notes (
    id INTEGER PRIMARY KEY CHECK (id = 1), sales_unsupported TEXT
) STRICT;
INSERT INTO projected_notes VALUES (1, NULL);
CREATE TABLE projected_sales (
    position INTEGER PRIMARY KEY, draft_id TEXT NOT NULL, invoice INTEGER NOT NULL,
    date TEXT NOT NULL, customer TEXT NOT NULL, items TEXT NOT NULL, lines INTEGER NOT NULL,
    packets INTEGER NOT NULL, total INTEGER NOT NULL, paid INTEGER NOT NULL,
    online INTEGER NOT NULL, cancelled INTEGER NOT NULL, balance INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_receipts (
    position INTEGER PRIMARY KEY, slot INTEGER NOT NULL, date TEXT NOT NULL,
    customer TEXT NOT NULL, amount INTEGER NOT NULL, online INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_customers (
    position INTEGER PRIMARY KEY, id TEXT NOT NULL, name TEXT NOT NULL, balance INTEGER NOT NULL
) STRICT;
INSERT INTO projected_customers VALUES (0, 'batch1-customer', 'Synthetic Customer', 28350);
CREATE TABLE projected_stock (
    position INTEGER PRIMARY KEY, product INTEGER NOT NULL, item TEXT NOT NULL,
    brand TEXT NOT NULL, on_hand INTEGER NOT NULL, reorder_level INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_catalog (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL, rate INTEGER NOT NULL
) STRICT;
INSERT INTO projected_catalog VALUES (0, 1, 'Synthetic Lime', 12050);
CREATE TABLE projected_cash_days (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, date TEXT NOT NULL,
    cash INTEGER NOT NULL, paytm INTEGER NOT NULL, phonepe INTEGER NOT NULL,
    goods INTEGER NOT NULL, misc INTEGER NOT NULL, salary INTEGER NOT NULL, debt INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_customer_contacts (
    position INTEGER PRIMARY KEY, mobile TEXT NOT NULL, addr1 TEXT NOT NULL, addr2 TEXT NOT NULL
) STRICT;
INSERT INTO projected_customer_contacts VALUES (0, '90000 00001', '12 Synthetic Lane', 'Kanpur');
CREATE TABLE projected_products (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, item TEXT NOT NULL, brand TEXT NOT NULL,
    sell INTEGER NOT NULL, reorder_level INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_suppliers (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL
) STRICT;
CREATE TABLE projected_crates (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL,
    price INTEGER NOT NULL, components INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_godown (
    position INTEGER PRIMARY KEY, item TEXT NOT NULL, cases INTEGER NOT NULL, note TEXT NOT NULL
) STRICT;
CREATE TABLE projected_gst_bills (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, number INTEGER NOT NULL,
    date TEXT NOT NULL, customer TEXT NOT NULL, cancelled INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_customer_names (
    position INTEGER PRIMARY KEY, id TEXT NOT NULL, name TEXT NOT NULL
) STRICT;
INSERT INTO projected_customer_names VALUES (0, 'batch1-customer', 'Synthetic Customer');
CREATE TABLE projected_manager_book (section TEXT PRIMARY KEY, body TEXT NOT NULL) STRICT;
INSERT INTO projected_manager_book VALUES ('cash_days', '[]');
INSERT INTO projected_manager_book VALUES ('checkout_terms', '[]');
INSERT INTO projected_manager_book VALUES ('crates', '{"last_id":0,"piece_mrps":[],"templates":[]}');
INSERT INTO projected_manager_book VALUES ('customers', '[]');
INSERT INTO projected_manager_book VALUES ('godown', '[]');
INSERT INTO projected_manager_book VALUES ('products', '[]');
INSERT INTO projected_manager_book VALUES ('purchasing', '{"orders":[]}');
INSERT INTO projected_manager_book VALUES ('receipts', '[]');
INSERT INTO projected_manager_book VALUES ('sales', '[]');
INSERT INTO projected_manager_book VALUES ('settings', '{"crate_rate":null,"default_product":0,"ledger":0,"loading":0,"movement":0,"next_cash":0,"next_invoice":1,"received_ledger":0,"reorder_default":7}');
CREATE TABLE projected_manager_loading (
    id INTEGER PRIMARY KEY CHECK (id = 1), rate INTEGER NOT NULL
) STRICT;
INSERT INTO projected_manager_loading VALUES (1, 250);
CREATE TABLE projected_product_labels (
    position INTEGER PRIMARY KEY, pack_size TEXT NOT NULL, uom TEXT NOT NULL,
    mrp INTEGER CHECK (mrp >= 0)
) STRICT;
CREATE TABLE projected_catalog_labels (
    position INTEGER PRIMARY KEY, pack_size TEXT NOT NULL, uom TEXT NOT NULL,
    mrp INTEGER CHECK (mrp >= 0), pack INTEGER NOT NULL CHECK (pack > 0)
) STRICT;
INSERT INTO projected_catalog_labels VALUES (0, '600 ml', 'Crate', 600, 24);
CREATE TABLE projection_raw_skeleton (
    id INTEGER PRIMARY KEY CHECK (id = 1), skeleton TEXT NOT NULL
) STRICT;
INSERT INTO projection_raw_skeleton VALUES (1, '{"cash_days":{"$rows":[]},"catalog":{"$rows":["5b0af0a2e8d37f57"]},"crates":{"$rows":[]},"customer_names":{"$rows":["0344c5da517fa16e"]},"customers":{"$rows":["59d7c6cc413bbeb7"]},"godown":{"$rows":[]},"gst_bills":{"$rows":[]},"manager":{"book":{"cash_days":{"$rows":[]},"checkout_terms":{"$rows":[]},"crates":{"last_id":0,"piece_mrps":[],"templates":[]},"customers":{"$rows":[]},"godown":{"$rows":[]},"products":{"$rows":[]},"purchasing":{"orders":[]},"receipts":{"$rows":[]},"sales":{"$rows":[]},"settings":{"crate_rate":null,"default_product":0,"ledger":0,"loading":0,"movement":0,"next_cash":0,"next_invoice":1,"received_ledger":0,"reorder_default":7}},"loading":250},"products":{"$rows":[]},"receipts":{"$rows":[]},"sales":{"$rows":[]},"sales_unsupported":null,"stock":{"$rows":[]},"suppliers":{"$rows":[]}}');
CREATE TABLE projection_raw_rows (
    path TEXT NOT NULL, position INTEGER NOT NULL, hash TEXT NOT NULL, body TEXT NOT NULL,
    PRIMARY KEY (path, position)
) STRICT;
INSERT INTO projection_raw_rows VALUES ('catalog', 0, '5b0af0a2e8d37f57', '{"id":1,"mrp":600,"name":"Synthetic Lime","pack":24,"pack_size":"600 ml","rate":12050,"uom":"Crate"}');
INSERT INTO projection_raw_rows VALUES ('customer_names', 0, '0344c5da517fa16e', '{"id":"batch1-customer","name":"Synthetic Customer"}');
INSERT INTO projection_raw_rows VALUES ('customers', 0, '59d7c6cc413bbeb7', '{"addr1":"12 Synthetic Lane","addr2":"Kanpur","balance":28350,"id":"batch1-customer","mobile":"90000 00001","name":"Synthetic Customer"}');
CREATE TABLE projected_credit_sales (position INTEGER PRIMARY KEY) STRICT;
CREATE TABLE projected_cancel_reasons (
    position INTEGER PRIMARY KEY, reason TEXT NOT NULL
) STRICT;
CREATE TABLE projected_cash_notes (
    position INTEGER PRIMARY KEY, goods TEXT NOT NULL, misc TEXT NOT NULL
) STRICT;
