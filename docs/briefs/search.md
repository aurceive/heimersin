# Brief: Search, runs, and one rule for long calculations

For М5 and У3 of the [backlog](../backlog.md), step 4 of the [map](site-map.md) (rules 3 and 4). 2026-12-30, by `design-lead`. When a step is built, its result moves to `pages.md` and leaves this file.

Accepted by the design thread on 2026-12-30, within the map the user accepted. Repeated by it at `ef981ba` with "Who else could play": a run left for another team shows nothing on return, though its buttons stay disabled in both teams; a reload asks nothing and the answer is gone.

**In one line:** first stop throwing away what is calculated, then put everything into one line with one sign in the header, then make Search the place where questions are asked and runs are found again.

## 1. Problem

Whose task: anyone who starts something longer than a few seconds, then looks at another team, stops, or comes back tomorrow.

Site at `aa81e0e`, made-up inventory, 4 cores (so 2 threads). "~" is an estimate from the speed of the first part.

| Calculation | Takes | Leave the page | Stop | Reload |
| --- | --- | --- | --- | --- |
| Strongest team | ~10–16 min | goes on, number in the header | keeps the teams; ends after 1.3 s with nothing said | asks first; teams kept except the last seconds; before the first team even the question is gone |
| Better rotation | 1 min–3 h, chosen | goes on, number in the header | keeps the best; if nothing was better, no way back to the team | asks first; the run is forgotten, and so is what the current pass had found |
| Calculate more (Base) | ~1.5 min for 60 | goes on, "1 of 60" in the header | keeps what is done | asks first (by the code); done ones are kept (by the code) |
| Who else could play | ~2 min 45 s (393 teams) | other team: runs on unseen, answer lost | **all lost** | **lost, no question** |
| What to pull for | ~35 s (88) | same code | same code | same code |
| How often to burst; ranking of weapons; of sets | 7 s; 22 s; 17 s | other team: a **finished** ranking is lost | lost (by the code) | bursts lost; the rest by the code |
| What raises the damage; What to farm and level | ~17 s; 13 s | lost (by the code) | lost (by the code) | lost (by the code) |
| Pick my artifacts | at most 1–30 min, chosen | closing the window stops it, the best is kept | keeps the best | **lost, no question** |

Three causes:

1. **An answer belongs to the opened editor, not to the team.** Opening another team drops it.
2. **There is no common line.** "What raises", "What to pull for" and a rotation search ran at the same time. Beside a strongest-team search, "What to pull for" went from 21 to 14 steps in 8 s; a search with a time limit gets less work for its minutes and does not say so. Yet a calculation left behind in team A disables the buttons of team B with no reason given.
3. **Search remembers one kind of run.** A stored strongest team also does not name the engine version, so after an update old and new numbers would stand in one order.

## 2. Decision

**Runs and answers in place.** A *run* makes a new team or rotation, takes minutes, and is started to be left. There are two: **Strongest team** and **Better rotation**. Only they stand in the list in Search. Everything else asks about one team, and its answer lives beside its question; a second copy in a list would break rule 3 and bury two useful lines under twenty. All of them share the behavior below.

**The common behavior**

- **While it runs:** what is being done, "31 of 100", time left, the best so far, Stop.
- **Leave:** it goes on.
- **Stop:** everything calculated stays, with "Stopped: 120 of 393 tried". **Continue** does only the rest. A finished run has **Search again**.
- **Reload or close:** the browser asks first, for every calculation. Results are written at least every 5 s. Afterwards: "Interrupted: the page was closed" and Continue. Nothing restarts by itself. Honestly lost: the last seconds, and for a rotation the attempt in progress (up to a minute).
- **Kept:** the last answer to each question for the 20 teams used last, long lists cut to the best 24. When space is short, old answers go first, never teams or the inventory.

**One line, nothing is refused**

- One calculation at a time. The next waits, shows "Next in line", starts by itself and can be cancelled. So five searches can be left overnight.
- **What is asked in place goes before runs:** nobody waits 16 minutes for a 7-second answer. The run pauses, its clock too. It hands out work in pieces (up to 4 s in a strongest-team search, 9 s in a rotation search), so both may overlap that long.
- The team's own DPS and its timeline never wait.

**The header.** One sign before Settings: a ring, a name, the time left, "+1" for those waiting. It leads to where the calculation lives. On a phone it is the ring and the time, in the row of the logo. When a run ends: "Strongest team: done", until opened. "Search" in the navigation is then always just "Search": today's "Search: 50,057" does not say what the number is, and on a phone most of the navigation is out of sight.

**The page `#search`**

```
Search
[ Strongest team                 ] [ Better rotation               ]
[ + Choose characters            ] [ Choose a team                 ]
Runs
(o)       Columbina            Searching for rotations, 31 of 100   50,057  [Stop]
          Strongest team       =====-------- about 9 min left
(o)(o)(o) Flins, Base No. 1    Next in line                              —  [Cancel]
(o)(o)(o) Nefer, my team       Interrupted: the page was closed    131,204  [Continue] x
          Better rotation                                            +3.1%
```

- **Choose characters** opens today's window and leads to `#search/team?who=…`, unchanged. **Choose a team** opens a window of teams, own first, then the Base, and then today's "Find a better rotation". The two tabs go; a run's page has a way back to Search.
- **A row** has portraits, the name, the question, the state, the result with the word DPS (for a rotation also the gain over the start), the date and one button. A press on the row opens the run: the strongest team at its present address, a rotation at `#search/rotation/<run>`. There the name leads to the **team it was started from**, also when nothing better was found.
- **Order and length:** running, waiting, then the newest; 20 rows. The five newest strongest-team runs keep 40 teams each, older ones 12. The same question again renews its row. "×" removes with Undo; saved teams stay. "Earlier" becomes this list.
- **Phone:** the cards stack; in a row the result stands beside the portraits and the button below.

Made of `.card`, `.faces`, `.progress`, `.note`, `tool`, `blank`, `characterGrid`. The row and the ring are new and shared.

**Stale answers** stay, dimmed, with the reason in words and a button to count again:

| What changed | What is said |
| --- | --- |
| the team | today's "The team has changed since: these numbers are for the earlier version." |
| the inventory | today's note with the names; in the list "Your inventory has changed since" |
| the engine or the game version | "Counted by an earlier version of the simulator". Old and new numbers are never ordered together; the old rotations are where the new search begins |
| the found team was deleted | "The team was deleted", with "Save as a new team" |

| English | Russian |
| --- | --- |
| Runs | Запуски |
| Better rotation | Ротация лучше |
| Choose characters / Choose a team | Выбрать персонажей / Выбрать отряд |
| Next in line | Следующий в очереди |
| Cancel (a waiting one) | Не запускать |
| Continue | Продолжить |
| Stopping… | Останавливается… |
| Stopped: {0} of {1} tried | Остановлено: проверено {0} из {1} |
| Interrupted: the page was closed | Прервано: страница была закрыта |
| Paused for a short calculation | Пауза: идёт короткий расчёт |
| less than a minute left | осталось меньше минуты |
| Counted by an earlier version of the simulator | Посчитано прежней версией симулятора |
| The team was deleted / Save as a new team | Отряд удалён / Сохранить как новый отряд |
| Started from: {0} | Начато с отряда: {0} |
| Nothing has been searched for yet | Поисков ещё не было |
| This run is not in this browser | Этого запуска нет в этом браузере |

New in `terms.md`: run, «запуск» (not job, task, «задача»); line, «очередь».

## 3. States

- **Nothing was ever run:** the two cards, and under them one sentence: "Nothing has been searched for yet. A search takes minutes; what it finds stays here."
- **No inventory:** Strongest team says that your characters are needed and offers Import. Better rotation works with the teams of the Base, so **Choose a team** is the main button.
- **No own teams:** the window begins with the Base.
- **Failed:** the row says what failed, keeps what was found and offers Continue.
- **No space in the browser:** "This answer lives until the page is closed", once.
- **A link to someone else's run:** "This run is not in this browser", with the two questions.

## 4. Steps and when they are accepted

**Step 1. Nothing calculated is lost** (closes У3; medium). Answers in place and the stored strongest team.

1. "Who else could play" stopped after 10 s shows the best found and "Stopped: n of 393 tried"; Continue goes on from n.
2. Started in team A, then team B, then back: A shows it running or finished. The same for a finished ranking of weapons.
3. After a reload the last answers of A are there; a change of the team marks them as old.
4. A reload during any calculation, Pick my artifacts included, makes the browser ask.
5. A button that is disabled because of another calculation says which one and leads to it.
6. A strongest team stopped before its first result keeps its question after a reload; one from another engine version says so.

**Step 2. One line and the sign in the header** (large). After М4, which rebuilds the header.

1. Two calculations never run at the same time, except for the seconds in which a run pauses.
2. "How often to burst" started during a run shows progress within 2 s; the run goes on afterwards with its time limit intact.
3. A second run waits, starts by itself and can be cancelled.
4. The sign is visible on every page at 1440 and 375 px in both languages, and one press leads to the calculation.
5. Leaving B while A's calculation runs disables nothing in B.

**Step 3. Search as a place** (large).

1. After a reload the list shows finished, stopped and interrupted runs of both kinds; opening yesterday's result is 2 actions: Search, the run.
2. From a rotation run one press leads to the team it was started from, also when nothing better was found.
3. Without an inventory a rotation search can be started from `#search` in 3 actions: Choose a team, the team, Start the search.
4. Task 19 still takes 5 actions, and `#search/team?who=…` links still work.
5. "×" and Undo bring a run back whole; the 21st run drops the oldest and no saved team.
6. In Russian at 375 px there is no sideways scroll, and the first run begins within an 800 px screen.

**Step 4. Pick my artifacts goes on behind a closed window** (small to medium).

1. After closing the window the pick goes on, the header shows it, and a press opens the team with the window.
2. After a reload the window offers the last pick, as it does now until a reload.

## 5. Not now

- The same runs in two open tabs: the last one to write wins, as today.
- Notifications of the browser, a choice of threads, runs moved between devices.
- "Order by team damage" and "Compare teams" stay tied to their windows; they only join the line.
- The Analysis tab: М6.

## 6. Rejected

- **Every calculation in the list:** a 7-second answer needs no history, and its place is known.
- **Refusing the second one,** as Search does now: it makes the user watch the clock for the machine.
- **All at once:** everything gets slower, and a search with a time limit gets worse unnoticed.
- **Restarting by itself after a reload:** a computer that gets loud with nothing pressed.
- **Keeping the two tabs:** they leave no place for the list, and one of them is an empty page until a team is opened elsewhere.

## 7. What was not checked

- No long calculation was run to its natural end; those times are estimates. Cells marked "by the code" or "same code" were read, not tried.
- That a run can pause is a conclusion from the code; no pause was built.
- Mixing numbers of two engine versions follows from the stored fields, which have no version; it was not reproduced.
- A full browser storage, a large real inventory, other browsers.

The mock-up and the screenshots are in the project's files, `interface/search`.
