# Security policy

rusty-vapor handles Steam credentials: passwords during login, and refresh
tokens kept in the OS keyring afterwards. Security reports are taken seriously.

## Reporting a vulnerability

Please **don't** open a public issue. Report it privately through
[GitHub's security advisories](https://github.com/janzezno/rusty-vapor/security/advisories/new).

Include what you found, how to reproduce it, and what an attacker could do
with it. You should get a reply within a week.

Examples of what counts:

- Credentials, tokens or Steam Guard data written to logs, disk or anywhere
  other than the OS keyring
- Anything sent to a host other than Valve's servers
- Crashes or memory blowups that a malicious server response can trigger

## Supported versions

The project is pre-1.0; only the latest commit on `main` gets fixes.
