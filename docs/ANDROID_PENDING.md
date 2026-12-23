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

## Noticed on the device, not changed

- **Paid box:** on Owner review, "Paid in cash (₹)" goes back to 20.00 after "Review sale terms". The bill still posted with the ₹60.00 that was typed, but pressing Review again would use 20.00.
- **Android's Back key** left the app from Order Planner and from the PO print preview. The unsaved Order Planner cart was empty afterwards.
- **Set and ×** sit one above the other on a tablet, because their column is narrower than two 48 px buttons. Nothing is cut off, but each bill line is about 100 px tall.

## Running it with less memory

- The emulator process reached 8.3 GB with `-gpu swiftshader_indirect`, and 5.2 GB just after starting with `-gpu host`. At its worst the Mac was using 30.4 of 31.7 GB of swap. Free some memory first.
- Untested idea: in the copied `config.ini`, use 1280×800 at density 160 instead of 2560×1600 at 320. The app gets the same 1280×800 layout with a quarter of the pixels.
- **Use a copy of the AVD, and never pass `-wipe-data` to the original.** Copy only `config.ini` into a scratch folder, write an `alm-trial.ini` that points to it, and set `ANDROID_AVD_HOME` to that folder. On 2026-12-24 the first two launches used the original, which deleted its saved user data.
- Use a port up to 5584. adb did not find the emulator on 5590.
- Under software rendering, `screencap` returned old frames. With `-gpu host`, `adb emu screenrecord screenshot <folder>` was current. Portrait images come out sideways: `sips -r 270`.
- Delete the old `/sdcard/u.xml` before each `uiautomator dump`. A failed dump otherwise leaves the previous screen to be read as if it were current.
