# How to shoot a flat-field

A flat-field is one frame of nothing but your light, through your lens. Halid divides every frame by it, which takes
out the falloff the lens and the light add towards the corners, so the edges match the middle. It's optional, but
strongly recommended. Shoot one for each scanning setup, and use it on every roll. This guide is also in the app:
*Help → Flat-field guide*, or click the *No flat-field* badge.

## Set up as for the roll

- Use the **same lens, aperture, focus distance and magnification** as the roll. Don't refocus or zoom between the
  flat and the roll.
- Leave the holder **empty**, just the light, or put **clear, unexposed leader** in it. Clear leader also gives the
  film base.
- Shoot RAW with the same camera and settings. A slightly blurred flat is fine: Halid blurs it anyway, so dust and
  texture on the light don't print.

## Expose to just below clipping

- Expose so the **brightest channel sits just below clipping**. Halid checks it when you add the flat, and warns
  when it's clipped, underexposed (the brightest channel under about a quarter of full scale), or doesn't match the
  roll's camera, size or orientation.
- **Scan the roll in manual exposure,** every frame at the same settings. Left to choose (aperture priority,
  program), the camera exposes each frame differently. Halid follows each frame's exposure, from its EXIF, but only to
  about a tenth of a stop, and a flat-field fits only the aperture it was shot at. Halid tells you when you import a
  roll scanned that way.
- **Set it so the rebate sits just below clipping too:** the brightest channel of the film's unexposed rebate. An
  underexposed scan loses the dense highlights.

## When to take a new one

- Whenever you change the lens, the aperture, the magnification or the light source.
- A scan keeps the flat it was made with, so a new flat changes nothing already imported. *Change setup…* (`U` on the
  roll page) moves a scan to another setup and renders it again.
- **Corrected a setup?** Replace its flat, or change its distortion or side, in *Manage setups…*, or pick the other
  film side when you import with it. Each scan made with it asks the next time you open it: `Enter` uses the setup as
  it is now, `K` keeps the scan as it was. On the roll page, *Change setup…* on a scan and its own setup picked again
  does it at once. A flat you bring in at import isn't a correction, so older rolls aren't asked about it.

Add the flat when you import a roll, at its scan setup, or later from the roll page. Without one, Halid still
converts the roll, and leaves the frames' edges out of its levels.
