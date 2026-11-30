# Security policy

## Supported versions

Only the latest release on `main` gets fixes.

## Reporting a vulnerability

Please don't open a public issue. Report it privately with GitHub's
[private vulnerability reporting](https://github.com/itsmusa/tamatisi/security/advisories/new)
(Security tab → Report a vulnerability).

Include what you found, how to reproduce it, and the version or commit. You
should get a reply within a week. Once a fix is out, you'll be credited in the
changelog unless you'd rather not be.

## Scope

Tamatisi runs locally and makes no network requests. Things worth reporting
include:

- the single-instance Unix socket (another local user could send commands)
- reading or writing `~/.config/tamatisi/settings.json` and the autostart
  `.desktop` file
- the D-Bus tray and session interfaces
- anything that runs commands, such as **Open settings file**
