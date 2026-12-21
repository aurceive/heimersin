# Метод людей: разбор урона по вкладам

`decompose.py ledger.jsonl`. Вход — бухгалтерия урона: `target/release/ledger.exe config.txt > ledger.jsonl`.

Что выводит:
- вклад каждого баффа в урон боя;
- граница «дать всё» для тех же ударов;
- что не дано;
- бюджет крит. урона a1 Анастасии.

Нужен только Python 3. Описание — `docs/archive/human-method.md`, поиск ротаций — `docs/human-method.md`.
