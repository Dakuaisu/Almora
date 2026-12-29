# Android checks still to run

The Android run of 2026-12-24 was stopped part-way because the emulator used too much of the Mac's memory. **Nothing in the table below has been seen on Android.** What did run is recorded in [RESULTS](RESULTS.md#follow-up-2026-12-24).

Build a new release APK first. The last APK whose screens were checked was `da3e9b3`. `a0318fe` was installed and started, but no screen was read. `805edb7` has not been run on Android.

## Setup for the figures below

Offline trial, starting as "trial · Owner". The expected figures come from the app's own code with these items:

| Item | Pack Size | Unit | Pcs/Packet | Buy | Sell | MRP | Received |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Dec Juice | 200 | ml | 6 | 60 | 72 | 15 | 5 packets |
| Plain Snack | 100 | g | 4 | 20 | 32 | blank | 3 packets |

Order both in Order Planner, then receive them in Purchase Orders. Stock Value is then ₹5,380.

## Checks

Check landscape first, then portrait.

| # | Check | Steps | Expected | Covered without Android by |
| --- | --- | --- | --- | --- |
| 1 | Price boxes with the on-screen keyboard (`805edb7`) | New Bill, Dec Juice: delete the rate 72.00, wait a second, type 14. Repeat with one slow Backspace at a time. Then type 14, wait, type .5. In Products, do the same on Sell Rate, typing 72 | The box keeps exactly what is typed: ₹14.00, ₹14.00, ₹14.50, and Sell 72. It shows 14.00 once left. A box left empty goes back to 72.00 | Two glue tests; real keystrokes in headless Chrome against the real handlers |
| 2 | New Bill in portrait (`a0318fe`) | Add a Piece line and a Packet line. Tap Unit, Rate, Qty, Set, ×, ＋ Add Item and Save, also with the keyboard open | "PCS/PKT" and "UNIT" do not touch. Nothing is cut off on the right. Every control responds | `tablet-parity.test.cjs` (Chrome, 800 px wide) |
| 3 | Owner posts typed rates | One bill: Dec Juice, Piece, rate 14, 4 pieces; Plain Snack, Piece, rate 9, 2 pieces. Save, Owner review, Paid 74, Review sale terms, Confirm | Review: "4 pc ₹14.00 (typed) ₹56.00", "2 pc ₹9.00 (typed) ₹18.00", "Owner total ₹74.00". Sales: ₹74, 1.17 pkt, Est. Profit ₹24. Stock: Dec Juice "4 + 2pc", Plain Snack "2 + 2pc", value ₹5,330 | `dec039_tests` |
| 4 | Manager posts a typed rate | Owner review > Manager. New bill: Dec Juice, 1 Packet, rate 70. Save, Paid 70, Post bill | "Posts at today's rates: ₹70.00", then "Bill #2 posted ✓". Sales ₹144 in all. Dec Juice "3 + 2pc" | `a_typed_rate_posts_as_typed_and_an_untouched_rate_follows_the_current_price` |
| 5 | Manager sees no costs | As Manager, open every menu item, including New Bill, Sales, Stock and Products | No buy rate, cost, margin, profit or stock value. Products says "Only the owner can do this. Products is the owner's." | `no_manager_screen_shows_a_cost` |
| 6 | Manager, Piece with no MRP | As Manager: Plain Snack, Piece, with no rate; then type 9 | "Enter a rate for the Piece line: this item has no MRP to sell a piece at." With 9 typed, it saves and posts | `a_piece_line_with_no_mrp_needs_a_typed_rate_for_both_roles_and_walk_ins_pay_in_full` |
| 7 | Share the bill image | Sales > 🖼 Image on the bill from check 3, then Share | The Android share sheet opens with a PNG. The image has no "Mob:" | `glue-share.test.cjs`; a PNG from the test suite was looked at |
| 8 | Shop mobile on the prints | Rate List print with no shop mobile. Then set a mobile in Settings and open the Rate List, the PO print and the bill image | No "Mob:" at first. Then "Mob: …" on all three | Rate List and PO print tests |
| 9 | The other screens in portrait | Settings, Products (add, edit, a negative MRP), receiving a PO, Stock, Sales, cancelling a bill | As in landscape | Not covered |
| 10 | Reopening the app | Save a draft, force-stop, reopen | No "ALM Trial isn't responding". It appeared once, while the Mac was almost out of swap; two later cold starts took 701 ms and 240 ms without it. The cause was not established | Not covered |

Retake the New Bill portrait screenshot too. `/tmp/alm-newbill-port.png` is from `da3e9b3` and still shows the "PCS/PKT" and "UNIT" headers touching, which `a0318fe` fixes.

## Payment on a bill (DEC-040)

Not run on Android: the emulator is not to be started on this Mac. Use an APK built from the commit that records [Payment on a bill](RESULTS.md#payment-on-a-bill). The offline trial's seeded shop is enough: Synthetic Customer (no balance) and Synthetic Lime at ₹120.50. Bills are dated today, so the Cash Book figures below are for today. Check landscape, then portrait, each with the on-screen keyboard open while typing.

| # | Check | Steps | Expected | Covered without Android by |
| --- | --- | --- | --- | --- |
| 11 | Owner review takes the payment | New Bill: Synthetic Customer, Synthetic Lime 1, Save. Owner review: Paid Now 20, Review sale terms, Confirm. New Bill: Synthetic Lime 2, Save, Owner review | Payment Mode shows Cash, Online, Credit, starting at Cash. Paid Now shows 0. "Bill Amount ₹241", "Old Balance ₹101" in red, "Paid ₹0", "New Balance ₹342" in red. Nothing is cut off and the three buttons and the boxes are at least 48 px | `dec040_tests`, `tablet-parity.test.cjs` |
| 12 | The buttons and typing | Tap Full + Old, then On Credit, then Paid Full. Then clear Paid Now and type 300 slowly | Full + Old puts 341.50 in the box, "Paid ₹342", "New Balance ₹0" in green. On Credit puts 0, Paid Full 241.00. While 300 is typed the box keeps exactly what is typed and the totals follow: "Paid ₹300", "New Balance ₹42" | `glue-behaviour.test.cjs` (data-set), `dec040_tests` |
| 13 | Owner posts Full + Old online | Choose Online, tap Full + Old, Review sale terms, Confirm | "Paid (Online) ₹341.50". Sales: bill #2 tagged "Online", balance "—". Counter: #2 "Online", #1 "Cash". Cash Book, Add Day Entry for today: "Cash ₹20 · Online ₹342" | `dec040_tests` |
| 14 | Manager posts online, no cost | Owner review > Manager. New Bill: Synthetic Customer, Synthetic Lime 1, Save. Header Payment Mode reads "Set below, when the bill is posted". In the Post form choose Online, Paid Full, Post bill | The Post form has the mode, Paid Now, the buttons and the totals. "Bill #3 posted ✓". Sales #3 "Online". Today's Cash Book: "Cash ₹20 · Online ₹462". No buy rate, cost, margin, profit or stock value on any Manager screen | `a_manager_posts_online_with_balances_and_no_costs` |
| 15 | Walk-in paid online | Owner: New Bill, 🚶 Local - Neighbor (Cash), Synthetic Lime 1, Save, Owner review | Payment Mode offers Cash and Online only; only Paid Full shows; no Old Balance or New Balance; the note reads "Local - Neighbor is a walk-in bill: paid in full, in cash or online, no udhaar." With Online and 1.00 typed, Review is refused with "Local - Neighbor is a walk-in bill: enter the full bill amount as paid." With 120.50 it confirms; the Cash Book's online rises by ₹121 | `walk_ins_pay_in_full_in_cash_or_online_and_never_on_credit` |
| 16 | A Credit bill | New Bill: Synthetic Customer, Synthetic Lime 1, Save, Owner review: Credit, Paid Now 50, Confirm | Sales and Counter tag it "Credit" in amber. Today's Cash Book cash rises by ₹50 | `a_credit_bill_is_tagged_credit_and_its_payment_counts_as_cash` |
| 17 | An advance, its edit and cancel | New Bill: Synthetic Customer, Synthetic Lime 1, Save, Owner review: Online, Paid Now 300, Confirm. Sales: Edit, then cancel and Undo | The row's balance shows an advance in green ("… adv"). The Edit dialog says "Paid ₹300 (Online) stays as entered on the bill." Changing the rate to 100 saves and the advance grows. Cancel takes ₹300 out of today's online figure; Undo puts it back. 🖼 Image shares a PNG | `an_advance_shows_on_sales_customers_the_estimate_and_edit_and_moves_on_cancel` |
| 18 | A crate bill | Crates: save a crate of 1 Synthetic Lime at ₹200. New Bill: Synthetic Customer, 📦 that crate, Save. In its Post form choose Online, Paid Now 250, Post crate bill | The form has the mode, Paid Now, the buttons and the totals. The bill posts and its ₹50 above the total lowers the customer's balance by ₹50; today's online figure rises by ₹250 | `a_crate_bill_posts_from_new_bill_in_its_payment_mode` |
| 19 | Reopening the app | After 13 to 18, force-stop and reopen | Every tag, balance and Cash Book figure is as before | `the_owner_review_takes_the_payment_mode_and_full_plus_old_and_it_survives_a_restart` |

## Cancelling and editing any bill

Not run on Android: the emulator is not to be started on this Mac. Use an APK built from the commit that records [Cancelling and editing any bill](RESULTS.md#cancelling-and-editing-any-bill). The offline trial's seeded shop is enough: Synthetic Customer, Synthetic Market, Synthetic Lime at ₹120.50 and Synthetic Soda at ₹62.50. Bills are dated today. Check landscape, then portrait, each with the on-screen keyboard open while typing.

| # | Check | Steps | Expected | Covered without Android by |
| --- | --- | --- | --- | --- |
| 20 | Cancel with a Reason | New Bill: Synthetic Customer, Synthetic Lime 2, Save. Owner review with Paid Now 0: Review sale terms, Confirm. Sales: 🚫 Cancel on that bill, type "order returned", Cancel this bill | The dialog reads "Bill #N (Synthetic Customer, ₹241) will be marked CANCELLED…" above a Reason box. Then "Bill #N cancelled": the row is dimmed and tagged CANCELLED, Synthetic Lime's stock is up by 2 and Synthetic Customer's balance is down by ₹241. Long-press the tag and note whether the Reason shows: it is only the tag's title. With TalkBack on, the tag reads "CANCELLED: order returned" | `cancel_asks_for_an_optional_reason_and_the_cancelled_tag_carries_it` |
| 21 | Asked before throwing away | 🚫 Cancel on another bill, type a Reason, tap the dimmed area outside the dialog. Then Edit a bill, change a quantity and tap outside again. Try Android's Back key in each | "Discard changes?" with Keep editing and Discard changes. Keep editing comes back with what was typed; Discard changes closes and nothing changes. Note what Back does | `closing_a_changed_dialog_by_esc_or_the_backdrop_asks_first`; two glue tests |
| 22 | Undo asks first | As Manager, look at the cancelled row from check 20. Back as Owner: Undo, then Cancel. Undo again, then Yes, continue | A Manager has no Undo. "Restore bill #N?" reads "Removes the CANCELLED mark — stock and balance count again." Cancel changes nothing. Yes, continue shows "Bill #N restored ✓"; the tag goes and the stock and balance move back | `undo_asks_first_restores_the_bill_and_is_the_owners_alone` |
| 23 | Edit the whole bill | Owner, Sales: Edit on that bill. Customer: type "mar", pick Synthetic Market. Date: yesterday. Payment Mode: Online. Type item: "soda", pick Synthetic Soda and set its Qty to 2. Synthetic Lime: Qty 3, Rate 118. Paid Now 100. Save Changes | The line amounts and totals follow the typing, and each box keeps what is typed. Then "Bill #N saved ✓". Sales: Synthetic Market, yesterday's date, Online, ₹479, "2 items · 5 pkt". Stock: Synthetic Lime down 1 more, Synthetic Soda down 2. Synthetic Customer's balance down ₹241, Synthetic Market's up ₹379 | `edit_bill_changes_lines_customer_date_mode_and_paid_of_a_posted_bill`; REST `cancel_restore_and_edit_any_bill_through_rest` |
| 24 | A long bill | Edit that bill and add Synthetic Lime and Synthetic Soda in turn until it has 14 lines, then the crate saved in check 18. Scroll to the end, then press Cancel | The dialog scrolls inside itself, and the totals and Save Changes are reachable at the end. Nothing is cut off and every control is at least 48 px. Cancel closes without asking, and the bill is as saved in check 23 | Headless Chrome screenshots at 1280×744 and 800×1224 |
| 25 | Undo beyond the stock (DEC-041) | Cancel the bill from check 23. New Bill: Synthetic Customer, Synthetic Lime: what Stock shows for it, less 2. Save, Owner review, Confirm. Sales: Undo on the cancelled bill, Yes, continue | "Bill #N restored ✓" and the tag goes. Stock: Synthetic Lime "-1", tagged OUT. Before DEC-041, Undo was refused here | `undo_takes_stock_below_zero_when_the_stock_it_needs_is_sold`; REST `cancel_restore_and_edit_any_bill_through_rest` |
| 26 | Reopening the app | After 20 to 25: Edit a bill, change a quantity without saving, force-stop and reopen | No dialog is open and the bill is as last saved. Every CANCELLED tag with its Reason, restored bill and edited bill is as before | `a_journal_replays_earlier_cancels_and_edits_beside_reasons_and_whole_bill_edits`; `a_projection_file_from_before_cancel_reasons_keeps_its_rows_and_then_stores_a_reason` |

## Selling more than the recorded stock (DEC-041)

Not run on Android: the emulator is not to be started on this Mac. Use a fresh install of an APK built from the commit that records [Selling more than the recorded stock](RESULTS.md#selling-more-than-the-recorded-stock). Its seeded shop has Synthetic Lime at 50 packets and Synthetic Soda at 40, each with reorder level 5. Run the checks in order. Check landscape, then portrait.

| # | Check | Steps | Expected | Covered without Android by |
| --- | --- | --- | --- | --- |
| 27 | The Owner posts beyond the stock | New Bill: Synthetic Customer, Synthetic Lime 53, Save. Owner review: Paid Now 0, Review sale terms, Confirm | It confirms with no stock message. Stock: Synthetic Lime "-3", tagged OUT; Stock Value ₹1,520; SKUs in stock 1 of 2; Out of Stock 1 | `dec041_tests` |
| 28 | A Manager posts beyond the stock | Owner: Crates: save "Soda Pair", 2 Synthetic Soda, ₹120. Owner review > Manager. New Bill: Synthetic Customer, Synthetic Lime 2, Save, Paid Now 0, Post bill. New Bill: Synthetic Customer, 📦 Soda Pair, 30 crates, Save, Paid Now 0, Post crate bill. New Bill: 🚶 Local - Neighbor (Cash), Synthetic Lime 10, Save, Paid Full, Post bill. Sales: Edit on bill #1, Synthetic Lime Qty 60, Save Changes | Each posts or saves with no stock message. Stock after each: Synthetic Lime "-5", Synthetic Soda "-20", Synthetic Lime "-15", then "-22" | `every_way_of_billing_posts_beyond_the_stock_for_the_owner_and_a_manager`; REST `bills_beyond_the_stock_post_through_rest` |
| 29 | Pieces below zero | Owner: add Dec Juice as in the setup at the top and receive 5 packets. New Bill: Synthetic Customer, Dec Juice, Piece, 45, Save, Owner review, Confirm. Stock: 📅 Lots, then Adjust, on Dec Juice | Stock "-3 + 3pc", tagged OUT. Lots: "Oldest stock sells first (FIFO). -3 + 3pc on hand." and "Remaining value ₹0". Adjust: "Current on-hand: -3 + 3pc", Full packets -3 | `stock_below_zero_reads_as_the_html_on_every_screen_and_a_manager_sees_no_cost` |
| 30 | A count below zero | In Adjust on Dec Juice: Full packets -4, Loose pieces 2, Save. Then Products, Reorder, Order Planner and Counter | "Stock adjusted ✓" and Stock "-4 + 2pc". Products: "-4 + 2pc pkt" with a "low" tag. Reorder, in red: Synthetic Lime "-22" 37 pkt, Synthetic Soda "-20" 35 pkt, Dec Juice "-4 + 2pc" 19 pkt. Order Planner: the same On Hand and Suggested. Counter: "3 items need reordering" | The same test; headless Chrome screenshots at 1280×744 and 800×1224 |
| 31 | Reports | Reports: Overview, then Daily Movement for today | Dead Stock: "No dead stock 👍". Daily Movement closing: Synthetic Lime "−22", Synthetic Soda "−20", Dec Juice "−3 + 4pc" (the same 22 pieces Stock shows as "-4 + 2pc") | The same test; screenshots |
| 32 | A receipt covers the shortage | Note bill #1's Est. Profit on Sales. Order Planner: Synthetic Lime 30, Create Purchase, save. Purchase Orders: receive the 30 | Stock: Synthetic Lime "8". Bill #1's Est. Profit is as before | `receipts_cover_some_all_and_more_than_the_shortage`; conformance and differential `selling_more_than_stock` |
| 33 | A Manager sees no cost | Owner review > Manager: Stock, Reorder, Counter | The same stock figures, with no Stock Value and no Lots. Reorder has no Best Supplier or Est. Cost | `stock_below_zero_reads_as_the_html_on_every_screen_and_a_manager_sees_no_cost`; screenshots |
| 34 | Reopening the app | After 27 to 33, force-stop and reopen | Every figure is as before | `a_projection_file_stores_stock_below_zero_and_files_from_before_load_as_they_are` |

## Features the first audit missed

Not run on Android: the emulator is not to be started on this Mac. Use a fresh install of an APK built from the commit that records [Features the first audit missed](RESULTS.md#features-the-first-audit-missed). The offline trial's seeded shop is enough. Check landscape, then portrait, each with the on-screen keyboard open while typing.

| # | Check | Steps | Expected | Covered without Android by |
| --- | --- | --- | --- | --- |
| 35 | Back closes a dialog | Suppliers: ＋ Add Supplier, press Back. Again, type a name, press Back, then Back on the question, then Discard changes. Repeat on Customers (＋ Add Customer), the Cash Book entry, Stock's Adjust and New Bill's 📦 Add Crate | With nothing typed Back closes the form. With a name typed "Discard changes?" appears; Back on it keeps editing with the name still there; Discard changes closes. Also with no box focused | `glue-behaviour.test.cjs` (Back), `esc-parity.test.cjs` (Chrome, nothing focused) |
| 36 | Back goes back a screen | Counter, Sales, open a bill (View), Close, then Back, Back | Close shows Sales; the first Back shows Counter (not the bill again); the next moves the app to the background. Reopen it from Recents: it is where it was | The Back test's walks |
| 37 | Back keeps the order cart | Order Planner: ➕ on two items. Back until the app goes to the background, then reopen | The two items are still in the cart | `glue-behaviour.test.cjs`; `MainActivity.kt` only asks the page and moves the app to the background |
| 38 | Back after another sign-in | Owner: Sales, Reports. Owner review > Manager. Press Back | The app moves to the background: the Owner's screens are not walked through | The Back test's account walk |
| 39 | A bill on WhatsApp | Sales: 💬 WA on a bill of Synthetic Customer with a mobile | The share sheet opens with the bill's picture. Where only saving works, the customer's chat opens to attach it | `glue-share.test.cjs`, `whatsapp_tests` |
| 40 | The crate builder in Edit Bill | Sales: Edit on a bill, 📦 Add Crate, build 6 Synthetic Lime pieces at ₹90, Add to Bill, Save Changes. Edit again, "✎ edit" on the crate, price 95, Add to Bill, Save | The crate is on the bill at ₹90, then ₹95; stock moves 6 pieces once only | `edit_bill_builds_a_crate_and_changes_one` |
| 41 | Order Planner typing | All products, By Supplier: type 7 in a row's Order Qty, then type in the search, clear it, switch to By Brand | The 7 stays in its row throughout; the list follows each letter typed; the box keeps the keyboard | `a_typed_quantity_survives_the_list_drawn_again`, glue live-search test |
| 42 | The top actions in portrait | Rate List in portrait | 📋 Copy, 🖨️ Print, 📄 Save PDF and 💬 WhatsApp are all visible, on two lines if needed, each with its whole text | `tablet-parity.test.cjs` (top actions) |
| 43 | A first Pcs/Packet after a Piece sale | Products: add an item with no Pcs/Packet. New Bill: Synthetic Customer, the item, Piece, rate 10, 2 pieces, loading 2. Save, Owner review, Confirm. Products: Pcs/Packet 6. Sales: open the bill, then Edit, change only the date, Save Changes | The bill reads ₹24.00 before and after, with the same picture and WhatsApp text. Stock is unchanged by the date edit | `a_bill_sold_before_the_first_pcs_per_packet_keeps_its_pack` (and its REST twin) |
| 44 | Typing over the customer | New Bill: Synthetic Customer, an item, Save Bill as Draft. Type "Synthetic Market" over the name without picking it, Save Bill as Draft. Type "Nobody Listed" over it, Save Bill as Draft. Then Sales: Edit on a bill of Synthetic Customer, type "Synthetic Market" over the name, Save Changes | The first Save puts the bill on Synthetic Market. The second is refused with "Select a connected customer." and the box still shows "Nobody Listed". Edit Bill saves the bill to Synthetic Market | `save_takes_the_customer_the_typed_name_names_or_refuses`, `a_name_typed_over_the_customer_in_edit_bill_names_the_customer_saved`, glue tests |
| 45 | A header changed after the save | Manager: New Bill, Synthetic Customer, an item, Save Bill as Draft. Change the date and press Post bill at once; Save, change the loading charge, Post bill; Save, type "Synthetic Market" over the customer, Post bill. Owner: the same with one saved crate alone on the bill and Post crate bill, then with an item and Owner review | Each Post bill and Post crate bill answers "Save the bill as a draft first."; Owner review says "Save or reopen the Manager draft first.". The totals follow the loading charge as it is typed. After Save Bill as Draft the bill posts with the new customer, date and charge | `a_header_changed_after_the_save_leaves_the_bill_unsaved_for_every_post`, glue tests ("typed just before") |
| 46 | Reopening the app | After 35 to 45, force-stop and reopen | No dialog is open; every bill, crate, quantity and figure is as before | The restart tests |
| 47 | Every page printed | In the light theme, then the dark one (Settings → Theme): Sales, View on a bill of 30 lines, 🖨️ Print, then 📄 Save PDF; Rate List, tick every item of a long list, 🖨️ Print | Every page is there: the bill's last line, Balance Due and the footer, and the list's last item. The paper is white with the bill's own colours in both themes | `print-parity.test.cjs` (Chrome), `glue-share.test.cjs` |

## HTML comparison, round 1

Not run on Android: the emulator is not to be started on this Mac. Use a fresh install of an APK built from the commit that records [HTML comparison, round 1](RESULTS.md#html-comparison-round-1). The offline trial's seeded shop is enough. Run the checks in order; bills are dated today. The figures were read off the same steps in Chrome at 800 px wide, except check 50, which was read at 1280 px. Check landscape first, then portrait, with the on-screen keyboard open while typing.

Use an APK of `7d0bd41` or later. Before it, typing could be lost and the GST form's Item box could not be tapped in portrait ([OPEN-016](OPEN.md#open-016-typing-that-is-lost-or-saved-wrong)), so run check 50 in both directions.

| # | Check | Steps | Expected | Covered without Android by |
| --- | --- | --- | --- | --- |
| 48 | A customer and a payment | Customers: ＋ Add Customer: Ravi Stores, 9876543210, Opening Balance 150, GSTIN 07abcde1234f1z5, Save. Ledger, 💵 Receive Payment: Amount 50, Note "half today", Save Payment. ✎: rename to Ravi Cold Drinks, Save. ✎, Delete | "Payment of ₹50 recorded ✓". The ledger: Opening Balance ₹150, "Payment (Cash) — half today" ₹50, ₹100. Delete answers "Ravi Cold Drinks still owes ₹100 — settle it first (Receive Payment or a bill), then delete" | `dialog-parity.test.cjs`, `second_audit_tests`, REST `customers_are_renamed_paid_and_deleted_through_rest` |
| 49 | The question, the note and the full bill | New Bill: Ravi Cold Drinks, Synthetic Lime 1. Counter, New Bill, Continue that bill. Note "back gate", Save Bill as Draft, Owner review, Review sale terms, Confirm. Then 🖨️ Print | "Draft #1 for Ravi Cold Drinks (1 item) was started but not saved." The saved bill has the shop's name and address, Bill Amount ₹120.5, Prev Balance ₹100, Balance Due ₹220.5 and "Note: back gate". The print preview shows the same page | `whatsapp_tests`, `print-parity.test.cjs` |
| 50 | A GST invoice for another state | GST Sales: ＋ New GST Invoice, pick Ravi Cold Drinks. Item Synthetic Lime, Qty 3, Rate 33.35. Save & View Invoice | The state is Delhi, 07, and locked. Invoice Total ₹100. The invoice has IGST 28.59, no CGST, and Round Off (-) 0.05 | `gst_sales/tests.rs` |
| 51 | Stock, a count and its lot | Stock: Adjust on Synthetic Soda, 44, Save. 📅 Lots. Then 🧾 Adjust Log | Columns Purchased, Sold and Fridge. Lots: "Opening stock" 40 left at ₹38, "Stock count" 4 left at ₹38, "On hand 44 pkt · FIFO value ₹1,672". Stock Value ₹5,102. The log: Synthetic Soda +4, 40 → 44 | `dec039_loose_pieces`, `adjust_log_tests` |
| 52 | A purchase order, made, edited, received and deleted | Purchase Orders: ＋ New Purchase Order: Synthetic Wholesale, Synthetic Soda 10, Save. Edit: 12, Save. Receive: 7 at rate 39. Stock. ✕ on the order, Yes, continue. Stock | "0 / 10 · 10 left", then "7 / 12 · 5 left", Partially Received. Synthetic Soda 51, Purchased 7. The question warns that stock goes back down by 7 case(s). Synthetic Soda is then 44, Purchased 0 | `po_form_tests`, `purchase_order_delete`, REST `a_purchase_order_is_deleted_through_rest` |
| 53 | An order pasted from a sheet | Reorder: ＋ New Purchase Order, 📋 Paste from Excel / Sheet, paste rows copied from a sheet app, → Parse & Fill, Save | The rows fill the form. The box names an item that is not in the product list, and a line whose rate × packets is not its total | `a_pasted_sheet_fills_the_order_form_and_says_what_it_found` |
| 54 | An order on WhatsApp | Purchase Orders: View on the order from check 53, 💬 WhatsApp. Then 📄 Save PDF / Print, and Close | The share sheet opens with "Order-PO-002.png", which shows no rate. The print page is the same order, and Close goes back to Purchase Orders | `whatsapp_tests`, `glue-share.test.cjs` |
| 55 | A Manager and purchase orders | Owner review > Manager. Purchase Orders: View, then 📥 Receive Goods | No ＋ New Purchase Order, Edit or ✕. View has Close and Receive Goods only. Receive Goods has no Rate ₹ and no Close Remaining. No cost anywhere | `view_and_receive_goods_read_as_the_htmls_for_both_roles`, `no_manager_screen_shows_a_cost` |
| 56 | A word in Hindi | With a Hindi keyboard, type a word in New Bill's Note and in a product's Item Name | Each box holds the word once, as typed | `typing-parity.test.cjs` (Chrome) |
| 57 | Dialogs and Back | In checks 48 to 53: type in a dialog and press Back, then Keep editing, then Back and Discard changes | "Discard changes?" is asked, the text stays after Keep editing, and Discard closes the dialog only | `esc-parity.test.cjs` |
| 58 | Reopening the app | After 48 to 57, force-stop and reopen | No dialog is open; every bill, order, balance and figure is as before | The restart tests |

## Typing that was lost or saved wrong

Not run on Android. Use a fresh install of an APK of `7d0bd41` or later ([record](RESULTS.md#typing-that-was-lost-or-saved-wrong)). Type at your normal speed or faster, without waiting between boxes, with the on-screen keyboard. The figures were read off the same steps in Chrome.

| # | Check | Steps | Expected | Covered without Android by |
| --- | --- | --- | --- | --- |
| 59 | Fast typing on a bill | New Bill: Synthetic Customer, pick Synthetic Lime. Without touching anything else type 6, then tap Rate ₹ and type 77 | The cursor and the keyboard are in the quantity after the pick. The line shows 6, 77.00 and ₹462.00 | `typing-parity.test.cjs` |
| 60 | A quantity that cannot be read | On that bill tap the quantity, type 2.5, Save Bill as Draft. Then type 4 and save again | "Quantity must be a positive whole number." shows above the keyboard, and the cursor is in the box with 2.5 selected. The second save says SAVED, with 4 | `glue-behaviour.test.cjs` |
| 61 | Back in Edit Bill | Post the bill. Sales, Edit: quantity 2.5, Note "back gate", then Back. Keep editing | "Discard changes?", then both boxes as typed. Save Changes answers "Each line needs a whole quantity above zero and a rate in rupees." | `sale_edit_tests` |
| 62 | A crate on a bill | New Bill: 📦 Add Crate, Synthetic Lime 2 Case, price 100, Add to Bill. On its row: 3 crates, then rate 90 | ₹300.00, then ₹270.00, without a Set button | `crate_row_live_updates_rate_and_crates_and_changed_rate_goes_to_owner_review` |

## Changes from other devices

Not run on Android. Use an APK of `79b6757` or later ([record](RESULTS.md#changes-arrive-in-the-background)), signed in to the test project as the Owner, and a second device signed in to the same project. The footer is under the menu; screens narrower than 760 px do not show it.

| # | Check | Steps | Expected | Covered without Android by |
| --- | --- | --- | --- | --- |
| 63 | The connection goes and comes back | Turn on flight mode, open Sales, wait a minute. Turn flight mode off and touch nothing | Sales opens at once. The footer says "No connection since" and the time. A few seconds after the connection is back it says "Synced" | `glue-sync.test.cjs` with a simulated event; the real event has not been seen |
| 64 | Coming back to the app | Open Customers, press Home. On the second device add a customer. Open the app again | The new customer is in the list about 3 seconds later | `glue-sync.test.cjs` |
| 65 | Typing while a change arrives | New Bill: pick a customer and an item, type a rate, and keep the keyboard open for two minutes. Meanwhile change that customer's name on the second device | The page does not jump, the keyboard stays open and every typed figure stays | `sync-parity.test.cjs` |
| 66 | A slow connection | On a weak mobile connection open five screens one after the other | Each opens at once | `held_background_pull_does_not_block_local_commands`; a server that took 6 seconds |
| 67 | Midnight | Leave the app open on an empty New Bill past midnight (or set the tablet's clock to 23:58) | Within a minute after midnight the bill has the new date. Receive Payment and a new Cash Book day have it too | `midnight_rollover_updates_today_cashbook_triggers_offline_redraw_and_empty_bill_date` |

Fixed since the 2026-12-24 run: Android's Back key no longer leaves the app from any screen (checks 35 to 38).

## Without a connection

In `8fbc208`. Use flight mode.

68. Sign in, wait for "Synced", close the app, turn flight mode on and open it. The first screen is there within a second or two, with the shop's data, and the footer says "No connection since".
69. Save a bill as a draft, then try to save a new customer. It says "No connection: nothing was saved", and the form keeps what was typed.
70. Turn flight mode off and save again. The customer is there once. The draft has not been posted by itself.
71. Set the date four days ahead with flight mode on. The app shows "Connection needed" and no shop data. "Check again" says there is still no connection. With the right date and a connection it opens by itself.
72. Do 68 as a Manager. No cost, buy rate or profit is shown.

## After the update to compact answers

In `282600e`.

73. Install it over an older build that holds data and a saved draft. Open it with a connection: the shop's data comes once in full, and the draft is still there.
74. Save a bill on another device. It appears here within a minute or on coming back to the app, and the app does not freeze while it arrives. Do it with a few thousand bills if there is a test shop of that size.

## Double taps and hidden amounts

In `545ff24`.

75. Tap Save twice quickly in Cash Book, Receive Payment and Receive Goods. Each is saved once.
76. Hide the amounts, then tap one on the Dashboard. That amount shows and no list opens; a second tap hides it.

## Noticed on the device, not changed

- **Android's Back key** left the app from Order Planner and from the PO print preview. The unsaved Order Planner cart was empty afterwards. Changed since: see checks 35 to 38.

Fixed since, and to be seen on Android with checks 2 and 3: Owner review's Paid box starts at 0 and keeps the reviewed date and amount, and Set and × sit side by side (in portrait, on the item name's line).

## Running it with less memory

- The emulator process reached 8.3 GB with `-gpu swiftshader_indirect`, and 5.2 GB just after starting with `-gpu host`. At its worst the Mac was using 30.4 of 31.7 GB of swap. Free some memory first.
- Untested idea: in the copied `config.ini`, use 1280×800 at density 160 instead of 2560×1600 at 320. The app gets the same 1280×800 layout with a quarter of the pixels.
- **Use a copy of the AVD, and never pass `-wipe-data` to the original.** Copy only `config.ini` into a scratch folder, write an `alm-trial.ini` that points to it, and set `ANDROID_AVD_HOME` to that folder. On 2026-12-24 the first two launches used the original, which deleted its saved user data.
- Use a port up to 5584. adb did not find the emulator on 5590.
- Under software rendering, `screencap` returned old frames. With `-gpu host`, `adb emu screenrecord screenshot <folder>` was current. Portrait images come out sideways: `sips -r 270`.
- Delete the old `/sdcard/u.xml` before each `uiautomator dump`. A failed dump otherwise leaves the previous screen to be read as if it were current.
