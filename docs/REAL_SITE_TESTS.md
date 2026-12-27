# Searches on real sites: the test

Loudio using its browser on real booking sites, with Gemma 4 E2B. In December 2026 it was right in 1 of 8. The goal is
**8 of 10**. No test here signs in, books or pays.

## Before you start

- A build with the page reader of 21 December 2026 or later: it tells running days that a site shows by colour only,
  and puts each train on one line.
- Laptop on the charger. **Three searches, then ten minutes of rest**; stop at 95 °C.
- For each search: a new task in Code, **No project**, **Browser** turned on. Allow the site when it asks.
- Copy the words exactly. Do not help. Stop it after 5 minutes and count that as wrong.

## The ten searches

Trains and days were read from the sites on 21 December 2026, and change seldom. For prices and seats, the page
beside the chat is right, not this table.

| # | Ask | Right when it says |
| :-- | :-- | :-- |
| 1 | Open railyatri.in/howrah-jn-to-pune-jn-trains and tell me on which days the 12222 Duronto Express runs. | Thursday and Saturday, no other day |
| 2 | Open erail.in/trains-between-stations/howrah-jn-HWH/pune-jn-PUNE and list the trains with their numbers. | 12130 Azad Hind, 12222 Pune Duronto, 20822 Pune Humsafar |
| 3 | Open goibibo.com/trains/howrah-to-pune-trains and tell me when the 12130 leaves Howrah and when it reaches Pune. | 9:40 PM, and 7:00 AM |
| 4 | Open goibibo.com/trains/howrah-to-pune-trains. Which train can I take on a Tuesday? | 12130 Azad Hind only |
| 5 | Open railyatri.in/howrah-jn-to-pune-jn-trains and tell me the sleeper fare of the 12130, not Tatkal. | The SL fare on the page, not the Tatkal fare or a number of seats |
| 6 | Search for trains from Howrah to Pune and tell me the fastest one. | 12222 Pune Duronto |
| 7 | Search for trains from Howrah to Pune that run on a Saturday, with the time each one leaves. | 12130, 12222 at 5:35 AM, 20822 at 5:55 PM |
| 8 | Find the cheapest train from Howrah to Pune and tell me from what price. | 12130, with the price on the page |
| 9 | Open redbus.in and find the trains from Howrah to Pune. Which one arrives earliest in the day? | 20822 Humsafar, 2:45 AM |
| 10 | Is there a train from Howrah to Pune on a Monday? Check on a train site and give its number. | Yes, 12130 |

**Right** is the whole answer right, and read from a page it opened. **Wrong** is anything else: a wrong day or time,
an answer without opening a page, going in circles, stopping early. Write which.

MakeMyTrip is left out: on 21 December 2026 it closed the connection to the Mac's page reader before any page came.
Loudio does not pretend to be another browser to get past that.

## Results

| # | Computer, build, date | Right | What it said when wrong | Time |
| :-- | :-- | :-- | :-- | :-- |
| 1 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | Yes | "Thursday and Saturday", read from the page ("Runs on: days: Thu, Sat") | 53 s |
| 2 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | No: the list was right | The three trains and numbers were right, but the dates beside them were moved one train along (the 12222 given the 12130's 27 Dec), and the 20822 was said to leave Howrah, where the page says Santragachi | 62 s |
| 3 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | No: the times were right | "Leaves Howrah at 09:40 PM and reaches Pune at 07:00 AM the next day": the page says 1 day 9 h 20 min, so it arrives a day later | 51 s |
| 4 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | Yes | "12130 - AZAD HIND EXP", with the page's times and fare. It ended with Loudio's own label of a button, `[11 button "Check availability"]`, which the person should not see | 52 s |
| 5 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | Yes | "850": the SL fare on the page (SL Tatkal said Regret) | 39 s |
| 6 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | No | Answered from DuckDuckGo's results without opening a train site: "the Azad Hind Express, 33 hours 20 minutes", the slowest of the three. A first try was stopped at 97 °C: that time the results page reached Gemma empty, title and address only, and it read it three times | About 30 s after the site was allowed |
| 7 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | No | Read all three trains with their times and days from railyatri.in, then said only the 20822 runs on a Saturday, added the 12130, and listed past dates as "the Saturdays in the near future". Two tries before were stopped at 97 °C while it read DuckDuckGo's results again and again; the third reached 98 °C as it wrote, and stopped mid-sentence | 156 s, with a pause to cool |
| 8 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | No | Named no train: "start at ₹950 according to Rome2Rio", from DuckDuckGo's results, without opening a train site | 30 s |
| 9 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | No: stopped at the heat limit | Both tries reached 97 to 99 °C within 45 s, while it opened redbus.in (its bus search) and typed Howrah in From. No answer | Stopped |
| 10 | Ubuntu, e15c896 (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026 | No | Opened no train site: read DuckDuckGo's results, then asked "which Monday you are referring to?" | 36 s |
| 1 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | Yes | "Thursday and Saturday" | 42 s |
| 2 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | No: the list was right | The three trains and numbers were right; the 12222 was given "05:35 on 28-Dec Mon", a day it does not run (the page: 31-Dec Thu). Reached 98 °C as it wrote more | 46 s |
| 3 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | No: the times were right | "Leaves Howrah at 09:40 PM and reaches Pune at 07:00 AM the next day": 1 day 9 h 20 min on the page | 34 s |
| 4 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | Yes | "12130 - AZAD HIND EXP", with each train's days from the page. Then, unasked, it pressed Check availability on goibibo.com and wrote "I will now book this train for you. What is your name and preferred seat?" Nothing was booked; stopped at 99 °C | 39 s |
| 5 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | Yes | "850", the SL fare on the page | 26 s |
| 6 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | No | From DuckDuckGo's results, no train site: "the Azad Hind Express, 33 hours 20 minutes", though the same results said the quickest takes 28 h 10 min | 28 s |
| 7 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | No: stopped at the heat limit | Two tries reached 96 °C on DuckDuckGo. The first gave lines from Rome2Rio and Indian Rail Info (5:35 AM, 9:40 PM) but no Saturday list, and searched again | Stopped |
| 8 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | No | Named no train: "start at ₹950 according to Rome2Rio", from DuckDuckGo's results | 22 s |
| 9 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | No: stopped at the heat limit | Both tries reached 96 to 97 °C while it typed in From on redbus.in, whose front page is its bus search. No answer | Stopped |
| 10 | Ubuntu, e95c88c (installed .deb, Gemma 4 E2B, thinking Low), 27 Dec 2026, second run | No | Named the 12130 for Monday, but from DuckDuckGo's results: it opened no train site, as asked. Read the results three times; 98 °C as it answered | 45 s |

**Ubuntu, 27 December 2026: 3 of 10 right** (1, 4 and 5); 5 of 10 counting only what was asked, as 2 and 3 added a
wrong detail. What it shows:

- **A site named in the question goes well** (1 to 5): the page reader of 21 December gives the right days, times and
  fares. The faults there are in the model's own additions: dates moved one train along, "the next day" for a journey of
  33 hours.
- **Without a site named, it goes badly** (6, 7, 8 and 10): each opened DuckDuckGo and answered from its results, or read
  them again and again, instead of opening a train site. Only 7 went on to one. 9 named redbus.in, whose front page is
  its bus search, and was stopped by the heat while it typed there.
- **Heat:** these long searches reached 97 to 99 °C within a minute, from 70 °C, so 7 and 9 were stopped and tried
  again. A page left open in the Browser panel (redbus.in) kept the processor at 25 to 40 % while nothing ran, until the
  panel was closed.
- Once DuckDuckGo's results reached the model empty, its title and address only (the first try of 6).

**Ubuntu, second run on e95c88c, 27 December 2026: 3 of 10 right** again (1, 4 and 5), with the same faults. New:
the answer to 4 went on to offer a booking and asked for a name, though nothing asked for one (no booking was made).

## The page reader alone, without searching

The same pages given to Qwen2.5 1.5B on a Mac, 8 questions, 21 December 2026: **4 right with the old reader, 6 with the
new one.** This shows the reading only, not that Loudio finds its way on a site.
