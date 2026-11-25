//! No App Nap while the engine works: it makes an export behind another app 3–5 times slower.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_foundation::{ns_string, NSActivityOptions, NSProcessInfo};

thread_local! {
    static HELD: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>> = const { RefCell::new(None) };
}

/// On the main thread.
pub fn hold(busy: bool) {
    HELD.with_borrow_mut(|held| match (busy, held.take()) {
        (true, None) => {
            let reason = ns_string!("Converting film: an import, analysis or export");
            *held = Some(
                NSProcessInfo::processInfo()
                    .beginActivityWithOptions_reason(NSActivityOptions::UserInitiated, reason),
            );
        }
        (true, Some(activity)) => *held = Some(activity),
        // SAFETY: the activity is the one `beginActivityWithOptions:reason:` returned.
        (false, Some(activity)) => unsafe { NSProcessInfo::processInfo().endActivity(&activity) },
        (false, None) => {}
    });
}
