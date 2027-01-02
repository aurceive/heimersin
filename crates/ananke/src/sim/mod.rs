//! Бой: кадр за кадром, как в gcsim. Состояние боя — данные, которые можно копировать; поведение
//! (задачи, обработчики событий, модификаторы) — замыкания без ссылок на состояние.
//!
//! Порядок кадра: враги и гаджеты, игрок (выносливость, смена, анимация, персонажи), отложенные
//! задачи, энергия от врага, событие кадра, проверка конца.

pub mod action;
pub mod character;
pub mod choose;
pub mod bloom;
pub mod combat;
pub mod data;
pub mod enemy;
pub mod equip;
pub mod energy;
pub mod eval;
pub mod explore;
pub mod event;
pub mod tables;
pub mod geo;
pub mod geom;
pub mod health;
pub mod kits;
pub mod mods;
pub mod nightsoul;
pub mod pieces;
pub mod player;
pub mod react;
pub mod rotation;
pub mod run;
pub mod shield;
pub mod task;
pub mod trace;
pub mod types;
mod weapons;

use std::collections::BTreeMap;

use self::character::{Char, WeaponProfile};
use self::combat::Combat;
use self::event::{Ev, Events};
use self::geom::pt;
use self::player::Player;
use self::run::RunState;
use self::task::Queue;
use self::types::{Element, Stats, st};
use crate::gcsl::config::Config;
use crate::num::{Num, Real, lit, num};

/// Один расклад случайной энергии: сдвиг каждого выпадения энергии противника от начала
/// интервала и поток бросков для энергии от обычных атак.
#[derive(Clone, Debug)]
pub struct EnergyRolls {
    pub offs: std::sync::Arc<Vec<u16>>,
    pub used: u32,
    pub seed: u64,
    /// Сколько бросков на энергию от атак уже сделано.
    pub hits: u32,
}

impl EnergyRolls {
    /// Следующий бросок на энергию от атаки: событие с вероятностью `p`.
    pub fn chance(&mut self, p: impl Into<Num>) -> bool {
        self.hits += 1;
        let x = data::mix(self.seed.wrapping_add((self.hits as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        ((x >> 11) as f64 / (1u64 << 53) as f64) < p.into()
    }
}

/// Задержка перед каждым действием: игрок нажимает не в первый же возможный кадр. Лишние кадры идут после того, как
/// действие стало возможно. Смена героя — тоже действие.
#[derive(Clone, Debug, Default)]
pub struct Lag {
    /// Сколько кадров, от и до включительно; оба нуля — без задержки.
    pub span: (i32, i32),
    /// Зерно расклада; без него задержка всегда средняя.
    pub seed: Option<u64>,
    /// How many such actions the character has already done in this round. A roll depends on the round, the character, the action
    /// and this number, so an edit in one place of a rotation does not change the delays of other actions.
    done: Vec<(u32, u8)>,
}

impl Lag {
    pub fn new(span: (i32, i32), seed: Option<u64>) -> Lag {
        Lag { span, seed, done: vec![] }
    }

    /// The number of a character by their key. It must never change: the results of the base repeat to the last bit.
    fn name(key: &str) -> u64 {
        key.bytes().fold(0, |x, b| data::mix(x ^ b as u64))
    }

    /// `name` stands for the character in the roll (see [`Lag::name`]). It is not the slot, or a team in another order, or with
    /// someone replaced, would be played on other delays.
    fn next(&mut self, round: u32, char: usize, name: u64, action: u32) -> i32 {
        let (a, b) = self.span;
        let Some(seed) = self.seed.filter(|_| b > a) else { return (a + b) / 2 };
        let key = round << 16 | (char as u32) << 8 | action;
        let k = match self.done.iter_mut().find(|x| x.0 == key) {
            Some(x) => {
                x.1 = x.1.wrapping_add(1);
                x.1
            }
            None => {
                // прошлые круги больше не нужны
                self.done.retain(|x| x.0 >> 16 == round);
                self.done.push((key, 0));
                0
            }
        };
        a + (data::mix(data::mix(seed ^ name ^ (round << 16 | action) as u64).wrapping_add(k as u64)) % (b - a + 1) as u64) as i32
    }
}

#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub damage_mode: bool,
    pub enemy_hp: enemy::Hp,
    pub def_halt: bool,
    pub enable_hitlag: bool,
    pub ignore_burst_energy: bool,
    /// Урон крита — математическое ожидание.
    pub mean_crit: bool,
    /// Энергия от обычных атак — ожидаемая (накопление шанса до 1).
    pub expected_hit_energy: bool,
    pub skip_waiting_after: i32,
    /// На какую долю меньше энергии дают частицы: запас для поиска без случайности.
    pub energy_cut: f64,
    pub skip_invalid: bool,
    /// Анастасия теряет благословение чести, уходя с поля: так в игре, в gcsim — нет (реестр А17).
    pub honor_ends_on_swap: bool,
    /// Кадры Анастасии по замерам живой игры, а не по gcsim (реестр А23, А24).
    pub anastasya_live: bool,
    /// Любой бросок — это число (0..1): так сверяется след с gcsim, где источник случайности заменён
    /// постоянным. Только для тестов.
    pub fixed_rand: Option<f64>,
}

#[derive(Clone)]
pub struct Sim {
    pub f: i32,
    /// The version of the game the fight is played by.
    pub game: crate::game::Game,
    pub flags: Flags,
    /// `Flags.Custom` gcsim: важно и значение, и наличие ключа.
    pub custom: BTreeMap<String, f64>,
    pub tasks: Queue,
    pub events: Events,
    /// Общие статусы боя: ключ → кадр окончания.
    pub status: BTreeMap<String, i32>,
    pub player: Player,
    pub chars: Vec<Char>,
    pub combat: Combat,
    pub shields: shield::Shields,
    /// Shards of crystallize, the oldest first.
    pub shards: Vec<geo::Shard>,
    pub harmony: geo::Harmony,
    pub constructs: Vec<geo::Construct>,
    pub run: RunState,
    pub duration: f64,
    pub energy: crate::gcsl::config::Energy,
    pub last_energy_drop: i32,
    /// Заранее разыгранная энергия противника и от атак ([`measure`]). Без неё случайный
    /// интервал и случайная энергия атак — ветвь при обходе или ошибка.
    pub energy_rolls: Option<EnergyRolls>,
    /// Задержка перед действиями.
    pub lag: Lag,
    /// Энергия от обычных атак: шанс и накопленный шанс по персонажу и классу оружия.
    pub hit_energy: run::HitEnergy,
    pub trace: Option<trace::Trace>,
    /// Состояние общих правил боя (то, что в gcsim живёт в замыканиях). Ключ на `-last` — кадр
    /// события (в виде с точностью до сдвига — относительно текущего).
    pub vars: BTreeMap<&'static str, f64>,
    /// Выбор исходов случайности при обходе ветвей; без него бросок — ошибка.
    pub oracle: Option<Oracle>,
    /// Энергия как распределение (только при обходе ветвей, [`energy`]).
    pub edist: Option<Box<energy::EnergyDist>>,
    /// Удары, которые сейчас обрабатываются (вложенные — сверху); на границе кадра пусто.
    pub hits: Vec<combat::Hit>,
    /// Урон по героям (как `total_damage`, вне канонического вида): кто сколько нанёс.
    pub char_damage: Vec<Num>,
    /// «Восходящее сияние»: прибавка к лунным реакциям.
    pub gleam: Num,
    /// Сколько действий пропущено как невозможные (`skip_invalid`, долгое ожидание; вне вида).
    pub dropped: u32,
    /// Сколько кадров действия ждали готовности (вне вида).
    pub waited: u32,
    /// Счёт ротаций ([`rotation`]).
    pub rotations: rotation::Rotations,
    /// Причины урона и хвост после последнего действия (вне вида, см. [`rotation::End`]).
    pub end: rotation::End,
}

/// Исходы бросков при обходе всех ветвей: заданные заранее и сделанные.
#[derive(Clone, Debug)]
pub struct Oracle {
    /// Выборы по порядку бросков; где их нет — первый исход.
    pub forced: Vec<u32>,
    /// Сделанные выборы: исход и число исходов.
    pub made: Vec<(u32, u32)>,
    /// Вероятность сделанных выборов.
    pub prob: f64,
}

impl Oracle {
    pub fn new(forced: Vec<u32>) -> Oracle {
        Oracle { forced, made: Vec::new(), prob: 1.0 }
    }
}

pub type SimResult<T> = Result<T, String>;

impl Sim {
    /// Задача через `delay` кадров: функция без захвата и её данные.
    pub fn add_task<D: data::Data>(&mut self, d: D, f: fn(&mut Sim, &D), delay: i32) {
        let now = self.f;
        self.tasks.add(now, task::task(d, f), delay, self.end.cause);
    }
    pub fn add_task_fn(&mut self, t: task::TaskFn, delay: i32) {
        let now = self.f;
        self.tasks.add(now, t, delay, self.end.cause);
    }
    pub fn custom(&self, k: &str) -> f64 {
        self.custom.get(k).copied().unwrap_or(0.0)
    }
    pub fn status_duration(&self, k: &str) -> i32 {
        match self.status.get(k) {
            Some(&e) if e > self.f => e - self.f,
            _ => 0,
        }
    }
    pub fn add_global_status(&mut self, k: &str, dur: i32) {
        self.note_renewed(None, k);
        self.status.insert(k.to_string(), self.f + dur);
    }
    /// Бросок крита вне режима ожидания: ветвь, как `Rand.Float64() < cr` в gcsim.
    pub fn crit_roll(&mut self, cr: f64) -> bool {
        self.chance(cr)
    }
    /// Бросок с исходами данных вероятностей: при обходе ветвей исход задаёт [`Oracle`].
    pub fn draw(&mut self, probs: &[f64]) -> usize {
        let Some(o) = self.oracle.as_mut() else {
            panic!("random draw outside of branching: use the deterministic flags or explore all branches");
        };
        let c = o.forced.get(o.made.len()).copied().unwrap_or(0);
        o.made.push((c, probs.len() as u32));
        o.prob *= probs[c as usize];
        c as usize
    }
    /// Событие с вероятностью `p`; ветвь — только при 0 < p < 1.
    pub fn chance(&mut self, p: f64) -> bool {
        if p <= 0.0 {
            return false;
        }
        if p >= 1.0 {
            return true;
        }
        self.draw(&[p, 1.0 - p]) == 0
    }
    /// Случайное событие умения с вероятностью `p`. С раскладами энергии — розыгрыш из расклада, при
    /// обходе — ветвь, а в детерминированном бою оно случается, когда накопится шанс (`key` — чей).
    pub fn roll(&mut self, key: &'static str, p: impl Into<Num>) -> bool {
        let p: Num = p.into();
        if let Some(x) = self.flags.fixed_rand {
            return x < p;
        }
        if let Some(r) = self.energy_rolls.as_mut() {
            return r.chance(p);
        }
        if self.oracle.is_some() {
            return self.chance(p.pin());
        }
        let s = self.vars.entry(key).or_insert(0.5);
        *s += p.pin();
        let hit = *s >= 1.0;
        if hit {
            *s -= 1.0;
        }
        hit
    }
    /// Одно из `n` равновероятных; в детерминированном бою — среднее.
    pub fn roll_of(&mut self, n: usize) -> f64 {
        if let Some(x) = self.flags.fixed_rand {
            return (x * n as f64).floor();
        }
        if let Some(r) = self.energy_rolls.as_mut() {
            return (0..n - 1).find(|k| r.chance(1.0 / (n - k) as f64)).unwrap_or(n - 1) as f64;
        }
        if self.oracle.is_some() {
            return self.draw(&vec![1.0 / n as f64; n]) as f64;
        }
        (n - 1) as f64 / 2.0
    }
    /// Место из `n` равновероятных, как `rand.Int() % n` в gcsim (при постоянном броске — его же число).
    pub fn roll_int(&mut self, n: usize) -> usize {
        match self.flags.fixed_rand {
            Some(x) => ((x * (1u64 << 63) as f64) as u64 % n as u64) as usize,
            None => self.roll_of(n) as usize,
        }
    }
    /// То же, что `rand.Intn(n)` в gcsim: старшая половина того же числа.
    pub fn roll_intn(&mut self, n: usize) -> usize {
        match self.flags.fixed_rand {
            Some(x) => (((x * (1u64 << 63) as f64) as u64 >> 32) % n as u64) as usize,
            None => self.roll_of(n) as usize,
        }
    }
    /// Any of the enemies in the area with equal chances.
    pub fn random_enemy_within(&mut self, area: &combat::AttackPattern) -> Option<usize> {
        let inside = self.combat.enemies_within(area);
        match inside.len() {
            0 => None,
            1 => Some(inside[0]),
            n => Some(inside[self.roll_intn(n)]),
        }
    }
    /// Сколько в отряде лунных знаков.
    pub fn moonsign_level(&self) -> i64 {
        self.chars.iter().map(|c| c.moonsign).sum()
    }
    pub fn active(&self) -> usize {
        self.player.active
    }

    /// Бой по разобранному конфигу: цели, персонажи, резонансы, подготовка умений.
    pub fn new(cfg: &Config, flags: Flags) -> SimResult<Sim> {
        let p = cfg.player_pos;
        if p[2] == 0.0 {
            return Err("player cannot have 0 radius".into());
        }
        let game = cfg.settings.game.unwrap_or(crate::game::CURRENT);
        crate::game::check(game, cfg.characters.iter().flat_map(|c| [&c.key, &c.weapon.key].into_iter().chain(c.sets.keys())).map(String::as_str))?;
        let mut sim = Sim {
            f: 0,
            game,
            flags,
            custom: BTreeMap::new(),
            tasks: Queue::default(),
            events: Events::default(),
            status: BTreeMap::new(),
            player: Player::new(cfg.settings.delays.swap as i32),
            chars: Vec::new(),
            combat: Combat::new(pt(p[0], p[1]), p[2]),
            shields: shield::Shields::default(),
            shards: Vec::new(),
            harmony: Default::default(),
            constructs: Vec::new(),
            run: RunState::default(),
            duration: cfg.settings.duration,
            energy: cfg.energy.clone(),
            last_energy_drop: 0,
            energy_rolls: None,
            lag: Lag::default(),
            hit_energy: run::HitEnergy::default(),
            trace: None,
            vars: BTreeMap::new(),
            oracle: None,
            edist: None,
            hits: Vec::new(),
            char_damage: Vec::new(),
            gleam: lit(0.0),
            rotations: Default::default(),
            end: Default::default(),
            dropped: 0,
            waited: 0,
        };
        sim.flags.damage_mode = cfg.settings.damage_mode;
        sim.flags.def_halt = cfg.settings.defhalt;
        sim.flags.enable_hitlag = cfg.settings.hitlag;
        sim.flags.ignore_burst_energy = cfg.settings.ignore_burst_energy;
        sim.setup_targets(cfg)?;
        sim.setup_chars(cfg)?;
        sim.setup_resonance();
        sim.setup_misc();
        sim.setup_hit_energy();
        sim.initialize_team()?;
        sim.emit0(Ev::Initialize);
        // these two listen after the characters, their weapons and sets
        sim.setup_nightsoul_burst();
        sim.setup_ascendant_gleam();
        Ok(sim)
    }

    fn setup_targets(&mut self, cfg: &Config) -> SimResult<()> {
        for t in cfg.targets.iter() {
            if t.pos[2] == 0.0 {
                return Err("target cannot have 0 radius".into());
            }
            let resists: BTreeMap<Element, f64> =
                t.resist.iter().map(|(e, v)| (Element::from_gcsl(*e), *v)).collect();
            let mut e = enemy::Enemy::new(pt(t.pos[0], t.pos[1]), t.pos[2], t.level, resists, 0.0, t.freeze_resist);
            if cfg.settings.damage_mode {
                e.hp = t.hp;
                e.max_hp = t.hp;
            }
            e.particle_threshold = t.particle_threshold;
            e.particle_count = t.particle_drop_count;
            e.particle_element = Element::from_gcsl(t.particle_element);
            if !t.hp_drops.is_empty() {
                return Err("monster hp drops are not supported yet".into());
            }
            e.base.key = self.combat.next_key();
            self.combat.enemies.push(e);
        }
        let ppos = self.combat.player.pos();
        let Some(d) = self.combat.closest_enemy(ppos) else {
            return Err("cannot set default target, got nil".into());
        };
        self.combat.default_target = self.combat.enemies[d].base.key;
        let dpos = self.combat.enemies[d].base.pos();
        self.combat.player.direction = geom::calc_direction(ppos, dpos);
        Ok(())
    }

    fn setup_chars(&mut self, cfg: &Config) -> SimResult<()> {
        if cfg.characters.len() > 4 {
            return Err("cannot have more than 4 characters per team".into());
        }
        let mut active = None;
        for (i, c) in cfg.characters.iter().enumerate() {
            if c.random_substats.is_some() {
                return Err("random substats are not supported (ananke takes the build as given)".into());
            }
            let base = crate::stats::base(c)?;
            let mut stats: Stats = std::array::from_fn(|s| crate::num::input(i, s, base.stats[s]));
            stats[st::NONE] = lit(0.0);
            let kit = kits::kit(&c.key).ok_or_else(|| format!("character {} is not implemented yet", c.key))?;
            let class = kits::weapon_class(&c.key).unwrap();
            let weapon = WeaponProfile {
                key: c.weapon.key.clone(),
                class,
                refine: c.weapon.refine,
                level: c.weapon.level,
                max_level: c.weapon.max_level,
                params: c.weapon.params.clone(),
            };
            let mut ch = Char::new(
                c.key.clone(),
                Element::from_gcsl(c.element),
                c.level,
                c.max_level,
                c.cons,
                c.talents,
                weapon,
                stats,
                kit,
            );
            ch.ascension = base.ascension;
            ch.index = i;
            for t in ch.talents {
                if !(1..=10).contains(&t) {
                    return Err(format!("invalid talent lvl: {t}"));
                }
            }
            if !c.react_bonus.is_empty() {
                return Err("reaction bonuses from add stats are not supported yet".into());
            }
            self.chars.push(ch);
            kits::new_char(self, i, &c.params)?;
            // энергия с начала боя — полная, если не задана
            let ch = &mut self.chars[i];
            ch.energy = lit(ch.energy_max);
            if let Some(&e) = c.params.get("start_energy") {
                ch.energy = lit((e as f64).min(ch.energy_max));
            }
            if c.params.contains_key("start_hp") {
                return Err("start_hp is not supported yet, use start_hp%".into());
            }
            let hp = c.params.get("start_hp%").filter(|&&p| p > 0).map_or(1.0, |&p| (p as f64 / 100.0).min(1.0));
            ch.hp_ratio = lit(hp);
            ch.hurt = hp < 1.0;
            equip::new_weapon(self, i, &c.weapon.key)?;
            let mut total = 0;
            for (k, &n) in c.sets.iter() {
                total += n;
                equip::new_set(self, i, k, n, c.set_params.get(k).cloned().unwrap_or_default())?;
                self.chars[i].sets.insert(k.clone(), n);
            }
            if total > 5 {
                return Err(format!("total set count cannot exceed 5, got {total}"));
            }
            if c.key == cfg.initial_char {
                self.player.active = i;
                active = Some(i);
            }
        }
        if active.is_none() {
            return Err("no active character set".into());
        }
        Ok(())
    }

    fn initialize_team(&mut self) -> SimResult<()> {
        // базовые статы уже посчитаны; подготовка умений, затем оружия и сетов
        for i in 0..self.chars.len() {
            let kit = self.chars[i].kit;
            kit.init(self, i)?;
            equip::init_weapon(self, i)?;
            equip::init_sets(self, i)?;
        }
        Ok(())
    }

    fn setup_resonance(&mut self) {
        let n = self.chars.len();
        if n < 4 {
            return;
        }
        let mut count: BTreeMap<Element, i32> = BTreeMap::new();
        for c in self.chars.iter() {
            *count.entry(c.element).or_default() += 1;
        }
        for (k, v) in count {
            if v < 2 {
                continue;
            }
            match k {
                Element::Cryo => {
                    for c in 0..n {
                        let m = mods::Mod::attack("cryo-res", -1, (), |sim, _ae, t, _| {
                            if t.kind() != types::TargetKind::Enemy {
                                return None;
                            }
                            if sim.aura_contains(t, Element::Cryo) || sim.aura_contains(t, Element::Frozen) {
                                let mut s = types::zero_stats();
                                s[st::CR] = num(0.15);
                                return Some(s);
                            }
                            None
                        });
                        self.add_mod(c, m);
                    }
                    self.subscribe(Ev::SpecialReactionAttack, "cryo-res-lunarcharge", (), |sim, args, _| {
                        let event::Args::Hit { target, atk } = args else { return };
                        if target.kind() == types::TargetKind::Enemy && (sim.aura_contains(*target, Element::Cryo) || sim.aura_contains(*target, Element::Frozen)) {
                            atk.snapshot.stats[st::CR] += 0.15;
                        }
                    });
                }
                Element::Hydro => {
                    for c in 0..n {
                        self.add_mod(c, mods::Mod::stat_const("hydro-res-hpp", -1, Some(st::HPP), equip::one_stat(st::HPP, 0.25)));
                    }
                }
                Element::Electro => {
                    let recover = |sim: &mut Sim, args: &mut event::Args<'_>, &on_core: &bool| {
                        let event::Args::Hit { target, .. } = args else { return };
                        if target.kind() != types::TargetKind::Enemy && !on_core {
                            return;
                        }
                        let last = sim.vars.get("electro-res-last").copied().unwrap_or(0.0) as i32;
                        if sim.f - last < 300 && last != 0 {
                            return;
                        }
                        let p = combat::Particle { source: "electro-res".into(), num: 1.0, ele: Element::Electro };
                        sim.distribute_particle(&p);
                        sim.vars.insert("electro-res-last", sim.f as f64);
                    };
                    for e in [
                        Ev::Overload,
                        Ev::Superconduct,
                        Ev::StellarConduct,
                        Ev::ElectroCharged,
                        Ev::LunarCharged,
                        Ev::Quicken,
                        Ev::Aggravate,
                        Ev::Hyperbloom,
                    ] {
                        self.subscribe(e, "electro-res", e == Ev::Hyperbloom, recover);
                    }
                }
                Element::Pyro => {
                    for c in 0..n {
                        let mut m = types::zero_stats();
                        m[st::ATKP] = num(0.25);
                        self.add_mod(c, mods::Mod::stat_const("pyro-res", -1, None, m));
                    }
                }
                Element::Anemo => {
                    self.player.stam_mods.push(("anemo-res-stam".into(), -1, -0.15));
                    for c in 0..n {
                        let k = mods::Kind::Cooldown(mods::cooldown_fn((), |_, _, _| -0.05));
                        self.add_mod(c, mods::Mod::new("anemo-res-cd", -1, k));
                    }
                }
                Element::Dendro => {
                    let give = |sim: &mut Sim, args: &mut event::Args<'_>, &(on_core, key, em): &(bool, &'static str, f64)| {
                        let event::Args::Hit { target, .. } = args else { return };
                        if target.kind() != types::TargetKind::Enemy && !on_core {
                            return;
                        }
                        for c in 0..sim.chars.len() {
                            sim.add_mod(c, mods::Mod::stat_const(key, 6 * 60, Some(st::EM), equip::one_stat(st::EM, em)).hitlag());
                        }
                    };
                    for c in 0..n {
                        self.add_mod(c, mods::Mod::stat_const("dendro-res-50", -1, Some(st::EM), equip::one_stat(st::EM, 50.0)));
                    }
                    for e in [Ev::Burning, Ev::Bloom, Ev::LunarBloom, Ev::Quicken] {
                        self.subscribe(e, "dendro-res", (false, "dendro-res-30", 30.0), give);
                    }
                    for e in [Ev::Aggravate, Ev::Spread, Ev::Hyperbloom, Ev::Burgeon] {
                        self.subscribe(e, "dendro-res", (matches!(e, Ev::Hyperbloom | Ev::Burgeon), "dendro-res-20", 20.0), give);
                    }
                }
                Element::Geo => self.setup_geo_resonance(),
                Element::None | Element::Physical | Element::Frozen | Element::Quicken => {}
            }
        }
    }

    /// «Восходящее сияние»: навык или взрыв героя без лунного знака усиливает лунные реакции отряда.
    fn setup_ascendant_gleam(&mut self) {
        const KEY: &str = "ascendant-gleam";
        if self.moonsign_level() < 2 {
            return;
        }
        fn update(sim: &mut Sim, c: usize, src: i32) {
            if sim.vars.get("ascendant-gleam-last").copied() != Some(src as f64) || !sim.status_active(c, KEY) {
                return;
            }
            let v = match sim.chars[c].element {
                Element::Electro | Element::Pyro | Element::Cryo => {
                    types::total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK])) * 0.009 / 100.0
                }
                Element::Hydro => types::max_hp(&sim.select_stat(c, true, &[st::BASE_HP, st::HPP, st::HP])) * 0.006 / 1000.0,
                Element::Dendro | Element::Anemo => sim.non_extra_stat(c, st::EM) * 0.0225 / 100.0,
                Element::Geo => sim.char_total_def(c, true) * 0.01 / 100.0,
                _ => return,
            };
            sim.gleam = v.min(0.36);
            sim.add_task((c, data::At(src)), |sim, &(c, src)| update(sim, c, src.0), 60);
        }
        for (e, k) in [(Ev::Skill, "ascendant-gleam-on-skill"), (Ev::Burst, "ascendant-gleam-on-burst")] {
            self.subscribe(e, k, (), |sim, _, _| {
                let c = sim.player.active;
                if sim.chars[c].moonsign != 0 {
                    return;
                }
                let f = sim.f;
                sim.vars.insert("ascendant-gleam-last", f as f64);
                for i in 0..sim.chars.len() {
                    let m = mods::Mod::react(KEY, 20 * 60, (), |sim, ai, _| {
                        if types::tag::is_lunar(ai.attack_tag) { num(sim.gleam) } else { num(0.0) }
                    });
                    sim.add_mod(i, m);
                }
                update(sim, c, f);
            });
        }
    }

    fn setup_misc(&mut self) {
        self.subscribe(Ev::EnemyDamage, "superconduct", (), |sim, args, _| {
            let event::Args::Damage { target, atk, .. } = args else { return };
            let types::TargetRef::Enemy(i) = *target else { return };
            if atk.info.attack_tag != types::tag::SUPERCONDUCT {
                return;
            }
            sim.enemy_add_resist_mod(i, react::SUPERCONDUCT_SHRED_KEY, 12 * 60, true, Element::Physical, -0.4);
        });
    }
}

crate::canon_struct!(Flags {
    damage_mode,
    enemy_hp,
    def_halt,
    enable_hitlag,
    ignore_burst_energy,
    mean_crit,
    expected_hit_energy,
    skip_waiting_after,
    energy_cut,
    skip_invalid,
    honor_ends_on_swap,
    anastasya_live,
    fixed_rand,
});
crate::canon_struct!(crate::gcsl::config::Energy { active, once, start, end, amount });

impl data::Canon for Sim {
    /// Всё состояние боя, кроме следа (он — вывод, на ход боя не влияет).
    fn canon(&self, w: &mut data::Words) {
        let Sim {
            f,
            // the same through the whole fight
            game: _,
            flags,
            custom,
            tasks,
            events,
            status,
            player,
            chars,
            combat,
            shields,
            shards,
            harmony,
            constructs,
            run,
            duration,
            energy,
            last_energy_drop,
            energy_rolls,
            lag,
            hit_energy,
            trace: _,
            vars,
            oracle: _,
            edist: _,
            hits,
            char_damage: _,
            gleam,
            dropped: _,
            waited: _,
            rotations,
            end: _,
        } = self;
        debug_assert!(hits.is_empty(), "canonical view in the middle of a hit");
        // вид с точностью до сдвига во времени — без самого кадра, кадры событий относительно него
        if !w.is_relative() {
            f.canon(w);
        }
        (flags, custom, tasks, events).canon(w);
        rotations.canon(w);
        w.word(status.len() as u64);
        for (k, t) in status {
            k.canon(w);
            w.until(*t as i64);
        }
        (shards, harmony, constructs).canon(w);
        (player, chars, combat, shields, run, duration, energy).canon(w);
        // часы энергии противника важны, только пока она идёт
        if energy.active {
            w.stamp(*last_energy_drop as i64);
        }
        if let Some(r) = energy_rolls {
            w.word(r.used as u64);
            w.word(r.hits as u64);
        }
        if lag.span.1 > 0 {
            w.word((lag.span.0 as u64) << 32 | lag.span.1 as u64);
            for (k, n) in &lag.done {
                w.word((*k as u64) << 8 | *n as u64);
            }
        }
        hit_energy.canon(w);
        gleam.canon(w);
        w.word(vars.len() as u64);
        for (k, v) in vars {
            k.canon(w);
            if k.ends_with("-last") {
                w.time(*v as i64);
            } else {
                v.canon(w);
            }
        }
    }
}

#[cfg(test)]
mod lag_tests {
    use super::Lag;

    /// Neither the slot nor what teammates do changes the delays of a character.
    #[test]
    fn delays_go_by_the_name() {
        let play = |slot: usize, mates: bool| {
            let mut lag = Lag::new((0, 10), Some(7));
            (0..60)
                .map(|n| {
                    if mates {
                        lag.next(n / 10, slot + 1, Lag::name("odette"), 1);
                    }
                    lag.next(n / 10, slot, Lag::name("danica"), n % 2)
                })
                .collect::<Vec<_>>()
        };
        let one = play(0, false);
        assert_eq!(one, play(2, true));
        assert!(one.iter().all(|x| (0..=10).contains(x)) && one.iter().any(|x| *x != one[0]));
    }
}
