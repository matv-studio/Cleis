//! A vault of fictitious data for the desktop runner, the captures and the tests (domains
//! `example-*.com`, as everywhere in Cleis).

use anyhow::Result;
use cleis_core::contact::{Address, ContactKind, Labeled};
use cleis_core::{Contact, Entry};
use cleis_store::Vault;
use std::path::Path;

pub const PASSWORD: &str = "correct horse battery staple";

/// Creates the demo vault at `path`: a dozen items, some favourites, two with a 2FA key; eight
/// contacts, one linked to an item (78c).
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
    contacts(&v)?;
    Ok(())
}

/// The contacts of mockup 78c and a few more (numbers in `99 00`, domains `example-*.com`).
fn contacts(v: &Vault) -> Result<()> {
    let space = v
        .spaces()?
        .into_iter()
        .find(|s| s.for_contacts)
        .map(|s| s.id)
        .unwrap_or_else(|| v.home_space());
    let dropbox = v
        .entries()?
        .into_iter()
        .find(|e| e.name == "Dropbox")
        .map(|e| e.id);
    // Given, family, company, job, phone, e-mail, label, favourite.
    type Person<'a> = (
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        bool,
    );
    let people: [Person; 7] = [
        (
            "Anouk",
            "Bellamy",
            "Example Films",
            "Producer",
            "+33 6 99 00 41 07",
            "anouk@example-films.com",
            "Client",
            true,
        ),
        (
            "Arno",
            "Elden",
            "Example Light",
            "Gaffer",
            "+33 6 99 00 58 21",
            "",
            "Supplier",
            false,
        ),
        (
            "Clara",
            "Fontaine",
            "Example Print",
            "Account manager",
            "+33 6 99 00 12 34",
            "clara@example-print.com",
            "Supplier",
            true,
        ),
        (
            "Gilles",
            "Marchand",
            "",
            "Colorist",
            "+33 6 99 00 77 10",
            "gilles@example-mail.com",
            "",
            false,
        ),
        (
            "Hugo",
            "Laurent",
            "Example Studio",
            "Editor",
            "+33 6 99 00 30 62",
            "hugo@example-studio.com",
            "",
            false,
        ),
        (
            "Léa",
            "Martin",
            "Example Studio",
            "Producer",
            "+33 6 99 00 28 45",
            "lea@example-studio.com",
            "",
            false,
        ),
        (
            "Nadia",
            "Petit",
            "Example Agency",
            "Art director",
            "",
            "nadia@example-agency.com",
            "Client",
            false,
        ),
    ];
    for (given, family, company, job, phone, mail, label, fav) in people {
        let mut c = Contact::person(space, given, family);
        c.company = company.into();
        c.job_title = job.into();
        if !phone.is_empty() {
            c.phones.push(Labeled::new("Mobile", phone.into()));
        }
        if !mail.is_empty() {
            c.emails.push(Labeled::new("Work", mail.into()));
        }
        if !label.is_empty() {
            c.labels.insert(label.into());
        }
        c.favorite = fav;
        if given == "Clara" {
            c.addresses.push(Labeled::new(
                "Work",
                Address::parse_line("12 Example Street, 69002 Lyon"),
            ));
            c.linked_entries.extend(dropbox);
        }
        v.put_contact(&c)?;
    }
    let mut bank = Contact::new(space);
    bank.kind = ContactKind::Organization;
    bank.company = "Example Bank".into();
    bank.emails
        .push(Labeled::new("Accounts", "accounts@example-bank.com".into()));
    v.put_contact(&bank)?;
    Ok(())
}
