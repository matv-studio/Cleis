//! Windows: Win32 for the window in front, UI Automation for fields and browser addresses.
//!
//! The only `unsafe` in Cleis outside its dependencies (D-52): plain Win32 calls with
//! buffers owned here; each block says what it relies on.
#![allow(unsafe_code)]

#[path = "windows_clip.rs"]
mod clip;
pub use clip::copy_once;

use super::keyboard::Keyboard;
use crate::{Driver, FillError, Foreground, WindowRef};
use cleis_core::autofill::{Context, Focus, Key};
use cleis_core::settings::TypingSpeed;
use std::time::{Duration, Instant};
use uiautomation::patterns::UIValuePattern;
use uiautomation::types::{ControlType, Handle, TreeScope, UIProperty};
use uiautomation::variants::Variant;
use uiautomation::{UIAutomation, UIElement};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_F22, VK_LWIN, VK_MENU, VK_RWIN,
    VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, SW_HIDE,
    SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
};
use windows::core::PWSTR;

fn hwnd(w: WindowRef) -> HWND {
    HWND(w.0 as usize as *mut core::ffi::c_void)
}

fn front() -> HWND {
    // SAFETY: no arguments; returns a handle value (possibly null), never dereferenced here.
    unsafe { GetForegroundWindow() }
}

/// Full path of the program that owns `pid`.
fn program_path(pid: u32) -> Option<String> {
    // SAFETY: OpenProcess only reads its arguments; the handle is closed below on every path.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` is valid for `len` UTF-16 units and outlives the call; `len` is updated
    // to the number of units written.
    let ok = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    }
    .is_ok();
    // SAFETY: `process` came from OpenProcess above and is closed once.
    let _ = unsafe { CloseHandle(process) };
    ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

fn title(h: HWND) -> String {
    let mut buf = [0u16; 512];
    // SAFETY: the slice is valid for its length; the function writes at most that many units.
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn foreground() -> Option<Foreground> {
    let h = front();
    if h.is_invalid() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: `pid` is a valid u32 the call writes into.
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    let path = program_path(pid).unwrap_or_default();
    let file = path.rsplit(['\\', '/']).next().unwrap_or("").to_owned();
    let app_name = file
        .rsplit_once('.')
        .map_or(file.as_str(), |(stem, _)| stem)
        .to_owned();
    // SAFETY: plain call on a window handle; returns a monitor handle value.
    let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    Some(Foreground {
        window: WindowRef(h.0 as usize as u64),
        monitor: (!monitor.is_invalid()).then_some(monitor.0 as usize as u64),
        context: Context {
            program: file.to_ascii_lowercase(),
            app_name,
            title: title(h),
            url: None,
        },
    })
}

fn automation() -> Option<UIAutomation> {
    // Each fill runs on its own thread: initialise COM there (multithreaded apartment).
    UIAutomation::new().ok()
}

/// First edit box of a browser window: the address bar in Chrome, Edge, Brave, Vivaldi,
/// Opera and Firefox, which all place it before the page in their accessibility tree.
pub fn browser_url(w: WindowRef) -> Option<String> {
    let ua = automation()?;
    let root = ua.element_from_handle(Handle::from(w.0 as isize)).ok()?;
    let bar = ua
        .create_matcher()
        .from(root)
        .control_type(ControlType::Edit)
        .depth(16)
        .timeout(600)
        .find_first()
        .ok()?;
    let v = bar.get_pattern::<UIValuePattern>().ok()?.get_value().ok()?;
    let v = v.trim().to_owned();
    (!v.is_empty()).then_some(v)
}

fn wait_front(h: HWND, max: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < max {
        if front() == h {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    front() == h
}

/// Brings `w` in front. Windows only lets the process that has the foreground hand it over;
/// when the first request is refused, a simulated Alt press (the method GPUI itself uses)
/// counts as input and the second one goes through.
pub fn activate(w: WindowRef) -> Result<(), FillError> {
    let h = hwnd(w);
    // SAFETY: plain calls on a window handle; Windows checks it and fails on a stale one.
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return Err(FillError::WindowGone);
        }
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
    if wait_front(h, Duration::from_millis(300)) {
        return Ok(());
    }
    crate::log("activate: refused, retrying after a dummy F22 key press");
    // Windows lets a process take the foreground after it received the last input event. A
    // simulated Alt (the usual trick, also in GPUI) is delivered to the app in front, which then
    // shows its access keys and keeps the keyboard: letters typed next open its menus. F22 has
    // no meaning on usual keyboards and apps, as in Chromium's `ForegroundHelper`.
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_F22,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    // SAFETY: `inputs` is a valid array of INPUT structures for the duration of the call.
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        let _ = SetForegroundWindow(h);
    }
    if wait_front(h, Duration::from_millis(800)) {
        Ok(())
    } else {
        Err(FillError::CannotActivate)
    }
}

pub fn accessibility_allowed() -> bool {
    true
}

pub fn request_accessibility() -> bool {
    true
}

/// Sends an unassigned key (0xE8) while Alt or Windows is still held after a shortcut, so their
/// release is not taken as a lone press (menu keys of the app in front, Start menu). Same idea
/// as AutoHotkey's `A_MenuMaskKey`.
pub fn mask_menu_key() {
    let down = |vk: VIRTUAL_KEY| {
        // SAFETY: reads the asynchronous key state; no pointers involved.
        (unsafe { GetAsyncKeyState(i32::from(vk.0)) }) as u16 & 0x8000 != 0
    };
    if ![VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(down) {
        return;
    }
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0xE8),
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    // SAFETY: `inputs` is a valid array of INPUT structures for the duration of the call.
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Waits until Ctrl, Shift, Alt and Windows are up: typing while the shortcut's keys are
/// still held would turn characters into shortcuts.
pub fn wait_modifiers_released(max: Duration) {
    let start = Instant::now();
    let held = || {
        [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
            .iter()
            // SAFETY: reads the asynchronous key state; no pointers involved.
            .any(|vk| unsafe { GetAsyncKeyState(i32::from(vk.0)) } as u16 & 0x8000 != 0)
    };
    while held() && start.elapsed() < max {
        std::thread::sleep(Duration::from_millis(15));
    }
}

pub struct SystemDriver {
    window: HWND,
    kb: Keyboard,
    ua: Option<UIAutomation>,
}

impl SystemDriver {
    pub fn new(w: WindowRef) -> Result<Self, FillError> {
        Ok(Self {
            window: hwnd(w),
            kb: Keyboard::new()?,
            ua: automation(),
        })
    }

    fn focused(&self) -> Option<UIElement> {
        self.ua.as_ref()?.get_focused_element().ok()
    }

    /// The window's password fields that a person can see and type into: `None` when UI
    /// Automation cannot search the window.
    fn password_fields(&self) -> Option<Vec<UIElement>> {
        let ua = self.ua.as_ref()?;
        let root = ua
            .element_from_handle(Handle::from(self.window.0 as isize))
            .ok()?;
        let password = ua
            .create_property_condition(UIProperty::IsPassword, Variant::from(true), None)
            .ok()?;
        let found = root.find_all(TreeScope::Descendants, &password).ok()?;
        Some(
            found
                .into_iter()
                .filter(|e| {
                    !e.is_offscreen().unwrap_or(false)
                        && e.is_enabled().unwrap_or(true)
                        && e.get_bounding_rectangle()
                            .is_ok_and(|r| r.get_width() > 0 && r.get_height() > 0)
                })
                .collect(),
        )
    }
}

/// Frameworks whose edit boxes take a value set through UI Automation as if typed. Web pages
/// (Chrome, Firefox) do not always see such a change, so they are typed into.
const NATIVE: [&str; 4] = ["Win32", "WinForm", "WPF", "XAML"];

impl Driver for SystemDriver {
    fn still_target(&mut self) -> Result<bool, FillError> {
        Ok(front() == self.window)
    }

    fn focus(&mut self) -> Focus {
        let Some(e) = self.focused() else {
            return Focus::Unknown;
        };
        let Ok(kind) = e.get_control_type() else {
            return Focus::Unknown;
        };
        if !matches!(
            kind,
            ControlType::Edit | ControlType::ComboBox | ControlType::Document
        ) {
            // Controls where typed letters act as shortcuts or choices: never typed into.
            // A pane, window or custom element may be a text box drawn by the app itself
            // (no accessibility): unknown, the plan types as usual.
            let not_text = matches!(
                kind,
                ControlType::Button
                    | ControlType::SplitButton
                    | ControlType::MenuItem
                    | ControlType::Menu
                    | ControlType::MenuBar
                    | ControlType::List
                    | ControlType::ListItem
                    | ControlType::Tree
                    | ControlType::TreeItem
                    | ControlType::Tab
                    | ControlType::TabItem
                    | ControlType::CheckBox
                    | ControlType::RadioButton
                    | ControlType::Hyperlink
                    | ControlType::ToolBar
                    | ControlType::Slider
                    | ControlType::ScrollBar
            );
            crate::log(&format!("focus: control {kind:?}"));
            return if not_text {
                Focus::Other
            } else {
                Focus::Unknown
            };
        }
        if e.is_password().unwrap_or(false) {
            return Focus::Password;
        }
        match e
            .get_pattern::<UIValuePattern>()
            .and_then(|p| p.get_value())
        {
            Ok(v) if v.is_empty() => Focus::EmptyText,
            Ok(_) => Focus::Text,
            Err(_) => Focus::Unknown,
        }
    }

    fn set_value(&mut self, value: &str) -> bool {
        let Some(e) = self.focused() else {
            return false;
        };
        let framework = e.get_framework_id().unwrap_or_default();
        let native = NATIVE.iter().any(|n| framework.eq_ignore_ascii_case(n));
        crate::log(&format!(
            "set_value: framework {framework:?}, native {native}"
        ));
        if !native {
            return false;
        }
        let Ok(p) = e.get_pattern::<UIValuePattern>() else {
            return false;
        };
        if p.is_readonly().unwrap_or(true) {
            return false;
        }
        p.set_value(value).is_ok()
    }

    fn type_text(&mut self, v: &str, s: TypingSpeed) -> Result<(), FillError> {
        self.kb.type_text(v, s)
    }

    fn press(&mut self, k: Key) -> Result<(), FillError> {
        self.kb.press(k)
    }

    fn paste(&mut self, v: &str) -> Result<(), FillError> {
        self.kb.paste(v)
    }

    fn pause(&mut self, d: Duration) {
        std::thread::sleep(d);
    }

    fn focus_password_field(&mut self) -> Option<bool> {
        let fields = self.password_fields()?;
        crate::log(&format!("password fields: {}", fields.len()));
        let Some(field) = fields.first() else {
            return Some(false);
        };
        if field.set_focus().is_err() {
            return None;
        }
        // The page may take a moment to move its focus there.
        for _ in 0..10 {
            if self.focus() == Focus::Password {
                return Some(true);
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        crate::log("password field: focus not taken");
        None
    }
}

pub fn set_window_visible(w: WindowRef, visible: bool) {
    let h = hwnd(w);
    // SAFETY: plain call on a window handle; Windows checks it and fails on a stale one.
    unsafe {
        let _ = ShowWindow(h, if visible { SW_SHOW } else { SW_HIDE });
    }
    if visible {
        let _ = activate(w);
    }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn set_open_at_login(on: bool, exe: &std::path::Path, args: &[&str]) -> Result<(), String> {
    let key = windows_registry::CURRENT_USER
        .create(RUN_KEY)
        .map_err(|e| e.to_string())?;
    if on {
        let mut cmd = format!("\"{}\"", exe.display());
        for a in args {
            cmd.push(' ');
            cmd.push_str(a);
        }
        key.set_string("Cleis", cmd).map_err(|e| e.to_string())
    } else {
        match key.remove_value("Cleis") {
            // Already absent.
            Err(e) if e.code() == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND.to_hresult() => {
                Ok(())
            }
            r => r.map_err(|e| e.to_string()),
        }
    }
}

// ---------- Opening Cleis (D-76) ----------
// Windows Hello as KeePassXC does it: a key pair of the Windows Hello key store (the TPM when
// there is one) signs a random challenge kept by Cleis; only the user, through the Windows Hello
// prompt, gets the signature, whose hash seals the vault on this computer. RSA PKCS#1 v1.5
// signatures are deterministic, so the same challenge always gives the same key.

/// Whether Windows Hello is set up for this Windows account.
/// Windows Hello decides itself between face, fingerprint and PIN.
pub fn hello_biometric() -> bool {
    hello_available()
}

pub fn hello_available() -> bool {
    windows::Security::Credentials::KeyCredentialManager::IsSupportedAsync()
        .and_then(|op| op.join())
        .unwrap_or(false)
}

/// The Windows Hello prompt (behind the app's window, or behind the app being filled when Cleis
/// asks from the background: a Windows fault, also handled by Chromium's
/// `HelloDialogForegrounder`): brought to the front as soon as it appears, with the F22 key that
/// lets a background process take the foreground (as `activate`), for a few seconds.
fn raise_hello_prompt() {
    std::thread::spawn(|| {
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            // SAFETY: plain window lookups by class name; the handle is only passed back.
            let found = unsafe {
                FindWindowW(windows::core::w!("Credential Dialog Xaml Host"), None)
                    .ok()
                    .filter(|w| !w.is_invalid())
            };
            if let Some(w) = found {
                let _ = activate(WindowRef(w.0 as usize as u64));
                return;
            }
        }
    });
}

/// Signs `challenge` with the Windows Hello key `name` (made the first time), after the prompt.
pub fn hello_sign(name: &str, challenge: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Security::Credentials::{
        KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus,
    };
    use windows::Security::Cryptography::CryptographicBuffer;
    let name = windows::core::HSTRING::from(name);
    raise_hello_prompt();
    let created =
        KeyCredentialManager::RequestCreateAsync(&name, KeyCredentialCreationOption::FailIfExists)
            .and_then(|op| op.join())
            .map_err(|e| e.to_string())?;
    let credential = match created.Status().map_err(|e| e.to_string())? {
        KeyCredentialStatus::Success => created.Credential(),
        KeyCredentialStatus::CredentialAlreadyExists => KeyCredentialManager::OpenAsync(&name)
            .and_then(|op| op.join())
            .and_then(|r| r.Credential()),
        KeyCredentialStatus::UserCanceled => return Err("Canceled".into()),
        _ => return Err("Windows Hello is not available".into()),
    }
    .map_err(|e| e.to_string())?;
    raise_hello_prompt();
    let data = CryptographicBuffer::CreateFromByteArray(challenge).map_err(|e| e.to_string())?;
    let signed = credential
        .RequestSignAsync(&data)
        .and_then(|op| op.join())
        .map_err(|e| e.to_string())?;
    match signed.Status().map_err(|e| e.to_string())? {
        KeyCredentialStatus::Success => {}
        KeyCredentialStatus::UserCanceled => return Err("Canceled".into()),
        _ => return Err("Windows Hello refused".into()),
    }
    let buffer = signed.Result().map_err(|e| e.to_string())?;
    let mut out = windows::core::Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(&buffer, &mut out).map_err(|e| e.to_string())?;
    Ok(out.to_vec())
}

/// Windows Hello not set up (09/12/2026, as macOS asks the Mac's password without Touch ID):
/// Windows' own credential prompt, for the account signed in, then its password checked by a
/// logon that is closed at once. Blocks until the prompt closes.
///
/// 15/12/2026: without `CREDUIWIN_GENERIC` the prompt shows the signed-in account's tile and
/// asks its password only (with it, a user name box came up empty and had to be typed).
pub fn account_password_check(caption: &str, message: &str) -> Result<(), String> {
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE};
    use windows::Win32::Security::Credentials::{
        CRED_PACK_PROTECTED_CREDENTIALS, CREDUI_INFOW, CREDUIWIN_ENUMERATE_CURRENT_USER,
        CredUIPromptForWindowsCredentialsW, CredUnPackAuthenticationBufferW,
    };
    use windows::Win32::Security::{
        LOGON32_LOGON_INTERACTIVE, LOGON32_PROVIDER_DEFAULT, LogonUserW,
    };
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    let caption = HSTRING::from(caption);
    let message = HSTRING::from(message);
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        pszCaptionText: PCWSTR(caption.as_ptr()),
        pszMessageText: PCWSTR(message.as_ptr()),
        ..Default::default()
    };
    let mut error = 0u32;
    for _ in 0..3 {
        let mut package = 0u32;
        let mut out: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut out_len = 0u32;
        raise_password_prompt();
        // SAFETY: `info` and its strings live for the call; Windows allocates `out`
        // (CoTaskMemAlloc), freed below once read.
        let r = unsafe {
            CredUIPromptForWindowsCredentialsW(
                Some(&info),
                error,
                &mut package,
                None,
                0,
                &mut out,
                &mut out_len,
                None,
                CREDUIWIN_ENUMERATE_CURRENT_USER,
            )
        };
        if r == ERROR_CANCELLED.0 {
            return Err("Canceled".into());
        }
        if r != 0 || out.is_null() {
            return Err(format!("Windows could not ask the password ({r})"));
        }
        let mut user = [0u16; 514];
        let mut domain = [0u16; 338];
        let mut password = zeroize::Zeroizing::new([0u16; 514]);
        let (mut nu, mut nd, mut np) = (user.len() as u32, domain.len() as u32, 514u32);
        // SAFETY: `out` holds `out_len` bytes from the prompt; the buffers are as long as said.
        let unpacked = unsafe {
            CredUnPackAuthenticationBufferW(
                CRED_PACK_PROTECTED_CREDENTIALS,
                out,
                out_len,
                Some(PWSTR(user.as_mut_ptr())),
                &mut nu,
                Some(PWSTR(domain.as_mut_ptr())),
                Some(&mut nd),
                Some(PWSTR(password.as_mut_ptr())),
                &mut np,
            )
        };
        // SAFETY: the buffer came from the prompt; wiped before it is given back.
        unsafe {
            std::ptr::write_bytes(out as *mut u8, 0, out_len as usize);
            CoTaskMemFree(Some(out));
        }
        unpacked.map_err(|e| e.to_string())?;
        let text = |b: &[u16]| {
            let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
            String::from_utf16_lossy(&b[..n])
        };
        let (name, dom) = (text(&user), text(&domain));
        // "DOMAIN\name" or "MicrosoftAccount\name@example.com" in the user name, or a UPN.
        let (name, dom) = match (dom.is_empty(), name.split_once('\\')) {
            (true, Some((d, n))) => (n.to_owned(), d.to_owned()),
            _ => (name, dom),
        };
        let mut tries: Vec<(String, Option<String>)> = Vec::new();
        if dom.eq_ignore_ascii_case("MicrosoftAccount") || (dom.is_empty() && name.contains('@')) {
            tries.push((name.clone(), None));
        }
        tries.push((
            name.clone(),
            Some(if dom.is_empty() { ".".into() } else { dom }),
        ));
        let ok = tries.into_iter().any(|(n, d)| {
            let mut token = HANDLE::default();
            let n = HSTRING::from(n);
            let d = d.map(HSTRING::from);
            // SAFETY: the strings live for the call; the token, if any, is closed at once.
            let r = unsafe {
                LogonUserW(
                    &n,
                    d.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
                    PCWSTR(password.as_ptr()),
                    LOGON32_LOGON_INTERACTIVE,
                    LOGON32_PROVIDER_DEFAULT,
                    &mut token,
                )
            };
            if r.is_ok() {
                unsafe {
                    let _ = CloseHandle(token);
                }
                true
            } else {
                false
            }
        });
        if ok {
            return Ok(());
        }
        // ERROR_LOGON_FAILURE: the prompt again, with Windows' own "wrong password" line.
        error = 1326;
    }
    Err("Wrong password".into())
}

/// The credential prompt brought to the front, as the Windows Hello one.
fn raise_password_prompt() {
    std::thread::spawn(|| {
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            // SAFETY: plain window lookups by class name; the handle is only passed back.
            let found = unsafe {
                FindWindowW(windows::core::w!("Credential Dialog Xaml Host"), None)
                    .ok()
                    .filter(|w| !w.is_invalid())
            };
            if let Some(w) = found {
                let _ = activate(WindowRef(w.0 as usize as u64));
                return;
            }
        }
    });
}

fn blob(data: &[u8]) -> windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
    windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    }
}

/// Copies and frees a blob returned by DPAPI.
fn take(out: windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB) -> Vec<u8> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    // SAFETY: DPAPI filled `out` with `cbData` bytes it allocated with LocalAlloc.
    unsafe {
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as *mut core::ffi::c_void)));
        v
    }
}

/// "Nothing": the key sealed by DPAPI for this Windows account (any program it runs reads it).
pub fn protect(secret: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Security::Cryptography::{CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData};
    let input = blob(secret);
    let mut out = Default::default();
    // SAFETY: the input blob points at `secret`, alive for the call; DPAPI allocates `out`.
    unsafe {
        CryptProtectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    }
    .map_err(|e| e.to_string())?;
    Ok(take(out))
}

pub fn unprotect(stored: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Security::Cryptography::{CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData};
    let input = blob(stored);
    let mut out = Default::default();
    // SAFETY: as in `protect`.
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    }
    .map_err(|e| e.to_string())?;
    Ok(take(out))
}

/// Windows "Show animations in Windows" (Settings › Accessibility › Visual effects).
pub fn animations_enabled() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut on = windows::core::BOOL(1);
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL at the pointer given.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut _ as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

/// The program Windows opens `mailto:` links with (Settings › Apps › Default apps › MAILTO):
/// its ProgId as the user chose it (`UserChoiceLatest` since Windows 11 24H2, else
/// `UserChoice`), `None` when none was chosen.
pub fn mail_handler() -> Option<String> {
    let base = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\mailto";
    ["UserChoiceLatest", "UserChoice"].iter().find_map(|k| {
        windows_registry::CURRENT_USER
            .open(format!("{base}\\{k}"))
            .ok()?
            .get_string("ProgId")
            .ok()
            .filter(|p| !p.is_empty())
    })
}

/// Only the Mac needs to let a window go first.
pub fn retire_view(_: usize) {}

/// The program in front (Quick Access's check on a Mac; here from the window in front).
pub fn front_program() -> Option<String> {
    foreground().map(|f| f.context.program)
}

/// D-300: to the Recycle Bin, without a question or a progress window (`SHFileOperationW`,
/// `FOF_ALLOWUNDO`).
pub fn recycle(path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NO_UI, SHFILEOPSTRUCTW, SHFileOperationW,
    };
    // The list of paths ends with two NULs.
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NO_UI.0) as u16,
        ..Default::default()
    };
    // SAFETY: `op` and the buffer it points to live through the call; no window is given.
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 {
        return Err(format!("Recycle Bin: error {r}"));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return Err("Recycle Bin: stopped".into());
    }
    Ok(())
}
