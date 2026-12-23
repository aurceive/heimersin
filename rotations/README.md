# Ротации

Конфиги gcsim: сборка отряда и ротация, строка после `active` — один круг. Числа — в первых строках каждого файла: DPS на 300 раскладах случайной энергии и сверка с gcsim. Что с ними делать и как искать новые — [docs/search/solve.md](../docs/search/solve.md), сами отряды — [docs/squads.md](../docs/squads.md).

| Файл в папке отряда | Что это |
| --- | --- |
| `best.txt` | Лучшая найденная пара «ротация + сборка» в обычных условиях |
| `no-energy.txt` | То же без энергии: пусто на старте, враги её не дают ([no-energy.md](../docs/search/no-energy.md)) |
| `base.txt` | Начальная сборка, от которой шёл поиск. У user, Варки и Флинса она в `crates/ananke/tests/fight` |

Отряды: [user](user) (Анастасия, Яэ, Даника, Одетта), [varka](varka), [flins](flins), [sandrone](sandrone), [mitya](mitya), [mizuki](mizuki). Доказанная пара Прюн + Сахароза лежит рядом со своими ценами: [tools/proof](../tools/proof).

## Только у user

| Файл | Что это |
| --- | --- |
| [walk-question.txt](user/walk-question.txt) | **Под вопросом:** приём «выстрел, шаг, выстрел», 307 948. Рекордом не считается |
| [blind.txt](user/blind.txt) | Слепая ротация 296 757, построена на том же приёме |
| [low-er.txt](user/low-er.txt) | Пара с меньшим ВЭ и почти без разброса |
| [history](user/history) | Прежние лучшие, по ним сверяется мера: `t1` → `free` → `robust` → `fixed` → `er` → `rounds` |
| [pieces](user/pieces) | Кусочки: `hand` — ручные, `short` и `search` — отобранные поиском, `carry` и `exits` — для проверки законов |
| [space](user/space) | Небольшие пространства ротаций для программы `space` |
