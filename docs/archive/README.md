# Архив

Полные разборы и замеры, которые закончены. Рабочие документы хранят из них только выводы.

| Документ | О чём | Где выводы |
| --- | --- | --- |
| [pronoia-architectures.md](pronoia-architectures.md) | Варианты устройства pronoia и замеры путей к доказательству, разделы 1–21 | [closed-paths.md](../proof/closed-paths.md) |
| [branching-analysis.md](branching-analysis.md) | Как удешевляли обход ветвей случайности | [architecture.md](../architecture.md), «Случайность» |
| [human-method.md](human-method.md) | Разбор вкладов отряда user, генератор, аддитивность, поиск — со всеми таблицами | [human-method.md](../search/human-method.md) |
| [expressions.md](expressions.md) | Как урон сделать выражением от сборки | [closed-paths.md](../proof/closed-paths.md) |
| [overview-2026-12-22.md](overview-2026-12-22.md) | The overview of the project up to 2026-12-23, with cancelled results | [overview.md](../overview.md) |
| [session-2026-12-26.md](session-2026-12-26.md) | The log of one long session, 2026-12-26 and 2026-12-27 | [backlog.md](../backlog.md) |
| [squads-2026-12-23.md](squads-2026-12-23.md) | How the squads were ported and searched, trials of other squads | [squads.md](../squads.md) |
| [pages-choice.md](pages-choice.md) | Variants of the structure of the pages and the choice | [pages.md](../pages.md) |
| [interface-2026-12-27.md](interface-2026-12-27.md) | The screen-by-screen comparison with Stellar Optimizer | [interface.md](../interface.md) |
| [architecture.md](architecture.md) | Исходное устройство ananke и pronoia с подробностями сделанного | [architecture.md](../architecture.md) |

**Код.** Программы замеров убраны из рабочего дерева. Состояние до сокращения — коммит перед `8c2fd3f`:

| Что | Для какого замера |
| --- | --- |
| `width`, `space` | Ширина графа ротаций, размер пространства |
| `bound`, `pareto`, `couple` | Граница остатка, доминирование, схождение состояний |
| `puzzle`, `probe` | Свободная сборка кусочков с точным слиянием, пробы боя |
| `tools/mip-pilot` | Модель MIP |
| `tools/human/additivity.py`, переменная `DUMP` у `cycles` | Аддитивность урона |
| `tools/human/user-pieces-gen.txt` | Пул генератора, 310 кусочков; строится заново программой `genpieces` |

```powershell
git show 8c2fd3f^:crates/ananke/src/bin/width.rs
```
