//! A vault of fictitious data for the desktop runner, the captures and the tests (domains
//! `example-*.com`, as everywhere in Cleis).

use anyhow::Result;
use cleis_core::Entry;
use cleis_store::Vault;
use std::path::Path;

pub const PASSWORD: &str = "correct horse battery staple";

/// Creates the demo vault at `path`: a dozen items, some favourites, two with a 2FA key.
pub fn create(path: &Path) -> Result<()> {
    let v = Vault::create(
        path,
        PASSWORD,
        seamline_crypto::KdfParams::insecure_for_tests(),
    )?;
    let home = v.home_space();
    let items: [(&str, &str, &str, bool, bool); 12] = [
        (
            "Slack",
            "team@example-studio.com",
            "slack.example-saas.com",
            true,
            false,
        ),
        (
            "Dropbox",
            "studio@example-studio.com",
            "dropbox.example-saas.com",
            false,
            true,
        ),
        (
            "Notion",
            "team@example-studio.com",
            "notion.example-saas.com",
            true,
            false,
        ),
        (
            "GitHub",
            "lea@example-studio.com",
            "github.example-saas.com",
            true,
            true,
        ),
        (
            "Microsoft 365",
            "accounting@example-studio.com",
            "office.example-saas.com",
            false,
            false,
        ),
        (
            "Vimeo",
            "studio@example-studio.com",
            "vimeo.example-saas.com",
            false,
            false,
        ),
        (
            "Figma",
            "lea@example-studio.com",
            "figma.example-saas.com",
            false,
            false,
        ),
        (
            "Frame.io",
            "post@example-studio.com",
            "frame.example-saas.com",
            false,
            false,
        ),
        (
            "Adobe",
            "lea@example-studio.com",
            "adobe.example-saas.com",
            false,
            false,
        ),
        ("Bank", "990012345", "bank.example-bank.com", false, false),
        ("Wi-Fi studio", "", "", false, false),
        (
            "Zoom",
            "studio@example-studio.com",
            "zoom.example-saas.com",
            false,
            false,
        ),
    ];
    for (i, (name, user, site, fav, totp)) in items.into_iter().enumerate() {
        let mut e = Entry::new(home, name);
        e.username = user.into();
        e.password = format!("Demo-{i:02}-example-pass");
        if !site.is_empty() {
            e.urls = vec![format!("https://{site}")];
        }
        e.favorite = fav;
        if totp {
            e.totp = cleis_core::totp::Totp::from_base32("JBSWY3DPEHPK3PXP").ok();
        }
        v.put_entry(&e)?;
    }
    Ok(())
}
