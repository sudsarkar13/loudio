# Active Context — Loudio

Updated 25 December 2026.

## Where things stand

- Version `1.1.0-alpha.10` (19 December). Stable is `v1.0.7`.
- Unreleased work is on `feat/loudio-code`, not yet on `main`. It is listed under `[Unreleased]` in `CHANGELOG.md`.

## Current focus

System jobs and memory in Chat (`docs/SYSTEM_AND_MEMORY_PLAN.md`):

| Step | State |
| :-- | :-- |
| Look and explain, memory, cleaning Loudio's files | Done |
| System caches and Bin, closing programs | Done |
| Memory files by topic (1d) | Files built; remembering fixes and checks for known problems to come |
| Admin cleanups | Ubuntu built; Mac and Windows to come |
| Commands, helpers (MCP, drivers), other apps | Not started |

Also in the unreleased work: Loudio's own read-aloud voice, thinking levels, low memory and disk warnings, the Safety section, Chrome profile cleaning, rename and delete for chats.

The latest sitting tested Chat's system jobs and memory on macOS and recorded the `pw-dump` problem on Ubuntu (see `progress.md`).

## Planned, not started

- Your library, Projects in Chat and documents: `docs/LIBRARY_AND_DOCUMENTS_PLAN.md`.
- Controlling the computer by voice: `docs/COMPUTER_CONTROL_PLAN.md`, after the system and memory work.
- System tools and memory builds beyond the above are on hold until the owner is present.

## Working rules

- Build in small steps and show each to the owner before the next.
- Mark a step **Done** in its plan once built.
- Chat-model tests by the agent wait until the system and memory plan is complete; the owner tests Chat.
- Commit and push are allowed without asking; tagging and releasing need approval.
- The owner is the sole commit author, with no co-author lines.
