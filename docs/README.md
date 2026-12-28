# Документы

Начать лучше с [обзора](overview.md): что есть, что доказано, чего нет, что дальше.

## Проект

| Документ | О чём |
| --- | --- |
| [product.md](product.md) | **Что делает приложение**: база ротаций, страницы, предложения и что ещё решить |
| [progress.md](progress.md) | **Ход длинной сессии**: сводки по этапам и вопросы |
| [base.md](base.md) | **База ротаций**: что записано, проверка условий, повтор расчётов |
| [pages.md](pages.md) | **Граф страниц**: три варианта каркаса, где лежат данные |
| [interface.md](interface.md) | **Интерфейс рядом с оптимизаторами**: чем экраны отличались, что сделано, что дальше |
| [workflow.md](workflow.md) | **How work is organized**: where a rule lives, the reviewer, the skills |
| [design.md](design.md) | **Interface design**: principles, states, screen checklist |
| [scenarios.md](scenarios.md) | **User scenarios**: the tasks and how many actions each takes |
| [stellar-pages.md](stellar-pages.md) | **Граф страниц Stellar Optimizer**: все страницы, окна и кнопки, расположение блоков |
| [stellar-optimizer.md](stellar-optimizer.md) | Разбор похожей программы: как она устроена и что из неё пригодится |
| [app.md](app.md) | **Приложение в браузере**: запуск, что умеет, где лежат свои варианты |
| [site.md](site.md) | **Сайт на Cloudflare**: что в нём есть, сборка и выкладка |
| [overview.md](overview.md) | **Обзор и критический разбор** |
| [v1.md](v1.md) | Что делает первая версия: вход, переменные, результат, цель |
| [architecture.md](architecture.md) | Устройство: модель боя, случайность, план формулы, этапы |
| [browser.md](browser.md) | Поиск с нуля в браузере без сервера: скорость, устройство, что осталось |
| [architecture-options.md](architecture-options.md) | **Какое устройство подходит задаче**: варианты ананке и пронойи, замеры, порядок работ |
| [journal.md](journal.md) | **Журнал урона**: формула вместо боя для других статов, правила для новых героев |
| [squads.md](squads.md) | Шесть отрядов: перенос, сборки, результаты |
| [registry.md](registry.md), [characters](characters/README.md) | Расхождения с gcsim и игрой |
| [backlog.md](backlog.md) | **Задачи по этапам** и вопросы, которые ждут решения |
| [questions.md](questions.md) | Открытые вопросы и предложения по ним |

## Поиск — `search`

| Документ | О чём |
| --- | --- |
| [solve.md](search/solve.md) | **Ротация с нуля за минуту** |
| [joint-search.md](search/joint-search.md) | Совместный поиск ротации и сборки |
| [lag.md](search/lag.md) | **Случайная задержка перед действиями**: условие, нынешние рекорды, что изменено в поиске |
| [no-energy.md](search/no-energy.md) | Второй вариант условий: без энергии на старте и от врагов |
| [wide.md](search/wide.md) | Пучок по всему бою |
| [human-method.md](search/human-method.md) | Поиск из кусочков, как собирают люди |

## Теория — `theory`

| Документ | О чём |
| --- | --- |
| [rotation.md](theory/rotation.md) | **Что такое одна ротация и как их считать** |
| [rotation-theory.md](theory/rotation-theory.md) | **Как строится ротация: законы и проверки** |
| [rotation-space.md](theory/rotation-space.md) | Пространство ротаций: как устроено и как искать поддеревьями |
| [relief.md](theory/relief.md) | Рельеф: графики срезов, карта вершин, обрывы и что из них следует для поиска |
| [lines.md](theory/lines.md) | Ротация как линии баффов и урона |
| [no-fights.md](theory/no-fights.md) | Оценка ротаций без боя: насколько угадывается порядок правок и почему поиску это не помогло |

## Доказательство — `proof`

| Документ | О чём |
| --- | --- |
| [proof.md](proof/proof.md) | **Доказанная лучшая ротация: Прюн + Сахароза** |
| [proof-lessons.md](proof/proof-lessons.md) | Что доказательство дало основной задаче |
| [closed-paths.md](proof/closed-paths.md) | Что проверено и закрыто |

Законченные разборы с полными таблицами и убранный код — [archive](archive/README.md).
