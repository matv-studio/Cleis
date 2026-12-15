//! GPUI's platform on Android, for the phone app (D-282): an `ANativeActivity`, touch and
//! keyboard input, wgpu (Vulkan) through `gpui_wgpu`, an `ALooper` run loop.
//!
//! Adapted from gpui-mobile 0.1.0 (Balamurali Pandranki, <https://github.com/itsbalamurali/gpui-mobile>),
//! taken under its Apache-2.0 licence (it is offered as GPL-3.0-or-later OR AGPL-3.0-or-later
//! OR Apache-2.0), and ported from Zed's `gpui` / `gpui_wgpu` to the `gpui-pre` 0.3.14 snapshot
//! that Cleis builds on. See `THIRD_PARTY.md`.
//!
//! Empty on every other system, so the workspace builds everywhere.
//!
//! The whole crate is a platform layer (NDK, JNI, raw window handles): `unsafe` is allowed here,
//! as in the platform modules of `cleis-autofill` (D-52).
#![allow(unsafe_code)]
// `c_char` is `u8` on arm64 and `i8` on x86_64: the casts of C strings for JNI are needed on one
// and redundant on the other.
#![allow(clippy::unnecessary_cast)]

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "android")]
pub mod momentum;

#[cfg(target_os = "android")]
pub use android::current_platform;
