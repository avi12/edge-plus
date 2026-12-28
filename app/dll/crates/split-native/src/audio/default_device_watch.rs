//! Signals an event when Windows makes another playback device the default one.
#![expect(
    clippy::inline_always,
    clippy::ref_as_ptr,
    reason = "the `implement` macro of `windows` writes both"
)]

use std::sync::Arc;

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, eConsole, eRender,
};
use windows::core::{PCWSTR, Result, implement};

use crate::event::Event;

#[implement(IMMNotificationClient)]
struct DefaultDeviceListener {
    changed: Arc<Event>,
}

impl IMMNotificationClient_Impl for DefaultDeviceListener_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _id: &PCWSTR) -> Result<()> {
        let is_our_device = flow == eRender && role == eConsole;
        if is_our_device {
            self.changed.signal();
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// Watches until it is dropped.
#[derive(Debug)]
pub(super) struct DefaultDeviceWatch {
    devices: IMMDeviceEnumerator,
    listener: IMMNotificationClient,
}

impl DefaultDeviceWatch {
    /// None when Windows won't tell; the sound then stays on its device until that is gone.
    pub(super) fn start(devices: IMMDeviceEnumerator, changed: Arc<Event>) -> Option<Self> {
        let listener = IMMNotificationClient::from(DefaultDeviceListener { changed });
        // SAFETY: the listener is counted, and unregistered in `drop` before the DLL can unload.
        unsafe { devices.RegisterEndpointNotificationCallback(&listener) }.ok()?;
        Some(Self { devices, listener })
    }
}

impl Drop for DefaultDeviceWatch {
    fn drop(&mut self) {
        // It fails only for a listener that isn't registered.
        // SAFETY: both are valid COM objects, and `start` registered the listener.
        let _unregistered = unsafe {
            self.devices
                .UnregisterEndpointNotificationCallback(&self.listener)
        };
    }
}
