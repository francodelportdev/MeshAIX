# 0006: Use keyring to keep the keys

Date: 2027-01-02

## Decision

The app uses `keyring` 4.2 to keep the keys of the providers: the Keychain on macOS, the Credential Manager on Windows and the Secret Service on Linux, which GNOME and KDE have.

## Reasons

- It is the most used one in Rust, with one interface for the three systems.
- It only needs Rust code on Linux, so there is no library to install.

## Cost

It adds 53 packages to `Cargo.lock`, most of them to talk to the Secret Service on Linux. Any call can wait for the user to unlock the keychain, so it runs in its own thread.

If the keychain is missing when the app starts to use it, the library does not look for it again until the app restarts.

## Ruled out

- **An encrypted file of our own:** its password would have to be somewhere, or the user would have to write it every time.
- **A Tauri plugin:** `tauri-plugin-keyring` wraps the same library, and has had no new version since 2024.
- **Writing the key in a file if there is no keychain:** the user would not expect it. It stays in memory, and the app says so.
