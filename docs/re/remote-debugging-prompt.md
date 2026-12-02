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

- `0x10f02bdc` is the dialog controller's constructor `(this, Browser*,
  callback)`, which shows the dialog; `0x10f02c42` `(this, result)` is what each
  button calls: it runs the callback, closes the dialog and frees the controller.

With the panel's switch on, the DLL puts "Allow this session" beside the
dialog's buttons (`permissions/debugging_button.h`); after a click it answers
`1` without opening the dialog (`permissions/remote_debugging.h`) until the last browser window
closes (`permissions/debugging_session.h`).
