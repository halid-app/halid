//! Quitting from outside the app on macOS: the Dock's Quit, logging out or
//! shutting down, AppleScript's `quit` (install.sh's). AppKit asks the app's
//! delegate first (`applicationShouldTerminate:`), but tao's delegate doesn't
//! answer, so the app ended at once, stopping an export (FR-EXP-05). Answered
//! here as the app's own Quit is: while an export runs, the UI asks, and the
//! app stays until it's told.

use std::sync::OnceLock;

use objc2::ffi::{class_addMethod, object_getClass};
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel};

/// `NSApplicationTerminateReply`: `NSTerminateCancel`, `NSTerminateNow`.
const CANCEL: usize = 0;
const NOW: usize = 1;

/// `applicationShouldTerminate:`, as a function: `Q@:@` (NSUInteger; self, `_cmd`, the sender).
type Reply = unsafe extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize;

static ASKS_FIRST: OnceLock<Box<dyn Fn() -> bool + Send + Sync>> = OnceLock::new();

/// Answer AppKit's "may the app quit?" with `asks_first`: true when the UI
/// asks first, and the app stays. On the main thread, once the app's
/// delegate is set (the app's setup).
pub fn ask_first(asks_first: impl Fn() -> bool + Send + Sync + 'static) {
    if ASKS_FIRST.set(Box::new(asks_first)).is_err() {
        return;
    }
    // SAFETY: on the main thread; `delegate` is NSApp's delegate, an object
    // whose class tao made without this method; `should_terminate` is a
    // `Reply`, the selector's signature.
    let added = unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![app, delegate];
        !delegate.is_null()
            && class_addMethod(
                object_getClass(delegate).cast_mut(),
                sel!(applicationShouldTerminate:),
                std::mem::transmute::<Reply, Imp>(should_terminate),
                c"Q@:@".as_ptr(),
            )
            .as_bool()
    };
    if !added {
        log::warn!("quitting from the Dock won't ask first: the app's delegate can't take it");
    }
}

unsafe extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    if ASKS_FIRST.get().is_some_and(|asks_first| asks_first()) {
        CANCEL
    } else {
        NOW
    }
}
