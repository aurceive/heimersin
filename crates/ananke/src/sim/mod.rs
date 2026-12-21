//! Бой: кадр за кадром, как в gcsim. Состояние боя — данные, которые можно копировать; поведение
//! (задачи, обработчики событий, модификаторы) — замыкания без ссылок на состояние.
//!
//! Порядок кадра: враги и гаджеты, игрок (выносливость, смена, анимация, персонажи), отложенные
//! задачи, энергия от врага, событие кадра, проверка конца.

pub mod action;
pub mod character;
pub mod choose;
pub mod combat;
pub mod data;
pub mod enemy;
pub mod equip;
pub mod energy;
pub mod eval;
pub mod explore;
pub mod event;
pub mod tables;
pub mod geom;
pub mod kits;
pub mod mods;
pub mod pieces;
pub mod player;
pub mod react;
pub mod measure;
pub mod rotation;
pub mod run;
pub mod shield;
pub mod task;
pub mod trace;
pub mod types;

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

/// Один расклад энергии противника: сдвиг каждого выпадения от начала интервала.
#[derive(Clone, Debug)]
pub struct EnergyRolls {
    pub offs: std::sync::Arc<Vec<u16>>,
    pub used: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub damage_mode: bool,
    pub def_halt: bool,
    pub enable_hitlag: bool,
    pub ignore_burst_energy: bool,
    /// Урон крита — математическое ожидание.
    pub mean_crit: bool,
    /// Энергия от обычных атак — ожидаемая (накопление шанса до 1).
    pub expected_hit_energy: bool,
    pub skip_waiting_after: i32,
    pub skip_invalid: bool,
    /// Анастасия теряет благословение чести, уходя с поля: так в игре, в gcsim — нет (реестр А17).
    pub honor_ends_on_swap: bool,
}

#[derive(Clone)]
pub struct Sim {
    pub f: i32,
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
    pub run: RunState,
    pub duration: f64,
    pub energy: crate::gcsl::config::Energy,
    pub last_energy_drop: i32,
    /// Заранее разыгранная энергия противника: сдвиги выпадений по порядку ([`measure`]).
    /// Без неё случайный интервал — ветвь при обходе или ошибка.
    pub energy_rolls: Option<EnergyRolls>,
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
    pub char_damage: Vec<f64>,
    /// Сколько действий пропущено как невозможные (`skip_invalid`, долгое ожидание; вне вида).
    pub dropped: u32,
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
    pub fn active(&self) -> usize {
        self.player.active
    }

    /// Бой по разобранному конфигу: цели, персонажи, резонансы, подготовка умений.
    pub fn new(cfg: &Config, flags: Flags) -> SimResult<Sim> {
        let p = cfg.player_pos;
        if p[2] == 0.0 {
            return Err("player cannot have 0 radius".into());
        }
        let mut sim = Sim {
            f: 0,
            flags,
            custom: BTreeMap::new(),
            tasks: Queue::default(),
            events: Events::default(),
            status: BTreeMap::new(),
            player: Player::new(cfg.settings.delays.swap as i32),
            chars: Vec::new(),
            combat: Combat::new(pt(p[0], p[1]), p[2]),
            shields: shield::Shields::default(),
            run: RunState::default(),
            duration: cfg.settings.duration,
            energy: cfg.energy.clone(),
            last_energy_drop: 0,
            energy_rolls: None,
            hit_energy: run::HitEnergy::default(),
            trace: None,
            vars: BTreeMap::new(),
            oracle: None,
            edist: None,
            hits: Vec::new(),
            char_damage: Vec::new(),
            rotations: Default::default(),
            end: Default::default(),
            dropped: 0,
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
            let mut stats: Stats = base.stats;
            stats[st::NONE] = 0.0;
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
            ch.energy = ch.energy_max;
            if let Some(&e) = c.params.get("start_energy") {
                ch.energy = (e as f64).min(ch.energy_max);
            }
            if c.params.contains_key("start_hp") || c.params.contains_key("start_hp%") {
                return Err("start_hp is not supported yet".into());
            }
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
            self.chars[i].hp_ratio = 1.0;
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
                                s[st::CR] = 0.15;
                                return Some(s);
                            }
                            None
                        });
                        self.add_mod(c, m);
                    }
                    self.subscribe(Ev::SpecialReactionAttack, "cryo-res-lunarcharge", (), |_sim, _args, _| {
                        unimplemented!("lunar reactions")
                    });
                }
                Element::Electro => {
                    let recover = |sim: &mut Sim, args: &mut event::Args<'_>, _: &()| {
                        let event::Args::Hit { target, .. } = args else { return };
                        if target.kind() != types::TargetKind::Enemy {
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
                    ] {
                        self.subscribe(e, "electro-res", (), recover);
                    }
                    self.subscribe(Ev::Hyperbloom, "electro-res", (), |_sim, _args, _| unimplemented!("hyperbloom"));
                }
                Element::None | Element::Physical | Element::Frozen | Element::Quicken => {}
                _ => unimplemented!("resonance of {}", k.name()),
            }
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
    def_halt,
    enable_hitlag,
    ignore_burst_energy,
    mean_crit,
    expected_hit_energy,
    skip_waiting_after,
    skip_invalid,
    honor_ends_on_swap,
});
crate::canon_struct!(crate::gcsl::config::Energy { active, once, start, end, amount });

impl data::Canon for Sim {
    /// Всё состояние боя, кроме следа (он — вывод, на ход боя не влияет).
    fn canon(&self, w: &mut data::Words) {
        let Sim {
            f,
            flags,
            custom,
            tasks,
            events,
            status,
            player,
            chars,
            combat,
            shields,
            run,
            duration,
            energy,
            last_energy_drop,
            energy_rolls,
            hit_energy,
            trace: _,
            vars,
            oracle: _,
            edist: _,
            hits,
            char_damage: _,
            dropped: _,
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
        (player, chars, combat, shields, run, duration, energy).canon(w);
        // часы энергии противника важны, только пока она идёт
        if energy.active {
            w.stamp(*last_energy_drop as i64);
        }
        if let Some(r) = energy_rolls {
            w.word(r.used as u64);
        }
        hit_energy.canon(w);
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
