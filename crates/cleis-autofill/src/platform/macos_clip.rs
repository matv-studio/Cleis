//! D-177: text given to the first paste only (macOS). The pasteboard holds a promised item:
//! AppKit asks this provider for the text when an app pastes it
//! (`pasteboard:item:provideDataForType:`); the text is handed over, then the pasteboard is
//! cleared a moment later if nothing else was copied since. The item is marked concealed so
//! that clipboard managers leave it out (nspasteboard.org).
//!
//! References: Apple, `NSPasteboardItemDataProvider` and "Pasteboard Programming Guide ›
//! Promised data".

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardItem, NSPasteboardItemDataProvider, NSPasteboardType,
    NSPasteboardTypeString, NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData, NSString};
use std::cell::RefCell;
use std::time::Duration;

/// After the paste, the text stays this long (the app finishes reading it), then goes.
const AFTER_PASTE: Duration = Duration::from_millis(800);

pub struct Ivars {
    text: RefCell<Option<String>>,
    /// The pasteboard's change count once the item was written.
    count: std::cell::Cell<isize>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no Drop.
    #[unsafe(super(NSObject))]
    #[name = "CleisClipboardOnce"]
    #[ivars = Ivars]
    pub struct OnceProvider;

    unsafe impl NSObjectProtocol for OnceProvider {}

    unsafe impl NSPasteboardItemDataProvider for OnceProvider {
        #[unsafe(method(pasteboard:item:provideDataForType:))]
        fn provide(
            &self,
            _pasteboard: Option<&NSPasteboard>,
            item: &NSPasteboardItem,
            kind: &NSPasteboardType,
        ) {
            let Some(text) = self.ivars().text.borrow_mut().take() else {
                return;
            };
            item.setString_forType(&NSString::from_str(&text), kind);
            zeroize_string(text);
            let count = self.ivars().count.get();
            std::thread::spawn(move || {
                std::thread::sleep(AFTER_PASTE);
                clear_if(count);
            });
        }

        #[unsafe(method(pasteboardFinishedWithDataProvider:))]
        fn finished(&self, _pasteboard: &NSPasteboard) {
            if let Some(t) = self.ivars().text.borrow_mut().take() {
                zeroize_string(t);
            }
            PROVIDER.with(|p| *p.borrow_mut() = None);
        }
    }
);

impl OnceProvider {
    fn new(text: String) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            text: RefCell::new(Some(text)),
            count: std::cell::Cell::new(0),
        });
        // SAFETY: NSObject's plain init.
        unsafe { msg_send![super(this), init] }
    }
}

thread_local! {
    /// The provider of the item on the pasteboard, kept alive until AppKit is done with it.
    static PROVIDER: RefCell<Option<Retained<OnceProvider>>> = const { RefCell::new(None) };
}

fn zeroize_string(s: String) {
    let mut b = s.into_bytes();
    b.iter_mut().for_each(|x| *x = 0);
}

/// The pasteboard cleared if nothing was copied since `count`.
fn clear_if(count: isize) {
    let pb = NSPasteboard::generalPasteboard();
    if pb.changeCount() == count {
        pb.clearContents();
    }
}

pub fn copy_once(text: &str, keep: Option<Duration>) -> Result<(), String> {
    let pb = NSPasteboard::generalPasteboard();
    let provider = OnceProvider::new(text.to_owned());
    let item = NSPasteboardItem::new();
    // SAFETY: an extern static of AppKit, set before any code runs.
    let string_type = unsafe { NSPasteboardTypeString };
    let types = NSArray::from_slice(&[string_type]);
    if !item.setDataProvider_forTypes(ProtocolObject::from_ref(&*provider), &types) {
        return Err("the pasteboard refused the item".into());
    }
    // Concealed: clipboard managers and history tools leave it out (nspasteboard.org).
    let concealed = NSString::from_str("org.nspasteboard.ConcealedType");
    item.setData_forType(&NSData::new(), &concealed);
    pb.clearContents();
    let objects: Retained<NSArray<ProtocolObject<dyn NSPasteboardWriting>>> =
        NSArray::from_retained_slice(&[ProtocolObject::from_retained(item)]);
    if !pb.writeObjects(&objects) {
        return Err("the pasteboard refused the item".into());
    }
    let count = pb.changeCount();
    provider.ivars().count.set(count);
    PROVIDER.with(|p| *p.borrow_mut() = Some(provider));
    if let Some(k) = keep {
        std::thread::spawn(move || {
            std::thread::sleep(k);
            clear_if(count);
        });
    }
    Ok(())
}
