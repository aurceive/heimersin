# heimersin

Формульные движки для Genshin Impact (т2), два крейта:

- **ananke** — симулятор. Бой отряда по конфигу он считает формулой: при заданной ротации урон — точная формула от оружия, сетов и характеристик, со всеми ветками развития событий.
- **pronoia** — оптимизатор. По ananke он ищет лучшую пару «сборка + ротация» и оценивает разрыв; доказательство топ-1 — только внутри заданных наборов.

Т1 — поиск ротаций поверх обычных симуляций gcsim. Он живёт в [giplest](../giplest), ветка `aarum-worktree-20261218`, и для heimersin служит эталоном и источником стартов.

## Состояние

ananke считает бои трёх отрядов (user, Варка, Флинс) как gcsim, побайтно, а для user — и точное матожидание. Поиск ротаций из кусочков живёт в программах ananke, подъём по артефактам — в pronoia; вместе их ведёт `tools/rotation/joint.py`. Оружие и сеты отбирает в gcsim `tools/rotation/gear.py`. Критический разбор — [docs/overview.md](docs/overview.md).

| Документ | О чём |
| --- | --- |
| [docs/overview.md](docs/overview.md) | **Обзор: что есть, что доказано, чего нет, что дальше** |
| [docs/v1.md](docs/v1.md) | Что делает первая версия: вход, переменные, результат, цель |
| [docs/rotation.md](docs/rotation.md) | **Что такое одна ротация и как их считать** |
| [docs/rotation-theory.md](docs/rotation-theory.md) | **Теория: как строится ротация, законы и проверки** |
| [docs/rotation-space.md](docs/rotation-space.md) | **Пространство ротаций: как устроено и как искать поддеревьями** |
| [docs/joint-search.md](docs/joint-search.md) | **Совместный поиск ротации и сборки: лучшая пара** |
| [docs/squads.md](docs/squads.md) | **Отряды Варки и Флинса: перенос и результаты** |
| [docs/lines.md](docs/lines.md) | **Ротация как линии баффов и урона: выравнивание** |
| [docs/proof.md](docs/proof.md) | **Доказанная лучшая ротация: Прюн + Сахароза** |
| [docs/no-energy.md](docs/no-energy.md) | **Второй вариант условий: без энергии на старте и от врагов** |
| [docs/architecture.md](docs/architecture.md) | Устройство: модель боя, случайность, план формулы, этапы |
| [docs/questions.md](docs/questions.md) | Открытые вопросы и предложения по ним |
| [docs/human-method.md](docs/human-method.md) | Поиск ротаций из кусочков: метод и результаты |
| [docs/closed-paths.md](docs/closed-paths.md) | Пути к доказательству топ-1: что закрыто и почему |
| [docs/registry.md](docs/registry.md), [docs/characters](docs/characters) | Расхождения с gcsim и игрой |
| [docs/backlog.md](docs/backlog.md) | Очередь задач |
| [docs/archive](docs/archive/README.md) | Полные разборы и замеры, убранный код |

## Сборка

Нужен Rust (stable) с инструментами сборки MSVC.

```powershell
cargo test
```

Программы занимают не больше 10 потоков (`RAYON_NUM_THREADS`, по умолчанию на два меньше, чем у машины) и не больше 5,5 ГБ кучи. Когда куча доходит до предела, программа останавливается с сообщением `memory limit reached`. Предел меняет переменная `ANANKE_MEM_GB`, в гигабайтах.

## Лицензия

Пока нет: код не распространяется, все права у автора.
