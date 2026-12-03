# The library

Halid opens to the library: every roll you've imported, newest first. It **points to your folders where they
are**: it never moves, copies or deletes a RAW file, and removing a roll or a scan from the library leaves the files
alone.

- `↑` `↓` (or `k` `j`) choose a roll, `Enter` opens its **roll page**, and `o` opens it straight in Review, where you
  left it. To open another frame, mark it first: in the strips view, `←` `→` (or `h` `l`) move along the roll.
- `V` switches between **strips**, each roll as a strip of film, and **sleeves**, each roll as a binder page.
  `Space` opens a roll's sleeve page full size.
- `/` searches by name, stock and notes. The bar above the rolls sorts them (by shot date, scan date, stock or name)
  and filters them (by stock, process and format).

## Rolls, scans and variants

- A **roll** is the film itself: its name, stock, format, shot dates, camera, lens and notes.
- A **scan** is one session of photographing it: one folder of RAW files, with its scan date and its scan setup. Scan
  a roll again with a better rig and import the new folder as a **new scan** of the same roll (`Ctrl+I` on its roll
  page). The old scan stays.
- A **variant** is one set of corrections on a scan, like a virtual copy: a neutral one and a warm one, say. Each
  has its own film type, base, levels, steps, states and geometry.
- One scan and one of its variants is the roll's **pick**: the one the library shows and exports.

## The roll page

The roll's details are on the left (`i` edits them; `Esc` leaves the form), and its scans and variants on the
right. `↑` `↓` choose a variant, and `Enter` opens it in Review.

| Key | Does |
|---|---|
| `Ctrl+Shift+D` | Duplicates the variant |
| `N` | A new variant from auto |
| `R` or `F2` | Renames it |
| `Backspace` | Deletes it (it asks first; `Ctrl+Z` brings it back) |
| `P` | Makes it the roll's pick |
| `U` | Changes the scan's setup, and renders the scan again with it |
| `Shift+Backspace` | Removes the scan from the library (its files stay) |

Under the details, **Conversion** holds the selected variant's own settings: the process (C-41 or B&W), the channel
a B&W frame is made from, whether auto levels come from the whole roll or each frame, and its
[recipe](several-frames.md#recipes).

Two of the roll's details reach its frames. A new **format** gives every frame's crop the format's shape; choose
the old format again to get the crops back as they were. A **stock** of another process, C-41 to B&W say, moves the
variants on the old process to the new one. `Ctrl+Z` takes back neither.

## Drives that come and go

A scan on a drive that isn't connected is **offline**: its roll shows an *Offline* badge and the thumbnails it
had, and you can still edit its details. Connect the drive and it comes back by itself. If you moved the folder,
**Locate…** on the roll page points the scan to where it is now; other offline scans that moved with it are found
too.

A RAW file renamed outside Halid keeps its settings: Halid finds it again by its size and capture time. A RAW file
that's gone keeps its frame and its settings, shown as missing.

Every scan folder carries its roll's details in its `.halid` folder, so adding the folders to a new library brings
the rolls back ([where your files are](files.md)).
