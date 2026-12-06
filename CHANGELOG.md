# Changelog

All notable changes to this project are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Connection to Steam CM servers over WebSocket, with server discovery and heartbeats
- Login with password and Steam Guard (email code, mobile code or mobile approval), or by QR code
- Saved login in the OS keyring
- Desktop app with sign-in screens and a searchable game library

### Changed

- The saved login is stored in the OS keyring under `rusty-vapor` instead of
  `amazing-steam`. An existing login is moved over automatically on first start.

[Unreleased]: https://github.com/janzezno/rusty-vapor/commits/main
