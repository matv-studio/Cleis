//! Sign in with Microsoft or Google to keep the vault in the account's own storage (D-104): the
//! code lives in `cleis-places`, shared with the phone (D-282); here, what ties it to the app.

pub use cleis_places::cloud::*;

/// The sync provider a cloud's storage is (Settings › Sync & backups).
pub trait CloudProvider {
    fn provider(self) -> crate::sync::Provider;
}

impl CloudProvider for Cloud {
    fn provider(self) -> crate::sync::Provider {
        match self {
            Cloud::Microsoft => crate::sync::Provider::OneDrive,
            Cloud::Google => crate::sync::Provider::GoogleDrive,
        }
    }
}

/// The browser's tab, once signed in, in the app's language.
pub fn set_pages() {
    cleis_places::pkce::set_pages(|| cleis_places::pkce::Pages {
        signed_in: crate::i18n::tr("Signed in. You can close this tab and go back to Cleis.")
            .to_owned(),
        refused: crate::i18n::tr("Sign-in refused. Go back to Cleis to try again.").to_owned(),
        lang: if crate::i18n::is_french() { "fr" } else { "en" }.to_owned(),
    });
}
