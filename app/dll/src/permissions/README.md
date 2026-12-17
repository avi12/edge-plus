# permissions/

Edge permission prompts that Edge+ changes, each behind its own panel switch.
The detours stay installed and pass straight through while a switch is off;
`split/control/config_apply.h` applies the config and re-enables these hooks
after it disables the split's.

- `protocol_handlers.h` — a site's `registerProtocolHandler` request is only
  blocked when the user says so (docs/re/protocol-handlers.md)
- `remote_debugging.h` — "Allow remote debugging?" gets "Allow this session"
- `debugging_button.h` — that button: a Win32 popup the dialog owns
- `debugging_session.h` — the session lasts until the last browser window closes

Where to add a new prompt: one header here with its detours, `ApplyConfig`,
`EnableHooks` and `Remove`; its RVAs in `edge/offsets.h`, its Edge calls in
`edge/api/`.

Invariants: `Remove` runs before unload on the UI thread, so no vtable slot,
subclass or window class is left pointing into a freed DLL. The remote
debugging switch is read from the config file on every question, never cached.
No unit tests: everything here touches Edge or Win32.
