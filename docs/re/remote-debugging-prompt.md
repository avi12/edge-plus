# "Allow remote debugging?" (158.0.4370.45, no public PDB)

With `chrome://inspect#remote-debugging` on, Edge asks before each app that
connects to its DevTools WebSocket.

- `ChromeDevToolsManagerDelegate`'s vtable is `0x124ff830` (found from the
  destructor next to the code that names `chrome_devtools_manager_delegate.cc`).
- Slot `+0xc0`, `0x10a53f80`, is `AcceptDebugging(this, callback)`: it binds the
  callback into a result handler (`0x10a54100`, which records
  `DevTools.RemoteDebugging.ConnectionPermission`) and opens the dialog.
- The dialog's Allow button answers `1`; Cancel, dismissing and "Turn off in
  settings" answer `0`.
- A `OnceCallback` is one `BindState` pointer; `BindState+0x8` is the function
  that runs it, and `0xfdca60` releases it.

The DLL answers `1` without opening the dialog while the panel's switch is on
(`permissions/remote_debugging.h`).
