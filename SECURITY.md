# Security

## Reporting a vulnerability

Please **don't** report a security problem in a public issue. Report it privately through GitHub instead:
[**Report a vulnerability**](https://github.com/halid-app/halid/security/advisories/new) (the repository's *Security*
tab). Only the maintainers see it.

Say what you found, how to reproduce it, and what it lets someone do. A sample file helps, if the problem is in
reading one. We'll reply there, work on a fix with you, and credit you in the advisory when it's published, unless
you'd rather not be named.

## What's in scope

Halid is a desktop app with no server and no network service of its own. What matters most:

- **Files it reads:** RAW files, its own settings files (`.halid/`, the library and config files), key maps you
  import. A crafted file that makes Halid run code, write outside where it should, or crash in a way that loses
  your work is a vulnerability.
- **The app's web view:** anything that lets content reach the system beyond what the app grants it, such as
  opening other pages or files.
- **Releases:** anything that would let someone ship an altered build as an official one.

## Supported versions

Halid is in public beta: fixes go into the next release. Use the latest one from
[Releases](https://github.com/halid-app/halid/releases).
