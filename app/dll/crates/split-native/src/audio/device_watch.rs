//! Tells when Windows gains, loses or prefers another playback device.
#![expect(
    clippy::inline_always,
    clippy::ref_as_ptr,
    reason = "the `implement` macro of `windows` writes both"
)]

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, eConsole, eRender,
};
use windows::core::{PCWSTR, Result, implement};

#[implement(IMMNotificationClient)]
struct DeviceListener {
    tell: Box<dyn Fn() + Send + Sync>,
}

impl IMMNotificationClient_Impl for DeviceListener_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _id: &PCWSTR) -> Result<()> {
        let is_our_device = flow == eRender && role == eConsole;
        if is_our_device {
            (self.tell)();
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> Result<()> {
        (self.tell)();
        Ok(())
    }
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> Result<()> {
        (self.tell)();
        Ok(())
    }
    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> Result<()> {
        (self.tell)();
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// Watches until it is dropped.
#[derive(Debug)]
pub(super) struct DeviceWatch {
    devices: IMMDeviceEnumerator,
    listener: IMMNotificationClient,
}

impl DeviceWatch {
    /// `tell` is called on a thread of Windows' own and must not wait. None when Windows won't tell;
    /// the sound then stays on its device until that is gone.
    pub(super) fn start(
        devices: IMMDeviceEnumerator,
        tell: impl Fn() + Send + Sync + 'static,
    ) -> Option<Self> {
        let listener = IMMNotificationClient::from(DeviceListener {
            tell: Box::new(tell),
        });
        // SAFETY: the listener is counted, and unregistered in `drop` before the DLL can unload.
        unsafe { devices.RegisterEndpointNotificationCallback(&listener) }.ok()?;
        Some(Self { devices, listener })
    }
}

impl Drop for DeviceWatch {
    fn drop(&mut self) {
        // It fails only for a listener that isn't registered.
        // SAFETY: both are valid COM objects, and `start` registered the listener.
        let _unregistered = unsafe {
            self.devices
                .UnregisterEndpointNotificationCallback(&self.listener)
        };
    }
}
