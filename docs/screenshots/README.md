# Store screenshots

These PNGs are what GNOME Software, KDE Discover and the Ubuntu App Center show
on Loudio's page. They are **not** packaged into the `.deb` — stores download
them over HTTP from `raw.githubusercontent.com`, so they only need to be
committed to `main` and pushed.

## What to add

Drop five PNGs here with these exact filenames. The names and captions are
already wired up in
[`src-tauri/appstream/io.github.sudsarkar13.loudio.metainfo.xml`](../../src-tauri/appstream/io.github.sudsarkar13.loudio.metainfo.xml)
— add the files and they appear, no config change needed.

| Filename | Caption already set | What to capture |
| :-- | :-- | :-- |
| `01-help.png` | What Loudio does: dictation in any app, tones, notes and snippets | The Help page, top |
| `02-voice-commands.png` | Voice commands for editing selected text | Help, scrolled to "Commands you can say" |
| `03-settings.png` | Settings for dictation, editing by voice and notes in calls | Settings → General |
| `04-models.png` | Speech and rewriting models, and how each fits this computer | The Models page, top |
| `05-model-details.png` | A model's details: size, memory, licence and source | Models, a rewriting model opened (one not downloaded, so no home folder path shows) |

`01-help.png` is marked `type="default"` and is the one used as the primary
thumbnail, so make it the most representative shot.

Pages that show your own dictations, names or email addresses (Home, History,
Dictionary, Snippets, Tone) are left out on purpose: these images are public.
They were taken on macOS with the window at 1280×720 points, scaled to
1600×900. Android screenshots follow once the Android app is developed.

## Requirements

- **Format:** PNG.
- **Size:** between 620x351 and 3840x2160. Aim for **1600x900 or 1920x1080**.
- **Aspect ratio:** keep all five consistent — 16:9 is ideal. Stores letterbox
  anything that disagrees, which looks untidy in the carousel.
- **Content:** window only, no desktop background or window shadow if you can
  avoid it. Use real transcripts rather than lorem ipsum, and avoid anything
  personal in the audio history — these are public.
- **Theme:** either is fine, but be consistent across all five.

On Ubuntu, `Alt`+`PrtSc` captures the focused window without the desktop behind it.

## After adding them

```bash
git add docs/screenshots/*.png
git commit -m "docs: add store screenshots for AppStream metadata"
git push origin main
```

Then confirm each URL resolves before cutting a release — a 404 shows as a blank
slot in the store:

```bash
for n in 01-help 02-voice-commands 03-settings 04-models 05-model-details; do
  url="https://raw.githubusercontent.com/sudsarkar13/loudio/main/docs/screenshots/$n.png"
  printf '%-18s %s\n' "$n" "$(curl -s -o /dev/null -w '%{http_code}' "$url")"
done
```

All five should print `200`. Screenshots must be on `main` **before** the
release is published, because stores fetch them from the `main` branch URL.

## Validating the metadata

```bash
appstreamcli validate --pedantic src-tauri/appstream/io.github.sudsarkar13.loudio.metainfo.xml
```
