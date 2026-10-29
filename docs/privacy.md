# Privacy

**Halid will not transfer any information to other networked systems unless specifically requested by the user or
the person installing or operating it.**

- **Offline.** Halid has no account, no telemetry, no analytics and no ads.
- **Updates, only if you turn them on.** The welcome asks on the first start, with neither answer chosen, and
  *Preferences → Check for updates* changes it. It's off unless you say yes. On, Halid
  asks GitHub for the latest release's manifest (`latest.json`) when it starts, at most once a day. *Help → Check for
  updates…* asks once, when you choose it. An update is installed only when you say so, and its signature is checked
  first.
- **Your files stay on your machine.** It reads your RAW files where they are, and writes its settings, previews and
  log on the same machine ([where your files are](guide/files.md)).
- **What your exports carry.** Each exported file holds the scanning camera's details and the scan time (EXIF), and
  the roll's details, your notes included (XMP), so photo apps can show them. Not the camera's serial number, its
  owner or a location. Turn *Metadata* off in the export settings for files without them
  ([Export](guide/export.md#metadata)).
- **Report a problem** (in Help) opens a new issue on GitHub in your browser, with the app's diagnostics in it: the
  version, your operating system, the GPU and how the preview self-test went, the open scan's camera, and where the
  log is. Nothing is sent until you submit the issue, and you can read and change it first. *Copy diagnostics* only
  puts the same text on the clipboard.
- The app's window is drawn by the system's web view, which only shows Halid's own pages: it opens no other page.
- **On Windows,** if the WebView2 runtime isn't installed yet, the installer downloads it from Microsoft.
