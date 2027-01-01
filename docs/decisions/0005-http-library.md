# 0005: Use reqwest to talk to the models

Date: 2027-01-01

## Decision

`meshaix-agent` uses `reqwest` 0.13 with `rustls`, without its other default features, and with `tokio`.

## Reasons

- Tauri already brings `tokio`, and `reqwest` was already in `Cargo.lock` for other platforms.
- It can cancel a request in the middle and read an answer while it arrives. The chat needs both.
- `rustls` is the same code on the three systems, and does not need OpenSSL on Linux. It trusts the certificates of the system.

## Cost

`rustls` uses `aws-lc-rs`, which has C and assembly code, so the first build takes longer. It needs a C compiler, which Tauri already needs on Linux. On Linux it was built without CMake. On Windows, the package has the assembly already built for computers without NASM.

## Ruled out

- **`ring` instead of `aws-lc-rs`:** it is lighter to build, but `rustls` marks it as deprecated.
- **`ureq`:** simpler, but it blocks a thread and cannot be cancelled in the middle.
- **The library of a provider:** one for each provider, when a single format covers most of them.
