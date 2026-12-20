# Research log: small models for Loudio

What was tried, what was measured and what was decided, newest first. Add an
entry for every experiment, including the ones that failed, with enough detail
to repeat it. No examples, names, accounts or passwords: this file is public.

Measured on one laptop unless said otherwise: AMD Ryzen 7 5700U with its built-in
graphics, 16 GB of memory, Ubuntu, llama.cpp b13132 (Vulkan).

## Open questions

1. Can a model of 250 to 360 MB learn Loudio's rewriting? It scores 0 of 16
   before any training (2026-12-12).
2. How many corrected examples does that take?
3. Does Gemma 4 E2B run well on an 8 GB Mac M1? It needs about 1.8 GB here.
4. A rewrite in parts takes about 10 seconds for every 100 words. Can it start
   while the person is still speaking?

## 2026-12-12: long dictations, in parts

At about 16 tokens a second, Gemma 4 E2B rewrites some 110 words in the 10
seconds allowed. A longer dictation is now given to it 70 words at a time.

Where it is divided matters. Whisper wrote a rambling 461-word dictation as one
sentence. Divided before "and", "... image generation | and video generation is
not part of this" came out as if images were included: the opposite of what was
said. Dividing first at a sentence's end, then after "okay", then before "so",
"but", "because" and "then", and before "and" only as a last resort, fixed that.
461 words took 31 to 42 seconds, and 150 words 21.

It still misreads some of a ramble: from "vision also but image generation and
video generation is not part of this" it made all three excluded.

## 2026-12-12: a 358 MB model, before training

VisionPsy2 490M (244 MB, and 114 MB for pictures), the starting point for a small
model of Loudio's own.

| Rewriting | Code | Automations | Reasoning | Memory | Pictures | Speed |
|---|---|---|---|---|---|---|
| 0/16 | 0/6 | 0/5 | 1/5 | 3/3 | 9/10 | 105 tokens/s |

It is six times as fast as Gemma 4 E2B and reads pictures as well, but cannot
follow an instruction about text: asked to tidy a request it answers it, and it
gives Kyoto as Japan's capital. Training on one narrow job may fix the first. It
will not fix the second: that knowledge does not fit in a model this size.

**Decided:** the small model is for rewriting only. General chat, code and
automations stay with Gemma 4 E2B.

## 2026-12-12: half of Gemma's memory was not needed

1.7 GB of Gemma 4 E2B is lookup tables, of which a few rows are used per word.
llama.cpp copied them to memory. Read from disk instead, with
`LLAMA_ARG_NO_HOST=1` and `LLAMA_ARG_LOAD_MODE=mmap`:

| | Memory | Typical rewrite | Rewriting test |
|---|---|---|---|
| Before | 3.4 GB | 1.5 to 1.8 s | 16/16 |
| After | 1.8 GB | 1.5 to 1.8 s | 16/16 |
| After, without graphics | 1.5 GB | 1.9 s | not run |

It kept its speed when held to 700 MB beside the graphics memory.

Tried without gain: guessing ahead from the text (`ngram-mod`, `ngram-simple`)
and with Gemma's own helper model (`draft-mtp`); moving only the output table
(`-ot token_embd=CPU`), which slowed writing from 16 to 10 tokens a second; and a
2-bit version, which saved 0.6 GB but fell to 1 of 6 on code and 5 of 10 on
pictures.

**Mistakes to avoid:**

- Gemma thinks before answering unless told not to. Loudio told it so in one of
  the two places it asks, so every Clearer and Shorter rewrite failed without a
  message, and the tests missed it because they switched thinking off
  themselves. Test through Loudio's own path.
- Phi-3.5 mini needs about 6 GB beyond its size for a 16,384-token conversation.
  Run beside Gemma, it used up the memory and ended the desktop session.

## 2026-12-12: which model for text and pictures

The same 45 tests for each: 16 of rewriting, through Loudio's own prompts and
checks; 6 of code, which is then run; 5 of choosing and filling in tools; 5 of
reasoning; 3 of memory, one in an 8,000-token text; and 10 of pictures. Each was
run once, so a difference of one or two says little.

| Model | Size | Rewriting | Code | Automations | Reasoning | Memory | Pictures | Passed |
|---|---|---|---|---|---|---|---|---|
| Gemma 4 E2B | 3.4 GB | 16/16 | 5/6 | 5/5 | 5/5 | 3/3 | 9/10 | 43/45 |
| Qwen2.5 3B | 2.1 GB | 14/16 | 4/6 | 5/5 | 4/5 | 3/3 | none | 30/35 |
| Llama 3.2 3B | 2.0 GB | 11/16 | 5/6 | 4/5 | 5/5 | 3/3 | none | 28/35 |
| Qwen3-VL 2B | 1.6 GB | 12/16 | 3/6 | 5/5 | 5/5 | 3/3 | 8/10 | 36/45 |
| Qwen2.5 1.5B | 1.1 GB | 9/16 | 2/6 | 4/5 | 5/5 | 3/3 | none | 23/35 |
| VisionPsy2 850M | 0.6 GB | 7/16 | 0/6 | 1/5 | 5/5 | 2/3 | 10/10 | 25/45 |

Phi-3.5 mini did not finish: at 7 tokens a second it ran out of time partway
through the rewriting test. Before that it passed 7 of 10 there, 2/6 on code, 1/5
on automations, 4/5 on reasoning and 3/3 on memory. Qwen3-VL 4B is not tested yet.

Also tried, and not added: Qwen3.5 2B (no better than Qwen3-VL 2B, and slower
with pictures) and LFM3-Omni 2B (changed the meaning of requests). Both were
scored with an earlier version of the tests.

The picture tests used private screenshots, so only the questions' kinds are
recorded: totals and lowest price on an invoice, reading a table and a sidebar
in an app, two figures in a terminal, and naming what three photos show.

**Decided:** Gemma 4 E2B is the suggested rewriting model from 12 GB of memory.

## 2026-12-21: Chat's tools with Qwen 2.5 1.5B

The owner found that the small model answered questions about the computer without
looking. Measured with `tool_choice_by_a_model` in `work/engine.rs`: 26 questions
asked with Chat's own instructions, tools and reading, on a llama-server started
as Loudio starts it (Loudio quit, one model, Ubuntu laptop).

| | Right | Done by Loudio itself |
| :-- | :-- | :-- |
| Chat as it was (`d164912`) | 11/26 | none counted |
| Loudio acts first, fewer tools, false claims asked again | 22/26 | 16 |
| The same, and no tools for a model that picks them poorly | 24/26 | 18 |

What went wrong before: it said "I've emptied the Bin" with no tool run; it
called a clean with numbers 1 to 5 before any list, and once wrote numbers past 70;
it looked at the computer for 2 of 10 questions; and offered tools at all, it
refused a pancake recipe and a letter as beyond it. The same two questions with no
tools were answered well; a one-line prompt or temperature 0 did not help.

**Decided:** Loudio does plain requests itself (looks, notes search, "clean 1 and
2", "empty the bin", "remember that…"), a Chat is offered only the tools of use
now, and a model under 5/5 on automations is offered only `write_file`, and only
when a document is asked for. Still missed: notes the person does not ask for
("My name is Ravi…"), and the letter was written in the answer, not as a file.

The laptop reached 100 °C in the first run and 85 to 91 °C in the others, with a
cool-down below 62 °C before each.
