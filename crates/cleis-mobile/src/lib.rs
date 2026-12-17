//! Cleis on a phone and a tablet (D-282). The screens are GPUI views, as on the desktop; while
//! they are developed they run in a desktop window of a phone's size (`cleis-mobile`), and on a
//! phone through GPUI's platform for it (iOS: `gpui-pre-ios`; Android: `cleis-android`).

pub mod admin;
pub mod app;
pub mod assets;
pub mod bio;
pub mod calendar;
pub mod conflict;
pub mod contacts;
pub mod demo;
pub mod edit;
pub mod health;
pub mod i18n;
pub mod item;
pub mod join;
pub mod kept;
pub mod library;
pub mod native;
pub mod native_calls;
pub mod org;
pub mod pairing;
pub mod phone;
pub mod phone_book;
pub mod places;
pub mod scan;
pub mod settings;
pub mod swipe;
pub mod team;
pub mod theme;
pub mod ui;
pub mod work_form;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod ios;
