# Where your files are

Halid never changes, moves or deletes a RAW file. This is everything it writes, and where.

## Beside your RAW files

Each scan's settings live in a hidden `.halid` folder beside its RAW files:

```text
2026-09 portra/
  DSC_0001.NEF …
  .halid/      the scan's settings and edits
  export/      exported files, if you export here
```

- **Move or copy the whole folder,** `.halid` included, and your edits go with it. Import it into another library
  and the roll comes back.
- **Each save keeps a backup** (`.bak`). If a file is damaged, Halid restores it and says so.
- **Halid never deletes old settings.** Starting over moves them aside, and the roll page can bring them back.
- **On a read-only drive,** settings go to Halid's data folder instead.

## Halid's own folders

| | macOS | Windows | Linux |
|---|---|---|---|
| **Library and data** | `~/Library/Application Support/halid` | `%APPDATA%\halid` | `~/.local/share/halid` |
| **Preferences, setups, recipes, keys** | `~/Library/Application Support/halid` | `%APPDATA%\halid` | `~/.config/halid` |
| **Previews (safe to delete)** | `~/Library/Caches/halid` | `%LOCALAPPDATA%\halid` | `~/.cache/halid` |
| **Log** | `~/Library/Logs/halid` | `%LOCALAPPDATA%\halid\logs` | `~/.local/state/halid` |

The log stays on your machine. *Help → Copy diagnostics* includes its path, for a bug report.

To try Halid without touching your library, start it with `HALID_DIR` set to another folder.
