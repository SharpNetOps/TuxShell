# Architecture

[Home](../README.md) · [Contributing](../CONTRIBUTING.md)

TuxShell is a Rust desktop binary. The UI thread owns the SQLite connection. Each SSH tab has a worker with a single-threaded Tokio runtime. Workers report state through messages and request a repaint when new data arrives.

## Follow one connection

1. [Host validation](../src/host.rs) normalizes addresses, usernames and key paths. [Storage](../src/store.rs) saves the host with a unique ID and records verified keys separately by address and port.
2. [The workspace](../src/ui/workspace.rs) starts a tab. [Session state](../src/session.rs) ties prompts and pending actions to a tab ID. A reconnect gets a fresh ID.
3. [The SSH worker](../src/ssh.rs) resolves the address and starts the handshake. It presents the server key to the UI and waits. A mismatch blocks authentication. A new endpoint requires explicit approval.
4. [Dialogs](../src/ui/dialogs.rs) collect a sign-in choice after verification. The worker checks that the choice refers to the same fingerprint. [Credential storage](../src/vault.rs) derives a credential identifier for Windows Credential Manager or Linux Secret Service from the host ID, endpoint, username and verified key digest.
5. On successful sign-in, the worker requests a PTY and interactive shell. Bounded queues transfer input and output. [Terminal state](../src/terminal.rs) parses VT sequences. [The shell UI](../src/ui/shell.rs) handles rendering, selection, clipboard events and resize.
6. Closing a tab cancels its worker. [The application](../src/ui/mod.rs) keeps retiring workers until they finish so queued operations cannot target a replacement tab.

## Where to make changes

| Change | Entry points |
| --- | --- |
| Startup and Windows icon | [main.rs](../src/main.rs), [build.rs](../build.rs), [application icon](../assets/TuxShell.ico) |
| Theme, layout and limits | [config.rs](../src/config.rs), [art.rs](../src/art.rs), [widgets.rs](../src/ui/widgets.rs) |
| End-to-end login behavior | [Loopback SSH tests](../src/ssh/tests.rs), [UI tests](../src/ui/tests.rs) |
| Persistence | [Store and schema tests](../src/store.rs), [credential tests](../src/vault.rs) |

The version comes from Cargo. Database schema changes need independent compatibility checks. Keep release packaging separate from application startup.
