# RustPainter

An auto-painter for signs and canvases in the game Rust, meant to be much faster
than dot-matrix painters. One of those estimated 4h40m for the author's logo on a
large canvas.

Instead of dithering the image and printing it dot by dot with a size-1 brush,
RustPainter paints the way a person would:

- **Back to front.** The majority (background) color goes down first with the biggest
  brush. Each color may spill onto pixels a later color will cover anyway, so only the
  last color on each pixel has to be precise.
- **Big brush to small.** Wide areas get long back-and-forth rows. Edges, curves and
  thin lines get continuous strokes that follow the shape. Smaller brushes only clean
  up what bigger ones can't reach.
- **Few, long drags.** The game fills a drag with brush dabs, so time goes into stroke
  count and corners, not pixels. Strokes are straightened where possible and joined
  into one drag wherever the brush can cross between them harmlessly.

It only sends mouse/keyboard input and reads the screen, like other sign painters. It never
touches the game's memory.

![RustPainter's window: your picture, how it will paint, and the painting settings](docs/screenshots/window.webp)
*Planning a pixel-art snake for a banner: Auto picked Blend, and the middle shows how it will paint.*

![The snake painted on a banner in Rust](docs/screenshots/banner.webp)
*The finished banner in game.*

## Install

Download `rustpainter.exe` from the project's Releases page and run it. The first time, it
offers to install itself for your Windows user, with no administrator prompt: into
`%LOCALAPPDATA%\Programs\RustPainter`, the Start menu and **Settings → Apps**. Afterwards,
start it from the Start menu, and delete the download.

Say No to run it from wherever it is without installing; it won't ask again for that
version. You can still install it later from the window (**About**, bottom left, →
**Install**). The zip on the Releases page holds the same exe with the license and this
how-to.

Windows may warn that it "protected your PC", because the exe isn't code-signed. Choose
**More info → Run anyway**. Each release lists checksums (`SHA256SUMS.txt`) and a build
attestation (`gh attestation verify rustpainter.exe --repo Freeflite/RustPainter`). These
prove the exe was built by the project's GitHub Actions from the published source.

Your sign setups, calibration, settings and previews live in `%LOCALAPPDATA%\RustPainter`.
That holds for an installed copy and for a downloaded one.

**Uninstall** from Settings → Apps. It removes the program, its shortcut and its Apps
entry, then asks whether to delete your setups and calibration too (keep them if you'll
install again).

## Getting started

1. **Set up the sign (each time you move to another sign).** In Rust, open the sign,
   press the camera button (reset view) and keep UI scale at 1.0. In RustPainter, click
   **Set up sign…**, then click into Rust and press **F9**. On the screenshot that opens,
   drag a box around the canvas and double-click it. Then drag a box from the top of
   TOOLS down to the bottom of the colour picker and double-click it. Check that the
   markers sit on the controls, then press **Enter**.

   Then it measures the sign: click into Rust and press **F9** again. It paints two thin
   diagonal lines and three dots (about 15 seconds; your painting covers them). The
   lines' stair steps show the sign's own texture pixels (each kind of sign has its own
   texture resolution), and the dots show how wide each brush SIZE paints there, so
   nothing about the sign is chosen by hand. Esc skips this, and the first painting's
   check measures it instead.

   **First run:** if this PC isn't calibrated yet, the same F9 carries straight on into
   calibration (about 2 more minutes), so a new PC needs nothing else.
2. **Pick a picture.** Click **Open image…** (or drop one on the window), crop it if you
   like, and choose a style and quality on the right. The middle shows how it will paint,
   and the bottom bar how long it will take.
3. **Paint.** Press **Paint**, click into Rust and press **F9**. Press **F9** again to
   stop; **Resume** carries on where it stopped. When it's done, it photographs the sign
   and compares it with the preview: the window says how close it came, and
   `out\check.png` in the data folder shows preview | painting | where they differ. Check
   the sign, then press **SAVE CHANGES** in Rust.

**Banners:** the camera button shows a banner too close, running off the top and bottom
of the screen (setup refuses a sign that does). Scroll the mouse wheel out over the banner
until all of it shows with a gap above and below, then set up. Paint from that same view;
if you close the sign, press the camera button and scroll out the same number of steps
(the painter stops if the view doesn't match setup). Setup snaps the box to the cloth's
outline against the grey backdrop, so the zigzag top and torn bottom are kept. The town
sign post works like any sign; it mirrors one face onto both sides, so one paint covers it.

**Don't zoom** otherwise. SIZE counts the canvas's own pixels, so zooming in only magnifies
the same dots; it adds no detail. Use the same view for setup, calibration and painting:
if the view doesn't match setup, the painter stops before painting.

**Calibrate…** (under *This PC*) runs the first setup's calibration again; do it after
changing resolution or graphics settings. Any sign, camera reset: it paints the canvas
black, then white and yellow test marks, for about 2 minutes. Press **CANCEL** in Rust
afterwards to throw the marks away.

Each painting's check also reads the sign's texture grid off the painted canvas and keeps
it with that sign's setup for later plans. Setting the same sign up again keeps what was
measured.

## The window

- **Sign (left):** the sign you're at. *Set up sign…* finds its canvas and the paint
  controls, then measures it: there's no list of signs to keep and no kind of sign to
  pick. Set up again whenever you move to another sign. The first setup on a PC also
  calibrates it; *Calibrate…* re-runs that after changing resolution or graphics settings.
  **While it works:** *Lock mouse & keyboard* (on by default) and *Status panel in game*
  (on by default); see "While it works" below.
- **Your image (middle left):** open or drop an image. Drag a box to crop it. The box is
  locked to the sign's shape; drag inside it to move it, double-click for the whole image
  (which fits in with bands of its border colour if its shape differs). **Stretch to
  fill** frees the box to any shape and stretches it (or the whole image) to fill the
  sign, squashing it if the shapes differ: a 9:16 phone picture on a 1:4 banner comes
  out at about 43% of its width.
- **How it will paint (middle right):** the simulated result, the reduced colours, or
  the fitted source. Scroll to zoom, drag to pan.
- **Painting (right):** style (**auto**, the default: it plans flat, blend and, for bright
  lines on a dark background, glow, then keeps the one that looks best for its paint
  time; or pick flat, blend or glow yourself) and tone (colour, grey, or green or
  amber like an old terminal screen). **Simple** mode has one **Faster / Better** slider
  that sets everything else (on the tiger: about 4 1/2 minutes at Faster, 10 at the
  default, 30 at Better); **Advanced** shows colours, detail, smoothing, speck size,
  brush tip, and for blend trim and texture, starting from where the simple slider was.
  The preview and estimate update as you change them. "Very close / close / rough" says how the
  painting compares with your image from a step back.
- **Paint:** press **Paint**, switch to Rust and press F9 (the window stays put: clicking
  into Rust puts it behind, or keep it on a second monitor). Press F9 again to stop.
  Progress shows at the bottom. If painting stops, **Resume** continues the same plan where
  it stopped, even if you've changed the settings since. The Resume button shows that
  plan's own time left; the estimate beside Paint is only for the current settings. If
  they differ, a yellow note says so: press **Forget**, then **Paint**, to use the new
  settings.

Settings are saved in `rustpainter-ui.json` (in the data folder above).

## Neon signs

Set up at a neon sign the same way (*Set up sign…*, camera button, F9). Setup sees
the neon editor and needs nothing drawn by hand:
- it reads the panel, including whether the sign is animated and how many frames it
  has (3 or 5);
- it finds the sign's mesh;
- with one more F9, it paints 4 white dots and erases them, to measure how big each
  brush size paints and whether the sign's texture is stretched.

The window then switches to neon:

- **What to paint:** a picture, a picture per frame (your own animation), or text in a
  Windows font, colour and boldness of your choice.
- **Animation** (animated signs): still, flicker, draw on, typewriter, word by word,
  pulse, grow in, flip, spin, wobble, scroll in any direction, bounce, shake or colour
  cycle. Presets that suit the picture are starred, and each shows its rough paint
  time.
- **Look:** filled shapes (logos), outlines (a neon line drawing; photos look best this
  way), or auto. Also how many colours, and bright neon colours.
- **Preview:** each frame's picture next to how it will look lit, looping like the
  sign. Frame tabs pause on one frame and show its strokes, and whether it starts as a
  copy of the frame before.

How neon gets painted:
- Dark parts of a picture are left unpainted, because dark paint barely shows. Any
  gap thinner than the smallest brush gets filled, since the glow would hide it anyway.
- Frame 1 is painted in full. Each later frame either copies the frame before and
  fixes what changed (paint over, erase what went dark) or starts fresh, whichever is
  quicker.
- Start on a blank sign: old paint stays wherever the new picture is dark.

## While it works

While RustPainter paints, measures a sign or calibrates:

- **Status panel:** a small panel at the top of the screen (or another edge, wherever it
  stays clear of the sign, its frame and the paint controls) says what RustPainter is
  doing, the step, how much is done and the time left, and how to stop. It never takes
  the focus and clicks go straight through it. Turn it off with the checkbox in the
  window.
- **Input lock:** the mouse and keyboard do nothing except **F9**, so a bump, a stray
  touch or a remote-desktop click can't spoil a stroke. This covers input from remote
  desktop tools too: only RustPainter's own input (which it tags) and F9 get through. F9
  frees them at once and stops the run. They also work again whenever the run pauses
  (another window took the focus), and on their own if the run ever goes quiet for 15
  seconds. Ctrl+Alt+Del always works. Turn it off with the checkbox in the window.

**Stopping:** press **F9** again at any time. With the input lock off, moving the mouse
stops it too. (Esc also works with the lock off, but Rust closes the sign editor on Esc.)

**If another window pops up** while painting, the painter pauses and lets go of the
mouse. Click back into Rust (not on the canvas) and press **F9**: it re-applies the brush
settings and repaints the stroke it was on.

Only one RustPainter can wait for F9 or paint at a time; a second one refuses to start,
so two copies can't fight over the mouse.

## Status

- [x] Planner, simulator and time estimate
- [x] Setup (screenshot, canvas and controls boxes, canvas edge snapping)
- [x] Calibration (hex field, brush size units, stroke length, input timing)
- [x] Auto-painter with safety stops and resume
- [x] Neon glow mode: soft brush and opacity
- [x] Blend mode judged from a step back: prunes specks, soft glazes for tone
- [x] Deep calibration capture and analysis
- [x] Built-in brushes (`crates/core/src/brushes`): what each of the 7 brushes leaves, from
      deep calibration (HDR off), so nobody needs to run it. Hard: flat colour and glazes;
      square: pixel art (typed 1/1.2 the size, as it comes out 1.2 times bigger); medium:
      soft-edged glazes and glows; soft: the faintest touches; splatter A/B and rough:
      texture. Clicks aim against the measured 2.5 px mark offset. The plan summary lists
      the strokes per brush.
- [ ] Screenshot touch-up pass for missed spots; zoomed, tile-by-tile painting;
      square and splatter brushes

## Layout

| Path | What it does |
|---|---|
| `crates/core` | Portable planning library: colors, stroke planner, simulator, time estimates, profile format |
| `crates/core/src/brushes` | The game's 7 brushes and what one click of each leaves (measured, built in) |
| `crates/winio` | Win32 wrappers: DPI, screen capture, synthetic mouse/keyboard, key polling, timing, the input lock, the status panel, and installing (shortcut, Apps entry) |
| `crates/picker` | Fullscreen screenshot box picker used by setup |
| `src/ui` | The window |
| `src/commands` | One file per command: `plan`, `setup`, `calibrate`, `deepcal`, `paint` |
| `src/deepcal` | Deep calibration: the test sheets, painting and capturing them |
| `crates/core/src/blend/texture.rs`, `busy.rs` | The texture pass and the busyness score it is judged by |
| `src/deepcal/analyze` | What the captured sheets show: screen colours, mixing, footprints, passes, drags, the check, timing |
| `src/game` | Sign editor knowledge: control positions, guarded input driver (with the status panel and input lock, `guard.rs`), setup file |
| `src/calib` | Calibration tests and image measurements |
| `src/paint` | Replays a plan in the game |
| `src/pipeline.rs`, `src/report` | Image to plan; preview images and summary text |
| `profiles/` | Paint-UI profiles (`rust-default.toml` is uncalibrated) |
| `src/install.rs`, `src/ui/about.rs` | Installing and uninstalling, the data folder, and the window's About section |
| `scripts/`, `.github/workflows` | Release build (strips build-machine paths, checks exploit mitigations), packaging, the install check, and CI |

## Building a release

Pushing a tag such as `v0.2.0` (with release notes in `docs/releases/v0.2.0.md`) has GitHub Actions build, test, install-check and publish the release. By hand:

```powershell
pwsh scripts\build-release.ps1     # target\dist\release\rustpainter.exe, no build-machine paths
pwsh scripts\package-release.ps1   # dist\: rustpainter.exe, the zip, SHA256SUMS.txt
pwsh scripts\check-install.ps1 dist\rustpainter.exe   # install, check, uninstall
```

## License

RustPainter is free for noncommercial use under the
[PolyForm Noncommercial License 1.0.0](LICENSE.md). That covers personal use, use by
noncommercial organizations, studying it and changing it. Anyone you pass it on to must
also get the license and its `Required Notice:` lines, which credit the original.

Selling RustPainter, or anything built on it, or using it commercially in any other way
needs the copyright holder's permission. Ask through the project's GitHub page.

Copyright 2026 FreeFlite.

## Command line

You don't need any of this to paint: the window does it all. Everything also works from
a terminal, though, and plans exactly the same way. The commands read and write `setup\`,
`profiles\`, `calib\` and `out\` in the folder they run in, so run them where your setups
live. For an installed copy that's the data folder:

```powershell
cd $env:LOCALAPPDATA\RustPainter
$rp = "$env:LOCALAPPDATA\Programs\RustPainter\rustpainter.exe"
```

From source, build it and run it in the project folder instead:

```powershell
cargo build --release
$rp = ".\target\release\rustpainter.exe"
```

Run `& $rp` with no command to open the window, or any command with `--help` for all its
options.

### Setup, calibrate and paint

- `& $rp setup` is the window's *Set up sign…*: press **F9** in game, draw the two boxes,
  **Enter**, then **F9** again to measure. It saves to `setup\` (look at
  `setup\check.png`). `& $rp setup --auto` finds the sign on its own and keeps your
  controls box, with no box drawing, then measures the sign the same way: handy when you
  move to another sign.
- `& $rp calibrate` is the window's *Calibrate…*. It writes `profiles\calibrated.toml`,
  plus `calib\report.txt` and `calib\canvas.png`.
- `& $rp paint logo.jpg` shows the plan, the time estimate and a preview
  (`out\compare.png`), then waits for **F9** in game. Afterwards it writes `out\check.png`
  (preview | painting | where they differ), `out\check.txt` (how far off, whether it lined
  up, and solid / see-through / texture strokes apart) and `out\paint_log.txt` (every step
  painted and how long each part took; a paint carried on after a stop adds to it). When
  painting stops early it prints a `--from STEP:STROKE` to continue where it left off.
  `--no-overlay` turns the status panel off and `--no-lock` the input lock.
- `& $rp plan logo.jpg` does the same planning without touching the game.
- `& $rp install` installs the copy you run, taking along the setups and calibration in
  the current folder if you have none installed yet. `& $rp uninstall` is the same as
  Settings → Apps; `--quiet` asks nothing and keeps your setups.

### Planning options

`plan` and `paint` take the same options. `--crop X,Y,W,H` (in image pixels) matches the
window's crop.

- `--auto`: plan flat, blend and (for bright lines on a dark background) glow, and keep
  the best trade-off: step-back difference plus paint time priced at `--trim`'s rate.
  Pixel art stays flat.
- `--glow`: neon mode. Dim halo colours become soft, low-opacity glows painted with the
  medium brush around the bright lines, instead of flat patches. Often faster too.
- `--blend`: the fast style for photos and detailed art. Flat colours paint the shapes,
  but every small stroke has to earn its time: specks that barely change how the
  painting looks from a step back (fur, foliage, grain) are left out, translucent glazes
  (low-opacity hard rows, soft-edged medium rows; the soft brush is faint in game) get
  those areas' overall colour right with a few long strokes instead, and a texture pass
  puts splatter and rough-brush flecks of the missing colours back where the image is
  busier than the painting. Examples: tiger photo at 16 colours 47m flat, 17m blend (the old blend took
  15m but lost the tiger's orange); smoothed skull 11m 54s flat, 7m 52s blend; simple
  logo 10m 15s flat, 5m 31s blend, looking the same. Flat stays crisper for pixel art.
  With blend, more colours cost little extra time (tiger: 32 colours 16m, closer to the
  photo than 16).
- `--trim 5`: with `--blend`, how hard to trim fine detail: 0 keeps every speck, 5 is
  the default, 10 is lean and fast (tiger at 16 colours: trim 3 22m, 5 17m, 8 13m).
- `--texture 1`: with `--blend`, how much looking as busy as the image counts next to its
  colour: 0 = no texture pass, 1 is the default, up to 3 for more flecks. A fleck may
  cost at most half the texture it adds in colour accuracy.
- `--detail 0.5`: a grid of two canvas pixels per cell, much faster and plenty for
  chunky art (the default 1 is one canvas pixel, the finest the brush can place).
- `--smooth 8`: blur the source first (sigma in its own pixels). Melts checkerboard
  dithering into the shades it imitates, which the game can paint directly: about half the
  time and smoother results (e.g. skullGarden: `--smooth 8 --detail 0.5 --colors 48`).
- `--tone grey|green|amber`: paint in shades of one colour, keeping every pixel's
  lightness (green and amber look like old terminal screens). Fewer colours, a little
  faster.
- `--brush square|round`: brush tip for flat colour. Square paints crisp squares and
  rectangles (the default with `--pixel-art`); round is the default otherwise.
- `--pixel-art --canvas 300x300`: for pixel art, scale with nearest neighbour onto a grid
  the size of the art, so every art pixel stays a crisp square. Example:
  `paint beachGarden.png --pixel-art --canvas 300x300 --detail 0.5 --colors 64 --min-area 1`.
- `--colors N`, `--min-area N` (merge specks; use `--min-area 1` for text-heavy art).
  For art with lots of text, `--colors 16 --min-area 1` keeps the lettering.
- `--denoise`, `--spill 0.16` (faster on noisy art, small visible errors),
  `--fit contain|cover|stretch`.

At a set-up neon sign, `plan` and `paint` also take `--preset spin`,
`--text "OPEN LATE" --font "Arial Black"`, `--frames b.png c.png` and
`--neon-style filled|outline|auto`. `plan` writes `out\neon_frame1.png` and on for each
frame.

### Deep calibration

You don't need to run this, and it's not in the window: what it found about every brush
is built into the app (`crates/core/src/brushes`). It's here to re-check them after a
game update, or to measure a new family of signs (neon signs have their own brushes).

To learn exactly how every move looks and what it costs (the basis of an actions library
the planner picks moves from), deep calibration paints 12 sheets of test marks, about
3,300 strokes in roughly 30 minutes, and saves a screenshot of each sheet with a record
of every mark. Colours are the typed hex values throughout (HDR can stay on): the
analysis learns how each typed colour shows on screen from the solid colours the sheets
paint, and reads every mark against what was under it on its own sheet.

| Sheets | What they teach |
|---|---|
| spots, big-spots | every brush (soft, medium, hard, square, rough, splatter A/B) at 8 sizes, repeated: footprints, and whether textured brushes repeat their pattern |
| opacity | every brush at 8 opacities with 1-5 passes, as spots, lines and back-and-forth drags |
| blends | 6 colours over 12 base colours at 4 opacities: how colours mix |
| textures | drags with soft and textured brushes at 5 spacings and 3 sizes |
| random | random brush, size, opacity, colour, passes and base colour: a check for the fitted models |

It only captures; the analysis runs afterwards on the screenshots, as often as needed,
without painting again. Use a blank sign you don't need (every sheet starts by painting
the whole canvas), and press CANCEL in Rust afterwards. Stopping (F9, or moving the
mouse with the input lock off) is safe: the next run carries on from the sheet that was stopped.
```powershell
& $rp deepcal --dry-run   # the sheets and their drawings (layout.png), no painting
& $rp deepcal             # paint them (F9 to start)
```
Results go to `setup\deepcal\` (the sign's setup folder): `program.json` with every
test, and per sheet `ground.png`, `bases.png`, `after.png` and `log.json` (how long each
setting change and stroke took). `--sheets 1,2` paints only those, `--again` repaints.
The sheets are laid out for the sign's canvas size, so a different sign can't carry on
a run started on another (delete the folder, or use `--out`, to start over).

Then work out what they show (any time, without the game; it reads whichever sheets are
finished):
```powershell
& $rp deepcal --analyze
```
This writes `setup\deepcal\analysis\`: `report.txt` (how typed colours show on screen,
which colour space the game mixes in, every brush's footprint and real size, what each
opacity and 1-5 passes really leave, textured drags, how well all that predicts the
random marks compared with the planner's built-in brushes, and what every setting change
cost), `model.json` (the same as numbers, for the planner) and `footprints.png` (every
brush's mark as read).
