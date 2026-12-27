# Dictation workflows: reference and Loudio blueprint

Date: 2026-12-01. Companion to `DICTATION_ROADMAP.md`. Proposal only.

Source: static reading of Wispr Flow 1.6.1655 (packaged code, interface text,
database migrations, native helper messages). Nothing was run or observed live,
so order and timing are inferred. Everything is described in our own words.
Replicate **behaviour**; design our own visuals, sounds, wording and code. Keep
this file out of the public repository unless publishing it is intended.

## 1. One dictation, start to finish

1. **Key down.** The mic is opened early, before the gesture is confirmed, so the
   first word is not clipped.
2. **Gesture.**
   - Hold: push-to-talk. Release ends it.
   - Double tap: locks hands-free. Press again to finish.
   - Triple tap or Escape: cancel.
   - Very short taps and "another shortcut was pressed" are discarded.
3. **Listening.** Start sound, overlay shows live audio level. Other audio is
   muted or paused. A muted or silent mic raises a warning.
4. **Context snapshot** (taken alongside recording): app name, bundle id, type,
   URL; text around the cursor (capped at 500 characters); words read from the
   screen; variable and file names in code editors; dictionary (starred first);
   user's name; previous result.
5. **Processing.** Audio is sent compressed; the server returns the raw
   transcript and a cleaned version. There are fallback transports and a
   fallback speech engine.
6. **Paste** (section 3).
7. **Save** to history: raw, cleaned, app, language, confidence, latency, status.
8. **Watch for edits** in that text field for up to 60 seconds; corrections feed
   the dictionary.

Sessions are limited to 20 minutes, with a warning in the last minute.

## 2. States

```text
hidden / resting
  -> initializing -> ready
  -> listening (push-to-talk | hands-free)
  -> processing
       -> pasted -> resting
       -> cleanup done (show changes / undo)
       -> error (retry from history)
  any state -> dismissed (cancel, too short, no internet, too long)
```

Saved result statuses distinguish: formatted, raw, fallback, empty, no audio,
error. Loudio should keep the audio for anything that is not a clean success.

## 3. Inserting text

1. Remember the focused app and element when dictation **starts**.
2. Save every clipboard type, not only plain text.
3. Offer the new text on the clipboard lazily, then send Cmd+V.
4. If no app asks for the data before a timeout, treat the paste as failed and
   show "press the paste-last shortcut".
5. Restore the previous clipboard.
6. Fallbacks: reactivate the app, then use the remembered element.

Edge cases they handle: keys still held down when pasting, secure input fields,
browsers that drop pastes, rich-text targets, optional "press enter" by voice.

The lazy-clipboard check (step 4) is the non-obvious one: it detects failure
without being able to read the target field.

## 4. Text features

| Feature | Behaviour |
| :-- | :-- |
| Auto cleanup | Four levels: exact words; remove fillers and fix grammar; edit for clarity; rewrite for brevity |
| Style | Separate tone for personal messages, work messages, email, everything else |
| Transforms | Saved prompts applied by shortcut to selected text, or automatically after dictation; shows changes |
| Instruct | Speak a command about selected text, or ask for a draft. Input is classified as dictation, instruction or settings change |
| Dictionary | Terms, replacement rules, starred terms, auto-learned from edits |
| Snippets | A spoken trigger expands to saved text |
| History | Search, replay audio, retry, copy, undo cleanup. Audio retry window is 14 days |

## 5. Design

- **Overlay:** its own transparent window, no frame, never takes focus, above
  other windows, on every desktop space, near the bottom of the screen under the
  cursor, draggable. Clicks pass through outside the control.
- **Main window:** history, dictionary, snippets, style, transforms, scratchpad,
  insights, notetaker, settings.
- **Menu bar app:** no Dock icon.
- **Sounds:** distinct cues for start, stop, hands-free lock, paste.
- **Onboarding:** sign-in, permissions, mic test, language, shortcut, then "try
  it" practice in mock apps, then style choices.

For Loudio: no sign-in; extend the System Readiness window into onboarding
(permissions, mic test, language, shortcut, try it).

## 6. Notetaker (later)

Detects a meeting (mic in use, calendar), records mic and system audio, shows a
live transcript, then refines it, labels speakers, writes a summary with action
items, and offers chat, folders and sharing.

Loudio would need system audio capture (a macOS API with its own permission and
version floor), speaker identification (Whisper does not do it) and a local
summarising model. It is a second product. Revisit after dictation works.

## 7. Suggestions for Loudio

Plan, platforms and phases are in `DICTATION_ROADMAP.md`. Behaviour notes:

- Build the hotkey states (sections 1 and 2) as one pure, tested Rust module
  shared by every platform.
- Hold-`Fn` is macOS-only and needs a native event tap. Windows and Linux need a
  different default shortcut.
- Context awareness: app type first, text near the cursor second. Skip screen
  reading and screenshots.
- The stacked auto-copy in the studio stays as it is.
- Strictly local: cleanup that Wispr does on servers will be weaker or slower on
  an 8 GB machine.
