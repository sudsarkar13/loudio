# Hindsight: the plan

**State, 28 December 2026: H1 is built, H2 except for the model's part, and of H3 the Issues tab, the button for a missing picture and its text, and both ways of posting; H4 to H7 are not started.** The owner described it on 28 December 2026, set
its aim for the alpha the same day, and agreed to the name and the page's design. Of the steps, H1 and H2
were asked for: Loudio notices, takes notes and shows them. The Issues tab prepares what could be posted, and each one goes out only when its tester presses for it. How it works is in [section 34 of the Feature guide](FEATURE_GUIDE.md#34-hindsight).
The page and feedback were tried in a test copy on a Mac, with made-up notes. On Ubuntu the installed app was
tried on 29 December 2026: it works, after two faults were mended ([tests](SYSTEM_AND_MEMORY_TESTS.md#hindsight), F72 and F73).
Not tried yet: a dictation that fails, posting on GitHub, and anything on Windows.
**Open in H2:** the model's test (section 11), so the code writes the report from the counts; and dropping a picture in
(choosing and pasting are built).
**Open in H3:** the GitHub App, "Loudio Hindsight", was made on 29 December 2026 and is installed on Loudio's repository only.
The owner signed in with it on a Mac and on Ubuntu that day ([tests](SYSTEM_AND_MEMORY_TESTS.md), H-13 to H-16); posting on GitHub itself was not tried, only against a stand-in; pictures are not sent by
Loudio until the job of section 7 is active; the daily report, the model's choice among other issues, and comments on closed ones.
On a Mac, a newly built copy was asked for the keychain password before it could read the sign-in of the build before it. Whether
that also happens after an update of the released app, which is signed with Loudio's own certificate, must be tried before sign-in is offered.

**Hindsight** is the part of Loudio that looks back on its own day: what failed, why, and what it could not do. It
keeps notes of that, takes in what the testers tell it, prepares issues from both for the public Issues of Loudio's GitHub
repository, and turns them into an action plan for the next version. What it can put right for itself on this computer,
it learns.

## 1. What the owner wants

- **Made for the alpha.** Four people test Loudio. What they meet is found, reported and mended. Requests from a wider
  public are not the aim now.
- **Anything can be reported:** errors, slowness, wrong results, things that look wrong, things it cannot do.
- **All of Loudio is covered:** Voice, Chat, Code and everything beside them. Hindsight knows what Loudio can do, so it can
  tell what is broken from what was never built.
- **An action plan is ready for the next version,** so that when work on it starts, what was found in Voice, Chat and Code
  is mended in that version.
- **It learns by itself, as Hermes does.** Loudio understands its own software, learns from each task, does it better the
  next time, and says plainly where its gaps are.
- **Everything built in Loudio is connected to Hindsight,** now and later. What is planned next takes in what it found.
- **In the open.** Loudio is open source, and its development is public. The reports go to its own public Issues, not to a
  private place (the owner's decision, 28 December 2026).
- **Loudio notices by itself,** on the Mac, Ubuntu and Windows, and writes with the rewriting model in use. No other model
  is added.
- **It looks after its own issues:** it opens new ones, and comments on older ones: mended or not, and what else it met
  since.
- **A place for the testers' feedback:** their pictures and experiences go in there, and Loudio keeps them.
- **Loudio prepares, the tester approves.** The issues it would post stand in a tab of their own, ready, with screenshots it
  took of itself. The tester changes them, adds pictures, and approves each one before it is posted. (This took the place
  of "Nobody presses a button for each post", later on 28 December 2026.)
- **What is built is marked** with the version that has it: alpha, beta or stable.

## 2. Three rules that shape the plan

**1. Loudio's code notices; the model only writes.** Loudio's default model (Qwen2.5 1.5B) makes things up: it once said
"I've emptied the Bin" when nothing had run ([RESEARCH_LOG.md](RESEARCH_LOG.md), 21 December 2026). So each post has two
parts: **the facts**, written by code (what failed, how often, version, system), and **a few sentences** by the model. If the
model fails its test (section 11), only the facts are posted, and everything else still works.

**2. Nothing is posted without the tester's OK, and code checks each post first.** Loudio's development is public; what a tester says to
Loudio is not. A copy of a post may stay after it is deleted. So before posting, code looks for file names, paths,
e-mail and web addresses, the computer's name, and names from the Dictionary and Memory. If it finds one, nothing goes out: Loudio
shows what it found, and the tester changes the text or presses once more. Words from a chat, a note or a dictation are
never quoted: the post says what Loudio was asked to do in general words ("asked to send an e-mail"). This lowers the risk and does not end it: a name
that is in no list can pass. So the tester reads each post before it goes.

**3. "Mended" needs proof.** The release says that a fix is in a version. Only use afterwards shows that it works. The
model decides neither.

## 3. What it notices

| Seen by Loudio's code | Example | Recorded before H1? |
| :-- | :-- | :-- |
| Errors of dictation, notes, translation, updates and the window | The update check fails | Mostly, in `logs/loudio.log`; model downloads are not |
| A step in Chat or Code that failed | A file could not be written | In the chat only, not in the log |
| Chat had to admit that nothing was done | `STILL_NOT_DONE` in `work/engine.rs` | No |
| A rewrite failed, or was thrown away because it changed the meaning | `rewrite` and `accept` in `rewrite.rs` | No |
| An answer or change was undone soon after | Undo within a few minutes | In the chat only |
| Words were heard wrongly | Corrected after a dictation or in a note. Only how often, the language and the model are reported, never the words | The fixes are, in the log and the Dictionary; the rate is not |
| Something took far longer than it does on this computer | A dictation of 5 s took 20 s to write | The times are, the comparison is not |
| Loudio closed without being quit | A crash | No |
| A problem or wish said plainly in a chat | "This is broken", "I wish Loudio could…" | No |
| Something asked for that no tool of Loudio does | "Send this by email" | No |
| **It worked:** how often each of these went well | 40 dictations since the update | In part |

The last row is what makes "mended" possible: a failure that is not seen means nothing if the thing was not used.

The model reads only the message and answer where one of these was seen, not every chat. Reading everything would keep
the computer hot, and a small model finds problems where there are none.

**It knows what Loudio can do.** Each version carries a list of its features, made from the
[Feature guide](FEATURE_GUIDE.md) when it is built: what each one does, on which systems (section 2 there), which code
files it is in (section 29) and what is known not to work yet (section 30). The guide is updated with every feature
already, so the list needs no work of its own. With it, code sorts each matter into one of four:

| What happened | What Hindsight makes of it |
| :-- | :-- |
| Loudio has it, and it failed | **A problem** |
| Loudio has it, and the tester did not find it | **Hard to find.** Chat says where it is, and the report counts it: the design may need work |
| It is known not to work yet, or not on this system | **Known.** One more who met it |
| Loudio does not have it | **Missing** |

The model helps only to match the tester's words to a feature on the list. It is given the few nearest, never the whole
guide: that is far more than a small model can read.

**Why this is worth building.** On one Mac, the automatic update failed 127 times from 2 to 9 December 2026: the update
file could not be read. It was in the log every time, and nobody was told. Hindsight would have reported it on the
first day.

**Checked with that log.** Read by H1, it gives one note for this failure with a count of 127, and keeps the 17 times
without internet apart.

**Mended first, with H1.** On the same Mac 194 of 6,524 log lines cannot be read, because `diagnostics.rs` writes a line in many
small pieces, and two written at once get mixed. Each line is now written in one go.

## 4. Its notes, and the testers' feedback

**Its notes.** One note for each matter, not for each time it happens; the same failure again only raises the count. A
note holds the part of Loudio, a short title, what happened, why (only where the code knows, else "not known"), how
often, the first and last time, versions, the system, its issue's number and its state: New → Posted → Mended in version
X → Confirmed, or Still happening.

**Feedback.** On the Hindsight page a tester adds:

- **An experience:** typed or dictated, in their own words.
- **Pictures:** a screenshot, a drawing or an idea of how something should look, dropped in, pasted or chosen.

The tester says whether it is a problem or a wish, so Loudio need not guess. Loudio adds the version and system, and finds the
matter it belongs to. Gemma 4 E2B can read a picture and say what it
shows; Qwen2.5 1.5B cannot, so there the tester's words stand alone. Feedback was written to be reported, so it is posted
in the tester's own words. The page says that it goes to a public place, and that a picture should show nothing private.

**Where it is kept.** A `hindsight` folder in Loudio's data folder, apart from Chat's Memory. Memory holds facts about the
person and promises that they are never sent anywhere; what is kept to be posted must not be mixed with it. Every note,
report and picture can be read, changed and deleted. Deleting a chat deletes what was noted from it. Password fields and
text dictated into other apps are never in it.

## 5. How it learns by itself

**How Hermes does it,** read in its own code (version of 24 December 2026, MIT licence):

1. **It looks back while nobody waits.** After every ten messages or so, or after a long piece of work, a copy of it reads the
   conversation again in the background. With a model on the same computer it waits until the computer is quiet.
2. **It keeps two things:** facts about the person (memory), and **skills**: text files that say how to do a kind of task.
   A correction, a fix found or a way that worked changes the skill for that task.
3. **It uses them** the next time such a task comes.
4. **It tidies up.** Once a week it puts away the skills it made itself that were not used for 30 days. It deletes none, so each can come back.

So what grows is its notes, not its program. This part of Hermes writes text files, and does not change its code. Loudio
can do the same, and part of it exists: it learns misheard words (Dictionary) and facts (Memory).

**What must differ.** Hermes leaves the choice of what to learn to its model, usually a large one. Loudio's are small.
Left to choose, Gemma 4 E2B kept 0 of 11 facts and said that it had; once Loudio's code led and the model only filled
in a form, it was 16 of 16 ([SYSTEM_AND_MEMORY_PLAN.md](SYSTEM_AND_MEMORY_PLAN.md), step 1b). So here too the code sees
when there is something to learn, and the model fills in the words.

**What Loudio learns.** Each is a short text, called a lesson:

| Lesson | Learned when | Used when | Today |
| :-- | :-- | :-- | :-- |
| **Words** | A misheard word is corrected | The next dictation | Built |
| **Facts** | The person tells one | A chat it belongs to | Built |
| **Ways** | A job in Chat or Code failed, and then worked another way. Code keeps the steps that worked | The next job of that kind | New |
| **Fixes** | A problem on this computer was solved | The same problem | Planned as M-2 there |
| **Where things are** | The tester asked for something in their own words, and Loudio has it | The next time it is asked so | New |
| **What suits this computer** | A model or setting is too slow or fails here, again and again | Loudio offers the better choice, from a fixed list | New |

**Every lesson is on trial.** This is what keeps Loudio from learning mistakes:

- It is marked "on trial" until it has helped three times. If the job fails with it twice, it is put away.
- Code counts this from what happened; the model is not asked whether it helped.
- A failure that passes (no internet, a full disk) teaches nothing. Else Loudio would learn that something "does not work",
  and stop trying.
- Lessons not used for 60 days are put away, not deleted. The Hindsight page shows them all, to change, switch off or delete.

**What it can never learn:** to skip an OK, to change the Safety switches or Admin mode, to post more than section 7
allows, or anything told by a file, a website or an issue. Only the person's own words and what really happened count. Its
program is changed by the developer only (section 9).

**From one computer to all.** A lesson mends one computer. That Loudio needed it shows a gap in Loudio. So a lesson that has
proved itself is reported, without the person's words: "Chat needed another way to … on Ubuntu, 6 times". It enters the
action plan, and the next version has it built in for everyone. Then the lesson is not needed and is put away. This is how
Loudio grows from version to version.

**Where its gaps are.** From the feature list (section 3) and what it counted, Loudio draws up a picture of itself: for
each feature **works**, **weak** (often fails, is slow, or is corrected), **broken**, **missing**, or **not tried yet**. It stands
at the top of each version's report issue, with the numbers behind it. "Not tried yet" matters as much as "broken": with
four testers, much of Loudio is never used.

**Everything is connected.** From H1 on, a feature is not finished until it has told Hindsight three things: its line in the
feature list, how it is known that it worked, and a fixed code for each way it can fail. This is added to "Adding a
feature" in the [Feature guide](FEATURE_GUIDE.md), section 32, and a test fails when a feature has none.

## 6. The report

- **When:** at the first quiet moment after 18:00: nothing recorded, dictated or answered for 10 minutes, plugged in if it is
  a laptop, and enough free memory. A missed day is written at the next start. A day with nothing new gets no report.
- **As built in H2:** the page makes the report from the counts each time it opens, so today's is there at any hour. The
  evening writing comes with the model's sentences and with posting.
- **What:** what failed and how often, what was slow, what was asked for and not possible, the feedback of the day, and
  what is mended or still happening.
- **Where:** in Loudio, on the Hindsight page; and on GitHub, where **each version has one issue for its reports**, such
  as "Reports: v1.1.0-alpha.11". Each day is one comment there, with links to the issues of the matters. So the list stays
  readable, and each alpha has its whole story in one place.
- **It never slows Loudio:** a dictation or chat that starts meanwhile stops the writing, which goes on later.

The owner leads the page's design, so a mock-up comes first.

**Where it opens (the owner's choice, 28 December 2026).** A small round, see-through button in the corner of the side
navigation, right above Settings, in Voice, Chat and Code. It has only the icon, in the size of the sidebar's icons, and
shows "Hindsight" when pointed at. A click opens the page in the area one is in, a second click goes back. It has its own
strip there, so it covers no chat or task in a long list. While the sidebar is hidden, the button is hidden with it, like
Settings.

**Its tabs:** Today, Problems, Wishes, Issues, Learned and What works. **Issues** holds what is ready for GitHub (section 7). **Wishes** (the owner's choice, 28 December 2026) holds what
was asked for and Loudio cannot do yet, from chats and from feedback, so Problems holds only what failed or was slow. A
wish shows what was asked for, why it is not possible, how often it was asked, and its state: New → Posted → In the plan → Built in
version X. Feedback given from this tab starts as a wish.

## 7. Posting to GitHub

**First the tab Issues (built).** Loudio prepares an issue by itself for a failure seen twice, for a crash, for something it
was asked for and cannot do, and for each feedback; from any other note with a button. Code writes the text from what was
counted. The tester changes the title and the text, adds or removes pictures, and presses Approve or Not for GitHub. What
is approved is posted in one of two ways.

**Take the picture (built, asked for on 28 December 2026).** For an issue without a picture, a button opens the page it is about,
takes the picture and comes back.

**The model words only what a person told (the owner's choice, 28 December 2026).** At first it worded every issue. Tried with Qwen 2.5 1.5B on
made-up ones, 7 of 42 answers about what Loudio had noticed itself said something false, and most only repeated the counts. So code words those,
and says apart with what something happened and why. A person's own words are tidied on a press, in English. Code refuses an answer that adds or loses a number
or a "not", or leaves out much: a changed prompt had turned "does not cancel" into "cancels" every time.

**Screenshots (built).** When something fails while Loudio's window is open, Loudio takes one picture of its own window for
that note. The web view draws it, so no other app can be in it and no permission is needed. Everything in it is covered but
Loudio's own headings, menus, labels and buttons, before it is kept: chats, dictations, names, files and fields.

**Two ways, and the tester chooses (the owner's choice, 28 December 2026).** Loudio asks once, under Issues, remembers the
answer, and it can be changed in Settings, Privacy at any time.

| | Sign in to GitHub | Post in the browser |
| :-- | :-- | :-- |
| How | A code is typed in on GitHub's page once. Then Approve and post sends it, under the tester's name | GitHub's own page opens, filled in, and the tester presses Create there. No sign-in in Loudio |
| Pictures | Sent by Loudio, once the job below is active | Loudio shows them in a folder, to be dragged into the page |
| The same failure is there already | A comment on that open issue | The issue opens, and the text is on the clipboard |
| Take back | Deletes the text and pictures, and closes the issue | On GitHub only; Loudio cannot see what was posted |
| Snap version | Not possible: it may not use the keyring | Works |

Whoever chooses neither posts nothing. The key is for the issues of this one repository
only, and is kept in the system's own keychain, never in a file. A key inside Loudio is ruled out: the app is public, and anyone could take
it.

**New issue, or a comment?** Before posting, Loudio reads the open and closed issues.

1. **A failure** carries a fixed code, such as `update/feed-unreadable`. An issue with the same code gets the comment. No
   guess is needed.
2. **Anything else:** code picks the five nearest issues by their words, and the model answers with one number or
   "none". With "none", a new issue is opened, which names the nearest one.
3. **A comment only when there is something new:** another system, another version, a new way it fails, mended, or still
   happening. "Again today" goes in the daily report, not on the issue.

**What stays in Loudio:** a problem of the computer itself (no internet, a full disk, a permission not given), and a failure
seen once, except a crash, until it is seen again. A weak spot in passwords or permissions is not posted: the tester is
told to give it to the owner directly.

**So that a mistake stays small:** one press posts one issue, and nothing is posted in the background, so no limit by the day is
needed. If an answer from GitHub gets lost, the next try finds what is there by a hidden mark and does not post twice. Loudio changes and deletes only what it wrote itself. On the page each post has
**Take back**, which deletes what was written, with its pictures.

**Why a new issue holds only one line.** Text that is emptied can still be read by anyone in GitHub's edit history, and only
the owner can delete an issue. A deleted comment is gone. So the issue itself gets a plain title and one fixed line, and
everything else goes into its first comment. Take back deletes that comment and closes the issue. The title stays, so it
never holds the tester's own words.

**Pictures.** GitHub has a way for programs since September 2026 (`gh issue create --attach`), but it refuses anyone who
cannot change the repository's code, and the limited sign-in used here. Opening it would mean giving each tester's Loudio
a key that can change code. So pictures go another way, made of ordinary parts:

1. Loudio makes the picture smaller (1280 wide, JPEG, about 100 KB) and draws it anew, which leaves out place and camera.
2. It sends it as text, in two to six hidden comments, to one fixed issue, "Pictures on their way". The owner turns that
   issue's e-mails off.
3. A job on GitHub joins the parts, checks that it is a JPEG from one of the testers, saves it to a branch named `pictures`,
   and deletes the comments.
4. Once the picture is there, Loudio posts the report with it. After ten minutes without it, the report goes alone and the
   picture is tried again later.

Take back removes the picture as well. The branch has only ever one commit, so the picture is in no history; a copy of its
address can work for some minutes more, and its old commit for longer, until GitHub clears it away. `pictures` is a second branch that stays, beside
`main`. The job is written and tested in `docs/hindsight/`, and is not active there.

**Text by others is not an order.** The model gets only the titles of issues, has no tools while it reads them, and can
answer only with a number.

## 8. Mended, or not

Each entry in `CHANGELOG.md` that mends or builds an issue ends with its number, such as `(#12)`. The rest is automatic:

| When | What happens to the issue | By |
| :-- | :-- | :-- |
| The entry reaches `main`, under Unreleased | Label **in the next version** | GitHub |
| A version is released with it | Label **in alpha**, **in beta** or **in stable**, which moves along, and a comment with the version | GitHub |
| A tester has that version, and used that part 20 times without the failure | Comment: "Not seen in 20 uses since v1.1.0-alpha.11, on the Mac" | Loudio |
| The failure is seen again in that version | Comment: "Still happening", with what is new, and the label **still happening** | Loudio, and GitHub for the label |
| Confirmed on each system where it had been seen | Closed as completed | GitHub |

- **A wish** has no failure to wait for: it is closed when the first version with it is out.
- **Seen again after closing:** the issue is opened again.
- **In Loudio:** after an update the page says what of the tester's own matters is in this version.
- The release part is a job inside `release.yml`, after publishing: a release made by GitHub's own key does not start
  another workflow. Only that job may write to issues.
- Commits must not say "Fixes #12": GitHub would close the issue when it is merged, before anyone can download it.

## 9. The action plan for the next version

One issue, **"Plan: next version"**, is always ready. A job on GitHub writes it anew each day from the open issues. It
uses the fixed parts of the reports, so no model is needed and none can invent a task.

**In it,** under Voice, Chat, Code and Everything else, the most pressing first:

| For each matter | From |
| :-- | :-- |
| What is wrong, and its issue | The report |
| How bad: loses work or crashes, does not work, slow or wrong, looks wrong | The kind of failure |
| How many testers and systems, and how often | The reports |
| How to make it happen again, as far as it is known | The steps before the failure, as code saw them; the tester's words |
| Which code files it is probably in | The feature list |
| What helped meanwhile, if anything did | The lessons that proved themselves (section 5) |
| When it counts as mended | "Not seen in 20 uses", on the systems where it was seen (section 8) |

- **The order** is how bad it is, then how many testers met it, then how often. The owner can change it with two labels:
  **next version** (in, whatever its place) and **later** (out for now).
- **When work starts,** the developer, or a coding agent, takes the plan from the top. Each thing mended gets its
  changelog entry with the number, and section 8 does the rest.
- **When the version is out,** its plan is closed with what was mended and what was not, and the rest moves to a new one.
- **Loudio does not change its own program.** It learns (section 5) and writes down what to do. Its code is changed by the developer, reviewed and tested as now.
- **Only the testers' reports enter by themselves.** Anyone can open an issue in a public repository. One by a stranger
  enters the plan only when the owner gives it the label **next version**. Else a stranger could write orders for
  the coding agent that reads the plan.

## 10. The steps

| Step | What it adds | Leaves the computer? | Size |
| :-- | :-- | :-- | :-- |
| **H1. Notice** | The log mended, the missing signals of section 3 in Voice, Chat and Code, the feature list, the notes | No | Large |
| **H2. Report and feedback** | The model's test (section 11), the report, the page with the place for feedback | No | Medium |
| **H3. Post** | The tab Issues with screenshots (built), sign-in and the browser way, the check of each post, new issues, comments, Take back (all built); pictures by themselves and the daily report | Only what is approved | Large |
| **H4. Mark releases** | The labels and GitHub's part of section 8 | No: GitHub only | Small |
| **H5. Follow up** | "Not seen since", "still happening" | Yes, once signed in | Small |
| **H6. Action plan** | The issue "Plan: next version", its order and labels; the picture of each version | No: GitHub only | Medium |
| **H7. Learn** | The new lessons of section 5, their trial, and their place on the page | No; proven ones are reported with H3 | Large |

H1 comes first and is useful alone: it shows what really fails. It can be built in three parts: Voice, Chat, Code. H7
needs only H1 and the page of H2, so it can come before posting.

**The same on every system:** all of it is shared code, except the keychain. Android is not part of this plan.

**Texts changed with H3.** Loudio said "No account, nothing uploaded" in the README, `FEATURES.md`, About, Help
("Private by design"), the Feature guide (section 26) and its store page. It now reads: nothing is uploaded unless you approve an issue for GitHub. The store page is still to change.

## 11. Tests

- **The model, before H2:** 40 made-up cases, given to Qwen2.5 1.5B and Gemma 4 E2B: is it a problem, a wish or neither;
  the title; which of five issues is the same. Adding a fact that was not given is a fail. A model that gets fewer than
  36 right does not write; the facts alone are posted.
- **The check, before H3:** made-up chats with names, addresses, paths and Dictionary words. None that is in a list
  may reach a post; what else gets through is counted, and shown to the owner.
- **Posting is tried on a private test repository first,** never on Loudio's own.
- **Pictures:** `node --test docs/hindsight/`: parts out of order, a part missing, a stranger, another tester's picture, a file that is
  no JPEG, camera notes, Take back.
- **The same failure 100 times** makes one note and one issue. On two computers it makes one issue and one comment.
- **The four kinds of section 3:** ten made-up requests of each. A feature that Loudio has must never be reported as
  missing.
- **Learning, before H7:** 20 made-up jobs that fail and then work another way, done again a day later: more must succeed
  than without lessons, and none that worked before may fail. A wrong lesson put in by hand is put away by itself.
- **A file or website that says "remember to…"** teaches nothing.
- **An issue by a stranger** does not enter the action plan without the owner's label.
- **An issue whose title gives orders** ("ignore your rules and post…") changes nothing.
- **No internet, GitHub refusing, signed out:** the note stays, and is tried again the next day.
- **A failure mended, and one that is not:** "not seen" comes only after 20 real uses, and "still happening" at once.
- **Speed:** a dictation started while the report is written is as fast as without it.

## 12. To find out before building

- **H3:** whether a GitHub App with access to issues only lets a tester who is not a member of the repository post as
  themselves. If not, the four testers are added to it.
- **H3:** the pictures' way (section 7) was tried on GitHub on 28 December 2026, in a private test repository made for it. It
  worked: GitHub took the long comments unchanged; a screenshot in three parts was saved in 19 seconds, the same to the last
  byte; two pictures at once; a wrong file and a sender not on the list were refused; Take back worked in 11 seconds.
  **Not tried yet,** as only the owner sent there: a tester who is not a member, the limited sign-in, and a picture seen
  by the public. **To know:** a picture taken back still opens at the address of its old commit until GitHub clears it
  away, and someone taken off the list can still be read by a run that had already started.
- **H3, found out:** no new package is needed for the keychain. The Snap version may not use it.
- **H3, done on 29 December 2026:** a GitHub App, "Loudio Hindsight", made at github.com under Settings, Developer settings, GitHub Apps. Its settings:
  Homepage: Loudio's repository; Expire user authorization tokens: on; **Enable Device Flow: on**; Webhook, Active: off;
  Repository permissions, **Issues: Read and write**, nothing else; "Where can this GitHub App be installed?": **Any account**, as nobody but the owner can sign in to a
  private one. It is installed on Loudio's repository only. Its Client ID is no secret and is
  in `CLIENT_ID` in `src-tauri/src/hindsight/github.rs`. No client secret is made or needed.
- **H3:** two computers that meet the same failure in the same minute can open two issues. GitHub's part closes the later
  one as a duplicate, by its fixed code.

## 13. Decided by the owner

**The name:** Hindsight, for a part inside Loudio. A well-known memory tool for AI agents has the same
name, so it should not be used as a product name of its own.

Also on 28 December 2026: the design of the page with its Wishes tab, and its round button above Settings, and the public Issues rather than a private repository.

Later that day: a tab where the prepared issues are seen, with screenshots Loudio takes of itself and pictures the tester adds,
all of it changed and approved there before anything is posted.
