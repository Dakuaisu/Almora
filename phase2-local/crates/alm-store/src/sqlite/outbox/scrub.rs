use super::{DraftStorageError, Outbox};

impl Outbox {
    /// Removes resolved payloads while retaining request IDs, statuses and numbering.
    ///
    /// A cleanup failure after the transaction commits leaves rows scrubbed; callers must retry
    /// to finish removing old bytes from the database and WAL.
    ///
    /// # Errors
    /// Fails on storage errors or when a WAL checkpoint is blocked by another connection.
    pub fn scrub_resolved(&mut self) -> Result<(), DraftStorageError> {
        self.store.conn.pragma_update(None, "secure_delete", true)?;
        let tx = self.store.begin()?;
        tx.execute(
            "UPDATE confirmation_outbox SET intent = '-', outcome = NULL
             WHERE status IN ('confirmed', 'rejected')",
            [],
        )?;
        tx.commit()?;

        checkpoint(&self.store.conn)?;
        self.store.conn.execute_batch("VACUUM;")?;
        checkpoint(&self.store.conn)
    }

    /// Removes the payloads of resolved requests whose text starts with `start`: one that holds a
    /// whole shop would be read again with every later request.
    ///
    /// # Errors
    /// Fails on storage errors.
    pub fn scrub_resolved_of(&mut self, start: &str) -> Result<(), DraftStorageError> {
        let tx = self.store.begin()?;
        tx.execute(
            "UPDATE confirmation_outbox SET intent = '-'
             WHERE status IN ('confirmed', 'rejected') AND substr(intent, 1, length(?1)) = ?1",
            [start],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn checkpoint(conn: &rusqlite::Connection) -> Result<(), DraftStorageError> {
    let busy: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
    if busy != 0 {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            Some("outbox WAL checkpoint is busy".into()),
        )
        .into());
    }
    Ok(())
}
