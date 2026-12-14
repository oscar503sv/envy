# Security policy

**English** · [Español](SECURITY.es.md)

Envy opens files that usually hold secrets, so security reports are taken seriously.

## Supported versions

Only the latest release receives security fixes.

| Version | Supported |
| ------- | --------- |
| 0.1.x   | Yes       |

## Reporting a vulnerability

Do **not** open a public issue, discussion or pull request for a vulnerability.

Report it privately through [GitHub private vulnerability reporting](https://github.com/oscar503sv/envy/security/advisories/new). If you cannot use GitHub, email [hello@ozkkar.dev](mailto:hello@ozkkar.dev) instead. Include:

- the Envy version and how you installed it (Flatpak or native);
- your distribution and GNOME version;
- the steps to reproduce the problem and its impact.

Use **synthetic** values only. Never attach real `.env` files, tokens, passwords or private keys.

## What to expect

- An acknowledgement within 7 days.
- An assessment and, if the report is confirmed, a fix plan within 30 days.
- Credit in the advisory and the changelog, unless you prefer to stay anonymous.

Please keep the details private until a fix is released.

## Scope

In scope, for example:

- keys, values, file contents or paths leaking into logs, error messages, crash output or temporary files;
- saves that lose data, change bytes that were not edited, or alter permissions, ownership, ACLs or SELinux labels;
- symlink, hard link or race attacks against opening, saving or file monitoring;
- the Flatpak sandbox granting more access than the declared permissions.

Out of scope:

- attacks that need an attacker who already runs code as your user;
- secrets that a user shows on screen on purpose;
- vulnerabilities in GTK, libadwaita, GLib or the GNOME runtime itself. Report those upstream.
