//! Keeps the list of the playback devices as Windows has them, on a thread of its own: Edge's must not
//! wait for a sound service that is slow to answer.

use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use super::audio_outputs::{AudioOutputs, active_devices, windows_devices};
use super::com_apartment::ComApartment;
use super::device_watch::DeviceWatch;
use crate::event::{Event, EventReset, wait_for_any};

/// Watches until it is dropped, which waits for its thread.
#[derive(Debug)]
pub(crate) struct OutputWatch {
    leaving: Arc<Event>,
    thread: Option<JoinHandle<()>>,
}

impl OutputWatch {
    /// `tell` is called on the thread of the watch each time `outputs` has another list, the first
    /// one included. It must not wait for anybody.
    ///
    /// # Errors
    /// When Windows has no thread or event to give.
    pub(crate) fn start(
        outputs: Arc<AudioOutputs>,
        tell: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let leaving = Arc::new(Event::new(EventReset::Never)?);
        let changed = Arc::new(Event::new(EventReset::Automatic)?);
        let thread = thread::Builder::new().spawn({
            let leaving = Arc::clone(&leaving);
            move || keep_list(&outputs, tell, &leaving, &changed)
        })?;
        Ok(Self {
            leaving,
            thread: Some(thread),
        })
    }
}

impl Drop for OutputWatch {
    fn drop(&mut self) {
        self.leaving.signal();
        if let Some(thread) = self.thread.take() {
            // It has nothing to hand over, not even after a panic.
            let _ended = thread.join();
        }
    }
}

fn keep_list(outputs: &AudioOutputs, tell: impl Fn(), leaving: &Event, changed: &Arc<Event>) {
    // Declared first, for what follows must be gone before COM is.
    let _apartment = ComApartment::join();
    let Ok(devices) = windows_devices() else {
        return;
    };
    // Before the first look, so that no change is missed.
    let _device_watch = DeviceWatch::start(devices.clone(), {
        let changed = Arc::clone(changed);
        move || changed.signal()
    });
    loop {
        let is_another_list = active_devices(&devices).is_ok_and(|now| outputs.set_devices(now));
        if is_another_list {
            tell();
        }
        if wait_for_any([leaving, changed], None) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// On a computer without a playback device it tells of nothing.
    #[test]
    fn the_first_list_is_told_and_the_watch_ends() {
        let outputs = Arc::new(AudioOutputs::kept_in(Path::new("")));
        let (sender, receiver) = mpsc::channel();
        let watch = OutputWatch::start(Arc::clone(&outputs), move || {
            sender.send(()).unwrap();
        })
        .unwrap();
        let is_told = receiver.recv_timeout(Duration::from_secs(5)).is_ok();
        drop(watch);
        assert_eq!(is_told, outputs.has_devices());
    }
}
