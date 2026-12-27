# Note-taker: plan for approval

Date: 2026-12-03. Keep this file out of the public repository, like the other planning notes.

**State, 27 December 2026: about 90% built.** Phases 1 to 3 work; phase 4 works for Google Meet
only. How it works today: [FEATURE_GUIDE.md, section 8](FEATURE_GUIDE.md#8-notes-for-calls-and-meetings);
on each system: section 2.

## What was asked

Record long conversations (hours), transcribe as it goes, split into meetings,
write notes (title, discussion, headlines) that can be renamed, tell speakers
apart, and use the screen to name participants. Everything on this computer.

## How it works

1. **Two audio streams.** Your microphone, and the Mac's sound output (the other
   people in a call), captured with ScreenCaptureKit (macOS 13 and later). The
   two streams give "You" and "Others" labels for free and reliably.
2. **Transcribe while recording.** Each stream is cut at pauses (the same
   splitter mixed-language dictation uses). While one piece is transcribed,
   recording carries on, so a three-hour meeting is ready minutes after it ends,
   not hours. Text is appended to the note as it arrives, so a crash loses at
   most one piece.
3. **Notes.** When the meeting ends, the local model writes a title, a summary,
   decisions and action items, working through a long transcript in parts. The
   1.5B model is weak at this; the 3B model (2.1 GB, measured on 2026-12-02) is
   the better choice for notes. Titles can be renamed.
4. **New meetings.** A meeting app opening or closing (Zoom, Teams, FaceTime,
   Meet in a browser tab), or a long silence, starts a new note.

## Phases

| Phase | Delivers | Needs | State, 27 Dec 2026 |
| :-- | :-- | :-- | :-- |
| 1 | Notes page; start and stop by hand or from the Bar; mic and system audio; live transcript with You and Others; title, summary, decisions and action items; rename and delete | Screen & System Audio Recording permission | **Done.** Works on macOS, Ubuntu and Windows. Also built: importing a recording, correcting lines (by hand and by voice), keeping and saving the recording |
| 2 | Detects a meeting starting and offers to take notes; splits into separate notes when a meeting ends | Nothing new | **Done.** The Bar offers notes when a call app takes the microphone; notes started that way end with the call, so each call is its own note. Works on macOS 14+ and Ubuntu (GNOME extension); Windows built, untested |
| 3 | Tells the other speakers apart (Speaker 1, Speaker 2), renamable | A speaker model on this computer (about 30 to 100 MB) | **Done.** A 55 MB download, "Tell speakers apart". Works on macOS and Windows; Ubuntu built, untested |
| 4 | Names participants from the meeting window | Reads the meeting window's text on screen; opt-in | **Partly.** Built for Google Meet, through a Chrome extension instead of reading the screen; works on macOS. the Zoom app next, and a guest bot later, on Ubuntu |

## Decisions for you

1. **Consent.** Recording other people without telling them is illegal in many
   places. Proposal: Loudio never starts on its own; it offers ("A meeting
   started. Take notes?") and shows a recording indicator while it runs.
2. **Audio.** Proposal: keep text only, as History does; an option keeps the
   audio for 14 days.
3. **Reading the screen (phase 4).** It sees whatever is in the meeting window,
   including shared screens. Proposal: off by default, names only, nothing
   stored but the names.
4. **Start with phase 1?**

What was built: (1) Loudio only offers, and nothing is recorded without a click; (2) a note's
recording is kept until it is deleted, not 14 days, as recordings are kept to train Loudio's own
models; (3) names come from the Google Meet page through an extension, not from the screen; (4) yes.

## Known limits

- System audio capture is macOS 13 and later; the Windows and Linux versions are built since.
- Speaker separation on this computer is less accurate than cloud services,
  especially with crosstalk.
- A long meeting's summary takes a minute or two with the 3B model.
