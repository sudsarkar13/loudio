# Your library, Projects in Chat and documents: the plan

**State, 27 December 2026: 0%, none of the seven steps is started.** They wait for the owner, who said on that day that
Loudio Code is to be built differently and gives the next instructions. What Loudio has already, from before this
plan, is in section 5. Written on 21 December 2026 from the owner's decisions. Nothing here is
built until the owner says so. Each step is marked **Done**
below once it is built, and its tests go in a record like
[SYSTEM_AND_MEMORY_TESTS.md](SYSTEM_AND_MEMORY_TESTS.md).

## 1. What the owner wants

- **Your library** in Chat's sidebar, in place of Documents (renamed on 21 Dec 2026, `4a11369`): one
  place for everything Chat has made, by kind.
- **Projects in Chat**, as Code has: a project groups chats and holds its own instructions and files,
  which every chat in it can use.
- **Documents that do real work:** presentations, Word documents with proper margins and alignment,
  tables, columns and images, formatted emails, better-looking pages, interactive pages, charts and
  diagrams, and editing what was made.
- **Scheduled** and **Plugins** in the sidebar later. Neither is planned yet: schedules are only named as
  a later idea in the Feature guide, and plugins nowhere. Each gets its own plan when the owner asks.
- **Same on every system:** Mac, Ubuntu and Windows get the same library, names and texts.

## 2. Your library

**Tabs:** Recents, Made and Chats. Scheduled is added once schedules are built, so there is never an
empty tab.

- **Recents:** what was made or opened lately, newest first.
- **Made:** everything Chat has made, as cards with a small preview, a name and when it was last
  changed. Filters by kind. Each opens in the chat that made it, as Documents does now.
- **Chats:** every chat, searchable, as in the sidebar but with more room.

**Make something new:** a row of tiles above the cards: Docs, Slides, Sheets, Design, Data, Whiteboard
and Make your own, as the owner described. **Every tile shows now** (owner's choice). A tile whose kind is not built yet
says so when picked, and nothing is started. A tile that works opens a new chat with a first line
ready, such as "Make a document about …".

**Kinds:** read from the file Loudio keeps, never guessed by the model: `.md` and `.docx` are Docs,
`.html` Design, `.pptx` Slides, `.xlsx` and `.csv` Sheets, a chart or diagram Data, and so on.

## 3. Projects in Chat

- **A project holds** a name, instructions (plain text the model reads first in each of its chats) and
  files (kept in the project's own folder under Loudio's data, never somewhere the person did not
  choose).
- **The sidebar** gets a Projects row in Chat, like Code's. A chat can be started in a project or moved
  into one.
- **Every chat in a project** reads its instructions, and can search and read its files. Writing to the
  project's files waits for an OK, as Chat's documents do now.
- **Deleting a project** puts its files in the Bin and keeps its chats, moved out of the project; the
  card says so before.

## 4. Documents

Most of the layout is Loudio's own code, not the model's: a small model writes the words and picks a
kind and a look; Loudio builds the file. The model never writes the bytes of a `.pptx` or `.docx`.

| Kind | What Loudio makes | Needs |
| :-- | :-- | :-- |
| Docs | `.md` now; `.docx` with margins, headings, lists, tables, columns and images | A Rust package that writes `.docx`. Its name, source and size are asked before download |
| Emails | A formatted email, copied or saved as `.eml` | Nothing new |
| Design | Better-looking HTML pages, and interactive pages that run in Loudio's own view, offline | Nothing new |
| Slides | `.pptx` from an outline: title, bullets, images, a few looks | A Rust package that writes `.pptx`, asked first |
| Sheets | `.xlsx` or `.csv` with formulas and formats | A Rust package that writes `.xlsx`, asked first |
| Data | Charts and diagrams, drawn by Loudio from numbers the model gives | Nothing new, if drawn as SVG |
| Edits | "Make the title bigger", "add a slide": Loudio changes the file and shows the change on a card | Nothing new |

## 5. The steps

| Step | What it adds | Status, 27 Dec 2026 | What Loudio has already |
| :-- | :-- | :-- | :-- |
| **L1. Your library page** | The three tabs, the cards, kinds read from files, all tiles | Not started | The sidebar row "Your library" and a plain list of what chats made; each opens in its chat (`DocumentsPage.tsx`). No tabs, cards, previews, filters or tiles |
| **L2. Projects in Chat** | Projects with instructions and files; the sidebar row | Not started | Projects in Code only, with files and `LOUDIO.md` as instructions |
| **L3. Design pages and emails** | Looks for HTML pages, interactive pages, formatted emails | Not started | Chat writes an `.html` page and shows it beside the chat, with scripts off. No looks, and no emails |
| **L4. Word documents** | `.docx` with margins, tables, columns and images | Not started | Chat writes `.md` only |
| **L5. Slides** | `.pptx` from an outline | Not started | Nothing |
| **L6. Sheets and charts** | `.xlsx`, `.csv`, charts and diagrams | Not started | Nothing |
| **L7. Editing what was made** | Changes to any kind, each on a card | Not started | A document is corrected by hand beside the chat, or written again by the model |

## 6. Questions, asked only when their step starts

- **L1:** what each card shows, and how the tiles look. The owner leads the design.
- **L2:** whether a chat can be in more than one project; how much of the instructions a small model can
  take before it answers worse.
- **L4 to L6:** which packages, with name, source and size, before any download.
- **Later:** Scheduled and Plugins, each with its own plan.
