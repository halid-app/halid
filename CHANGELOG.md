# Changelog

What changes in each release of Halid, newest first. Versions follow [Semantic Versioning](https://semver.org/); until
1.0, a minor version may change how things work.

Each release's notes are written with the changes themselves, as change files in `.changeset/`, and gathered here by
[Knope](https://knope.tech) when the release is prepared ([CONTRIBUTING.md](CONTRIBUTING.md#the-changelog)).
## 0.1.0 (2026-12-02)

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

#### Greys come out grey on a roll full of strong colours

A roll of neon signs, red buses and warm evening light used to come out orange from end to end, its shadows red,
because each colour's black and white points came from its own darkest and brightest pixels, which were the coloured
ones. Halid now finds the roll's greys, the walls, roads and clouds, and makes them grey; a roll that was already
neutral barely changes. Frames with their own levels find theirs from the roll's. Black and white rolls are as they
were, and *Pick neutral…* still sets any frame's colour by hand.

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

#### Locate and remove the selected roll from the keyboard

In the library, `Shift+L` locates the selected roll's folder while it's offline, and `Shift+Backspace` removes the
roll from the library after asking. The question now opens over the library, from the palette too, instead of
taking you to the roll's page first.

#### The library shows its rolls by month, and a long one jumps to any month

Sorted by shot date or scan date, the rolls now sit under a heading for each month, in the strips and in the
sleeves. `[` and `]` go to the month before and after, and the command palette goes to any month ("Go to Aug
2026"). A long library also has a rail down its right edge with the years and months: point at it to see a month,
and click or drag to go there.

#### Messages stay at the bottom of the window until the next one

Why a key did nothing, what went wrong, what just happened: the last message now stays at the end of the key-hint line, on every page and over a dialog, instead of a note that was gone after two seconds. It goes when the next one comes, or when you change page. A message too long for its place shows whole when you point at it or reach it with Tab.

#### Preferences come in five groups, and say when your keys change

Preferences open on the theme, so a stray key changes what you see, never what your keys do. The settings come in
five groups: Display & preview, Keys, Step sizes, Rolls and Updates. The sign settings say what they do, "+D makes
the picture darker" or "lighter", with a line that your frames keep their look, and the correction keys show which
of each pair is +. Changing the key preset or a sign, in Preferences or the palette, says what +D is now and where
to switch back.

#### In the export presets dialog, ↵ uses the selected preset

R renames it now, and the button that makes a preset says so.

#### Review no longer changes frames: undo, reset, carrying steps over and paste are made in Edit

In Review, `Ctrl+Z`, `Backspace`, `=`, `Ctrl+Shift+Enter` and Paste now leave the frame alone and say to press `Z`.
Accepting and skipping work in Review as before. Frames you select in Review stay selected in Edit, and Edit's frame
panel says how many.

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

#### Undo right after Enter or X takes back that accept or skip

In Edit, accepting or skipping a frame moves on to the next one, and `Ctrl+Z` then undid a change on the next frame.
Now `Ctrl+Z` right after it takes the decision back on the frame you made it on, and goes back there. A strip's accept
is taken back whole. In Review, `Ctrl+Z` takes back an accept or a skip; other changes are still undone in Edit. Each
undo and redo now says what it took back, and on which frames.

### Fixes

- Cancelling an export just before it ends cancels its last frames too, and quitting still asks while they're written
- An empty scan-setup library says what a setup is and how to make one
- After an import, Esc goes back to where you started it, not to the import
- A flat-field file too small to use is refused with a message, instead of stopping Halid
- Every action keeps a key: a key map import that would leave one with none skips that change, and says so
- Help, Keys and the export queue show their `j` `k` keys in lower case, as every other list does
- The command palette offers only what would run: Sync selection waits for several selected frames
- The Paste dialog names the keys that choose its groups as you've set them, not always `1` to `5`
- The export queue names the keys that choose a job as you've set them, not always `j k`
- On a Mac, a damaged scan's banner and the queue's command say *Show in Finder*, as the rest of Halid does
- In Review, the reminder to correct in Edit names Edit's key as you've set it, not always `Z`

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

#### Camera names forgive a slip

While you type a camera or lens, a name one letter off what you've typed is offered too, so "Leice" still finds
"Leica M4-P". Names that differ only in capitals, accents or spaces at the ends are one camera, both in what's
offered as you type and in the Camera filter: typing "cafe" offers "Café".

#### Without GPU previews, the next frame in Edit is sharp as soon as you step to it

Halid now makes the next frame at the size it fits at while you look at the one on show, as GPU previews already do,
so a step shows it sharp at once rather than first soft.

#### With GPU previews off, a correction at fit shows sharp, without the frame going stale first

Edit's whole frame is now one picture at the pixels it covers on screen. A correction redraws it from what Halid kept of the frame, so it comes in a fraction of the time. Until now, the frame stayed as it was before the correction until a new set of full-resolution tiles had come. Holding `\` shows the before at once.

#### A new scan setup no longer takes the scans of a deleted setup of the same name

Delete a setup and make another with its name, at import or in the setup library, and the scans made with the deleted
one were counted as the new one's, were asked to take its flat-field and film side, and a whole-scan flip of one of them
changed the new setup's side. Each setup is now its own, whatever its name.

#### A deleted variant no longer comes back after a restart

A variant deleted while its roll was offline, or in a folder Halid can't write to, looked deleted but came back the next
time Halid started. An offline roll's variants now can't be deleted until it's back, and a variant whose file can't be
deleted stays, with a message saying why.

#### A button you can't use right now looks it

Every button greys out the same way when it can't be used, and the orange one drops its orange, since orange means
the action to take. The import's *Reading…* and *Importing…* buttons are now really off while the folder is read or
the roll imported.

#### On macOS, quitting from the Dock while an export runs asks first

Quitting from the Dock, logging out or shutting down, and the install script's quit stopped an export under way
without a word. They now ask first, as Halid's own Quit does.

#### On a network drive, a roll's camera previews and its analysis start sooner

Before it reads a roll, Halid checks which of its frames it has read before. It checked them one after another, and
the camera's previews waited until it was done, which on a slow network drive could take many seconds. It now checks
them all at once.

#### Exports at a set long edge show no false patterns in fine detail

A smaller export took one sample of the frame for each of its pixels, so fine detail such as film grain could turn
into a fine grid pattern. It's now made smaller as Halid's views are, keeping the detail the file can hold.
Full-size exports don't change.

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

#### On a network drive, opening Halid no longer reads each flat-field file again

Halid checks how a flat-field file is exposed once, and remembers the answer until the file changes. Before, it read
the whole file again each time Halid started, which on a slow network drive took as long as a RAW file.

#### A roll on a network drive shows its pictures without waiting for its flat-field

Opening a roll read its flat-field file over again on almost every processor core before any picture showed, which
took minutes on a slow network drive. Now a roll whose previews are saved shows them without reading it, the
flat-field is read once, and opening a roll takes much less memory.

#### With a library on a network drive, coming back to Halid's window looks for its rolls' folders all at once

Halid looked for them one after another whenever its window got focus, and keys pressed meanwhile waited. It now looks for them side by side, once at a time however often you switch windows, and so does the import's folder step for the folders beside the one you chose.

#### A crop to a line in the picture, just inside the frame's edge, no longer passes without a check

When a straight line in the picture, a wall's joint say, ran beside a frame's edge and looked as clear, frame
detection could crop to the line, cutting off the picture beyond it, and not ask you to check. It now prefers the
edge with unexposed film outside it, and asks when it still can't tell.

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

#### Every detected crop is the format's shape, and one whose edge the holder hides stays inside the picture

A frame's crop is now always its format's shape, 3:2 for 35mm, centred on the frame. Where an older holder's opening
covers the edge of a frame, or a tight capture cuts off its sides, the crop is that shape inside the picture that
shows: a thin strip of the picture is lost, and no holder, rebate or sprocket hole is left in the crop. The bright lip
around a holder's opening stays out of the crop too.

#### Fewer frames on holder rolls ask you to check a crop that's right

Frame detection now finds a frame's edge at full detail even where the picture beside it has a line of its own, a
ledge or a shelf, or where the picture is so dark along the edge that the edge shows only here and there.

#### Import shows that it's reading a folder, and how far it has got

When you choose or drop a folder, its path shows at once with how many of its RAW files have been read so far,
and a bar fills along the path. Before, nothing changed until the frames appeared, so it looked as if the folder
hadn't been taken. Choosing another folder meanwhile reads that one instead.

#### Typing Japanese or Chinese with an input method no longer sets off Halid's keys

The ↵ that confirms a word now goes to the input method, as does the Esc that drops it. Before, renaming a variant
this way saved the name at the first word and sent the rest of what was typed to the roll page as commands.

#### Keys named in a sentence show as keys

A key named in a note or an explanation, such as "S picks the other side" at the import, shows as a keycap, so it
no longer reads like a typo. Keys on buttons all look the same, set a little apart from the button's words.

#### Keys asks before putting every key back or importing a key map

*All back to the preset…* and *Import…* now ask first, saying how many of your key changes go. An import replaces
every key you've changed, for both presets, and the question says so; afterwards it names the keys it left out.

#### The black and white points in Edit's Levels tab no longer meet or cross

Moving the black point up and the white point down far enough made a frame render, and export, in two tones, and then
as a negative. The white point now stops just above the black point.

#### The library fits a small window, and its count says what you're looking at

- The count reads "1 roll", "1,200 rolls" and, while a search or filter is on, "2 of 6 rolls".
- In a narrow window the top bar drops the *Sort* label first, then the count, and the search field no longer cuts off
  its hint.
- The filter bar fades out at the edge that runs on, and the command palette's key is the first hint after Help.
- *No rolls match* says what is filtering, and *Clear* works when only a search is on.
- A long roll name is shortened, so its progress and *Locate…* stay in view.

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

#### On the library, the command palette acts on the roll you selected

Remove, Locate and the palette's other commands for a roll used to act on the last roll you opened, even with another
one selected in the library. They now act on the selected roll, as Export already did.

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

#### Review's layouts are in the command palette, and a frame's tip names your key for Edit

The palette sets Review's layout directly (_Review layout strip_), as it already set the surround. Pointing at a frame
in Review says the key that edits it, also after you change that key.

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

#### The import's scan setup step says what a setup is

A scan setup is the rig you scan with: the light, the lens, and which side of the film faces the camera. The step now
says so at the top, and how Halid uses it, so it doesn't read as only the flat-field.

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

#### On a Mac, an import or export left running behind another app goes as fast as in front

macOS slows an app it thinks nobody is using, and an export behind your browser could take four times as long or more.
Halid now tells macOS it's working while an import, analysis or export runs, and lets it rest the app once it's done.
