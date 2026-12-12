# Training Loudio's own rewriting model

How to go from your own dictations to a model Loudio can use. Every step can be
picked up on another computer or account: all that is needed is this repository
and your exported examples.

Steps marked **tried** were done and checked. The others are written from the
tools' own documentation and are to be corrected when first followed.
What was learned along the way is in [RESEARCH_LOG.md](RESEARCH_LOG.md); the goal
and stages are in [LOUDIO_MODEL_PLAN.md](LOUDIO_MODEL_PLAN.md).

## Before you start

**What this model is for.** Dictation clean-up: punctuation, the Clearer and
Shorter tones, and editing by voice. A model this small can do one narrow job
well. It cannot do everything a large assistant does.

**Rules on the data.**

- Never use text written by Claude, ChatGPT, Gemini or similar services as the
  text to learn from. Anthropic's terms do not allow Claude's output, or Claude
  itself, to be used to build a general assistant that competes with it;
  specialised tools are allowed. Check the terms again before widening the goal:
  <https://support.claude.com/en/articles/12326764-can-i-use-my-outputs-to-train-an-ai-model>.
- Text written by Gemma 4 or Qwen3-VL (Apache 2.0) may be used. Qwen2.5 3B's
  licence is for research only, and Llama's asks for "Llama" in the new model's
  name, so the converter leaves both out.
- This repository is public. Examples, exports and trained files made from them
  never go into it. `loudio-examples*.jsonl` is in `.gitignore`.
- Passwords and access tokens are never written down here, in a notebook that is
  shared, or in a commit.

## Accounts

| Account | For | Needed |
|---|---|---|
| Hugging Face | downloading the starting model, publishing yours | step 4 (publishing) |
| Google | Colab, a free GPU in the browser | step 3 |
| Kaggle | the same, if Colab has no GPU free | only as a fallback |

Sign in to each yourself, in your own browser, and keep the password in your
password manager. For Hugging Face, make an access token under Settings, Access
Tokens, with **write** access only when you publish; in Colab, store it under the
key icon (Secrets) as `HF_TOKEN`, not in a cell.

Colab and Kaggle do not promise how much GPU time is free, and it changes. Save
your work to Google Drive or download it before a session ends.

## Step 1: collect examples (tried)

1. In Loudio, open Settings, Privacy, and switch on **Keep examples for
   training**. It is off until you do.
2. Choose **Clearer** or **Shorter** on the Tone page, with Gemma 4 E2B as the
   rewriting model. Only those two tones are used for training.
3. Dictate as usual. Each dictation of 4 to 400 words is kept as text.
4. Open **Training examples** (Settings, Privacy, Review). For each one, fix the
   text until it is exactly how you would want it, then approve it. Delete any
   with names, addresses or anything else you would not share.

The fixes matter most. An example approved unchanged only teaches a small model
to copy Gemma; one you corrected teaches it something Gemma gets wrong.

Aim for 200 approved examples for a first trial and 1,000 or more before
expecting a better model. These are rules of thumb, not measurements.

## Step 2: export and convert (tried)

1. On the Training examples page, press **Export approved**. Read through the
   file once more.
2. Turn it into chats:

   ```bash
   python3 scripts/training/to_chat.py ~/Downloads/loudio-examples.jsonl ~/loudio-training
   ```

   It writes `train.jsonl`, and `held-out.jsonl` with about a tenth of them,
   which the model must never be trained on. The instructions in each chat are
   read from `src-tauri/src/rewrite.rs`, so training matches real use.

## Step 3: train on a free GPU (not yet tried)

Start with Qwen3.5 0.8B: it has a ready-made free notebook, an Apache 2.0
licence, and needs about 3 GB of GPU memory to train.

1. Open Unsloth's notebook list, <https://unsloth.ai/docs/get-started/unsloth-notebooks>,
   and the **Qwen3.5 0.8B** notebook. Choose File, Save a copy in Drive.
2. Choose Runtime, Change runtime type, and pick a GPU (usually a T4).
3. Run the cells that install Unsloth and load the model. Do not switch on 4-bit
   training: Unsloth advises against it for Qwen3.5.
4. Upload `train.jsonl` with the folder icon, and replace the cells that load the
   notebook's own data with:

   ```python
   from datasets import load_dataset
   dataset = load_dataset("json", data_files="train.jsonl", split="train")
   ```

   Keep the cell that applies the chat template, pointed at the `messages`
   column, with thinking off.
5. Train for one to three passes over the data. Stop when the loss on
   `held-out.jsonl` stops falling: past that it is memorising.
6. Save as GGUF with the notebook's export cell, `q4_k_m`, and download it.

Then repeat with VisionPsy2 490M (`qvac/VisionPsy2-490M`, Apache 2.0). It is a
cut-down Qwen3.5, so the same notebook should load it. It is the one that meets
the size wanted: 244 MB, or 358 MB with its picture part.

## Step 4: test before using it (tests tried, on other models)

Start the model as Loudio does, on Linux:

```bash
LLAMA_ARG_NO_HOST=1 LLAMA_ARG_LOAD_MODE=mmap llama-server -m model.gguf --port 18080 -c 16384 --parallel 1 -ngl 99 --jinja --reasoning off
```

Loudio's own copy of `llama-server` is in
`~/.local/share/io.github.sudsarkar13.loudio/runtime/llama/`. Then, in another
terminal:

```bash
cd src-tauri && PORT=18080 cargo test --lib rewriting_by_a_model -- --ignored --nocapture > /tmp/rewriting.txt
```

```bash
python3 scripts/model-tests/rewriting.py /tmp/rewriting.txt
```

```bash
python3 scripts/model-tests/skills.py 18080
```

**Mind the memory.** Quit Loudio first, run one model at a time, and keep 2 GB
free. Two models at once used up a 16 GB computer and ended the desktop session.

The model is worth using if it passes at least 14 of the 16 rewriting tests and
does better on `held-out.jsonl` than the model it started from. The other tests
do not matter for a rewriting model.

## Step 5: publish and add to Loudio (not yet tried)

1. Make a model repository on Hugging Face. State the starting model, its
   licence, how many examples were used and the test scores. Do not upload the
   examples.
2. Add the model to `REWRITE_MODELS` in `src-tauri/src/rewrite.rs` with its exact
   size in bytes and its scores.
3. Add what happened to the research log, whether it worked or not.
