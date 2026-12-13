# Changelog

What changes in each release of Halid, newest first. Versions follow [Semantic Versioning](https://semver.org/); until
1.0, a minor version may change how things work.

Each release's notes are written with the changes themselves, as change files in `.changeset/`, and gathered here by
[Knope](https://knope.tech) when the release is prepared ([CONTRIBUTING.md](CONTRIBUTING.md#the-changelog)).
## 0.1.0 (2026-12-12)

### Features

#### ↑ and ↓ stop at a setting's first and last choice

On a focused choice, in Edit, on the roll page and in Preferences, ↑ and ↓ now stop at the ends as a slider does,
instead of going round: ↓ on UI scale at 100% no longer jumps to 200%, and a stray ↓ on a setting at its first
choice changes nothing. Enter and Space still step round the choices, and the rotate and flip keys turn as before.

#### Importing a folder Halid has worked on before asks whether to keep its settings or start over

The question comes before anything changes, and says which roll the settings are and when they were last saved.
Keep them, and the roll comes back as it was. Start over, and they're moved aside to `.halid.previous` beside the RAW
files, nothing deleted. A folder that's already in your library opens its roll page instead, or starts its frames
over in a new variant.

#### Settings set aside by Start over can be brought back from the roll page

A scan's card has a **Bring back settings from…** button, named for the day they were last saved. It says which roll
they were for, then puts them back, and moves the settings the scan has now aside in their place, nothing deleted, so
those can come back too.

#### Shift+C opens a frame's corners in Edit, beside C for crop mode

Correcting where a frame lies, what CHECK CROP asks for, now has a key of its own. Edit's key hints and the keys sheet show it, and Keys in Preferences can change it.

#### Correcting a frame's corners by hand is quicker, and a corrected frame can fix the rest of the roll

In **Edit corners…**, each side now has a handle of its own besides the corners', and `Tab` goes round all eight. The
arrows move the selected corner or side by one pixel of the capture (`Shift`: ten), and `Ctrl =` / `Ctrl −` zoom in on
it.

The edges Halid found on the capture show as faint lines. Let go of a corner or a side near one and it lines up with
it; hold `Alt` (`Option`) as you let go to leave it exactly where you put it. `=` and `−` step the selected side out or
in to the next edge found. Where the edge Halid found is wrong, it costs nothing: put the side where it belongs.

Once a frame's corners are right, **Use as frame reference** in the Frame tab places the roll's other frames marked
CHECK CROP at that frame's size. They stay marked, for you to check, and Halid says how many it placed again. Frames
Halid was sure of, frames you placed or accepted keep theirs, and one undo takes it back. A preference does it each
time you apply corners placed by hand.

#### Edit shows the roll as a filmstrip under the picture

Click a frame on it to go there. `V` hides and shows it, and Halid remembers which; Preferences has it too. A short window leaves it out, to keep its height for the picture. The zoom moves into the frame panel as a readout, so the picture sits in the middle of its surround, with as much room above it as below.

#### Edit says when the roll's last frame is decided, and how to export it

Accepting or skipping the last frame still to decide in Edit now says "Every frame decided · ⌘E exports" on the status
line. Review already showed it, as its export button turns orange.

#### G picks neutral, and Edit's buttons and hints say what they do

Pick neutral has a key of its own in Edit: G, for grey. The frame panel's buttons read "Prev steps" and "Reset", and
their tooltips name the action in full. Edit's hint line now shows undo and `\` (hold for before), and no longer
offers Tab on the Lab tab, where it has nowhere to go. When the film-base sample is off the rebate, the mode bar says
to move it there, instead of just greying out "Use as film base".

#### Export leaves skipped frames out unless you choose *Export all*, and warns before replacing files

- With no frame accepted yet, Export offers every frame that isn't skipped. Skipped frames, blanks and leader included, go out only with *Export all*.
- The export dialog says how many of the files are in the folder already, and what will happen to them.
- Every export button shows its key, and a variant not analysed yet can be opened from the dialog.
- A folder chosen because the scan's folder is read-only is said to be kept for every later export, with how to go back.

#### An export that failed partway, or was cancelled, can finish just the frames it didn't write

It keeps its file names and settings, so no `_2` copies are made. Cancelling a running export in the queue takes a second press of ⌫.

#### The exposure hint says which key to press

When a frame looks dark or bright, or its shadows or highlights clip, Edit shows what to try on its own line under
the EV, with the keys to press, such as "Try S (lighter) or D (less contrast)". It follows your sign convention and
your own keys. Review says what to try in Edit.

#### Halid's first public beta

Everything below is new: this is Halid's first release.

**Converting**

- Camera scans of C-41 and B&W negatives, from CR2, CR3, NEF, ARW, RAF (Bayer and X-Trans), ORF, RW2, PEF and DNG
  files ([supported cameras](docs/cameras.md)).
- The film base sampled from the rebate, a per-channel inversion, and roll-wide auto levels, so a roll converts
  consistently. Each frame can follow its own levels instead, or lock them.
- Flat-field correction from a scan setup, checked for exposure and fit, with a guide to shooting one.
- Frames found on their captures, with crop, straighten, quarter turns, flip, perspective from the corners, and lens
  distortion.
- Blank frames and fogged leader skipped by the analysis.

**Lab mode**

- Review, the roll as film strips in three layouts, and Edit, one frame large with its sidebar.
- Density, cyan, magenta, yellow, contrast and saturation in fixed steps from the auto result, with the lab sign
  convention (or the other way round), a Letters and a Numpad preset, and coarse steps.
- Accept, skip, carry the previous frame's steps over, or give a frame's steps to the rest of the roll; per-frame
  undo.
- Pick neutral, the base eyedropper, clipping warnings, before and after, the surround, zoom to 400%.
- Copy and paste settings, several frames selected at once, and crop and rotation to the selection or the roll.
- Recipes: a standing correction carried from roll to roll.

**The library**

- Rolls, scans and variants, with a pick per roll; strips and binder-sleeve views; sorting, filters and search.
- Roll details with a stock catalog, custom stocks, and the cameras and lenses of earlier rolls offered.
- Scans on drives that come and go, relinking moved folders, and RAW files renamed outside the app found again.
- Settings saved beside the RAWs in a hidden `.halid` folder, each save keeping the last as a backup, and never
  written over when they can't be read.

**Export**

- 16-bit TIFF and 8-bit JPEG, in sRGB, Adobe RGB or ProPhoto with the profile embedded; greyscale for B&W.
- Each file carries the scanning camera and when the frame was scanned (EXIF), and the roll's stock, dates, film
  camera, lens and notes (XMP), so photo apps file and find it; or nothing, if you turn it off.
- Full size or a long edge, file names from a template, beside the RAWs or in a folder you choose, and nothing
  overwritten unless you say so.
- Export presets, an export guard for frames not accepted yet, and a background queue.

**The app**

- Keyboard first: the shortcut sheet by context, a command palette with every command, and any key rebound, with key
  maps exported and imported.
- A high-contrast theme, UI scaling from 100% to 200%, and a window that fits 1366×768.
- A first-run welcome, Help, the flat-field guide in the app, a local log, and *Report a problem*.
- GPU previews with a CPU fallback.
- Updates, only if you ask: the welcome asks, *Preferences → Check for updates* changes it, and *Help → Check for updates…* looks now.
  An update shows what's new in it, and *Help → What's new* has every release.
- macOS, Windows and Linux. On a Mac, `install.sh` downloads Halid, checks it's Halid's and installs it. The app is
  signed with Halid's own certificate, not notarized, so a dmg downloaded in a browser needs *Open Anyway* once.

#### Your first scan setup is named after your camera

At the first import, the setup's name field shows what the setup will be called, "Nikon Z 6II setup" for a roll
scanned with that camera, instead of an empty field and a setup called "Scan setup". Type a name to use your own.

#### Flip a whole scan at once, for a roll loaded the other way

In Edit, `Shift+H` flips every frame of the scan. Frames you already flipped yourself stay as they are, and `Ctrl+Z`
takes it back. Your scan setup remembers the side, so the next roll starts from it. When you flip a second frame by
hand, Halid offers it.

#### A folder imported before asks about its settings as soon as you choose it

Choose it, or drop it on the window, and Halid asks at once whether to keep its settings or start over. Stepping
through folders with ← → only says so, and Continue asks. The folder step now leads with what it found, and asks
which way up the roll went in only for a new scan: once you start over, not when its settings are kept.

#### Greys come out grey on a roll full of strong colours

A roll of neon signs, red buses and warm evening light used to come out orange from end to end, its shadows red,
because each colour's black and white points came from its own darkest and brightest pixels, which were the coloured
ones. Halid now finds the roll's greys, the walls, roads and clouds, and makes them grey; a roll that was already
neutral barely changes. Frames with their own levels find theirs from the roll's. Black and white rolls are as they
were, and *Pick neutral…* still sets any frame's colour by hand.

#### ⌘? opens Help on a Mac

F1 needs Fn on a Mac's own keyboard, so on a Mac Help now opens with ⌘?, the Mac's usual key for it, and every
page's key hints show ⌘? in place of F1. The Help menu writes it ⇧⌘/, the same keys. F1 still works, and stays
Help's key on Windows and Linux.

#### With the sidebar hidden, Edit still shows the frame's readout

Hiding the sidebar (⌘B on a Mac, Ctrl+B elsewhere) to see a frame larger no longer hides what you're correcting. A
line under the picture, on the surround, keeps the frame's number, its state, its steps and its EV, in neutral white
so nothing coloured sits beside the photo.

#### The import asks which side of the film faced the camera

The scan setup step shows a frame of your roll as it will come out from each side: as shot from the shiny base
side, or flipped back from the matte emulsion side. Pick the one that reads the right way round, or press `H`. The
setup remembers it, so your next roll starts from the same side.

#### A new roll's format starts as your last roll's, and the import says so

Medium-format shooters no longer have to change 35mm to 6×7 on every import. Until you choose a format, the import says
where it came from ("From your last roll, …"), so a roll can't be cropped to a format nobody chose.

#### The import keeps its place when you leave it, and Start import is always on screen

Press `Esc` half-way through an import and nothing is lost: `Ctrl+I` takes you back to the step you left. The step's
buttons and keys stay at the bottom of the window, even on a small screen, and before you start, a line says what will
be imported and that your RAW files aren't changed. `Enter` in a text field goes on to the next step. A date Halid
can't read says so as you type it, instead of being dropped. A flat-field with a problem says what the import would do
with it, next to *Choose another file…* and *Import without one*, and the arrow keys move the choice that has focus.

#### A repeat roll imports from one page

From your second roll on, the folder step holds the whole import: the roll's details sit under its frames, your scan
setup on one line, and `Enter` starts it. `U` changes the setup and `S` picks the film's other side. Your first roll
still goes through the steps.

#### The import keeps your roll in view, as a sleeve beside every step

The folder's frames stay on screen while you import it, laid out in strips like a sleeve. Each frame is numbered in the
edge print as the roll will number it, and the flat-field is marked there. Choosing the emulsion side flips the frames
as they will come out. Once the import starts, the imported frames fill the sleeve, and a frame with no clear edge says
CHECK. The steps sit in a panel beside the roll. Over *Start import*, a summary says what you're about to
import, now with the film side and the flat-field.

A repeat roll's import, all on its first page, now says so: it's headed *Repeat roll*, and the steps it holds are
underlined in the step line at the top. Your first roll says it goes through each step once.

#### The import says when a roll was scanned at different exposures

When the camera chose the exposure frame by frame (aperture priority, program), the import's folder step now says
so, with the exposures the frames span, before anything is imported. Halid follows each frame's exposure only to
about a tenth of a stop, so the flat-field guide says to scan in manual exposure, every frame at the same settings.

#### See the flat-field before you import with it

The import's scan setup step shows a picture of the flat-field it will use: the one Halid found among the folder's
files, your setup's, or a file you picked. It's the light your camera recorded, so you can tell at a glance it's an
even, empty frame and not one of the roll's pictures. It follows your choice as you change it.

#### Import shows the frames in a folder before you import it

When you choose a folder, the import's first step now shows a thumbnail of each RAW file, the negative as your camera
saw it, so you can tell it's the roll you meant. This helps most on Windows, whose folder picker shows no files. Not
the right roll? Press `F` to choose another folder: the picker opens beside the one you chose.

#### Step through the folders beside the one you chose to import

On the import's first step, `←` and `→` go to the folder before or after the one you chose, in the same parent, and
show its frames. Going through a drive of rolls to find the one you want no longer means opening the folder picker
again for each.

#### Make the interface bigger or smaller from the command palette

Press `:`, or `⌘K`, and type *zoom*, *bigger* or *text size*: *Make the interface bigger*, *Make the interface
smaller* and *Interface back to 100%* change the UI scale in steps of 25%, from any page. The status line says the
new size, and that Preferences keeps it too.

#### Open any frame of a roll from the library, by keyboard

In the strips view, `h` and `l` (or `←` and `→`) now mark a frame on the selected roll's strip, as Review marks its
frame, and the strip follows. `o` opens Review at that frame, or where you left the roll when none is marked. Before,
`h` and `l` only scrolled the strip, and any frame but the last one you were on needed a click.

#### Locate and remove the selected roll from the keyboard

In the library, `Shift+L` locates the selected roll's folder while it's offline, and `Shift+Backspace` removes the
roll from the library after asking. The question now opens over the library, from the palette too, instead of
taking you to the roll's page first.

#### The library shows its rolls by month, and a long one jumps to any month

Sorted by shot date or scan date, the rolls now sit under a heading for each month, in the strips and in the
sleeves. `[` and `]` go to the month before and after, and the command palette goes to any month ("Go to Aug
2026"). A long library also has a rail down its right edge with the years and months: point at it to see a month,
and click or drag to go there.

#### The library shows where each roll stands, and how many rolls are in progress

Each roll's line draws its frames as Review's roll navigator does, a tick a frame, so the decided and the undecided read at a glance; click a tick to mark its frame. The header's *In progress* counts the rolls with frames still to decide, and a click shows only them.

#### Messages stay at the bottom of the window until the next one

Why a key did nothing, what went wrong, what just happened: the last message now stays at the end of the key-hint line, on every page and over a dialog, instead of a note that was gone after two seconds. It goes when the next one comes, or when you change page. A message too long for its place shows whole when you point at it or reach it with Tab.

#### A roll can be named as it's imported

The import's roll details start with *Name*. Left empty, the roll gets its name from its stock and shot date as before,
and the empty field shows that name as you fill in the rest. A name you type is used in exports' `{roll}` too.

#### An unplugged drive is one notice in the library, not one per roll

When a drive holding many rolls isn't connected, the library says so once, above the list: the drive, how many rolls,
and one Locate…. Its rolls still show OFFLINE and their cached thumbnails, and each says which drive it's on.
Connecting the drive brings them all back. A folder moved with several rolls in it is said once the same way.

#### Every page has the same quiet header, and the library's sort has a key

The library, the roll page and import now show what they hold the way Review and Edit do: a small label over each
value, with no lines between them and no boxes. A setting you can change, such as the library's layout and sort or
Review's layout and surround, is a menu marked ▾, and its key is written beside its label. `S` steps through the
library's sorts.

#### Preferences come in five groups, and say when your keys change

Preferences open on the theme, so a stray key changes what you see, never what your keys do. The settings come in
five groups: Display & preview, Keys, Step sizes, Rolls and Updates. The sign settings say what they do, "+D makes
the picture darker" or "lighter", with a line that your frames keep their look, and the correction keys show which
of each pair is +. Changing the key preset or a sign, in Preferences or the palette, says what +D is now and where
to switch back.

#### Preferences draws your correction keys the way Edit does

Under Keys, Preferences now lays out the correction keys as on Edit's Lab tab: each + key above its − key, with the dot that shows which way it moves the picture. Turn a sign round and the dots turn round with it, and a key you've changed shows in orange. The welcome shows the same keys. No tip covers the sheet as it opens any more.

#### In the export presets dialog, ↵ uses the selected preset

R renames it now, and the button that makes a preset says so.

#### In the recipes dialog, ↵ uses the selected recipe on the roll you have open

It goes on the variant open in Review or Edit, or selected on the roll page, so Edit no longer sends you to the roll page for it. R renames a recipe now, as it renames a preset. With no roll open, ↵ says to open one.

#### Review no longer changes frames: undo, reset, carrying steps over and paste are made in Edit

In Review, `Ctrl+Z`, `Backspace`, `=`, `Ctrl+Shift+Enter` and Paste now leave the frame alone and say to press `Z`.
Accepting and skipping work in Review as before. Frames you select in Review stay selected in Edit, and Edit's frame
panel says how many.

#### Review's header and bar read like a scanner's status panel

Each value in Review's header and bottom bar now has a small label over it: roll, stock, process, notes, view, layout, surround, accepted and skipped in the header; the frame, its state, its corrections, the exposure verdict, the histogram and the roll in the bar. Click the layout, surround or view field to step it on, as its key does. The bar keeps every field in place from frame to frame, and now shows the frame's corrections in full. In the key hints, accept and skip come first and stand out, so a small window keeps them. The corrections printed on the film's edge are in the edge's own colour rather than orange, and Single drops the caption under its frame, so the frame is larger.

#### Review accepts only the frames you can see

- `Shift+Enter` accepts the frames on screen: the strip in Overview, the three or two in Strip, the one in Single. It says how many it accepted.
- With several frames selected, `Enter`, `Space` and `X` accept, toggle or skip them all at once.
- `N` goes to the next frame still to accept or skip, and `Alt+N` to the next one marked CHECK CROP.
- A frame still converting says CONVERTING under it, so the camera's negative isn't taken for the result.
- Progress reads as done when it is: "35 accepted · 1 skipped" rather than "35/36 accepted".
- Locate… for a disconnected drive shows in every layout of Review, and Review fits a small window with a busy scan.

#### The roll page leads with the pictures

The selected variant's frames now come first, with its conversion settings right under them and its name in their heading. Open and Export act on that same variant, so Export no longer takes the pick while another variant is selected. Press `C` to go straight to the conversion settings.

- After choosing a stock of another process, Process shows the new one at once, and Halid says how many variants now convert differently.
- Each variant counts its skipped frames as well as its accepted ones, each scan says when its drive is offline or its settings can't be read, and every scan with a problem gets its banner, not only the first.
- The key hints follow the field you're in, and Format is one Tab stop, changed with the arrow keys.
- Scans are numbered the same on the roll page and in the export dialog.

#### The roll page's scans are no longer boxed

Each scan is a line with its date, its problems and its frames, its setup and its buttons under it, then its
variants. The page's headings have a rule after them, as Edit's do, and the PICK badge is an outline, so it no
longer looks like an accepted frame. *New scan…* shows its key.

#### A scan asks whether to use its setup, corrected since

When you correct a scan setup (its flat-field, lens distortion or which side of the film faced the camera), every
roll scanned with it asks the next time you open it: `Enter` uses the setup as it is now, `K` keeps the scan as it
was, `Esc` asks again later. On the roll page, *Change setup…* with the scan's own setup picked again takes your
corrections at once, and frames you flipped by hand keep how they look.

#### Your scan setups are in Preferences

Scan setups… in Preferences opens the setup library, where you change a setup's lens, flat-field or film side, or
make a new one. Esc goes back to Preferences.

#### Settings… in the macOS app menu

Preferences open from *Settings…* in the Halid menu, with ⌘, as before.

#### The import's scan setup step sums up the setup under its name

One line says what the frames will be corrected with: the setup's lens, magnification and distortion, the film side
and the flat-field, so a wrong setup is seen before the roll renders with it. With only one setup there's no list of
one: its name shows with Change…, to pick or make another.

#### A skipped frame keeps its brightness, and is struck out on the film's edge instead

A skipped frame is no longer darkened, so you can still judge it. Its frame number is struck through in the edge print, with SKIPPED beside it: in Review, on the library's strips, on the full-size sleeve page and on the roll page.

#### When Halid stops after a problem, it says what becomes of an export that was running

The page says how far the export had got, that it goes on until you quit and quitting stops it, that the frames
written are whole and where they are, and how to write the rest. Exports waiting behind it won't start, and it says
so. The last message from the page before no longer shows under its buttons.

#### A roll scanned upside down turns the right way up in one go

The import asks which way up the roll went in: pick *Upside down*, or press `T`, and the scan starts turned. For a
roll already imported, `Shift+]` in Edit turns every frame of the scan 180°, in every variant, and one undo takes it
back. Crops and corners stay where they were, and a frame you turned or flipped by hand keeps that on top. Press it
again to turn the scan back.

#### Undo right after Enter or X takes back that accept or skip

In Edit, accepting or skipping a frame moves on to the next one, and `Ctrl+Z` then undid a change on the next frame.
Now `Ctrl+Z` right after it takes the decision back on the frame you made it on, and goes back there. A strip's accept
is taken back whole. In Review, `Ctrl+Z` takes back an accept or a skip; other changes are still undone in Edit. Each
undo and redo now says what it took back, and on which frames.

### Fixes

- Cancelling an export just before it ends cancels its last frames too, and quitting still asks while they're written
- An empty scan-setup library says what a setup is and how to make one
- After an import, Esc goes back to where you started it, not to the import
- The library's filter row no longer repeats "Filter" under the header's *Filter*
- With the library's filters open, Tab goes into them before the rolls
- A flat-field file too small to use is refused with a message, instead of stopping Halid
- Import is orange again in the library's header
- Every action keeps a key: a key map import that would leave one with none skips that change, and says so
- In a narrow window, the library's hint line keeps search, filters and the layout key in sight
- The selected roll in the library stands out: its whole strip sits on the lighter band, not only its name's line
- Help, Keys and the export queue show their `j` `k` keys in lower case, as every other list does
- The command palette offers only what would run: Sync selection waits for several selected frames
- The Paste dialog names the keys that choose its groups as you've set them, not always `1` to `5`
- The export queue names the keys that choose a job as you've set them, not always `j k`
- On a Mac, a damaged scan's banner and the queue's command say *Show in Finder*, as the rest of Halid does
- In Review, the reminder to correct in Edit names Edit's key as you've set it, not always `Z`

#### A frame can be accepted only once its conversion has come

Right after an import, a frame shows the camera's negative, captioned CONVERTING, until its conversion arrives.
Accepting it then signed off on a picture nobody had seen. Now Enter, Space and accept strip wait: while a frame they
would accept is still converting, they accept nothing and the status line says which frames. Press the key again once
they show. Skipping doesn't wait.

#### A roll's film base and levels always follow its latest settings

A change made while the roll was still being analysed, such as a new film type, a straightened frame or a new
flat-field, could leave the base, the roll levels and the skipped blank frames of the settings before it.

#### A roll whose folder now holds another roll's scan shows as offline

When a roll's folder was reorganised, or another drive of the same name was plugged in, opening the roll could show
the other scan's frames under its name and write its own details over the other scan's settings. It now shows as
offline, and nothing in that folder changes. "Locate…" finds its folder, or says whose scan the chosen one holds.

#### Apply to remaining leaves each frame Auto or Corrected by its own settings

Run from a turned or cropped frame, it marked every untouched frame Corrected; run from an untouched frame, it marked a
turned or cropped one Auto.

#### A roll scanned in auto exposure comes out as the film was exposed

When the scanning camera chose each frame's exposure (aperture priority, program), Halid measured every frame against
one film base, so the camera's metering decided how light each frame came out, and it shifted their colour. Now each
frame is measured against the film base at its own exposure, from its EXIF, and comes out as the film was exposed: a
thin negative prints darker, as it would from a scan in manual exposure. Rolls scanned in manual exposure don't
change.

#### Editing a black-and-white roll shows only density and contrast

Edit's Lab tab used to show a B&W roll's colour and saturation steps, greyed out, with Pick neutral and Reset colour.
They did nothing to a grey picture, so they're gone: the tab shows D and K. The colour keys still do nothing there, and
the status line now says why: a B&W roll has no colour. A roll switched from colour to B&W keeps its frames' colour
steps unused, and gets them back if it goes back to colour.

#### A recipe saved from a B&W frame holds its D and K, not the colour steps it kept from C-41

Giving a recipe a B&W frame's steps works the same way. Used on a colour roll later, such a recipe no longer shifts its colour.

#### Camera names forgive a slip

While you type a camera or lens, a name one letter off what you've typed is offered too, so "Leice" still finds
"Leica M4-P". Names that differ only in capitals, accents or spaces at the ends are one camera, both in what's
offered as you type and in the Camera filter: typing "cafe" offers "Café".

#### A cancelled export counts every frame it left in the folder

Cancelled while it was busy, an export could finish one more frame without counting it: its note said "the 5 frames
already written stay" with 6 in the folder, and *Export the 31 not written* would have exported that frame again.

#### Enter and Space change a choice in Preferences opened over crop mode

With Preferences opened over crop mode, or another of Edit's modes, Enter, Space and Shift+Enter on a choice such as
*UI scale* did nothing. They go round its options again, as they do anywhere else.

#### A new CineStill roll's name keeps the maker: “CineStill 800T · Sep 2026”, not “800T · Sep 2026”

A roll named “800T · Sep 2026” before now shows its stock in the library too.

#### Without GPU previews, the next frame in Edit is sharp as soon as you step to it

Halid now makes the next frame at the size it fits at while you look at the one on show, as GPU previews already do,
so a step shows it sharp at once rather than first soft.

#### With GPU previews off, a correction at fit shows sharp, without the frame going stale first

Edit's whole frame is now one picture at the pixels it covers on screen. A correction redraws it from what Halid kept of the frame, so it comes in a fraction of the time. Until now, the frame stayed as it was before the correction until a new set of full-resolution tiles had come. Holding `\` shows the before at once.

#### An empty date field shows when it has the focus

Tab onto an empty *Start date*, on the import or the roll page, used to show almost nothing. The field's box now turns
orange, as a text field's does.

#### The date picker shows its last weeks in a small window

In a small window, the calendar that opens from a date field could run under the key-hint line, its last weeks and its
Today and Clear out of sight. It now scrolls into view as it opens and as its cursor moves. Where the form is too short
to hold it whole, as on the import in the smallest window, its field and the day under the cursor stay in sight.

#### The date picker shows only the month's own days

The days of the months either side, too faint to read, are gone, so the only dim days are those after today. The
arrows and ‹ › still go on into the next month or back to the last.

#### A new scan setup no longer takes the scans of a deleted setup of the same name

Delete a setup and make another with its name, at import or in the setup library, and the scans made with the deleted
one were counted as the new one's, were asked to take its flat-field and film side, and a whole-scan flip of one of them
changed the new setup's side. Each setup is now its own, whatever its name.

#### A deleted variant no longer comes back after a restart

A variant deleted while its roll was offline, or in a folder Halid can't write to, looked deleted but came back the next
time Halid started. An offline roll's variants now can't be deleted until it's back, and a variant whose file can't be
deleted stays, with a message saying why.

#### Closing a dialog gives the keyboard focus back to where it was

Close a dialog, with Esc or its buttons, and focus goes back to the button, field or control that had it before the dialog opened, so Tab carries on from there rather than from the top of the window.

#### A dialog's key hints drop whole when it runs out of room

The keys along the foot of a dialog, the export queue's among them, no longer end in a hint cut part-way: those that
don't fit drop from the end, as on the key-hint line.

#### A button you can't use right now looks it

Every button greys out the same way when it can't be used, and the orange one drops its orange, since orange means
the action to take. The import's *Reading…* and *Importing…* buttons are now really off while the folder is read or
the roll imported.

#### On macOS, quitting from the Dock while an export runs asks first

Quitting from the Dock, logging out or shutting down, and the install script's quit stopped an export under way
without a word. They now ask first, as Halid's own Quit does.

#### A double-click that opens a page stays on it

Double-clicking a roll in the library opens its roll page, and the second click no longer opens Review from whatever lands under the pointer.

#### Edit's key hints show only the steps the film has, and keep the frame keys and undo in a small window

On a B&W roll the hint line no longer lists C, M, Y and S, which do nothing there. In a narrow window the frame keys and
undo now come before *accept & next*, whose key the frame panel's *Accept* button shows already.

#### In Edit, Tab goes round the open tab's controls on the Lab tab too

On the Lab tab, Tab used to walk the whole window, header and key hints included. It now goes round the tab's step
buttons, Pick neutral, Reset colour and Save as recipe, as it goes round the other tabs' controls. Esc gives the keys
back to the image.

#### Edit's zoom control no longer covers the picture's corner

At fit, the frame leaves room under it for the zoom control. The sidebar's tabs stay in sight while their controls
scroll, and the open tab is underlined in white rather than orange. The Lab tab's TONE and COLOUR have headings like
the other tabs' groups, without boxes, and the keys printed on its buttons are easier to read.

#### On a network drive, a roll's camera previews and its analysis start sooner

Before it reads a roll, Halid checks which of its frames it has read before. It checked them one after another, and
the camera's previews waited until it was done, which on a slow network drive could take many seconds. It now checks
them all at once.

#### Esc in a dialog lets go of a control you reached with Tab before it closes the dialog

In Preferences, Export's settings, the setup library and Welcome, Esc on a control you'd reached with Tab closed the
dialog at once. Now the first Esc lets go of the control and the dialog stays, its own keys working again; a second
Esc closes it. Esc on a button still closes the dialog, as Cancel does, and so does Esc in Preferences when you've
only just opened it.

#### Esc on a button you reached with Tab lets go of it first

It used to leave the page at once: in Review, back to the library. Now the first Esc drops the focus, so ↵ and Space
accept and toggle again, and a second Esc goes back, as in a text field. In a dialog Esc still closes it, and in a
mode it still cancels.

#### Exports at a set long edge show no false patterns in fine detail

A smaller export took one sample of the frame for each of its pixels, so fine detail such as film grain could turn
into a fine grid pattern. It's now made smaller as Halid's views are, keeping the detail the file can hold.
Full-size exports don't change.

#### Edit's Export tab keeps up with the keys on a network share

On a scan kept on a network share, moving between frames or typing a file name on the Export tab no longer waits for a test write in the export folder. Halid checks whether a folder can be written to once, in the background, and the tab says *read-only drive* when that check comes back. An export still checks its folder before it starts.

#### Exporting to an exFAT drive works on macOS

With "Keep both" or "Skip" for a file that exists, "Keep both" being the default, every frame failed with "Operation
not supported" on an exFAT drive, the usual format of a drive shared with a PC.

#### The message that an export has finished waits until Halid's window is in front again

The export indicator counts finished exports and failed frames each in its own words: "2 finished · 3 frames failed".

#### When Halid can't go on, its keys and menus no longer act on the page behind the message

Keys, menu items and Copy used to reach the page hidden behind the message, and Quit could open a question during an
export that never showed. Now only Quit, Copy diagnostics and Report a problem work there, and Quit stops the exports
and quits.

#### A fast scroll through a long library no longer ends on "Something went wrong drawing this page"

On a busy Mac, a quick fling through hundreds of rolls could, now and then, replace the library with the error page
until the window was reloaded. A roll that scrolls into view now also has the fade at the end of its strip from the
moment it's drawn, rather than a moment later.

#### A flat-field in a scan's folder goes with the folder, to another computer too

A scan saved on one computer and opened on another kept the path its flat-field had on the first, so it showed
FLAT-FIELD MISSING until you used Locate…, even with the flat-field in the scan's own folder. Halid now keeps a
flat-field inside the folder by its name there, and finds it wherever the folder is: moved, or on a shared drive
that another computer mounts somewhere else. Scans saved before this find a flat-field beside their RAW files by
its name, also when the path was written on Windows and the scan is opened on a Mac.

A RAW file or flat-field that isn't there now says so, rather than that it isn't a RAW file Halid reads.

#### A roll opened on another computer finds its flat-field in a folder near it

A roll imported on one computer, with its flat-field in another folder on the same shared drive, showed
FLAT-FIELD MISSING on a computer that mounts the drive somewhere else (`Z:` on Windows, `/Volumes/…` on a Mac),
until you used Locate…. Halid now also looks for it in the folders near the scan's, by the folder names both paths
share, such as a flat-field in `negatives/1` for a scan in `negatives/2`. It looks nowhere else: a flat-field it
can't find there still asks to be located.

#### On a network drive, opening Halid no longer reads each flat-field file again

Halid checks how a flat-field file is exposed once, and remembers the answer until the file changes. Before, it read
the whole file again each time Halid started, which on a slow network drive took as long as a RAW file.

#### A roll on a network drive shows its pictures without waiting for its flat-field

Opening a roll read its flat-field file over again on almost every processor core before any picture showed, which
took minutes on a slow network drive. Now a roll whose previews are saved shows them without reading it, the
flat-field is read once, and opening a roll takes much less memory.

#### Tabbing through the controls no longer hides the next ones under a tip

The focused control's tip shows in the status line at the bottom instead. The pointer on a label still shows it under the label.

#### With a library on a network drive, coming back to Halid's window looks for its rolls' folders all at once

Halid looked for them one after another whenever its window got focus, and keys pressed meanwhile waited. It now looks for them side by side, once at a time however often you switch windows, and so does the import's folder step for the folders beside the one you chose.

#### A crop to a line in the picture, just inside the frame's edge, no longer passes without a check

When a straight line in the picture, a wall's joint say, ran beside a frame's edge and looked as clear, frame
detection could crop to the line, cutting off the picture beyond it, and not ask you to check. It now prefers the
edge with unexposed film outside it, and asks when it still can't tell.

#### In crop, corners and the samplers, the frame panel's buttons wait

While a mode is open, Accept, Prev steps, Skip and Reset are greyed out, as ↵ and ⌫ apply and reset the mode there.
A click on Accept used to accept the frame with the mode still open.

#### Frames are found from the whole roll: one frame for the roll, set on the edges each capture shows

One camera exposed every frame of a roll, so its frames are all the same size and shape. Halid now measures that
frame from the whole roll and places it on each capture by the edges that capture shows, each side on its own edge
where it shows. A frame whose edge is under the holder, in a fogged gap between frames or lost in a dark picture is
placed by its other edges, and a line in the picture can no longer be taken for an edge. The frame Halid finds sits a
few pixels inside the picture's edge all round.

Halid is sure of a crop only when the capture shows every edge of the frame that the holder doesn't hide, on a roll
whose frame it could measure; every other frame is marked CHECK CROP. A roll photographed in two goes, with the
camera moved in between, gets a frame size for each. No crop holds the holder or its lip where they reach in over a
side.

#### A frame that runs on under the film holder is found whole

Where the holder's opening hides one edge of every frame on a roll, the frame used to end where the format's shape put
that edge, and a strip of the picture still in view lay outside it. The frame now reaches the holder: its crop at the
format's shape is centred on the whole picture, and in crop mode it can be moved down to the holder. A holder that sits a
little crooked decides only how far the frame reaches, never its angle.

#### Cropping or straightening a frame changes that frame alone

The roll's levels now come from each frame where it lies on the film, not from how you've cropped, straightened,
turned or flipped it. Framing one frame no longer moves the levels of the whole roll, or makes every other frame
render again. On a roll you've already framed by hand, its levels may change when you next open it, most where
every frame is cropped tight.

#### Edit's frame on the GPU always shows your latest correction

When a frame turned sharp at the moment a correction, or a step to another frame, was being drawn, Edit could keep
showing the picture from before it until the next key. It was most likely on a slower computer, just after opening Edit,
jumping to a frame or changing the whole roll.

#### Every detected crop is the format's shape, and one whose edge the holder hides stays inside the picture

A frame's crop is now always its format's shape, 3:2 for 35mm, centred on the frame. Where an older holder's opening
covers the edge of a frame, or a tight capture cuts off its sides, the crop is that shape inside the picture that
shows: a thin strip of the picture is lost, and no holder, rebate or sprocket hole is left in the crop. The bright lip
around a holder's opening stays out of the crop too.

#### Fewer frames on holder rolls ask you to check a crop that's right

Frame detection now finds a frame's edge at full detail even where the picture beside it has a line of its own, a
ledge or a shelf, or where the picture is so dark along the edge that the edge shows only here and there.

#### An import no longer stops on *Reading RAW files* when its previews are ready first

Re-importing a scan with its earlier settings could leave the import's progress stuck part of the way, though every frame was in the library.

#### Import shows that it's reading a folder, and how far it has got

When you choose or drop a folder, its path shows at once with how many of its RAW files have been read so far,
and a bar fills along the path. Before, nothing changed until the frames appeared, so it looked as if the folder
hadn't been taken. Choosing another folder meanwhile reads that one instead.

#### The import's Format is one Tab stop, changed with the arrows

On the import's metadata step, Tab used to stop at each of Format's six options. It now stops once, the arrows change
the format, and ↵ goes on with the import, as on the import's other choices.

#### The import's summary no longer calls a roll with no stock or date “Roll”

Over *Start import*, a new roll with nothing yet to name it by reads "36 frames → new roll · 35mm", rather than quote
the stand-in name like a placeholder left unfilled. Give it a stock or a shot date and the summary names it.

#### Typing Japanese or Chinese with an input method no longer sets off Halid's keys

The ↵ that confirms a word now goes to the input method, as does the Esc that drops it. Before, renaming a variant
this way saved the name at the first word and sent the rest of what was typed to the roll page as commands.

#### A new key preset keeps your place in Preferences

Choosing the other key preset in Preferences or Welcome used to send the focus back to Theme at the top, so the next ↑
changed the theme. The focus now stays on Key preset, and the keys shown everywhere follow the new preset, or a key
changed in Keys, at once.

#### Keys named in a sentence show as keys

A key named in a note or an explanation, such as "S picks the other side" at the import, shows as a keycap, so it
no longer reads like a typo. Keys on buttons all look the same, set a little apart from the button's words.

#### Keys asks before putting every key back or importing a key map

*All back to the preset…* and *Import…* now ask first, saying how many of your key changes go. An import replaces
every key you've changed, for both presets, and the question says so; afterwards it names the keys it left out.

#### Keys on a roll kept on a network share no longer wait for its folder

Each key on an open roll waited while Halid looked for the roll's folder, which on a network share is a trip over the
network, and on a share that stopped answering, a long wait. Halid now looks right after the key instead. A roll whose
folder has gone still shows as offline, and a change made just before then is saved once its folder is back.

#### Keys groups the actions the shortcut sheet doesn't list by where they work

Preferences' *Change keys…* put about 45 actions under OTHER. The recipe library's, the export presets', the setup
library's, the import's and *Paste settings*' now have a group each, so they can be found by reading. OTHER keeps the
dialogs that have one key, each still saying which dialog.

#### The black and white points in Edit's Levels tab no longer meet or cross

Moving the black point up and the white point down far enough made a frame render, and export, in two tones, and then
as a negative. The white point now stops just above the black point.

#### A click on a roll the library's edge cuts opens it, rather than scrolling it from under the pointer

A double-click there no longer opens a frame of the roll's strip instead.

#### The library's filters are menus, as its header's Sort is

Each filter under the library's header (Process, Format, Status, Stock, Camera and Year) is now a plain menu marked ▾,
with no box, its value in orange once it's set. `Tab` stops once on each, rather than on every option.

#### The library fits a small window, and its count says what you're looking at

- The count reads "1 roll", "1,200 rolls" and, while a search or filter is on, "2 of 6 rolls".
- In a narrow window the top bar drops the *Sort* label first, then the count, and the search field no longer cuts off
  its hint.
- The filter bar fades out at the edge that runs on, and the command palette's key is the first hint after Help.
- *No rolls match* says what is filtering, and *Clear* works when only a search is on.
- A long roll name is shortened, so its progress and *Locate…* stay in view.

#### In the library, the roll Tab reaches is the selected roll

Tabbing to a roll's name now selects it, and j and k then move the focus with the selection, so the marked roll is
the one Enter opens. Before, the marker could stay on one roll while another had the focus.

#### Strips or sleeves is called the library's layout everywhere

The header already said *Layout*; the command palette and the key list now say *Library layout* too, as Review's
own `V` is *Review layout*. Searching the palette for "view" still finds them.

#### A skipped frame says SKIPPED on the library's strips and sleeve pages

It was only dimmed, which hardly shows on a dark frame. Its edge print now says SKIPPED, as it does on the roll page.

#### Sleeve pages say when, and their keys match the library's

A sleeve page's caption now shows when the roll was shot, and "2 of 2" where several rolls share a day. On a sleeve
page opened full size, `Enter` now opens the roll page and `o` opens it for scanning, the same keys as in the
library; `E` no longer does anything there. Its header sits on a panel of its own.

#### The library's strips say more with less

The selected roll's line is highlighted, so it's easy to find while you move with `j` and `k`. A roll's details
leave out the stock when its name already says it ("Portra 400 · Aug 2026"). A strip that runs past the window
fades out at that edge.

#### A tidier top of the library

The filters stay out of the way until you want them: press `f` or click Filter, and they show while any filter is
on. The Filter button counts the filters on. The stock, camera and year lists keep their width, and the search box
says what it looks through: names, stocks, cameras, lenses and notes. An empty library shows only Import.

#### A flat-field you locate on another computer is found for every roll that uses it

A flat-field kept outside the scans' folders, such as one on a shared drive that each computer mounts in its own
place, showed as missing on the other computer. "Locate…" fixed the rolls Halid had read so far, but each roll read
after that showed it missing again. Halid now remembers where you located it, so you locate it once on each
computer.

#### The loupe on a frame's corners keeps out of the way of the handles

While you place a frame's corners in Edit, the loupe that magnifies the corner you're moving moves aside from every
corner's handle, so you can always see and grab them, in any window size. It can sit beside the picture too, not only
on it, and it stays put while you drag unless a handle comes under it.

#### A malformed RAW file shows as one that can't be read, and the rest of its roll is converted

One could stop its roll's analysis, leaving the roll analysing until Halid was restarted.

#### Changes to several frames say what they did, and how to undo them

The paste dialog names every frame it pastes to, such as "Paste settings to frames 17–19". Applying steps to the
remaining frames, pasting, syncing a selection and putting a crop on every frame now end with the key that undoes
them. `=` (the previous frame's steps) and ⌫ (reset) now say what they did, or why nothing changed. The Frame tab's
"Every frame" button carries the ALL tag.

#### A scan whose flat-field file is missing shows its pictures without failing first

Opening a scan whose flat-field file had moved or gone showed NOT RENDERED on every frame for a moment. Now the scan
renders without the flat-field from the start and shows FLAT-FIELD MISSING.

#### A right-click no longer opens the webview's menu, with its Reload and Back

Outside text fields and copyable paths, a right-click or the Menu key opens nothing, as in other desktop apps. In a
text field it still offers Cut, Copy and Paste.

#### Slide film (E-6) is no longer offered

Halid doesn't convert slide film yet, so the film stock list no longer has Velvia, Provia or Ektachrome. The roll page's Process control offers only C-41 and B&W. Slide film is still planned.

#### Halid no longer highlights its labels or drags its pictures like a web page

Dragging across the window, double-clicking or pressing Select All no longer highlights labels and buttons, the
pointer stays an arrow over text, and a frame can't be dragged off as a picture. Text fields work as before, and a
folder's path or an error message can still be selected to copy it.

#### An offline roll says its folder isn't found, not that a drive is unplugged

Halid can't tell an unplugged drive from a folder that was moved or renamed, so the library and the roll page now say
only what they know. When another of a roll's scans is the one missing, its row names that scan.

#### Halid opened a second time says it's already open, instead of losing work

Two copies running at once, say after a double-click on Windows, wrote over each other's changes: a roll imported in
one could vanish from the library when the other saved. A second copy now says Halid is already open, and changes
nothing.

#### Every dialog has Close in the same place

The sheets, the shortcut sheet, the setup, recipe and preset libraries and the export queue all put Close with its
key at the top right, and their key hints at the bottom left, in the same grey.

#### Every command has one name, in the palette, the menus and the shortcut sheet

Typing "keyboard" in the command palette finds _Keyboard shortcuts_, and other words for a command find it too, such
as "shortcut sheet" or "third-party". The palette, the Help menu and the shortcut sheet now call each command by the
same name.

#### Small caps labels look the same everywhere

The labels over the header's values, the headings of groups, sections and months, the import's steps and Edit's
readouts were set in six sizes and spacings. They're one now, the header's.

#### A row of options is one Tab stop: Shot on, a custom stock's Process, Mirrored

`Tab` went to each option of these in turn. Each is now one stop, as the roll page's Format is: `↑` and `↓` move the
choice, and the key-hint line says so.

#### On the library, the command palette acts on the roll you selected

Remove, Locate and the palette's other commands for a roll used to act on the last roll you opened, even with another
one selected in the library. They now act on the selected roll, as Export already did.

#### The command palette finds what has no key

Edit's *Detect frame again*, *Reset to detected frame* and *Use as frame reference* (or *Stop using as frame
reference*), a damaged scan's *Start over…* and *Show in Finder*, the import's *Choose another flat-field file…*,
*Import without a flat-field* and its setup, *Check for updates…* and saving the chosen export preset are now in the
palette. Typing "setups" finds the scan-setup library, and "teach" finds the frame reference.

#### The command palette stays clear of the key-hint line in a small window

In a short window it shows fewer rows, and scrolls to the one chosen, rather than reach into the line at the bottom,
where a long message could draw over its keys.

#### The command palette lists Preferences and Help, and says when nothing matches

With nothing typed, the palette now ends with Preferences and Help on every page, so _Report a problem…_ and the
guide can be found without knowing their names. _Copy diagnostics_ sits there too, beside _Report a problem…_. A search that finds nothing says so, where it showed "0 / 0".

#### A frame that was slow to render shows its picture once it's ready

When Halid was busy, a frame whose picture wasn't ready within a few seconds could stay blank until the roll was
opened again. Now its picture shows as soon as its render is done.

#### After a problem, Halid's page lets you report it, and quit

The page that takes the window when Halid can't go on now has *Report a problem…*, a *Quit* after a page that couldn't be shown, and each button's key. *Copy diagnostics* says it copied, and the page says where the log is.

#### Quitting while a roll is being analysed no longer waits for it to read every frame

Halid finishes the frames it's reading and quits. On a slow network drive it could stay open for minutes after its window closed.

#### Quiet text is easier to read

Notes, counts, key hints, dates and file names that were set in the dimmest greys are now bright enough to read
comfortably in the standard theme, on every page and dialog. The roll navigator's AUTO and SKIPPED ticks stand out
from the bar, and in high contrast an unselected choice card keeps a visible outline.

#### A recipe saved from a frame and used on its own roll no longer doubles that frame's steps

The frame's own steps are cleared as the recipe goes on, so it gets them once. Ctrl+Z takes off the recipe and gives the steps back.

#### A repeat roll's flat-field warning offers its ways out

When the check finds fault with the flat-field of a roll imported from the folder step, **Choose another file…** and
**Import without one** now work there, as they do on the setup step, and the command palette offers them.

#### In Review, the crop, corner, rotate and turn keys say to press Z

`C`, `Shift+C`, `[`, `]`, `Shift+H` and `Shift+]` change a frame's geometry, which is done in Edit. In Review they
did nothing and said nothing. Now they say to press `Z`, as the other keys that change a frame do there.

#### Review's layouts are in the command palette, and a frame's tip names your key for Edit

The palette sets Review's layout directly (_Review layout strip_), as it already set the surround. Pointing at a frame
in Review says the key that edits it, also after you change that key.

#### The roll page scrolls to the variant `j` and `k` select

In a small window, the variant selected with `j` or `k` could sit below the fold while the page stayed put. The page
now scrolls just enough to show its row.

#### The roll page's Roll form matches the Conversion settings above it

The roll's name, stock, dates, camera, lens and notes now use the same label size, control height and spacing as
Conversion, on the same left edge, so the column reads as one. More of it fits in a small window.

#### A roll open in Halid no longer saves over another roll that took its folder's place

When another drive of the same name was plugged in while Halid was open, or two rolls' folders swapped names in the
Finder, a roll Halid had already opened could save its corrections over the other roll's settings. The roll now goes
offline instead, keeps its changes, and nothing in that folder changes. "Locate…" finds its folder and saves them
there.

#### A roll open in Halid no longer moves into a folder of another roll's RAW files

When another drive of the same name was plugged in while Halid was open, or a folder of another roll took the roll's
folder's place, Halid could take that folder for the roll's own: it saved the roll's settings there and matched its
frames to the other roll's files by their names. It now does that only when the folder holds the roll's own RAW files,
told by their names, sizes and capture times. Otherwise the roll shows as offline, and nothing in that folder changes.
"Locate…" makes the same check.

#### A sleeve keeps its "2 of 2" when a search or filter hides the day's other roll

The sleeves layout captions a roll with its place among the rolls shot the same day. A search or filter that left the
day's other roll out dropped it, although the roll was still the second of that day. Now the place counts every roll in
the library.

#### The import's scan setup step says what a setup is

A scan setup is the rig you scan with: the light, the lens, and which side of the film faces the camera. The step now
says so at the top, and how Halid uses it, so it doesn't read as only the flat-field.

#### On Windows, Tab no longer stops on the import's roll, the stock list or the sleeve's scroll area

Windows' web view made each box that scrolls a Tab stop of its own, with a blue ring. Tab now passes over them, as it does on macOS and Linux.

#### Holding a key or dragging a corner in Edit works out the roll again once you stop, not at every step

A change to one frame's straightening, perspective, crop or corners makes Halid work out the roll's levels again,
and draw every frame again with them. While a key was held or a corner dragged, it did that at every step. It now
does it once the change stops, and the frame you're changing is drawn at each step meanwhile.

#### Halid no longer quits when a network drive drops while it reads a RAW file

The frame it was reading says it can't be read, and the rest go on. Before, the whole app closed without a word, with
any import or export under way.

#### A network drive that stops answering no longer holds up all of Halid

With a library on a network drive that's still connected but no longer answering, Halid waited for the drive when it started and whenever you came back to its window, and every key waited with it. It now looks for its rolls' folders in the background, so the rest of Halid keeps working. A roll on that drive still waits for it when you open or edit it.

#### Zooming in on a frame's corners shows the RAW's own pixels

When you zoom in while placing a frame's corners (`Ctrl+=`), the part of the capture on screen now comes from the
RAW file once the view stops moving. Before, the zoom only enlarged the preview, so the frame's edge was soft just
where a corner goes.

#### The corners' loupe shows the RAW's own pixels

When you place a frame's corners, the loupe now shows the capture round the corner from the RAW file, a sensor
pixel about a screen point across, once the corner stops moving. Before, it magnified the preview, which was soft
just where the edge has to be placed exactly.

#### Frames look sharp in every view, pixel for pixel on high-resolution screens

Review, Edit's crop and corners modes, and the base eyedropper showed frames from previews smaller than the screen,
stretched to fit, and Edit's fit could be a pixel off. Each now shows its frame at exactly the pixels it covers on
screen, made from the RAW file when the previews have too few, and sent to the window without losing any detail.
Thumbnails in the library and on the roll page are larger and sharper too. Exported files don't change.

#### The shortcut sheet never splits a key across two lines

On the shortcut sheet (`?`), a row with more than one key, such as Undo / redo, could break a key's caps onto two
lines, so ⌘⇧Z read as ⌘⇧ and a lone Z. Each key now stays whole, with "/" between a row's keys, and a key that
doesn't fit beside the others moves to the next line.

#### The shortcut sheet shows each place's own keys after a rebind

Undo and redo, the layout key and the up and down keys are one row on the shortcut sheet, because they share keys in
Edit, Review, the library and the roll page. Once you changed such a key in one place only, the row still showed one
place's keys everywhere, so in the library it could show Edit's redo. Now the row splits into one row for each place,
each with the keys that work there.

#### The shortcut sheet lists undo with the library's keys

In the library, on a sleeve page and on a roll page, `?` now shows undo and redo with the page's own keys, not only
under ALL OTHER KEYS, and says what they take back there: a deleted variant. Keys in Preferences lists them under GO.

#### Skipping a frame no longer makes every picture in Review flicker

A skip moves the roll's levels a little, so every frame is converted again. In Review each picture then fell back to
a softer stand-in for a moment before the new one came, all at once. Now each picture stays on show until its new one
has come, and changes in one step. Skipping or accepting a frame also no longer converts that frame again, as its
picture doesn't change, and its library thumbnail is kept.

#### Sleeve pages in the library fit their film

A 120 sleeve is no longer a small film in a big empty box: each page is as wide as its own film, so a row holds more of them, and each caption has room for the roll's full name.

#### A scan started over keeps its frames in the order it was imported in

When the camera's file counter wrapped during a roll (`DSC_9999`, then `DSC_0001`), *Start over* put the frames in
file name order, not in the order they were shot, as the import does.

#### An import that can't go ahead no longer moves a folder's settings aside first

Starting a folder over at import, into a roll that has since gone, with a recipe since deleted, or with only the
flat-field in it, moved its settings aside to `.halid.previous` and then imported nothing. Now Halid checks first,
and the settings stay where they were.

#### Halid says why when it can't start, instead of closing at once

When one of its own files can't be read, such as preferences saved by a newer version after going back to an older
one, or a settings file edited by hand and broken, the window now names the file and says what to do. Nothing is
changed. Before, the app closed at launch without a word.

#### A step's number changes as soon as you press its key

On a roll kept on a network drive, a correction key pressed while Halid was saving the roll could wait for the save,
so its number, and the picture, changed only once it was done. Saving no longer holds up a key.

#### The film stock list closes as soon as you Tab past it

The list of stocks opens when you reach *Film stock*, and it waited a moment after you left before closing. Tab quickly
on to *Format*, *Shot on* or the fields below and they were under it. Now it closes the moment focus leaves the field, on
the roll page and in the import, and leaving chooses no stock, as Esc doesn't.

#### On 6×6 and 6×7 rolls, Review's Strip layout shows a whole strip

It showed two frames at a time, so a page could join the end of one strip to the start of the next, and accepting the page took half of each. Now a page is the strip's three frames, as the sleeve holds them.

#### Tab goes on past the settings on the roll page, in Welcome and in Export

Tab used to go round a few settings for ever: the roll page's Conversion, Welcome's correction keys and Export's
settings. It now carries on to the rest of the page or dialog, as it does everywhere else. Only Edit's sidebar still
goes round its controls.

#### Tab moves in Help, the shortcut sheet, the sleeve and the other dialogs that start on a list or a text

In Help, the shortcut sheet, the flat-field guide, Licences, What's new and the sleeve page, Tab didn't move: Close and the sleeve's buttons could be reached only with Shift+Tab. It now goes round them, and back to the list or text it started on. The Keys list and the export queue can be reached again with Tab once it has left them.

#### Tab starts in the page and passes over the header and the key hints

Each page opens with the keyboard focus in its view, so the first Tab goes to its first field or list rather than to the top of the window. The buttons in the page headers, the import's step rail and the key-hint line can still be clicked, and their keys still work, but Tab no longer stops on them. The library's sort and search are still Tab stops.

#### Exported TIFFs follow the TIFF standard's layout, for apps that check it strictly

Some exported TIFFs put their metadata at odd byte positions, which the TIFF 6.0 standard doesn't allow. The apps
tried so far opened them anyway, but a strict one might not. The pictures and their metadata are unchanged.

#### Frames photographed tight, with the sprocket holes in view, are cropped inside the holes

When the light through the sprocket holes wasn't clipped, Halid took it for the film's base and couldn't find the
frame's edges, so it cropped to the whole capture, holes and all. It now tells that light from the film, finds the edges
along the holes, and keeps them even when it isn't sure of the rest of the frame.

#### A setting's explanation shows when you reach it from the keyboard

The tip under a setting's dotted label, in Edit's sidebar and in Preferences, now opens when the keyboard moves to
its control too, not only when the pointer rests on the label.

#### Undo takes back a run of key presses alone, never the change before it

A key held, or pressed again quickly, is one step to undo. When its first press changed nothing (a step at the end of its range, then back the other way), the presses after it joined the change made before them, so one undo took back both: now they're a step of their own. And in crop mode, Ctrl Z undoes the mode's own straightening only: a change made in the sidebar since stays, and the mode says so.

#### Ctrl+Z undoes your last move while you crop or place a frame's corners

In crop mode, on a frame's corners and with the film base or neutral samplers, `Ctrl+Z` now takes back your last
drag or run of arrow keys, one at a time, and `Ctrl+Shift+Z` puts it back. Straightening in crop mode is undone the
same way. Before, `Ctrl+Z` did nothing there, or brought back a variant you had deleted on the roll page.

#### Ctrl Z brings back a deleted variant only on the library, sleeve and roll pages

In the import and in a dialog it does nothing now: before, it brought back a variant deleted on the roll page, out of sight. In one of Edit's modes, the command palette offers Undo and Redo only when there is a step to undo or redo, and offers the mode's actions rather than Edit's.

#### A larger UI scale keeps the window on the screen

On a laptop's screen, switching to a larger UI scale made the window grow down past the bottom of the screen, hiding
the key hints and the status line until it was dragged back up. Now a window that grows past the screen's edge moves
back onto it.

#### On Windows, a scan's settings stay in its folder when another program has a file open

When a virus scanner or the search indexer had one of a scan's settings files open just as Halid saved it, Windows
refused the save and Halid took the folder for a read-only one: that save went to Halid's own data folder instead. The
settings still came back on this computer, but the scan's folder kept the older ones until a later save reached it.
Halid now tries again for a moment first.

#### On a Mac, an import or export left running behind another app goes as fast as in front

macOS slows an app it thinks nobody is using, and an export behind your browser could take four times as long or more.
Halid now tells macOS it's working while an import, analysis or export runs, and lets it rest the app once it's done.
