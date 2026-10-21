//! Whether the engine has work under way (#201): an analysis or a render in
//! the previews' queue, or an export being written. While it has, the app
//! keeps the system from napping it: macOS puts a background app's threads
//! on the efficiency cores, and an export there takes three to five times
//! as long. Each source says when it starts and stops being busy; the hook
//! hears when the engine as a whole does.

use std::sync::Mutex;

type Hook = Box<dyn Fn(bool) + Send + Sync>;

#[derive(Default)]
pub struct Activity {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// The sources busy now.
    busy: usize,
    hook: Option<Hook>,
}

impl Activity {
    /// Hear when the engine starts and stops being busy: at once when it
    /// is busy now, then at each change.
    pub fn on_change(&self, hook: impl Fn(bool) + Send + Sync + 'static) {
        let mut inner = self.inner.lock().unwrap();
        if inner.busy > 0 {
            hook(true);
        }
        inner.hook = Some(Box::new(hook));
    }

    /// Whether any source is busy.
    #[cfg(test)]
    fn busy(&self) -> bool {
        self.inner.lock().unwrap().busy > 0
    }

    /// A source became busy, or stopped being. Each source says so only when
    /// it changes.
    pub(crate) fn source(&self, busy: bool) {
        let mut inner = self.inner.lock().unwrap();
        let was = inner.busy > 0;
        if busy {
            inner.busy += 1;
        } else {
            inner.busy = inner.busy.saturating_sub(1);
        }
        let now = inner.busy > 0;
        if was != now {
            if let Some(hook) = &inner.hook {
                hook(now);
            }
        }
    }
}

/// A source's own state: says when it changes.
#[derive(Default)]
pub(crate) struct Source {
    busy: bool,
}

impl Source {
    /// The source is busy now, or not.
    pub(crate) fn set(&mut self, busy: bool, activity: &Activity) {
        if busy != self.busy {
            self.busy = busy;
            activity.source(busy);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn the_hook_hears_when_the_engine_as_a_whole_starts_and_stops() {
        let a = Activity::default();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (mut previews, mut exports) = (Source::default(), Source::default());
        previews.set(true, &a);
        let h = heard.clone();
        a.on_change(move |busy| h.lock().unwrap().push(busy));
        exports.set(true, &a);
        exports.set(true, &a);
        previews.set(false, &a);
        exports.set(false, &a);
        previews.set(false, &a);
        assert_eq!(*heard.lock().unwrap(), [true, false], "busy at once, then idle when both are");
        assert!(!a.busy());
    }
}
