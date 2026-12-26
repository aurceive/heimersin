# Граф страниц Stellar Optimizer

Опись интерфейса Stellar Optimizer 1.119.1 (26 декабря 2026, коммит `a9f07ea`): страницы, вкладки, окна, меню, кнопки и переходы между ними. Она нужна, чтобы наши страницы не проигрывали ему в удобстве. Код, картинки и длинные тексты Stellar (лицензия AGPL-3.0) сюда не перенесены: здесь только наблюдения и короткие надписи кнопок.

**Как снято.** Программа собрана из исходного кода и запущена с вымышленным инвентарём: отряд Флинс, Инеффа, Коломбина и Сахароза, 23 персонажа, 260 артефактов, 37 видов оружия. Кнопки нажимались по одной, недостающее дочитано по коду. Страницы и окна, которые удалось понять только по коду, помечены «по коду».

**Как читать.** Узел это всё, что меняет экран целиком или ложится поверх него: страница, вкладка, окно, меню или заметно другое состояние страницы. У узла указан вид, затем раскладка и кнопки. Стрелка `→` ведёт к другому узлу. «Правка на месте» значит, что изменение видно сразу, без кнопки сохранения.

## Дерево переходов

Каждый узел стоит в дереве один раз, у ближайшего пути. Остальные пути перечислены у самого узла в строке «Открывается».

- [Каркас сайта](#shell)
  - [Главная](#home) · страница
  - [Characters](#characters) · страница
    - [Import from Enka.Network](#enka) · окно
    - [Персонаж](#character) · окно, свой адрес
  - [Weapons](#weapons) · страница
    - [Choose a weapon](#weapon-picker) · окно
    - [Bulk actions (оружие)](#weapons-bulk) · меню
    - [Правка оружия](#weapon-editor) · окно
  - [Artifacts](#artifacts) · страница
    - [Artifact guide](#artifact-guide) · окно
    - [Show duplicates](#artifact-duplicates) · окно
    - [Правка артефакта](#artifact-editor) · окно
      - [Scan screenshots](#artifact-scan) · окно, по коду
    - [Bulk actions (артефакты)](#artifacts-bulk) · меню
  - [Teams](#teams) · страница
    - [Import team](#team-import) · окно
    - [Вкладка Team](#team) · вкладка
      - [Enemy](#enemy) · окно
        - [Stygian Onslaught boss](#enemy-boss) · состояние окна
      - [Select a character](#picker) · окно
      - [Меню Loadout](#loadout-menu) · меню
        - [Loadout](#loadout) · окно
          - [Bonus stats](#bonus-stats) · окно
          - [Multi-optimization](#multi-target) · окно
      - [Меню Build](#build-menu) · меню
        - [Builds](#builds) · окно
      - [Шапка отряда](#team-header) · каркас отряда
        - [Edit team name & description](#team-name) · окно
        - [Team builds](#team-builds) · окно
        - [Меню Export team](#team-export) · меню
          - [Export to gcsim](#gcsim-export) · окно
        - [Delete team](#team-delete) · окно
        - [Overview](#hero-overview) · вкладка
          - [Шапка героя](#hero-header) · каркас вкладки
            - [Уровень героя](#hero-level) · окно
            - [Build card](#build-card) · окно
            - [Talents](#hero-talents) · вкладка
            - [Optimize (один герой)](#hero-optimize) · вкладка
              - [Select a build constraint target](#constraint-picker) · окно
              - [Characters to take artifacts from](#take-from) · окно
              - [Select an optimization target](#target-picker) · окно
              - [Результаты подбора для героя](#hero-results) · состояние вкладки
                - [Look at this piece](#piece) · окно
            - [Improve](#hero-improve) · вкладка
            - [Theorycraft](#theorycraft) · состояние вкладки
        - [Team optimize](#optimize) · вкладка
          - [Write rotation](#writer) · окно
            - [Frame data](#frames) · окно
            - [Import from gcsim](#gcsim-import) · окно
            - [Ping and swap time](#ping) · меню
            - [Меню взрыва](#burst-menu) · меню
          - [Import a team rotation](#import-attacks) · окно
          - [Burst scenarios](#scenarios) · окно
          - [Search rotations](#search) · окно
          - [Меню Rotations counted](#counted-menu) · меню
          - [Меню Player skill](#skill-menu) · меню
          - [Удары участника](#attacks) · состояние панели
            - [Правка удара](#hit-editor) · окно
          - [Enter character stats](#direct) · окно
          - [Меню «⋯» участника](#member-menu) · меню
            - [Edit levels and gear](#member-dialog) · окно
              - [Swap weapon](#swap-weapon) · окно
                - [Equip on … (сравнение)](#equip-artifact) · окно
              - [Swap artifact](#swap-artifact) · окно
          - [Optimize gear](#gear) · окно
            - [Excluded artifacts](#excluded) · окно
            - [Оружие для подбора](#weapon-pool) · окно
            - [ER calculator](#er) · окно
            - [Artifact sets](#sets) · окно
          - [Team optimize без ротации](#optimize-empty) · состояние вкладки
          - [Результат Team optimize](#optimize-results) · состояние вкладки
            - [Equip the result](#equip) · окно
            - [Меню More actions](#result-menu) · меню
              - [Team sheet, Team card](#share) · окно
            - [Stats](#stats) · окно
            - [Equipment rankings](#rankings) · состояние панели
            - [Timeline](#timeline) · окно
            - [Investment comparison](#investments) · состояние панели
              - [Constellation rotations](#cons-rotations) · состояние панели
          - [Результат по старым настройкам](#optimize-stale) · состояние вкладки
        - [KQM Theorycrafting](#kqm) · вкладка, по коду
          - [Team variants](#variants) · окно, по коду
    - [Ссылка на отряд](#team-link) · страница
  - [Меню Settings](#settings-menu) · меню
    - [Settings](#setting) · страница
      - [Database upload](#db-upload) · окно
    - [Archive](#archive) · страница
      - [Оружие в справочнике](#archive-weapon) · окно
      - [Персонаж в справочнике](#archive-character) · окно
    - [Tools](#tools) · страница
    - [Scanners](#scanner) · страница
    - [Documentation](#doc) · страница
  - [Send feedback](#feedback) · окно
  - [Changelog](#changelog) · окно

## Как расположены блоки

Шесть подсказок пользователя о компоновке и то, чем Stellar отвечает на каждую.

| Подсказка | Как сделано у Stellar |
| --- | --- |
| Больше полезного на экране | Ширина до 1920–2240 px, строки 36–40 px, кнопки 30–36 px, пояснения спрятаны в ⓘ. На вкладке Team четыре героя целиком видны рядом. |
| Всё рабочее пространство | Одинаковые блоки участников стоят колонками на одной высоте, поэтому сравнение идёт по строке. Там, где есть ввод и ответ (Theorycraft, Improve, Search rotations), ввод слева, ответ справа. |
| Ясная иерархия | На экране одно яркое действие: Optimize gear, Generate builds, Start, Create team. Остальные кнопки приглушены. Главное число крупнее прочих. |
| Компактные элементы | Вложенных карточек нет: внутри панели только тонкие линии и отступы. Числа ровно по правому краю. |
| Меньше действий | Частое вынесено на страницу, редкое ушло в «⋯» и окна. Почти нет кнопок «Сохранить»: правка действует сразу, а в уведомлении есть Undo. |
| Текст остаётся читаемым | Подписи короткие, цвет стихии только у имени и значка, приглушённый текст отдан второстепенному. В правилах Stellar нижний предел ширины 360 px. |

## Приёмы, на которых держится удобство

1. **Из окна можно уйти глубже и вернуться.** Самая длинная цепочка: Team optimize → «⋯» → Edit levels and gear → карточка артефакта → Swap artifact → Add new artifact → Scan screenshots. Страница отряда всё это время остаётся под окнами.
2. **Одно и то же окно открывается отовсюду.** Выбор героя вызывается из шести мест, правка участника из трёх, правка артефакта из восьми. Учить их заново не нужно.
3. **Любой портрет и любая плитка нажимаются.** Портрет в списке отрядов ведёт сразу к герою, уровень на портрете открывает правку уровня, строка ротации открывает редактор.
4. **Рядом с выбором стоит число.** Сколько артефактов подойдёт (31/47), сколько затронет массовое действие, сколько отрядов у героя, сколько наборов включено.
5. **Закрытая кнопка объясняет, почему закрыта**, а поле без данных говорит, чего не хватает.
6. **Дорогой расчёт запускается своей кнопкой**, прежний результат при этом остаётся на экране с пометкой Earlier settings.
7. **У каждой таблицы и картинки есть выход наружу:** копировать, скачать, отдать в gcsim.
8. **Пустая страница предлагает действия**, а не сообщает, что пусто.

## Где Stellar неудобен

Повторять это не стоит.

- Переключатели бонусов на вкладке Team действуют только на подбор для одного героя. Из-за этого наверху висит постоянное предупреждение.
- Урон отряда показан в трёх местах тремя числами: DPS found, Team DPS и доля героя по нынешней сборке. Какое из них главное, понятно не сразу.
- Страница Team optimize с результатом длинная: до шкалы времени и вложений приходится прокручивать несколько экранов, оглавления нет.
- Optimize у героя и Team optimize решают похожую задачу на разных страницах, и первая сама советует перейти на вторую.
- С выбранной теоретической сборкой вкладки Optimize и Improve пусты, пока не вернёшься к надетому.

## Общее для всех страниц

### <a id="shell"></a>Каркас сайта

*каркас*

**Блоки.** Одна строка сверху, она не уезжает при прокрутке. Разделы стоят слева со счётчиками, настройки справа. Внизу строка ссылок. Содержимое занимает почти всю ширину: до 2240 px на странице отряда, до 1920 px у списков, до 1600 px у остальных.

- **Stellar Optimizer** — логотип, на главную → [Главная](#home)
- **Released site** — внешняя ссылка: эта сборка бета, а рядом живёт выпущенная версия
- **Characters**, **Weapons**, **Artifacts**, **Teams** — разделы, у каждого число записей → [Characters](#characters), [Weapons](#weapons), [Artifacts](#artifacts), [Teams](#teams)
- **Settings** — меню редких разделов → [Меню Settings](#settings-menu)
- **Feedback** — плавающая кнопка справа внизу → [Send feedback](#feedback)
- **Changelog** (номер версии внизу) — список изменений → [Changelog](#changelog)
- **Character optimizers**, **FAQ**, **GitHub**, **Buy me a coffee** — ссылки внизу страницы
- **Undo** — всплывает после удаления, надевания, замены ротации и сброса; отменяет последнее действие

### <a id="settings-menu"></a>Меню Settings

*меню* · Открывается: [Каркас сайта](#shell)

**Блоки.** Сверху название текущей базы, под ним пять пунктов.

- **Settings**, **Archive**, **Tools**, **Scanners**, **Docs** — переходы → [Settings](#setting), [Archive](#archive), [Tools](#tools), [Scanners](#scanner), [Documentation](#doc)

### <a id="feedback"></a>Send feedback

*окно* · Открывается: [Каркас сайта](#shell)

**Блоки.** Узкое окно в углу, страница под ним остаётся видна.

- **Bug**, **Idea**, **Other** — вид отзыва, от него зависит подсказка в поле
- **Add screenshots** — снимки щелчком, перетаскиванием или вставкой
- **Discord name** — куда ответить
- **Include my data and this page** — приложить базу и адрес страницы
- **Send**

### <a id="changelog"></a>Changelog

*окно* · Открывается: [Каркас сайта](#shell), [Главная](#home)

**Блоки.** Версии сверху вниз, внутри группы New, Improved, Fixed.

- **v1.119.1** и другие версии — ссылка на выпуск в GitHub

### <a id="picker"></a>Select a character

*окно* · Открывается: [Вкладка Team](#team), [Edit levels and gear](#member-dialog), [Меню «⋯» участника](#member-menu), [Team optimize](#optimize), [Teams](#teams), [Characters](#characters)

**Блоки.** Сверху поиск и списки, ниже строка фильтров значками, дальше плотная сетка портретов. Окно одно и то же для замены героя, сбора отряда и добавления персонажа.

- **Search by name, nation, element or weapon** — одно поле ищет сразу по четырём признакам
- **Nation**, **Sort by** — страна; порядок по новизне, имени и другим признакам
- **Element**, **Weapon**, **Rarity**, **Favorites** — фильтры значками, их можно сочетать
- **Clear filters** — видна всегда, активна, когда есть что сбросить
- **звёздочка на портрете** — в избранное прямо из окна
- **портрет** — выбрать; на портрете подписаны уровень и созвездие своих героев, а у занятых номер места в отряде
- **четыре места вверху и Done** — только в режиме сбора отряда: портреты ставятся по очереди, окно не закрывается после каждого

## Отряд: шапка и вкладка Team

### <a id="team-header"></a>Шапка отряда

*каркас отряда* · Открывается: [Вкладка Team](#team)

**Блоки.** Первая строка это название и действия над отрядом, вторая это вкладки: Team, четыре героя с портретами, Team optimize. На узком экране действия собраны в одно меню Team actions. При переходе с героя на героя открытая подвкладка сохраняется.

- **← Teams** — назад к списку → [Teams](#teams)
- **карандаш** — название и описание → [Edit team name & description](#team-name)
- **Team builds** — картинка со всем отрядом → [Team builds](#team-builds)
- **Export team** — выгрузка → [Меню Export team](#team-export)
- **Duplicate team** — копия отряда, сразу открывается
- **Delete team** → [Delete team](#team-delete)
- **Team** → [Вкладка Team](#team)
- **портрет героя** → [Overview](#hero-overview)
- **Team optimize** → [Team optimize](#optimize)

### <a id="team-name"></a>Edit team name & description

*окно* · Открывается: [Шапка отряда](#team-header)

**Блоки.** Два поля, кнопки сохранения нет.

- **Team name**, **Team description** — сохраняются, когда поле теряет фокус

### <a id="team-builds"></a>Team builds

*окно* · Открывается: [Шапка отряда](#team-header)

**Блоки.** Готовая картинка на всё окно, кнопки сверху.

- **Copy image**, **Download JPG** — скопировать или скачать

### <a id="team-export"></a>Меню Export team

*меню* · Открывается: [Шапка отряда](#team-header)

- **Copy to clipboard**, **Save as file** — отряд в JSON
- **Include every saved build** — вместе с сохранёнными сборками
- **gcsim config…** → [Export to gcsim](#gcsim-export)

### <a id="gcsim-export"></a>Export to gcsim

*окно* · Открывается: [Меню Export team](#team-export), [Theorycraft](#theorycraft)

**Блоки.** Настройки сверху, ниже текст конфигурации, который меняется вместе с ними.

- **сборка у каждого участника** — какую из сборок выгрузить
- **Enemy**, **Rotation** — добавить врага и ротацию
- **Copy config**, **Open gcsim** — скопировать, открыть сайт gcsim

### <a id="team-delete"></a>Delete team

*окно* · Открывается: [Шапка отряда](#team-header), [Teams](#teams)

**Блоки.** Один вопрос, что пропадёт вместе с отрядом, и одна галочка.

- **Delete the loadouts that no other team uses** — удалить и наборы настроек, которые больше нигде не нужны; имена перечислены
- **Cancel**, **Delete**

### <a id="team"></a>Вкладка Team

*вкладка* · Открывается: [Шапка отряда](#team-header), [Главная](#home), [Teams](#teams), [Import team](#team-import), [Персонаж](#character)

**Блоки.** Слева узкая колонка с бонусами отряда, справа враг одной строкой и четыре одинаковые колонки героев. Одинаковые блоки героев стоят на одной высоте, поэтому героев легко сравнивать построчно.

- **Open Team optimize** — в предупреждении: переключатели этой страницы действуют только на подбор для одного героя → [Team optimize](#optimize)
- **Team Resonance**, **Moonsign**, **Hexerei** — что даёт состав, со счётом вида 3/4; неполученное приглушено
- **Superconduct**, **Stellar-Conduct**, **Polestar Field** — переключатели реакций
- **Enemy** — строка с уровнем и сопротивлениями, раскрывается на месте → [Enemy](#enemy)
- **Quick Setup** — собрать всех четырёх за один заход → [Select a character](#picker)
- **Reset N set by hand** — вернуть бонусы, переключённые вручную
- **ручка в углу колонки** — перетащить героя; первый в отряде считается ведущим
- **имя героя (Change character…)** — заменить → [Select a character](#picker)
- **✕ (Remove from team)** — убрать; на его месте остаётся Add character
- **Loadout** — набор настроек героя → [Меню Loadout](#loadout-menu)
- **Build** — какая сборка надета → [Меню Build](#build-menu)
- **On-field character / To field** — сделать героя ведущим, он переходит на первое место
- **портрет** — страница героя → [Overview](#hero-overview)
- **уровень и созвездие на портрете** → [Edit levels and gear](#member-dialog)
- **пять артефактов и оружие** — плитки с основной характеристикой, у оружия уровень и усиление
- **Received team buffs N** — раскрыть список полученных бонусов с источником
- **карточка бонуса** — переключатель условия, число стаков или длительность; правка на месте

### <a id="loadout-menu"></a>Меню Loadout

*меню* · Открывается: [Вкладка Team](#team)

- **набор настроек** — выбрать; отдельно показаны наборы, не занятые отрядами
- **New loadout** — новый набор
- **Loadout settings…** → [Loadout](#loadout)

### <a id="loadout"></a>Loadout

*окно* · Открывается: [Меню Loadout](#loadout-menu), [Шапка героя](#hero-header)

**Блоки.** Сверху две строки с итогом (None или число), ниже название и описание.

- **Bonus stats** — характеристики, прибавленные вручную → [Bonus stats](#bonus-stats)
- **Multi-optimization targets** — свои составные цели → [Multi-optimization](#multi-target)
- **Loadout name**, **Loadout description**
- **New loadout**

### <a id="bonus-stats"></a>Bonus stats

*окно* · Открывается: [Loadout](#loadout), [Overview](#hero-overview), [Optimize (один герой)](#hero-optimize)

**Блоки.** Сверху поиск характеристики, ниже три группы полей: основные, прочие, редкие. Поля стихии и лунных реакций показаны те, что нужны этому герою.

- **Add a stat** — добавить поле, которого нет в списке
- **поле** — число, действует сразу

### <a id="multi-target"></a>Multi-optimization

*окно* · Открывается: [Loadout](#loadout), [Overview](#hero-overview), [Optimize (один герой)](#hero-optimize), [Select an optimization target](#target-picker)

**Блоки.** Список целей; нажатие открывает поверх окно правки с перечнем ударов и суммой.

- **New target**, **Import** — новая цель или вставка готовой текстом
- **Add a hit** — добавить удар; у строки число повторов, реакция, стихия и бонусы только для неё
- **Move up**, **Move down**, **Remove this hit**
- **Copy as text**, **Duplicate**, **Delete**

### <a id="build-menu"></a>Меню Build

*меню* · Открывается: [Вкладка Team](#team), [Edit levels and gear](#member-dialog), [Шапка героя](#hero-header), [Team optimize](#optimize)

**Блоки.** Сверху надетое, ниже Saved builds; у каждой строки набор артефактов и пометка This team’s.

- **Equipped** и сохранённые сборки — переключить на месте
- **All builds…** → [Builds](#builds)

### <a id="builds"></a>Builds

*окно* · Открывается: [Меню Build](#build-menu)

**Блоки.** Сборки сверху вниз, каждая одной строкой: оружие и пять артефактов с характеристиками. Действия стоят в заголовке строки.

- **New build** — пустая, из надетого или теоретическая
- **gcsim** — выгрузить сборку
- **Use** — использовать в этом отряде
- **Equip** — надеть на героя
- **Theorycraft a copy** — копия, которую можно менять числами → [Theorycraft](#theorycraft)
- **Save as a build**, **Duplicate**, **Name and description**, **Delete**
- **оружие или артефакт** — заменить → [Swap weapon](#swap-weapon), [Swap artifact](#swap-artifact)
- **Edit** — изменить сам предмет → [Правка оружия](#weapon-editor), [Правка артефакта](#artifact-editor)

### <a id="member-dialog"></a>Edit levels and gear

*окно* · Открывается: [Вкладка Team](#team), [Меню «⋯» участника](#member-menu), [Team optimize](#optimize)

**Блоки.** Слева уровень, созвездие и таланты, справа шесть карточек снаряжения. Открывается с любой страницы отряда, поэтому из неё не приходится уходить.

- **Change character** → [Select a character](#picker)
- **Level**, **Select level** — число или готовые ступени с возвышением
- **C0…C6** — созвездие одним нажатием
- **Lv. N у таланта** — выпадающий список
- **Build** → [Меню Build](#build-menu)
- **Open its page** — страница героя → [Overview](#hero-overview)
- **карточка предмета** — заменить → [Swap weapon](#swap-weapon), [Swap artifact](#swap-artifact)
- **карандаш на карточке** — изменить предмет → [Правка оружия](#weapon-editor), [Правка артефакта](#artifact-editor)

### <a id="member-menu"></a>Меню «⋯» участника

*меню* · Открывается: [Team optimize](#optimize)

**Блоки.** Пять строк с одинаковыми значками слева, удаление последним.

- **Change character…** → [Select a character](#picker)
- **Edit levels and gear…** → [Edit levels and gear](#member-dialog)
- **Equip this build…** — есть, только когда выбранная сборка ещё не надета
- **Move left**, **Move right** — то же, что перетаскивание, но с клавиатуры
- **Remove from team**

### <a id="enemy"></a>Enemy

*окно* · Открывается: [Вкладка Team](#team), [Team optimize](#optimize)

**Блоки.** Сверху выбор между своим врагом и боссом, ниже числа в одну строку и восемь сопротивлений сеткой 4 × 2.

- **Custom enemy** — свои числа
- **Stygian Onslaught boss** — готовый босс → [Stygian Onslaught boss](#enemy-boss)
- **HP**, **Level**, **DEF reduction**, **DEF ignored**
- **∞ у сопротивления** — иммунитет; само число при этом не теряется
- **All 10%** — вернуть обычные сопротивления; активна, только когда что-то изменено
- **the wiki** — таблица сопротивлений других врагов
- **Frozen**, **Innate aura**, **Game mode** — можно ли заморозить, своя стихия врага, режим (от него зависят правила энергии)
- **Done**

### <a id="enemy-boss"></a>Stygian Onslaught boss

*состояние окна* · Открывается: [Enemy](#enemy)

**Блоки.** Боссы собраны по сезонам, у каждого портрет и сопротивления.

- **сложность** — меняет уровень и здоровье
- **поиск** — по имени босса
- **фаза боя** — свои сопротивления у каждой
- **How the fight goes** — раскрыть короткое описание боя

## Отряд: вкладка героя

### <a id="hero-header"></a>Шапка героя

*каркас вкладки* · Открывается: [Overview](#hero-overview)

**Блоки.** Одна полоса с артом героя: слева имя и уровень, рядом урон в секунду и доля в отряде, справа сборка. Под полосой четыре подвкладки.

- **уровень, созвездие, таланты** → [Уровень героя](#hero-level)
- **Build** → [Меню Build](#build-menu)
- **Build card** — картинка сборки → [Build card](#build-card)
- **Edit loadout** → [Loadout](#loadout)
- **Overview** (или **Theorycraft**, если выбрана теоретическая сборка), **Talents**, **Optimize**, **Improve** → [Overview](#hero-overview), [Talents](#hero-talents), [Optimize (один герой)](#hero-optimize), [Improve](#hero-improve)

### <a id="hero-level"></a>Уровень героя

*окно* · Открывается: [Шапка героя](#hero-header)

- **Level**, **Select level**, **C0…C6**, **Lv. N у трёх талантов** — правка на месте

### <a id="build-card"></a>Build card

*окно* · Открывается: [Шапка героя](#hero-header), [Персонаж](#character)

**Блоки.** Слева предпросмотр картинки, вокруг настройки.

- **характеристики, которые учитывать в Roll Value** — десять переключателей
- **тема и масштаб** — вид картинки
- **Copy image**, **Download PNG** или **JPG**, **Share**

### <a id="hero-overview"></a>Overview

*вкладка* · Открывается: [Шапка отряда](#team-header), [Вкладка Team](#team), [Edit levels and gear](#member-dialog), [Шапка героя](#hero-header), [Главная](#home), [Teams](#teams)

**Блоки.** Сверху снаряжение шестью карточками в ряд, под ним оценка артефактов и совет, что фармить, ниже характеристики и урон плиткой карточек разной высоты.

- **Save as a build** — сохранить надетое
- **Take off artifacts** — снять всё, с отменой
- **карточка предмета** — заменить → [Swap weapon](#swap-weapon), [Swap artifact](#swap-artifact)
- **карандаш на карточке** → [Правка оружия](#weapon-editor), [Правка артефакта](#artifact-editor)
- **Artifact benchmarks** — сравнение с уровнями Casual, Good, Great и выше
- **What to farm** — какой предмет слабее всего, со ссылками → [Optimize (один герой)](#hero-optimize), [Improve](#hero-improve)
- **Non-CRIT**, **Avg. DMG**, **CRIT** — какой урон показывать
- **реакция** — Vaporize, Melt, Aggravate и прочие, только доступные герою
- **Compare** — вторая сборка рядом, разница у каждого числа
- **? у числа** — формула со всеми множителями
- **Bonus stats · Edit**, **Multi-optimization · Edit** → [Bonus stats](#bonus-stats), [Multi-optimization](#multi-target)
- **Received team buffs** — раскрыть список

### <a id="theorycraft"></a>Theorycraft

*состояние вкладки* · Открывается: [Builds](#builds), [Шапка героя](#hero-header), [Результаты подбора для героя](#hero-results), [Improve](#hero-improve)

**Блоки.** Слева ввод (оружие, артефакты, доп. характеристики), справа характеристики и урон. Числа справа меняются во время ввода.

- **Use KQMS** — заполнить по стандарту KQM
- **gcsim Export** — выгрузить → [Export to gcsim](#gcsim-export)
- **Back to Equipped** — вернуться к надетому
- **Weapon**, **уровень**, **R1…R5** → [Choose a weapon](#weapon-picker)
- **основные характеристики, редкость и уровень артефактов** — списки по пяти местам
- **Set pieces** — наборы 2 и 4 предмета
- **±** — прибавить или убрать один ролл
- **тип ролла** — максимальный, средний и другие
- **Sliders & limits** — ползунки и предел роллов вместо кнопок
- **Best roll distribution** — разложить роллы лучшим образом под выбранную цель → [Select an optimization target](#target-picker)
- **Minimum build constraints** → [Select a build constraint target](#constraint-picker)
- **Stat value** — сколько даёт ещё один ролл каждой характеристики

### <a id="hero-talents"></a>Talents

*вкладка* · Открывается: [Шапка героя](#hero-header)

**Блоки.** Три колонки талантов с множителями, ниже пассивные таланты и шесть созвездий. Числа уже посчитаны для этого героя.

- **Lv. N** — уровень таланта
- **карточка созвездия C1…C6** — включить или выключить до этого места
- **условие у таланта** — тот же переключатель, что на вкладке Team

### <a id="hero-optimize"></a>Optimize (один герой)

*вкладка* · Открывается: [Шапка героя](#hero-header), [Overview](#hero-overview)

**Блоки.** Три колонки: наборы, ограничения и надетое | уровень и основные характеристики | запас артефактов и бонусы. Снизу липкая полоса с целью и единственной яркой кнопкой. Ниже результаты.

- **Artifact sets · Edit** → [Artifact sets](#sets)
- **Add a constraint** — нижняя граница характеристики → [Select a build constraint target](#constraint-picker)
- **Use equipped artifacts · Edit** — у каких героев можно забирать надетое; рядом счёт «All 16 allowed» → [Characters to take artifacts from](#take-from)
- **Artifact level** — двойной ползунок
- **Main stats** — включить или выключить характеристику; рядом число подходящих предметов вида 31/47
- **Main stat level** — считать основную характеристику улучшенной до выбранного уровня
- **Exclude artifacts · Manage** → [Excluded artifacts](#excluded)
- **Use teammates’ artifacts**, **Allow partial builds** — переключатели
- **Team buffs · Edit** — переключатели бонусов отряда, те же, что на вкладке Team
- **Bonus stats · Edit**, **Multi-optimization targets · Edit** → [Bonus stats](#bonus-stats), [Multi-optimization](#multi-target)
- **Team optimize** — в совете внизу: для всего отряда точнее → [Team optimize](#optimize)
- **цель** — что увеличивать → [Select an optimization target](#target-picker)
- **число сборок**, **потоки**, **CPU / GPU**, **звук по окончании** — в той же полосе
- **Generate builds** — запуск, результат появляется ниже → [Результаты подбора для героя](#hero-results)

### <a id="take-from"></a>Characters to take artifacts from

*окно* · Открывается: [Optimize (один герой)](#hero-optimize)

**Блоки.** Сетка героев с числом надетых артефактов, сверху готовые выборы и счёт «16 of 16».

- **All**, **Not in other teams**, **None** — выбрать разом
- **Find a character**
- **герой** — разрешить или запретить

### <a id="hero-results"></a>Результаты подбора для героя

*состояние вкладки* · Открывается: [Optimize (один герой)](#hero-optimize)

**Блоки.** Строка итога, график, затем сборки строками с номером и разницей в процентах от надетого.

- **Graph** — цель против любой характеристики, с порогом; точку на графике можно добавить в список сборок, данные скачать
- **Clear** — убрать результаты
- **Non-CRIT / Avg. / CRIT**, **реакция** — пересчитать показанное, не запуская подбор снова
- **Compare** — разница с надетым или с выбранной сборкой
- **Target scales with** — от чего растёт цель
- **Theorycraft**, **Save**, **Equip** — у каждой сборки → [Theorycraft](#theorycraft)
- **предмет в строке** → [Look at this piece](#piece)
- **All stats and damage** — раскрыть полные числа

### <a id="piece"></a>Look at this piece

*окно* · Открывается: [Результаты подбора для героя](#hero-results)

**Блоки.** Надетое (Now) и найденное (In this build) рядом, под каждым владелец.

- **Use this artifact in searches** — брать ли его в подбор
- **2-Set**, **4-Set** — какой набор этого предмета требовать в подборе
- **карточка** → [Правка артефакта](#artifact-editor)
- **замок**, **корзина**

### <a id="target-picker"></a>Select an optimization target

*окно* · Открывается: [Theorycraft](#theorycraft), [Optimize (один герой)](#hero-optimize), [Improve](#hero-improve)

**Блоки.** Сверху общие цели (урон отряда, урон героя), ниже все удары по талантам с текущим числом.

- **Team DPS**, **DPS героя** — если есть ротация
- **строка удара** — выбрать и закрыть
- **Multi-optimization** — свои цели стоят тут же → [Multi-optimization](#multi-target)

### <a id="constraint-picker"></a>Select a build constraint target

*окно* · Открывается: [Theorycraft](#theorycraft), [Optimize (один герой)](#hero-optimize), [Optimize gear](#gear)

**Блоки.** Три колонки карточек: основные характеристики, реакции, таланты и бонусы; всё на одном экране.

- **характеристика или удар** — добавляет строку с полем «не меньше»

### <a id="sets"></a>Artifact sets

*окно* · Открывается: [Optimize (один герой)](#hero-optimize), [Optimize gear](#gear)

**Блоки.** По строке на набор: значок, число предметов по местам, условие и переключатель. Итог Using 61 of 61 sets стоит в нижней полосе.

- **Search sets**
- **Owned**, **All**, **By hand** — что показывать, у каждого число
- **All**, **None** — включить или выключить всё
- **Advanced** — отдельно 2 и 4 предмета и «только этот набор»
- **условие (From rotation)** — чем включается бонус; можно выключить или задать стаки вручную
- **переключатель строки** — брать ли набор
- **Done**

### <a id="excluded"></a>Excluded artifacts

*окно* · Открывается: [Optimize (один герой)](#hero-optimize), [Optimize gear](#gear)

**Блоки.** Два режима вверху: уже исключённые и поиск. Ниже фильтры и сетка артефактов, по 40 за раз.

- **Excluded N**, **Find artifacts**
- **Artifact set**, **место**, **Main stat**, **All filters** — фильтры
- **артефакт** — исключить или вернуть одним нажатием
- **Show more** — следующая часть

### <a id="hero-improve"></a>Improve

*вкладка* · Открывается: [Шапка героя](#hero-header), [Overview](#hero-overview)

**Блоки.** Сверху строка с целью, под ней две колонки: слева таблица ценности характеристик, справа фильтры и артефакты, которые стоит улучшать первыми.

- **Select an optimization target** → [Select an optimization target](#target-picker)
- **Non-CRIT / Avg. / CRIT**, **реакция**
- **Theorycraft this build** → [Theorycraft](#theorycraft)
- **Stat value: Substats / Main stats** — что сильнее поднимает цель
- **Extra rolls +1 / +2 / +5 / +10**, **−**, **+** — примерить роллы: видны прибавка от всех и от следующего
- **Level**, **редкость**, **Artifact sets** — какие артефакты проверять; рядом счётчик 106 of 111
- **Add** — ввести новый артефакт → [Правка артефакта](#artifact-editor)
- **More options** — основные характеристики, наборы и два приёма игры: Reshape (перебросить роллы) и Define (создать артефакт с выбранными строками); рядом число изменённых настроек
- **карточка артефакта** — шанс стать лучше надетого, средняя прибавка и график исходов; тут же карандаш и **Equip** → [Правка артефакта](#artifact-editor)

## Отряд: вкладка Team optimize

### <a id="optimize"></a>Team optimize

*вкладка* · Открывается: [Шапка отряда](#team-header), [Вкладка Team](#team), [Optimize (один герой)](#hero-optimize), [Search rotations](#search), [Write rotation](#writer), [Главная](#home), [Teams](#teams)

**Блоки.** Сверху вниз в порядке работы: Rotation, Enemy, Extra buffs, Members, результат. Каждый раздел это одна панель без вложенных карточек. Снизу липкая полоса «4 of 4 to optimize» и одна яркая кнопка Optimize gear, поэтому запуск доступен из любого места страницы.

- **Write rotation** — главный редактор → [Write rotation](#writer)
- **DPS found**, **Team DPS**, **DMG** — найденное и нынешнее число рядом с ротацией
- **Export attacks**, **Import attacks** — скопировать удары в JSON и вставить → [Import a team rotation](#import-attacks)
- **строка ротации** — цветная запись, нажатие открывает редактор → [Write rotation](#writer)
- **Burst scenarios** → [Burst scenarios](#scenarios)
- **Search rotations** → [Search rotations](#search)
- **Rotations counted** → [Меню Rotations counted](#counted-menu)
- **Player skill** → [Меню Player skill](#skill-menu)
- **Rotation time** — длина в секундах, если ротация собрана руками
- **полоса участника** — урон, доля, число ударов; раскрывается в список → [Удары участника](#attacks)
- **уровень на портрете** → [Edit levels and gear](#member-dialog)
- **Enemy · Edit** → [Enemy](#enemy)
- **Energy at the start**, **HP at the start**, **Frozen**, **Innate aura**, **Game mode** — частые условия боя вынесены на страницу, без окна
- **Extra buffs** — раскрыть еду и прочие бонусы: кому, какая характеристика; общий выключатель виден и в свёрнутом виде
- **Enter character stats** → [Enter character stats](#direct)
- **Quick Setup** → [Select a character](#picker)
- **Show less** — свернуть участников в одну строку
- **ручка** — порядок участников перетаскиванием
- **⋯ у участника** → [Меню «⋯» участника](#member-menu)
- **Optimize / Use a build** — подбирать герою снаряжение или оставить выбранную сборку → [Меню Build](#build-menu)
- **Optimize gear** — настройка запуска → [Optimize gear](#gear)

### <a id="optimize-empty"></a>Team optimize без ротации

*состояние вкладки* · Открывается: [Team optimize](#optimize)

**Блоки.** Вместо пустой панели стоят способы начать, от самого простого к самому подробному. Участники видны сразу.

- **Find the best rotation** — программа придумает сама → [Search rotations](#search)
- **Write rotation** → [Write rotation](#writer)
- **Add attacks** — указать удары и их число руками → [Удары участника](#attacks)
- **Import from gcsim** → [Import from gcsim](#gcsim-import)
- **Templates** — готовые ротации для этого ведущего с длиной в секундах
- **Import a rotation** → [Import a team rotation](#import-attacks)

### <a id="attacks"></a>Удары участника

*состояние панели* · Открывается: [Team optimize](#optimize), [Team optimize без ротации](#optimize-empty)

**Блоки.** Раскрывается под полосой героя: строка это удар, число повторов и доля урона. Удары с разными условиями сложены в одну строку «N parts».

- **строка удара** → [Правка удара](#hit-editor)
- **N parts** — раскрыть части
- **✕** — убрать удар
- **Add attack** — меню ударов героя
- **Select** — отметить несколько и убрать вместе

### <a id="hit-editor"></a>Правка удара

*окно* · Открывается: [Удары участника](#attacks)

**Блоки.** Сверху удар и его урон, дальше слагаемые этого урона: характеристики с источниками, враг, бонусы. Внизу Remove и Duplicate слева, Done справа.

- **−**, **+**, **Hits per rotation** — число повторов, можно дробное
- **Average / Non-crit / Crit**, **Reaction** — как считать удар
- **On the field during these hits** — кто на поле, от этого зависят бонусы
- **Stats for this hit** — множитель и характеристики с источником; **Not used by this hit (7)** раскрывает лишние
- **Buffs during this attack** — у каждого бонуса выключатель, стаки и пометка From rotation или Auto
- **Hits with this buff** — на сколько ударов из всех бонус действует
- **No effect on this attack (11)** — раскрыть бонусы, которые этому удару ничего не дают
- **Extra stats · Add a stat** — прибавка только для этого удара
- **Remove**, **Duplicate**, **Done**

### <a id="import-attacks"></a>Import a team rotation

*окно* · Открывается: [Team optimize](#optimize), [Team optimize без ротации](#optimize-empty)

- **Rotation JSON** — поле для вставки
- **Cancel**, **Use imported attacks**

### <a id="counted-menu"></a>Меню Rotations counted

*меню* · Открывается: [Team optimize](#optimize), [Write rotation](#writer)

- **Steady DPS (rot 3–4)** — установившийся урон
- **First rotation**, **First 2 rotations** и дальше до шести — урон с начала боя

### <a id="skill-menu"></a>Меню Player skill

*меню* · Открывается: [Team optimize](#optimize), [Write rotation](#writer)

**Блоки.** Три варианта и таблица, на сколько кадров игрок опаздывает.

- **Pro**, **Normal**, **Casual** — задержка каждого действия; пересчитывает время ротации и урон

### <a id="direct"></a>Enter character stats

*окно* · Открывается: [Team optimize](#optimize)

**Блоки.** Вкладки героев сверху, слева числа с экрана героя, справа оружие и наборы. Нужен тем, кто не хочет заводить артефакты по одному.

- **Stats from Enka** — прочитать итоговые числа по UID
- **Import them to your inventory** — ссылка на полный импорт → [Import from Enka.Network](#enka)
- **HP, ATK, DEF, EM, CRIT, ER, бонус стихии** — пустое поле считается без артефактов
- **More stats** — остальные бонусы, свёрнуты
- **Change weapon**, **Weapon level**, **Refinement** → [Choose a weapon](#weapon-picker)
- **Add artifact set**, **2 pc / 4 pc**, **✕**
- **Use these stats** — активна, когда что-то введено

### <a id="gear"></a>Optimize gear

*окно* · Открывается: [Team optimize](#optimize)

**Блоки.** Сверху запас, ниже таблица: строка это участник, колонки Sets, Set effects, Main stats, Min ER, Constraints. Все настройки запуска видны разом. Слева внизу дополнительное, справа запуск.

- **Artifact level: +20 / +16 and up / Any** — рядом счёт «180 artifacts to choose from»
- **Other characters’ artifacts** — разрешить брать надетое на других
- **Excluded artifacts · Edit** → [Excluded artifacts](#excluded)
- **Weapons too** — подбирать и оружие; появляются выбор оружия и **Share weapons** (одно оружие на нескольких) → [Оружие для подбора](#weapon-pool)
- **ER: Automatic / Manual** — кто задаёт восстановление энергии
- **Calculate ER** → [ER calculator](#er)
- **переключатель участника** — подбирать ли ему артефакты
- **Sets**, **Set effects** → [Artifact sets](#sets)
- **Main stats** — раскрывается под строкой: пески, кубок, корона со счётом подходящих
- **Min ER** — число; в режиме Automatic закрыто
- **Constraints** → [Select a build constraint target](#constraint-picker)
- **Auto-rank equipment** — после подбора сразу посчитать рейтинги
- **сброс (стрелка назад)** — отменить всё, что изменено с открытия окна
- **Start** — запуск → [Результат Team optimize](#optimize-results)

### <a id="weapon-pool"></a>Оружие для подбора

*окно* · Открывается: [Optimize gear](#gear)

**Блоки.** Сверху поиск и готовые выборы, ниже оружие по типам: строка с галочкой, уровнем, условием бонуса и портретами тех, кому его можно дать.

- **All 4–5★**, **Only 5★**, **Level 80 and up**, **None** — отметить разом
- **Show 1–3★ & under level 70** — показать слабое, оно скрыто
- **Usable by** — портреты: кому разрешено это оружие
- **условие бонуса** — считать ли его и сколько стаков
- **Add**, **Change weapon**, **Edit weapon**, **Delete from inventory** — правка запаса, не выходя из окна → [Choose a weapon](#weapon-picker), [Правка оружия](#weapon-editor)

### <a id="er"></a>ER calculator

*окно* · Открывается: [Optimize gear](#gear), [KQM Theorycrafting](#kqm)

**Блоки.** Сверху враг, под ним вкладки участников сразу с ответом в процентах. У выбранного полоса «откуда пришла энергия» и расчёт по частям.

- **Automatic / Manual**
- **Rotation average / Timed rotation** — средний запас или проверка перед каждым взрывом
- **How it works** — пояснение
- **Clear time**, **Enemy particles**, **Particle RNG**, **Electro interval**
- **ERC 7.3** — ссылка на таблицу KQM, откуда взяты числа
- **вкладка участника** — открыть расчёт
- **Skill and Burst**, **Field and particles**, **Extra energy** — сколько навыков, кто ловит частицы, Фавоний и прибавки
- **Done**

### <a id="search"></a>Search rotations

*окно* · Открывается: [Team optimize](#optimize), [Team optimize без ротации](#optimize-empty), [Write rotation](#writer)

**Блоки.** Сверху нынешняя ротация с её числом. Слева узкая колонка настроек с кнопкой внизу, справа с каких сборок начнёт и что будет сделано; там же потом появляются находки.

- **Main DPS** — кто стоит на поле
- **Game mode**, **Energy at the start**, **Rotations counted**, **Player skill** — те же условия, что на странице
- **Time limit: 30 s / 2 min / 5 min / 15 min**
- **Any rotation / Tweak yours** — с нуля или менять отмеченное в своей
- **Search**, **Stop now**, **Search again**
- **Use** — взять находку вместе с её сборками; можно вернуть → [Team optimize](#optimize)
- **посмотреть находку** — открыть её в редакторе → [Write rotation](#writer)

### <a id="scenarios"></a>Burst scenarios

*окно* · Открывается: [Team optimize](#optimize), [Write rotation](#writer)

**Блоки.** Сверху частота взрыва каждого героя кнопками, ниже список получившихся вариантов со строкой ротации, временем и нужным ER.

- **Every / Every 2nd / Every 3rd / Skip** — можно отметить несколько, варианты перемножаются
- **Instead of Q** — чем заменить пропущенный взрыв
- **Custom rotation** — добавить свою строку с подписью
- **галочка у варианта**, **Details** — считать ли его; развернуть
- **Fast / Full** — быстрый или полный подбор на вариант
- **Compare N scenarios** — запуск; в списке появляются урон и разница с нынешней ротацией
- **Apply** — взять этот вариант

### <a id="writer"></a>Write rotation

*окно* · Открывается: [Team optimize](#optimize), [Team optimize без ротации](#optimize-empty), [Search rotations](#search)

**Блоки.** Сверху общие условия, ниже текст ротации с цветом по героям, под ним кнопки вставки, дальше живая шкала времени и счёт ударов. Любая правка текста сразу видна на шкале.

- **Rotations counted**, **Player skill** → [Меню Rotations counted](#counted-menu), [Меню Player skill](#skill-menu)
- **Frame data** → [Frame data](#frames)
- **Import from gcsim** → [Import from gcsim](#gcsim-import)
- **Templates** — меню готовых, с предупреждением, что текст заменится
- **Export to gcsim** — раскрывает готовый текст с кнопкой копирования
- **Burst scenarios**, **Search rotations** → [Burst scenarios](#scenarios), [Search rotations](#search)
- **How to write it (?)** — памятка по записи прямо под полем
- **герои, E, Q, N3, CA, D, J, W, WK, ->** — вставить в место курсора
- **First rotation only** — отдельный текст первой ротации; кнопки вставки знают, в какое поле писать
- **E?, Q?, Q?/N4, [Q E]?/[N3 N3], 3[N3 CA]** — приёмы записи, вставляются нажатием
- **More syntax** — остальная памятка
- **Ping** → [Ping and swap time](#ping)
- **чип взрыва у героя** — Auto, каждая, через одну, раз в три → [Меню взрыва](#burst-menu)
- **шкала времени** → [Timeline](#timeline)
- **Hits per rotation** — сколько каких ударов вышло у каждого
- **Discard** — вернуть, как было до открытия
- **Use this rotation** (или **Replace rotation**, если ротация уже есть) — применить; в уведомлении есть Undo → [Team optimize](#optimize)

### <a id="burst-menu"></a>Меню взрыва

*меню* · Открывается: [Write rotation](#writer)

- **Auto · Follow the rotation**, **Every rotation**, **Every 2nd**, **Every 3rd**

### <a id="ping"></a>Ping and swap time

*меню* · Открывается: [Write rotation](#writer), [Frame data](#frames)

- **Ping**, **Swap time** — одно считается из другого
- **KQM default · 12 f** — вернуть обычное
- **How swaps work** — раскрыть пояснение

### <a id="gcsim-import"></a>Import from gcsim

*окно* · Открывается: [Team optimize без ротации](#optimize-empty), [Write rotation](#writer)

**Блоки.** Слева чужой текст, справа он же записью Stellar. Перевод идёт во время ввода.

- **gcsim** — конфигурация, её ротация или ссылка на gcsim.app
- **Read differently** — список строк, прочитанных иначе, с номерами
- **Use this rotation**

### <a id="frames"></a>Frame data

*окно* · Открывается: [Write rotation](#writer)

**Блоки.** Слева действия героя, справа выбранное действие: длина и отмена в каждое следующее. Всё в кадрах.

- **Characters / This rotation** — все действия или шаги ротации по порядку
- **Ping** → [Ping and swap time](#ping)
- **герой**, **All / In use / Variants**, **Filter by action**
- **Full length**, **Cancel into…** — любое число можно поправить, правка действует на расчёт
- **On timeline** — где это действие стоит в ротации
- **Timing details** — удары, снаряд, снимок характеристик

### <a id="timeline"></a>Timeline

*окно* · Открывается: [Write rotation](#writer), [Результат Team optimize](#optimize-results)

**Блоки.** Дорожки по героям, у каждого действия, энергия, стаки и бонусы; сверху взрывы и стихия на враге, снизу урон. Под шкалой характеристики всех героев в выбранный миг. Та же шкала поменьше стоит на странице результата.

- **Play the rotation** — ползунок едет в настоящем времени
- **Energy** — показать энергию на дорожке
- **протянуть по шкале** — урон в секунду на любом отрезке
- **действие** — выбрать; видны его удары и бонусы
- **Download every hit** — таблица CSV, отчёт Markdown или копирование отчёта
- **Full screen**

### <a id="optimize-results"></a>Результат Team optimize

*состояние вкладки* · Открывается: [Team optimize](#optimize), [Optimize gear](#gear)

**Блоки.** Строка с числом и действиями липнет к верху раздела, под ней четыре сборки рядом. Дальше рейтинги, доля урона, шкала, вложения и таблица «что поднимет урон». Дорогие расчёты не запускаются сами: у каждого своя кнопка.

- **DPS found**, **Found in 8.3 s** — число и время подбора
- **Compare with equipped** — разница со старым снаряжением на каждой карточке
- **Equip** → [Equip the result](#equip)
- **Save and use** — сохранить сборками отряда, не трогая надетое; рядом формат имени
- **Compact / Tiles / Sheet** — три плотности показа
- **More actions (⋯)** → [Меню More actions](#result-menu)
- **Discard** — убрать результат, после вопроса; сохранённые сборки остаются
- **⊘ на артефакте** — больше не брать; можно запустить снова
- **ER 127.3%** — хватает ли энергии
- **View stats** → [Stats](#stats)
- **Rank equipment** — посчитать замены оружия и наборов → [Equipment rankings](#rankings)
- **By member / By element**, **Elemental application** — доля урона и наложение стихий
- **шкала**, **Detailed timeline** → [Timeline](#timeline)
- **Investment comparison** → [Investment comparison](#investments)
- **What raises team damage** — таблица: +1 ролл, уровень таланта, уровень героя; сверху лучший следующий шаг
- **Show these rows** — открыть строки без прибавки

### <a id="optimize-stale"></a>Результат по старым настройкам

*состояние вкладки* · Открывается: [Team optimize](#optimize)

**Блоки.** Результат остаётся на месте с пометкой Earlier settings, а Equip и Save and use закрыты.

- **Run again** — подобрать заново
- **Recalculate** — пересчитать те же сборки с новыми условиями

### <a id="result-menu"></a>Меню More actions

*меню* · Открывается: [Результат Team optimize](#optimize-results)

- **Investments** → [Investment comparison](#investments)
- **Team sheet**, **Team card** — картинки с результатом → [Team sheet, Team card](#share)

### <a id="share"></a>Team sheet, Team card

*окно* · Открывается: [Меню More actions](#result-menu), [KQM Theorycrafting](#kqm)

**Блоки.** Предпросмотр во всё окно, настройки в одной строке.

- **тема** — у Team sheet 14 оформлений: шесть светлых и восемь тёмных
- **Copy image**, **Download JPG** (у Team sheet PNG)

### <a id="equip"></a>Equip the result

*окно* · Открывается: [Результат Team optimize](#optimize-results)

**Блоки.** Строка на участника: было и стало по предметам.

- **галочка участника** — кому надевать
- **Equip 4 members** — число в кнопке меняется вместе с галочками

### <a id="stats"></a>Stats

*окно* · Открывается: [Результат Team optimize](#optimize-results)

**Блоки.** Вкладки участников сверху, слева сборка, справа числа.

- **Stats / Damage**
- **Final / Unbuffed** — с бонусами отряда и без
- **Compare** — вместе с надетым

### <a id="rankings"></a>Equipment rankings

*состояние панели* · Открывается: [Результат Team optimize](#optimize-results)

**Блоки.** У выбранного героя два списка полосами: оружие и наборы, с уроном отряда и разницей от лучшего. Под ними Top builds.

- **Auto-rank after optimize** — считать самому после каждого подбора
- **строка** — выбрать оружие, и наборы пересчитаются под него; наоборот тоже
- **Sets / Pieces** — показывать наборы или сами предметы
- **Its artifacts** — раскрыть, с чем посчитана строка
- **Copy as a table**, **Reset**
- **Show top N**, **Changes / All gear** — лучшие сборки отряда и чем они отличаются

### <a id="investments"></a>Investment comparison

*состояние панели* · Открывается: [Результат Team optimize](#optimize-results), [Меню More actions](#result-menu)

**Блоки.** Слева лучший путь на каждое число молитв, справа пять лучших вариантов полосами для выбранного числа. Ниже по карточке на героя: что даёт каждое созвездие и усиление оружия.

- **Pulls: +1 … +6, All** — сколько пятизвёздочных готовы получить
- **строка пути** — показать варианты для этого числа
- **Options** — окно: усиления оружия, созвездия четырёхзвёздочных, у каждого героя предел созвездий, какое оружие получать и до какого усиления
- **Cons rotations**, **Set C1 rotation** — у созвездия, которое меняет ротацию, своя запись; строки без неё помечены Needs rot → [Constellation rotations](#cons-rotations)
- **Compare investments** — запуск

### <a id="cons-rotations"></a>Constellation rotations

*состояние панели* · Открывается: [Investment comparison](#investments)

**Блоки.** Раскрывается над сравнением: вкладки героев, под ними строка на каждое созвездие C1…C6 с пояснением, что меняется.

- **герой**, **Multi-member combinations** — чьи созвездия настраивать; сочетания нескольких
- **Edit** — своя ротация для этого созвездия прямо в строке, рядом её длительность
- **Auto-find C1 rotation** — подогнать самой программой
- **Team rotation** — вернуть общую
- **Done**

### <a id="kqm"></a>KQM Theorycrafting

*вкладка, по коду* · Открывается: [Шапка отряда](#team-header)

**Блоки.** Та же панель ротации, ниже Setup участников и сравнение сборок по стандартам KQM, а не из инвентаря. В выложенной сборке вкладка выключена.

- **Constellation**, **Talents**, **Artifacts** — у каждого участника; уровни артефактов KQM Standard, Good, Great, Top, Perfect или свои роллы
- **замок** — закрепить оружие или наборы
- **Choose weapons**, **Choose sets** — что перебирать; оружие собрано по источнику: Battle Pass, баннеры
- **ER calculator** → [ER calculator](#er)
- **Generate builds**
- **Copy from Team optimize** — взять ротацию с соседней вкладки, и обратно
- **Share** — карта отряда и графики оружия, наборов, созвездий → [Team sheet, Team card](#share)
- **Team variants** → [Team variants](#variants)

### <a id="variants"></a>Team variants

*окно, по коду* · Открывается: [KQM Theorycrafting](#kqm)

- **New variant** — тот же отряд с другим героем, созвездием или оружием
- **Generate combinations** — до 8 героев: закрепить основу, остальные перебрать
- **Run all** — считать в фоне
- **Rename**, **Duplicate**, **Make it the original**, **Show in Teams tab**, **Delete**
- **Compare variants** — картинка сравнения

## Списки

### <a id="home"></a>Главная

*страница* · Открывается: [Каркас сайта](#shell)

**Блоки.** Сверху четыре шага для новичка, выполненные отмечены. Ниже последний отряд с крупными портретами, потом слева счётчики инвентаря, справа новости.

- **Hide** — убрать шаги навсегда
- **Open the optimizer** — сразу в последний отряд → [Team optimize](#optimize)
- **All teams** → [Teams](#teams)
- **портрет героя** → [Overview](#hero-overview)
- **Team optimize**, **Open team** → [Team optimize](#optimize), [Вкладка Team](#team)
- **Characters / Weapons / Artifacts / Teams** — плитки с разбивкой по стихиям и типам → [Characters](#characters), [Weapons](#weapons), [Artifacts](#artifacts), [Teams](#teams)
- **Full changelog** → [Changelog](#changelog)

### <a id="teams"></a>Teams

*страница* · Открывается: [Каркас сайта](#shell), [Шапка отряда](#team-header), [Главная](#home), [Ссылка на отряд](#team-link)

**Блоки.** Поиск слева, порядок и вид справа, ниже карточки отрядов. На карточке четыре портрета с оружием и наборами.

- **Import team** → [Import team](#team-import)
- **Create team** — сразу выбор героев, без пустого отряда → [Select a character](#picker)
- **Search teams**, **Characters in the team** — по названию и по составу
- **Sort by** — имя, недавние, DPS из Team optimize, DPS нынешних сборок, стоимость отряда, свой порядок
- **Descending** — направление
- **Group by on-field DPS** — по ведущему, группы сворачиваются
- **One team per row** — плотный список
- **карандаш** — переименовать прямо на карточке
- **корзина** → [Delete team](#team-delete)
- **портрет** — сразу к герою → [Overview](#hero-overview)
- **название** → [Вкладка Team](#team)
- **Team optimize** → [Team optimize](#optimize)

### <a id="team-import"></a>Import team

*окно* · Открывается: [Teams](#teams)

- **JSON Data** — текст отряда или ссылка с другого сайта
- **Open a team file** — файл, можно перетащить
- **Import** → [Вкладка Team](#team)

### <a id="team-link"></a>Ссылка на отряд

*страница* · Открывается: [Teams](#teams)

**Блоки.** Адрес `/teams/import` принимает отряд прямо в ссылке; без него показывает подсказку.

- **Go to Teams** → [Teams](#teams)

### <a id="characters"></a>Characters

*страница* · Открывается: [Каркас сайта](#shell), [Главная](#home)

**Блоки.** Фильтры одной строкой, ниже плотная сетка карточек: портрет, уровень, созвездие, таланты и шесть предметов.

- **Import from Enka** → [Import from Enka.Network](#enka)
- **Add character** → [Select a character](#picker)
- **Search characters**, **стихия**, **тип оружия**, **редкость** — фильтры значками
- **Sort by** — имя, уровень, редкость
- **сердечко** — избранное
- **карточка** → [Персонаж](#character)

### <a id="enka"></a>Import from Enka.Network

*окно* · Открывается: [Enter character stats](#direct), [Characters](#characters)

**Блоки.** Одно поле и три шага, как открыть витрину в игре. После загрузки список героев с галочками.

- **UID**, **Fetch**
- **scanner** — ссылка на полный импорт → [Scanners](#scanner)

### <a id="character"></a>Персонаж

*окно, свой адрес* · Открывается: [Characters](#characters)

**Блоки.** Слева арт, уровень, созвездие и таланты, справа снаряжение 3 × 2, характеристики и отряды героя.

- **сердечко** — избранное
- **Build card** → [Build card](#build-card)
- **Delete** — с объяснением, что отряд лишится героя, а вещи останутся
- **Level**, **C0…C6**, **Lv. N** — правка на месте
- **Unequip artifacts** — снять все артефакты
- **предмет** — изменить → [Правка оружия](#weapon-editor), [Правка артефакта](#artifact-editor)
- **Change** — заменить → [Swap weapon](#swap-weapon), [Swap artifact](#swap-artifact)
- **замок на предмете** — запереть
- **New team** — отряд сразу с этим героем → [Вкладка Team](#team)
- **карточка отряда** → [Вкладка Team](#team)

### <a id="swap-weapon"></a>Swap weapon

*окно* · Открывается: [Builds](#builds), [Edit levels and gear](#member-dialog), [Overview](#hero-overview), [Персонаж](#character)

**Блоки.** Сетка своего оружия нужного типа; надетое стоит первым с меткой Now, у остальных подписан владелец.

- **Search weapons**, **редкость**, **Sort by**
- **оружие** — сравнение с надетым → [Equip on … (сравнение)](#equip-artifact)
- **Add new weapon** → [Choose a weapon](#weapon-picker)

### <a id="swap-artifact"></a>Swap artifact

*окно* · Открывается: [Builds](#builds), [Edit levels and gear](#member-dialog), [Overview](#hero-overview), [Персонаж](#character)

**Блоки.** Те же фильтры, что на странице артефактов, место уже выбрано.

- **Unequip artifact**
- **Add new artifact** → [Правка артефакта](#artifact-editor)
- **Artifact sets**, **Filters**, **Sort by**
- **артефакт** — сравнение с надетым → [Equip on … (сравнение)](#equip-artifact)

### <a id="equip-artifact"></a>Equip on … (сравнение)

*окно* · Открывается: [Swap weapon](#swap-weapon), [Swap artifact](#swap-artifact)

**Блоки.** Сверху Now и After двумя карточками, ниже все характеристики и удары героя, которые изменятся.

- **Takes gear from …** — у кого вещь забирается; этот герой взамен получает снятую
- **Save the current gear as a build first** — галочка: сохранить нынешнее снаряжение сборкой
- **Equip**, **Cancel**

### <a id="weapons"></a>Weapons

*страница* · Открывается: [Каркас сайта](#shell), [Главная](#home)

**Блоки.** Фильтры строкой, дополнительные раскрываются под ней, ниже сетка по пять. На карточке уровень, усиление, две характеристики и владелец.

- **Add weapon** → [Choose a weapon](#weapon-picker)
- **Search weapons**, **тип**, **Filters** — в фильтрах редкость, замок, надето; у каждого число
- **Sort by**, **Descending**
- **Bulk actions** → [Bulk actions (оружие)](#weapons-bulk)
- **карточка** → [Правка оружия](#weapon-editor)
- **замок**, **корзина** — у надетого и запертого корзина закрыта, причина в подсказке
- **Equip on…** — выбрать владельца прямо на карточке

### <a id="weapons-bulk"></a>Bulk actions (оружие)

*меню* · Открывается: [Weapons](#weapons)

**Блоки.** Сверху напоминание, к скольким предметам применится: к тем, что прошли фильтр.

- **Level to 90**, **Lock**, **Unlock**, **Delete unlocked, unequipped weapons** — у каждого число затронутых

### <a id="weapon-picker"></a>Choose a weapon

*окно* · Открывается: [Theorycraft](#theorycraft), [Enter character stats](#direct), [Оружие для подбора](#weapon-pool), [Swap weapon](#swap-weapon), [Weapons](#weapons), [Правка оружия](#weapon-editor)

- **Search weapons**, **тип**, **редкость**
- **оружие** — добавить → [Правка оружия](#weapon-editor)

### <a id="weapon-editor"></a>Правка оружия

*окно* · Открывается: [Builds](#builds), [Edit levels and gear](#member-dialog), [Overview](#hero-overview), [Оружие для подбора](#weapon-pool), [Персонаж](#character), [Weapons](#weapons), [Choose a weapon](#weapon-picker)

- **название** — заменить на другое → [Choose a weapon](#weapon-picker)
- **Level**, **R1…R5**, **владелец**, **замок**
- **Delete**

### <a id="artifacts"></a>Artifacts

*страница* · Открывается: [Каркас сайта](#shell), [Главная](#home)

**Блоки.** Как у оружия; раскрытые фильтры стоят двумя колонками. На карточке основная характеристика, четыре дополнительные с роллами и общая оценка в процентах.

- **Guide** → [Artifact guide](#artifact-guide)
- **Show duplicates** — найти повторы → [Show duplicates](#artifact-duplicates)
- **Add artifact** → [Правка артефакта](#artifact-editor)
- **Search artifact sets**, **место** — фильтры
- **Filters** — уровень, редкость, число строк, основные и дополнительные характеристики, замок, владелец, оценка роллов
- **характеристики для Roll Value** — какие из десяти считать полезными
- **Sort by** — редкость, уровень, набор, дата набора, нынешняя и наибольшая оценка
- **Bulk actions** → [Bulk actions (артефакты)](#artifacts-bulk)
- **карточка** → [Правка артефакта](#artifact-editor)
- **Equip on…**, **замок**, **корзина**

### <a id="artifacts-bulk"></a>Bulk actions (артефакты)

*меню* · Открывается: [Artifacts](#artifacts)

- **Unequip from characters**, **Lock**, **Unlock**, **Delete unlocked artifacts** — у каждого число затронутых

### <a id="artifact-guide"></a>Artifact guide

*окно* · Открывается: [Artifacts](#artifacts)

**Блоки.** Справка с примерами на настоящих карточках: роллы, оценка, редактор, сканеры.

- **Click here** → [Scanners](#scanner)

### <a id="artifact-duplicates"></a>Show duplicates

*окно* · Открывается: [Artifacts](#artifacts)

- **список повторов** — оставить один, удалить остальные

### <a id="artifact-editor"></a>Правка артефакта

*окно* · Открывается: [Builds](#builds), [Edit levels and gear](#member-dialog), [Overview](#hero-overview), [Look at this piece](#piece), [Improve](#hero-improve), [Персонаж](#character), [Swap artifact](#swap-artifact), [Artifacts](#artifacts)

**Блоки.** Слева набор, место, основная характеристика и уровень, справа четыре строки. Пока не выбран набор, остальное закрыто.

- **Artifact set**, **Rarity**, **место**, **Main stat**
- **Level**, **0 / 4 / 8 … 20** — готовые ступени
- **Substat 1…4** — характеристика и число; под полем подсказаны возможные следующие значения
- **Initial roll** — первый ролл, если известен
- **владелец**, **замок**
- **Upload screenshot (or Ctrl-V)** — распознать со снимка
- **Scan artifacts from screenshots** → [Scan screenshots](#artifact-scan)
- **Clear**, **Delete**
- **Save artifact** (или **Add artifact**) — при добавлении предупреждает о повторе и об улучшении уже имеющегося

### <a id="artifact-scan"></a>Scan screenshots

*окно, по коду* · Открывается: [Правка артефакта](#artifact-editor)

- **Upload screenshots** — несколько снимков сразу, очередь на проверку

## Прочие страницы

### <a id="setting"></a>Settings

*страница* · Открывается: [Меню Settings](#settings-menu), [Scanners](#scanner)

**Блоки.** Сверху язык, ниже четыре базы сеткой 2 × 2 и диаграмма занятого места.

- **Language** — язык интерфейса
- **Let it snow** — снег по праздникам
- **Database name** — переименовать базу
- **Swap** — сделать базу текущей
- **Clipboard**, **Download** — выгрузить в буфер или файл
- **Upload** → [Database upload](#db-upload)
- **Delete** — перечисляет, что пропадёт, и советует сначала скачать

### <a id="db-upload"></a>Database upload

*окно* · Открывается: [Settings](#setting)

**Блоки.** Файл или текст, после чтения сводка: сколько нового, обновится и пропадёт.

- **Open** — файл JSON
- **поле** — вставить текст
- **Update database**

### <a id="archive"></a>Archive

*страница* · Открывается: [Меню Settings](#settings-menu)

**Блоки.** Три вкладки справочника, в каждой поиск и фильтры строкой.

- **Artifacts** — наборы сразу с бонусами 2 и 4 предметов
- **Weapons** — плитки с основными числами → [Оружие в справочнике](#archive-weapon)
- **Characters** — портреты → [Персонаж в справочнике](#archive-character)

### <a id="archive-weapon"></a>Оружие в справочнике

*окно* · Открывается: [Archive](#archive)

- **R1…R5** — описание меняется вместе с усилением

### <a id="archive-character"></a>Персонаж в справочнике

*окно* · Открывается: [Archive](#archive)

**Блоки.** Таланты, пассивные таланты, созвездия сверху вниз.

- **Close**

### <a id="tools"></a>Tools

*страница* · Открывается: [Меню Settings](#settings-menu)

**Блоки.** Три плитки, всё видно без прокрутки.

- **America / Europe / Asia / TW, HK, MO** — время сервера и сколько до сброса
- **Your resin**, **0, −60 … +60, 200** — смола и когда она заполнится
- **Reach the level / Stay just below** — книги опыта: сколько потратить и что останется
- **Use these books**

### <a id="scanner"></a>Scanners

*страница* · Открывается: [Меню Settings](#settings-menu), [Import from Enka.Network](#enka), [Artifact guide](#artifact-guide)

**Блоки.** Четыре карточки программ с одинаковыми метками: платформа, что сканирует, как.

- **Upload a scan** → [Settings](#setting)
- **Open Artiscan**, **Download…**, **Discord** — внешние ссылки

### <a id="doc"></a>Documentation

*страница* · Открывается: [Меню Settings](#settings-menu)

**Блоки.** Оглавление слева, текст с примерами кода справа.

- **Overview, Key names, StatKey, ArtifactSetKey, CharacterKey, WeaponKey, MaterialKey, Team links, Version history** — разделы формата GOOD
- **Copy** — у каждого примера
