# Code signing policy

Halid's official releases are signed, so you can check that a download is the project's, unchanged.

- **macOS:** the app and its disk image are signed with the project's own certificate, the same for every release.
  It's self-signed and the app isn't notarized (the project has no Apple Developer account), so macOS asks once before
  it opens a browser download. `install.sh` installs only an app signed with that certificate.
- **Windows:** free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by
  [SignPath Foundation](https://signpath.org/), once the project's application is approved. Until then, the Windows
  installer is unsigned, and SmartScreen warns about it.
- **Linux:** the AppImage and `.deb` aren't signed.

## What gets signed

Only the release builds that GitHub Actions makes from this repository: from a version tag on `main`, with the
[release workflow](../.github/workflows/release.yml), on GitHub's own runners. Nothing built anywhere else is signed,
and every signed file comes from source anyone can read here. Third-party components in the bundles are the
upstream projects' own, and every bundle lists them in its `THIRD-PARTY-NOTICES.md`.

## Who

| Role | Who |
|---|---|
| Committers and reviewers | The members of the [halid-app](https://github.com/halid-app) organisation with write access |
| Approvers (a release is signed only when they approve it) | The project's maintainer, [@DraxNoid](https://github.com/DraxNoid) |

Every change reaches `main` through a pull request the maintainer has reviewed, and every account with write access
must use two-factor authentication.

## Privacy

This program will not transfer any information to other networked systems unless specifically requested by the user
or the person installing or operating it. [Privacy](privacy.md) has the details.
