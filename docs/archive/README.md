# Архив

Полные разборы и замеры, которые закончены. Рабочие документы хранят из них только выводы.

| Документ | О чём | Где выводы |
| --- | --- | --- |
| [pronoia-architectures.md](pronoia-architectures.md) | Варианты устройства pronoia и замеры путей к доказательству, разделы 1–21 | [closed-paths.md](../proof/closed-paths.md) |
| [branching-analysis.md](branching-analysis.md) | Как удешевляли обход ветвей случайности | [architecture.md](../architecture.md), «Случайность» |
| [human-method.md](human-method.md) | Разбор вкладов отряда user, генератор, аддитивность, поиск — со всеми таблицами | [human-method.md](../search/human-method.md) |
| [expressions.md](expressions.md) | Как урон сделать выражением от сборки | [closed-paths.md](../proof/closed-paths.md) |
| [architecture.md](architecture.md) | Исходное устройство ananke и pronoia с подробностями сделанного | [architecture.md](../architecture.md) |

**Код.** Программы замеров убраны из рабочего дерева. Состояние до сокращения отмечено локальным тегом `archive-2026-12-21`:

| Что | Для какого замера |
| --- | --- |
| `width`, `space` | Ширина графа ротаций, размер пространства |
| `bound`, `pareto`, `couple` | Граница остатка, доминирование, схождение состояний |
| `puzzle`, `probe` | Свободная сборка кусочков с точным слиянием, пробы боя |
| `tools/mip-pilot` | Модель MIP |
| `tools/human/additivity.py`, переменная `DUMP` у `cycles` | Аддитивность урона |
| `tools/human/user-pieces-gen.txt` | Пул генератора, 310 кусочков; строится заново программой `genpieces` |

```powershell
git show archive-2026-12-21:crates/ananke/src/bin/width.rs
```
