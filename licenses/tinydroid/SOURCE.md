# Tinydroid source and local changes

Base project: <https://github.com/zhinea/tinydroid> version 0.11.5, PolyForm Noncommercial
License 1.0.0. See `LICENSE` and `NOTICE` in this folder.

The release binary is linked against glibc 2.35 so the bundle runs on Ubuntu 22.04+, Debian 12+,
Fedora and Arch Linux x86-64.

The Linux x64 build bundled in releases carries these local changes on top of 0.11.5:

- `Boot.java`: default `http.agent` property for startup and a realistic Pixel 5 HTTP agent.
- `core/src/machine.rs` and `host/src/main.rs`: `--serve-unix` and `--fds` support to connect the
  screen stream over a Unix socket, including resuming after the runtime switches apps.
- `host/src/serve.rs`: handshake status (`home` / `app`), `appclose` and short notices forwarded
  to the mod client.
- `java/tinydroid/Atm.java`: report `appclose` when the last activity finishes at the app root
  instead of dropping to the launcher.
- Image metadata: Pixel 5 build properties and additional root CA certificates for TikTok login
  and verification pages.

Release bundles include the Tinydroid `LICENSE`, `NOTICE` and `image/` files unchanged from the
patched build. Users who want to rebuild Tinydroid can start from the upstream tag and apply the
changes above.
