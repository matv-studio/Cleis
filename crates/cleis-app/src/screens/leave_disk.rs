//! Mockup 91 (8), S-13: an organization reached on a server, joined with nothing of it on this
//! computer, is kept in memory only (it comes back from the server at each start).
//!
//! 22/12/2026 (user's request: colleagues stuck on "Moving local data to server", its folders
//! could not be erased): the move of an organization already kept in the vault file is gone.
//! Such an organization stays in the file, synced as before; nothing of it is erased here.

use crate::app::Session;

/// Before a sync of `key`: an organization on a server with nothing of it in the vault file is
/// kept in memory; one already in the file stays there.
pub fn before_sync(s: &mut Session, key: &str) {
    let Some(o) = s.org.as_ref() else { return };
    if o.m.in_folder() || s.vault.is_volatile_org(key) {
        return;
    }
    if let Ok(0) = s.vault.org_spaces_on_disk(key) {
        s.vault.set_volatile(key);
    }
}
