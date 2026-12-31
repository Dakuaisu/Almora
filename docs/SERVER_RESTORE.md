# When the server's data is lost or put back

Two cases. In both, first **switch the network off on every device** and update no app until it is done: a connected device loads what the server holds now. Do not clear the cards of waiting requests.

## A. The server is empty: fill it from a full backup

Use this when the project is gone or was made anew. It brings back bills, payments, stock, customers, purchases, GST invoices, Cash Book, Godown, crates, suppliers and settings as they were in the file.

1. Make the new project, run every migration, and make the staff accounts with their roles. Enter no shop data.
2. On the Windows PC take the newest `ALM_data.json` from the backup folder. Copy it to a USB stick first.
3. In the app, connect to the new server and sign in as the Owner. Open Settings, Backup & Restore. The card "The server holds no shop data" is there only for an empty server.
4. Choose the file. Check its date, the number of bills, sales, receivables and stock. Type FILL and press the button. Keep the app open.
5. The page then shows the file's figures beside the server's, and says whether every row is the same.
6. Switch the other devices on. Each loads the whole shop again.
7. A request that waited on a device is shown as a card. Send it if the shop does not hold it, else remove it.

Entries made after the file was written are not in it: enter them again. Not in any backup: accounts and roles, activity older than the last 200 entries, and GST numbers held back without an invoice.

## B. The server was put back from its own older backup

The devices hold a later state than the server. Without step 4 a device can go on showing rows that are gone.

1. With the network off, open Settings on every device and read "The shop's data on this device has the number …". Note the highest.
2. Put the server back from its backup in the Supabase dashboard.
3. Open the SQL editor of the project.
4. Run `select public.restart_changes_above(<the highest number>);` and note the number it returns.
5. Switch the devices on. Each loads the whole shop again.
6. Check that every device shows the same number, not lower than the returned one, and that the newest bills and the receivables agree.
7. The backup folder may hold a newer file than the server now has. It is kept until the Owner presses Save to Folder Now. If that file holds bills the server lost, enter them again before pressing it.
