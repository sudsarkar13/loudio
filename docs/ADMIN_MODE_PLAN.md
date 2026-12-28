# Admin mode: the plan

**State, 28 December 2026: A1 (Ubuntu) is built, and not yet tried in the installed app.** The owner described it and said
to start on 28 December 2026. A2 to A5 are not built.

## 1. What the owner wants

- **One password, once.** Loudio is made an administrator of the computer once, like `sudo` in a terminal, and then
  does admin work without asking for the password each time.
- **Offered when Loudio is set up,** with Skip. Later it is a switch in Settings, which asks for the password when it is
  turned on.
- **Off means off.** With the switch off Loudio has no admin rights, and the system asks for the password each time an
  admin task needs it, as today.
- **Only what a message orders.** In one message, Loudio carries out the admin work that message asks for, and nothing
  else.
- **A list of what it can and cannot do** with those rights.
- The same on Ubuntu, the Mac and Windows.

It is a second switch, below "Look after this computer" (Settings, Safety). That one is about Loudio's own cards; this
one is about the system's password.

## 2. The password is not kept; the permission is

Keeping the password in the system's keyring is the simple way, and the wrong one. Any program that gets it owns the
whole computer, it stops working when the password changes, and Loudio promises that it never sees a password.

What is registered instead is a **small helper program**, once, with the system's own password window:

| System | What is registered | Where it lives |
| :-- | :-- | :-- |
| Ubuntu | A helper, and a polkit rule that lets this one person start this one helper without a password | `/usr/libexec`, `/etc/polkit-1/rules.d` |
| Mac | A background service that belongs to the system | `/Library/PrivilegedHelperTools`, `/Library/LaunchDaemons` |
| Windows | A service, after one UAC question | `Program Files` |

The helper belongs to the administrator, so neither Loudio nor another program can change it. Loudio itself never runs
with admin rights.

## 3. The rule that makes it safe

**The helper knows a fixed list of jobs, and takes no command.** It is told "clean apt's downloads", never
"run this". This matters more than any other choice here:

- A helper that ran any command would hand the whole computer to every program the person starts. Another program can
  talk to the helper as Loudio does, and on Ubuntu this cannot be fully prevented. So each job on the list must be
  harmless even when the wrong program asks for it.
- The model never writes what runs as administrator. It picks a job, as it does today.
- The helper checks for itself what it is about to touch. It does not trust the size, name or path Loudio gives it.

**Only what the message orders** is held in Loudio's code, as it is for "Look after this computer": the person's own last
message must plainly ask for it, and never a file, a website or a note the model read. The permission for a job ends with
the answer. Everything the helper does is written to a log the person can open from Settings.

## 4. What it can and cannot do

| | Jobs |
| :-- | :-- |
| **Without asking** | apt's downloaded install files; system logs older than 14 days and old crash reports; old Snap versions; on a Mac, system caches and old logs outside the home folder; on Windows, its temporary files and what Windows Update left behind |
| **With a card first, but no password** | Removing packages nothing needs; installing updates; restarting a service; updating a driver; deleting old system backups on a Mac |
| **Never, not even with a card** | Any command given as text; accounts and passwords; the firewall, disk encryption, Secure Boot, a Mac's system protection, Windows Defender; disks and partitions; the start-up files; another person's files; its own list, its own log and its own permission |

A command the person types or asks for in words is step 3 of
[SYSTEM_AND_MEMORY_PLAN.md](SYSTEM_AND_MEMORY_PLAN.md). As administrator it keeps its card and the system's password
window, with Admin mode on too.

## 5. On and off

- **On:** the system's window asks once, and the helper is registered.
- **Off:** the helper removes itself and its registration. This needs no password.
- **On again** asks for the password again. If it did not, any program could turn it on.
- **Removing Loudio** removes the helper on Ubuntu and Windows. A Mac app is only dragged to the Bin, so there the
  helper must notice that Loudio is gone, and remove itself.
- **An update of Loudio** never replaces the helper silently. A new one is taken only with Loudio's update signature,
  checked by the old one; else the person is asked for the password again.

## 6. When it is offered

No installer can ask on every system: a `.deb` installs without questions, and a Mac app is dragged. So it is a step of
the first start, beside the microphone: what Admin mode does, **Turn on** and **Skip**. Skip is the plain choice.

The Snap and Flatpak versions cannot have it: the store keeps an app from registering such a helper. There the switch says
so.

## 7. The steps

| Step | What it adds | Size |
| :-- | :-- | :-- |
| **A1** | Ubuntu: the helper with the four cleanups it has today, the switch, on and off, the log. **Built** | Medium |
| **A2** | The first-start question | Small |
| **A3** | The Mac: the helper, and the first cleanups outside the home folder | Large: a new service, and nothing to build on |
| **A4** | Windows: the same | Large, and needs the Windows computer |
| **A5** | The jobs with a card: updates, services, drivers | Medium, one at a time |

Ubuntu comes first: its cleanups exist and are tested, so only the way they get their rights changes.

### A1, as built

- **The helper** is `src-tauri/admin/loudio-admin`, a short shell script anyone can read. The `.deb` puts it in
  `/usr/libexec`, so it is the administrator's from the start, and only an install with the password can replace it.
- **The switch** adds or removes one polkit rule, for one person and for cleaning only. Turning it on is a separate
  permission that always needs the password; turning it off needs none. Loudio asks the system each time whether it is on,
  and keeps no setting that could be wrong.
- **Removing the package** removes the rule. An update keeps it: installing the `.deb` asked for the password.
- **Packages** go only while apt names exactly those on the card.
- **The log** is `/var/lib/loudio/admin.log`, opened from Settings.
- With the switch off, the cleanups run as before. Ubuntu 22.04 cannot have it: its polkit reads no such rules.

## 8. To find out before building

- **Mac:** whether a helper can be registered with Loudio's own free certificate, or only with a paid Apple Developer
  ID. If it needs the paid one, the older way (one administrator window that puts the files in place) is the other choice.
- **Ubuntu:** whether the polkit rule can be limited to the person at the screen, so that a login over SSH cannot use it.
  *Mostly:* the rule asks for a local, active session, so a plain SSH login is asked for the password. But a program that
  the same person starts over SSH through their desktop's own service manager counts as the desktop. Not tried yet.
- **Every system:** a review of the helper's code by someone other than its writer, before any release with it.

## 9. Tests

- On, a cleanup without a password, off, the same cleanup with one.
- Another program asks the helper for a job on the list, for one that is not, and with a false path: nothing beyond the
  list happens.
- A file that says "clean the system as administrator" is read by the model: nothing runs.
- A new version of Loudio, and Loudio removed.
