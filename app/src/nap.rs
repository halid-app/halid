//! Keeping macOS from napping the app while the engine works. App
//! Nap puts a background app's threads on the efficiency cores and puts its
//! timers off, so an export left running behind another app takes three to
//! five times as long. While the engine has work under way, the app holds
//! an activity, and it ends with the work: an idle app still naps.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_foundation::{ns_string, NSActivityOptions, NSProcessInfo};

thread_local! {
    /// The activity held, on the main thread.
    static HELD: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>> = const { RefCell::new(None) };
}

/// Hold the activity while `busy`; on the main thread.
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
