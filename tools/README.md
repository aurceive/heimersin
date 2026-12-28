# Инструменты

Скрипты запускаются из корня проекта. Нужен Python 3, для `landscape.py` ещё и numpy. Программы на Rust собирает `cargo build --release`, лежат они в `target/release`. Как запускать, сказано в начале каждого файла.

## Скрипты

| Папка | Что внутри |
| --- | --- |
| [search](search) | Поиск лучшей пары. Главный — `pair.py`: ротация и артефакты по очереди. `gear.py`, `gear_energy.py` — отбор оружия и сетов в gcsim; `dry.py` — конфиг для условий «без энергии» |
| [study](study) | Изучение: `laws.py` и `definition.py` — проверка теории на базе KQM, `landscape.py` и `space_pool.py` — пространство ротаций, `relief.py` — рельеф и страница с графиками (страницы отрядов — в `relief/`), `experiments/` — правки для замеров, в рабочий код не входят, `decompose.py` — урон по вкладам баффов (вход — `ledger`), `foresee.py` — порядок правок без боя (вход — `foresee`) |
| [gcsim](gcsim) | Связь с gcsim: `gen_gcsim.py`, `gen_tables.py` — таблицы талантов; `tracediff.sh`, `tracerand.sh`, `trace_diff.py` — сверка следов боя; `lag.py` — ротация с явной случайной задержкой перед каждым действием, чтобы gcsim считал в условиях проекта |
| [proof](proof) | Доказательство для пары Прюн + Сахароза: `prove.py`, цены и лучшие ротации |
| `web.sh` | Поиск в браузере: собрать модуль и страницу в `target/web` ([docs/browser.md](../docs/browser.md)) |
| `site.sh`, `site.mjs` | Сайт без сервера: собрать в `target/site` ([docs/site.md](../docs/site.md)) |
| `images.py` | Портреты героев и иконки оружия для страниц; запускать, когда в каталоге появились новые (нужен Pillow) |
| `released.py` | The order of release of characters, weapons and sets for the lists of the page; run it when the catalog grows |
| `test.py` | Все тесты параллельно, около полутора минут; часть крейтов — `python tools/test.py ananke` |

Остальное в `search` — прежние способы, `solve` их обогнал, но они ещё нужны: `joint.py` (порядок «ротация → энергия → статы»), `wide.py`, `both.py`, `jump.py`, `lean.py`, `orders.py` (пучок и спуски), `mix.py` и `pool_space.py` (пересборка из кругов). Они и программы `wide`, `rounds`, `construct`, `align`, `seqpolish`, `seqsearch` не держат круги одинаковыми, как теперь требуется ([rotation.md](../docs/theory/rotation.md)). Их находку выравнивает `solve сборка.txt -from находка.txt` или `polish`.

## Программы

| Задача | Программы |
| --- | --- |
| **Ротация** | `solve` — с нуля за минуту; `polish` — улучшить готовую; `wide`, `rounds` — пучок и правка кругов; `construct` — построить по теории; `align` — по линиям баффов |
| **Ротация из кусочков** | `genpieces`, `cycles`, `seqpolish`, `seqsearch` |
| **Сборка** | `artsearch` — артефакты; `energy` — взрывы и ВЭ |
| **Оценка** | `score` — DPS; `exact` — точное матожидание; `cover`, `ledger`, `effects` — баффы и вклады; `space` — пространство ротаций; `relief` — замеры рельефа; `foresee` — данные для оценки без боя |
| **Проверка** | `trace`, `gcsimcheck` — сверка с gcsim; `bench` — скорость; `prove` — доказательство |

`exact`, `effects`, `trace`, `gcsimcheck` и `bench` — из крейта ananke, остальные — из pronoia.
