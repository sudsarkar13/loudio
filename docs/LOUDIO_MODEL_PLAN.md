# Loudio's own model: plan

Status: **wanted** (2026-12-12; on hold from 2026-12-05). The way chosen is to
start from an existing open model and teach it, not to build one from nothing.
Stage 1 is built (text only, no audio); the steps are in
[TRAINING_GUIDE.md](TRAINING_GUIDE.md) and the results in
[RESEARCH_LOG.md](RESEARCH_LOG.md). Each later stage is agreed before it is built.

**State, 27 December 2026: about 10% done.** Stage 0 partly: the rewriting models are scored (the
Scores tab in Settings, Models; a 358 MB starting model scored 0 of 16 on rewriting), but there is no
test set of dictations and no word-error score for speech yet. Stage 1 partly: training examples
(text) are kept and exported (FEATURE_GUIDE section 21); a note's recording is kept until deleted,
and a line the person corrects keeps what Loudio heard, so notes give audio with corrected text.
There is still no switch that keeps dictation audio. Stages 2 to 4 are not started; no model has
been trained (TRAINING_GUIDE step 3, "not yet tried").

The model is for Loudio's own work, rewriting first. It is not a general
assistant: one this small cannot be, and Anthropic's terms do not allow Claude to
be used to build a competing one.

## Goal

One small model of Loudio's own, shipped as a download link, that:

- turns speech into text (English first; more languages later);
- punctuates and drafts: commas, question marks, quotes, sentence case;
- rewrites into the tones (Exact, Light, Clearer, Shorter, and the agentic input
  tone, which is the most wanted);
- can keep being trained on new data.

Until it exists, Loudio uses **two models at a time**: one for speech to text
(through whisper.cpp) and one for text and pictures (through llama.cpp), which
does the rewriting and, later, automations. People may choose any model listed
on the Models page for each job.

## What exists today

| Job | Model | Size on disk | Used by |
|---|---|---|---|
| Speech to text | Whisper small (MIT) | 465 MB | every dictation, History files, notes |
| Rewriting | Qwen2.5 1.5B Instruct Q4_K_M (Apache-2.0) | 1.0 GB, ~1.3 GB in memory | tones, punctuation pass, edit by voice, summaries |
| Optional | NLLB-200 (CC-BY-NC, non-commercial) | 3–7 GB | translating out of English only |
| Optional | pyannote + CAM++ via sherpa-onnx | 98 MB | speaker labels in notes |

Findings that shape the plan:

- The 1.5B rewriting model handles punctuation and light polish but fails the
  agentic tone: it cannot reliably turn a ramble into a structured prompt, or
  apply a spoken change to the whole field.
- NLLB's licence forbids commercial use. With English as the only focus, it is
  the first candidate to remove.
- Training a model from scratch is out of reach (tens of thousands of hours of
  audio, a GPU cluster). "Our own model" means **fine-tuning an open model** and
  shipping the result under its licence.

## Stages

### Stage 0: measure before training (no GPU needed) — partly

1. Build a test set of real dictations: audio, the correct text, and the wanted
   output for each tone. Start with 200 English clips: Indian English accents,
   the user's own vocabulary (names, product words), short and long, quiet and
   noisy.
2. Score the current two models on it: word error rate for speech; for tones,
   meaning kept (no flipped statements, see "Shorter" bug), punctuation right,
   structure right for the agentic tone.
3. Every later model must beat these scores before it ships.

### Stage 1: collect training data inside Loudio (opt-in) — partly: text examples, and notes' audio with corrected lines

Loudio deliberately keeps no audio today. Training needs pairs, so:

- add an off-by-default switch, "Keep my recordings to improve Loudio", with a
  clear size limit and a delete-all button;
- when on, store the audio, Whisper's text, and the text the person ended with
  (after their own corrections, which learn-from-corrections already notices);
- store tone pairs: the spoken text and the accepted rewrite;
- nothing leaves the Mac unless the person exports it.

### Stage 2: fine-tune the speech model — not started

- Fine-tune Whisper small (or a distilled English Whisper) on Stage 1 audio for
  accents and vocabulary. Rent a GPU for hours, not buy one.
- Convert to ggml for whisper.cpp, so the app code does not change.
- Ship only if it beats Stage 0 scores.

### Stage 3: fine-tune the rewriting model — not started

- Pick a base that fits an 8 GB Mac alongside Whisper (1.5B–4B, Q4). Candidates
  to compare at the time: Qwen 2.5/3 small instruct (Apache-2.0), Phi mini (MIT),
  Gemma small. On 2026-12-12 Gemma 4 E2B (Apache-2.0) did best by far in the
  tests behind the Models page's scoreboard, so it is the base to start from; it
  takes about 1.8 GB of memory, as half of it stays on disk. Not yet tried on
  an 8 GB Mac.
- Train on tone pairs (LoRA), with the agentic tone as the main target:
  ramble → points and bullets; "change X to Y" → full rewritten prompt.
- Convert to GGUF for llama.cpp.

### Stage 4: one model for both (the end goal) — not started

- Models that take audio and follow instructions exist (Gemma 3n, Phi-4
  multimodal). Re-check at the time: size on an 8 GB Mac, speed of a 5-second
  dictation, and whether llama.cpp runs their audio side.
- A single model is simpler to train and ship, but is not automatically smaller:
  it stays loaded all the time. Adopt it only if it matches Stage 2 + 3 quality
  at similar memory.

## Shipping the model

- Host files on GitHub Releases or Hugging Face under a Loudio account.
- Pin each file's SHA-256 in the app, like the speaker models, and download only
  when the person asks.
- Version models separately from the app, so a better model ships without an
  app update.

## Open questions

- Odia: Whisper has none. Out of scope while English is the focus.
- Where tone pairs come from before enough users opt in: write them by hand for
  the agentic tone, or generate drafts with a large model and correct them.
- Whether to remove NLLB translation now that English is the focus.
