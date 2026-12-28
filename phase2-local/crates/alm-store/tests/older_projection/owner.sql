CREATE TABLE projection_scope (account_hex TEXT NOT NULL, role TEXT NOT NULL) STRICT;
INSERT INTO projection_scope VALUES ('747269616c', 'owner');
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
INSERT INTO projected_sales VALUES (0, '1', 1, '2025-04-30', 'Synthetic Customer', 'Synthetic Lime
Synthetic Soda', 2, 3, 30350, 2000, 0, 0, 28350);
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
INSERT INTO projected_stock VALUES (0, 1, 'Synthetic Lime', '', 48, 5);
CREATE TABLE projected_catalog (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL, rate INTEGER NOT NULL
) STRICT;
INSERT INTO projected_catalog VALUES (0, 1, 'Synthetic Lime', 12050);
CREATE TABLE projected_cash_days (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, date TEXT NOT NULL,
    cash INTEGER NOT NULL, paytm INTEGER NOT NULL, phonepe INTEGER NOT NULL,
    goods INTEGER NOT NULL, misc INTEGER NOT NULL, salary INTEGER NOT NULL, debt INTEGER NOT NULL
) STRICT;
INSERT INTO projected_cash_days VALUES (0, 1, '2025-04-30', 2000, 0, 0, 0, 0, 0, 0);
CREATE TABLE projected_customer_contacts (
    position INTEGER PRIMARY KEY, mobile TEXT NOT NULL, addr1 TEXT NOT NULL, addr2 TEXT NOT NULL
) STRICT;
INSERT INTO projected_customer_contacts VALUES (0, '90000 00001', '12 Synthetic Lane', 'Kanpur');
CREATE TABLE projected_products (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, item TEXT NOT NULL, brand TEXT NOT NULL,
    sell INTEGER NOT NULL, reorder_level INTEGER NOT NULL
) STRICT;
INSERT INTO projected_products VALUES (0, 1, 'Synthetic Lime', 'Synthetic', 12050, 5);
CREATE TABLE projected_suppliers (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL
) STRICT;
INSERT INTO projected_suppliers VALUES (0, 0, 'Synthetic Wholesale');
CREATE TABLE projected_crates (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, name TEXT NOT NULL,
    price INTEGER NOT NULL, components INTEGER NOT NULL
) STRICT;
INSERT INTO projected_crates VALUES (0, 1, 'Party crate', 50000, 2);
CREATE TABLE projected_godown (
    position INTEGER PRIMARY KEY, item TEXT NOT NULL, cases INTEGER NOT NULL, note TEXT NOT NULL
) STRICT;
INSERT INTO projected_godown VALUES (0, 'Synthetic Soda', 4, 'back room');
CREATE TABLE projected_gst_bills (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, number INTEGER NOT NULL,
    date TEXT NOT NULL, customer TEXT NOT NULL, cancelled INTEGER NOT NULL
) STRICT;
INSERT INTO projected_gst_bills VALUES (0, 1, 1, '2025-04-30', 'Synthetic GST Buyer', 0);
CREATE TABLE projected_customer_names (
    position INTEGER PRIMARY KEY, id TEXT NOT NULL, name TEXT NOT NULL
) STRICT;
CREATE TABLE projected_manager_book (section TEXT PRIMARY KEY, body TEXT NOT NULL) STRICT;
CREATE TABLE projected_manager_loading (
    id INTEGER PRIMARY KEY CHECK (id = 1), rate INTEGER NOT NULL
) STRICT;
CREATE TABLE projected_product_labels (
    position INTEGER PRIMARY KEY, pack_size TEXT NOT NULL, uom TEXT NOT NULL,
    mrp INTEGER CHECK (mrp >= 0)
) STRICT;
INSERT INTO projected_product_labels VALUES (0, '600 ml', 'Crate', NULL);
CREATE TABLE projected_catalog_labels (
    position INTEGER PRIMARY KEY, pack_size TEXT NOT NULL, uom TEXT NOT NULL,
    mrp INTEGER CHECK (mrp >= 0), pack INTEGER NOT NULL CHECK (pack > 0)
) STRICT;
INSERT INTO projected_catalog_labels VALUES (0, '600 ml', 'Crate', 600, 24);
CREATE TABLE owner_sale_costs (
    position INTEGER PRIMARY KEY, draft_id TEXT NOT NULL UNIQUE, revenue INTEGER NOT NULL,
    cost INTEGER
) STRICT;
INSERT INTO owner_sale_costs VALUES (0, '1', 30350, 17777);
CREATE TABLE owner_stock_value (id INTEGER PRIMARY KEY CHECK (id = 1), value INTEGER) STRICT;
INSERT INTO owner_stock_value VALUES (1, 333333);
CREATE TABLE owner_buy_rates (product INTEGER PRIMARY KEY, buy INTEGER NOT NULL) STRICT;
INSERT INTO owner_buy_rates VALUES (1, 7000);
CREATE TABLE owner_supplier_prices (
    product INTEGER NOT NULL, supplier INTEGER NOT NULL, rate INTEGER NOT NULL,
    PRIMARY KEY (product, supplier)
) STRICT;
INSERT INTO owner_supplier_prices VALUES (1, 0, 6900);
CREATE TABLE owner_purchase_orders (
    position INTEGER PRIMARY KEY, id INTEGER NOT NULL, supplier TEXT NOT NULL,
    date TEXT NOT NULL, status TEXT NOT NULL
) STRICT;
INSERT INTO owner_purchase_orders VALUES (0, 0, 'Synthetic Wholesale', '2025-04-30', 'PartiallyReceived');
CREATE TABLE owner_purchase_lines (
    order_position INTEGER NOT NULL, position INTEGER NOT NULL, item TEXT NOT NULL,
    product INTEGER, ordered INTEGER NOT NULL, received INTEGER NOT NULL,
    remaining INTEGER NOT NULL, rate INTEGER NOT NULL, PRIMARY KEY (order_position, position)
) STRICT;
INSERT INTO owner_purchase_lines VALUES (0, 0, 'Synthetic Lime', 1, 10, 4, 6, 6900);
CREATE TABLE owner_state_sections (section TEXT PRIMARY KEY, body TEXT NOT NULL) STRICT;
INSERT INTO owner_state_sections VALUES ('activity', '[]');
INSERT INTO owner_state_sections VALUES ('cash_days', '[]');
INSERT INTO owner_state_sections VALUES ('checkout_terms', '[]');
INSERT INTO owner_state_sections VALUES ('crates', '{"last_id":0,"piece_mrps":[],"templates":[]}');
INSERT INTO owner_state_sections VALUES ('customers', '[]');
INSERT INTO owner_state_sections VALUES ('godown', '[]');
INSERT INTO owner_state_sections VALUES ('gst_bills', '[]');
INSERT INTO owner_state_sections VALUES ('gst_deleted', '[3]');
INSERT INTO owner_state_sections VALUES ('legacy', '{"manifests":[],"records":[],"resolutions":[]}');
INSERT INTO owner_state_sections VALUES ('products', '[]');
INSERT INTO owner_state_sections VALUES ('purchasing', '{"costs":[],"orders":[],"price_suppliers":[],"products":[],"quotes":[],"suppliers":[]}');
INSERT INTO owner_state_sections VALUES ('receipts', '[]');
INSERT INTO owner_state_sections VALUES ('sales', '[]');
INSERT INTO owner_state_sections VALUES ('settings', '{"crate_rate":null,"default_product":0,"ledger":0,"loading":0,"movement":0,"next_cash":0,"next_invoice":1,"received_ledger":0,"reorder_default":7}');
CREATE TABLE projection_raw_skeleton (
    id INTEGER PRIMARY KEY CHECK (id = 1), skeleton TEXT NOT NULL
) STRICT;
INSERT INTO projection_raw_skeleton VALUES (1, '{"cash_days":{"$rows":["560c0908afc2fabd"]},"catalog":{"$rows":["5b0af0a2e8d37f57"]},"crates":{"$rows":["71b646db4b3d6e7d"]},"customer_names":{"$rows":[]},"customers":{"$rows":["59d7c6cc413bbeb7"]},"godown":{"$rows":["17c80db79c8d2165"]},"gst_bills":{"$rows":["e815d0830a8d5bf5"]},"owner":{"book":{"activity":{"$rows":[]},"cash_days":{"$rows":[]},"checkout_terms":{"$rows":[]},"crates":{"last_id":0,"piece_mrps":[],"templates":[]},"customers":{"$rows":[]},"godown":{"$rows":[]},"gst_bills":{"$rows":[]},"gst_deleted":{"$rows":["4e07408562bedb8b"]},"legacy":{"manifests":[],"records":[],"resolutions":[]},"products":{"$rows":[]},"purchasing":{"costs":[],"orders":[],"price_suppliers":[],"products":[],"quotes":[],"suppliers":[]},"receipts":{"$rows":[]},"sales":{"$rows":[]},"settings":{"crate_rate":null,"default_product":0,"ledger":0,"loading":0,"movement":0,"next_cash":0,"next_invoice":1,"received_ledger":0,"reorder_default":7}},"buy_rates":{"$rows":["7d5e9258eaf4db4b"]},"purchase_orders":{"$rows":["50f258973115364b"]},"sale_costs":{"$rows":["5e6016710ed5c091"]},"stock_value":333333,"supplier_prices":{"$rows":["795ab21242fb6a92"]}},"products":{"$rows":["356aa671f8b01f6b"]},"receipts":{"$rows":[]},"sales":{"$rows":["59af6ddb9ca704f6"]},"sales_unsupported":null,"stock":{"$rows":["4cb7406fa6598173"]},"suppliers":{"$rows":["cd27f30dc08a0c3e"]}}');
CREATE TABLE projection_raw_rows (
    path TEXT NOT NULL, position INTEGER NOT NULL, hash TEXT NOT NULL, body TEXT NOT NULL,
    PRIMARY KEY (path, position)
) STRICT;
INSERT INTO projection_raw_rows VALUES ('cash_days', 0, '560c0908afc2fabd', '{"cash":2000,"date":"2025-04-30","debt":0,"goods":0,"goods_note":"Water Sure","id":1,"misc":0,"paytm":0,"phonepe":0,"salary":0}');
INSERT INTO projection_raw_rows VALUES ('catalog', 0, '5b0af0a2e8d37f57', '{"id":1,"mrp":600,"name":"Synthetic Lime","pack":24,"pack_size":"600 ml","rate":12050,"uom":"Crate"}');
INSERT INTO projection_raw_rows VALUES ('crates', 0, '71b646db4b3d6e7d', '{"components":2,"id":1,"name":"Party crate","price":50000}');
INSERT INTO projection_raw_rows VALUES ('customers', 0, '59d7c6cc413bbeb7', '{"addr1":"12 Synthetic Lane","addr2":"Kanpur","balance":28350,"id":"batch1-customer","mobile":"90000 00001","name":"Synthetic Customer"}');
INSERT INTO projection_raw_rows VALUES ('godown', 0, '17c80db79c8d2165', '{"cases":4,"item":"Synthetic Soda","note":"back room"}');
INSERT INTO projection_raw_rows VALUES ('gst_bills', 0, 'e815d0830a8d5bf5', '{"cancelled":false,"customer":"Synthetic GST Buyer","date":"2025-04-30","id":1,"number":1}');
INSERT INTO projection_raw_rows VALUES ('owner.book.gst_deleted', 0, '4e07408562bedb8b', '3');
INSERT INTO projection_raw_rows VALUES ('owner.buy_rates', 0, '7d5e9258eaf4db4b', '[1,7000]');
INSERT INTO projection_raw_rows VALUES ('owner.purchase_orders', 0, '50f258973115364b', '{"date":"2025-04-30","id":0,"lines":[{"item":"Synthetic Lime","ordered":10,"product":1,"rate":6900,"received":4,"remaining":6}],"status":"PartiallyReceived","supplier":"Synthetic Wholesale"}');
INSERT INTO projection_raw_rows VALUES ('owner.sale_costs', 0, '5e6016710ed5c091', '[1,30350,17777]');
INSERT INTO projection_raw_rows VALUES ('owner.supplier_prices', 0, '795ab21242fb6a92', '[1,0,6900]');
INSERT INTO projection_raw_rows VALUES ('products', 0, '356aa671f8b01f6b', '{"brand":"Synthetic","id":1,"item":"Synthetic Lime","mrp":null,"pack_size":"600 ml","reorder_level":5,"sell":12050,"uom":"Crate"}');
INSERT INTO projection_raw_rows VALUES ('sales', 0, '59af6ddb9ca704f6', '{"balance":28350,"cancelled":false,"customer":"Synthetic Customer","date":"2025-04-30","draft_id":1,"invoice":1,"items":["Synthetic Lime","Synthetic Soda"],"lines":2,"online":false,"packets":3,"paid":2000,"total":30350}');
INSERT INTO projection_raw_rows VALUES ('stock', 0, '4cb7406fa6598173', '{"brand":"","item":"Synthetic Lime","on_hand":48,"product":1,"reorder_level":5}');
INSERT INTO projection_raw_rows VALUES ('suppliers', 0, 'cd27f30dc08a0c3e', '{"id":0,"name":"Synthetic Wholesale"}');
CREATE TABLE projected_credit_sales (position INTEGER PRIMARY KEY) STRICT;
CREATE TABLE projected_cancel_reasons (
    position INTEGER PRIMARY KEY, reason TEXT NOT NULL
) STRICT;
CREATE TABLE projected_cash_notes (
    position INTEGER PRIMARY KEY, goods TEXT NOT NULL, misc TEXT NOT NULL
) STRICT;
INSERT INTO projected_cash_notes VALUES (0, 'Water Sure', '');
CREATE TABLE owner_supplier_contacts (
    position INTEGER PRIMARY KEY, mobile TEXT NOT NULL, note TEXT NOT NULL,
    deleted INTEGER NOT NULL CHECK (deleted IN (0, 1))
) STRICT;
CREATE TABLE owner_customer_gstins (
    position INTEGER PRIMARY KEY, gstin TEXT NOT NULL
) STRICT;
