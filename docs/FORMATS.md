# Formats shared with Reelin (D-251)

Reelin is another app of the same organization: it reads and writes some of Cleis's records on
the same server, sealed with the same space keys. These formats do not change without notice.

| Kind | Type (cleis-core) | Read by Reelin | Written by Reelin |
| --- | --- | --- | --- |
| `contact` | `Contact` (with `billing: ContactBilling`) | yes | yes |
| `clabel` | `contact::SharedLabels` | yes | no |
| `bset`, `brates`, `bcosts` | `billing::Settings`, `Rates`, `Costs` | yes | yes |
| `bquote`, `binvoice`, `bpurchase` | `billing::Quote`, `Invoice`, `Purchase` | yes | yes |
| `bproj`, `bshared`, `bspace` | `billing::ProjectBill`, `Shared`, `Marker` | yes | yes |
| `r.…` | Reelin's own | yes | yes (Cleis ignores them) |

Rules:

- A field is only added with `#[serde(default)]` (and `skip_serializing_if` when it is
  empty), never renamed or removed; a meaning never changes.
- `crates/cleis-core/tests/formats.rs` reads each fixture of `crates/cleis-core/tests/formats/`
  into its type and writes it again: it fails when a format changes. When the change is
  meant, regenerate the fixtures (`cargo test -p cleis-app --test e2e write_format_fixtures --
  --ignored`), write the change below with the version, and tell Reelin.
- Reelin's kinds are `r.` followed by 1 to 32 lower-case letters or `_`
  (`cleis_core::is_record_kind`); Reelin's spaces carry `SpaceInfo::app = Some("reelin")` and
  Cleis lists them nowhere.
- Numbers that must never repeat (invoices, projects) come from the server:
  `POST /v1/counter` with `{ "name": "…", "floor": n }` answers `{ "value": n }`.

## Changes

- 0.4.6: formats frozen; `SpaceInfo::app` and `/v1/counter` added.
- 0.4.7 (14/12/2026): contact types retired. `Contact::ctype` removed (it was never written
  when empty); `Contact::field_defs` added (`[{ "id", "name", "kind" }]`, the definitions of
  the custom fields the contact fills, written with it). `ctype` records are no longer
  written nor read (Cleis reads them once to keep their fields; the server still accepts the
  kind for older apps).
- 0.4.7 (14/12/2026, D-260): `Contact::trades` added (a list of words, what the person
  does, apart from `labels`; absent when empty). The organization's colours of a trade are
  kept in the same `clabel` record as the labels', under the key `trade:<name>`.
- 0.4.7 (14/12/2026, D-259): `Preferences::health_ignored` added (by item id:
  `{ "kinds": [ "weak" | "reused" | "old" | "leaked" | "all" ], "password_at": n }`).
