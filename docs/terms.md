# Terms

One thing has one name. Code, data, addresses, documents and both languages of the interface use it. A new concept gets its line here.

| Thing | English | Russian | Not |
| --- | --- | --- | --- |
| Up to four characters who fight together | team | отряд | squad; party (only when retelling the text of a game effect) |
| One of them | character | персонаж | hero, герой |
| A set of artifacts | artifact set | набор | сет |
| The numbers of a character or an artifact | stats | характеристики | статы |
| One upgrade of a substat | roll | бросок | ролл |
| R1–R5 of a weapon | refinement | пробуждение | ранг |
| The attack that ends a fall | plunge | атака в падении | удар в падении |
| One of the six repeats of a rotation | round | круг | circle |
| A rotation as `Nefer E 2[CA D] Q?(odd)`; it began as the notation of Stellar Optimizer and has its own conditions, waits and rounds | short notation; Short on a button | краткая запись | the notation of Stellar (that is what "Copy for Stellar" gives) |
| The version of a rotation that Discard goes back to | saved | сохранённая | |
| What differs from it on the screen; it is kept at once and is what the DPS counts | unsaved changes | несохранённые правки | draft (in the code only) |
| The whole fight drawn on one line of time | fight timeline | бой по времени | round timeline |
| Time in which the next press was not possible though the last action was over | waiting | ожидание | delay (that is the input delay) |
| A released version or a build of a beta | game version | версия игры | patch; version alone, if the engine could be meant |
| Hexerei, Witch's Revelation: what an old character got after the release | upgrade | усиление | buff, бафф (a bonus in a fight) |
| A character of an own team who follows the inventory | linked (in the interface: From my inventory) | из инвентаря | synced, привязанный |
| One who does not | theoretical | теоретический; «Теория» on a button | custom, свободный |
| An own team with both | mixed team | смешанный отряд | |
| The best found team of owned characters around chosen ones | strongest team | сильнейший отряд | best team; party builder |
| The character on the field who deals more damage than any teammate, when one is asked for | main character | главный персонаж | carry (in the code only), мейн-дд |
| The HP of an enemy that never dies, equal to the mean damage of the team in a fight | enemy HP | здоровье врага | virtual HP |
| Trying other weapons and sets one change at a time | ranking | рейтинг замен | roster, ростер |
| A weapon or main stats tried outside the conditions of the Base | trial (in the code); outside the baseline | вне базовой линии | scenario, сценарий |
| The tab of a team with the questions about the whole of it | Analysis | Анализ | Calculations, «Расчёты» |
| A calculation that makes a new team or rotation and is started to be left: a strongest team, a better rotation | run | запуск | job, task, задача |
| The order in which long calculations go, one at a time | line | очередь | queue |
| The shared teams of the site with their rankings | the Base | База, with a capital | база (that is a database), base (the stats without artifacts) |

The game calls the upgrades Hexerei, «Ведьмовство», and Witch's Revelation, «Пророчество ведьмы» (the item is Witch's Revelation Case, «Шкатулка
пророчества ведьмы», checked on 2026-12-29).

Where the game has an official word, it is the word here: отряд, персонаж, набор and «атака в падении» were checked against the game's
texts on [gi.yatta.moe](https://gi.yatta.moe) (2026-12-29). The game's English word for a team is Party; we say team, as players and
the interface do (chosen 2026-12-29).

## Earlier names

The fields `squad`, `circles`, `heroes` and `hero` were stored until 2026-12-29 in the base, saved teams, backups, team files and links.
They are still read: `serde(alias)` in `crates/base` and `crates/app/ui/old.js`, which also forwards the old addresses `#squads`,
`#squad/…` and `#heroes`. Records under `docs/archive` and dated measurements keep the words of their day.
