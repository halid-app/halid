# Where your files are

Halid never changes, moves or deletes a RAW file. This is everything it writes, and where.

## Beside your RAW files

Each scan's settings are kept in a hidden folder in the scan's own folder:

```text
2026-09 portra/
  DSC_0001.NEF …
  .halid/
    scan.json            the scan: its frames, its setup, a copy of the roll's details
    variants/<id>.json   each variant: every frame's steps, state, levels and geometry
  export/                the exported files, if you export beside the RAWs
```

- Move or copy the whole folder, `.halid` included, and the roll's work goes with it. Importing the folder into
  another library brings the roll back: the import asks whether to keep its settings, or to start over.
- Each save keeps the file it replaces as `<name>.bak`. A damaged file comes back from it, and Halid says so.
- Settings saved by a newer version of Halid, or damaged with no good copy, are never written over: the scan's roll
  page says why it can't open, and **Show in folder** shows them.
- Settings that are damaged with no good copy can **Start over…** from the roll page. Halid moves them aside into
  `.halid.damaged`, deleting nothing, and reads the RAW files again as a new scan of the same roll: every frame starts
  from auto, and the roll's details stay.
- Settings that starting over moved aside, at import or from the roll page, are the scan's **earlier settings**. Its
  card on the roll page has a **Bring back settings from…** button for each, with the day they were last saved; it says
  which roll they're for before it puts them back:
  the settings it has now move aside in their place, deleting nothing, so they can come back the same way.
- On a read-only drive, a scan's settings go to Halid's data folder instead, and the scan says where.

## Halid's own folders

| | Holds | macOS | Windows | Linux |
|---|---|---|---|---|
| Data | the library, `library.json`, the settings of scans on read-only drives, and when Halid last looked for an update | `~/Library/Application Support/halid` | `%APPDATA%\halid` | `~/.local/share/halid` |
| Config | preferences, scan setups, recipes, export presets, your keys, custom stocks | `~/Library/Application Support/halid` | `%APPDATA%\halid` | `~/.config/halid` |
| Cache | previews and thumbnails, rebuilt when needed | `~/Library/Caches/halid` | `%LOCALAPPDATA%\halid` | `~/.cache/halid` |
| Log | `halid.log`, kept to a few MiB | `~/Library/Logs/halid` | `%LOCALAPPDATA%\halid\logs` | `~/.local/state/halid` |

On Linux, `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME` and `XDG_STATE_HOME` move them. To try Halid without
touching your library, start it with `HALID_DIR` set to another folder: its library, config and cache go there.

The cache can be deleted at any time. The log stays on your machine; *Help → Copy diagnostics* includes its path, for
a bug report.
