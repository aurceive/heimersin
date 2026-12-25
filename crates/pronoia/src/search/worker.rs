//! Работник поиска с нуля: одно задание — один поток, без файлов, часов и общей памяти (docs/search/solve.md).
//!
//! Поэтому тот же код идёт и в программе, и в браузере, где у каждого потока своя память. Что делать, решает
//! распорядитель ([`super::chief`]); задание и ответ — простые данные, их можно передать строкой. Время работник узнаёт
//! только через вопрос «пора ли кончать».

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::acts::{self, Act};
use super::beam::{self, Team, mean};
use super::measure::{LAG, Measure, SEARCH_SEED};
use super::plan::{self, Carry, Circle, Exit, Plan, Squad};
use super::ready::unfold;
use super::polish::{Around, Kick, Polish, Rot};
use ananke::sim::data::mix;
use ananke::sim::eval::Fight;
use rayon::prelude::*;

pub const ROUNDS: usize = 6;
/// Расклады, по которым сравниваются находки.
pub const ROLLS: usize = 200;
/// Расклады, среди которых ищутся редкие срывы.
pub const RARE: usize = 1000;
/// На сколько вариант может отстать от исходной ротации на границе круга, доля урона боя.
const DROP: f64 = 0.005;
/// На скольких раскладах играет вариант и на скольких других подтверждается удача.
const FEW: usize = 4;
const JUDGE: usize = 48;
/// Правок в пачке. От 100 до 5 000 — разницы не видно, решает случай.
const PACK: usize = 1500;
/// Виды встрясок: пачка мелких правок и одна крупная, которая меняет строение круга.
const KICKS: [Kick; 2] = [Kick { edits: (2, 4), loss: (0.0, 0.03) }, Kick { edits: (1, 1), loss: (0.02, 0.1) }];

/// Что ищем: сборка отряда и условия.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    /// Конфиг gcsim; берётся всё до `active`.
    pub src: String,
    /// Часть имени главного героя; без неё пробуются все.
    pub carry: Option<String>,
    /// Готовые ротации (конфиги), от которых начать вместо построенных.
    pub ready: Vec<String>,
    pub lag: (i32, i32),
    /// Шаг после атаки и тем, у кого он в gcsim не измерен.
    pub walk: bool,
}

impl Task {
    pub fn new(src: &str) -> Task {
        Task { src: src.into(), carry: None, ready: vec![], lag: LAG, walk: false }
    }
}

/// Начало для построителя: главный герой, порядок поддержек, ждать ли откатов, предел поля главного, кадры.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seed {
    pub carry: usize,
    pub order: Vec<usize>,
    pub wait: bool,
    pub longest: Option<i32>,
}

/// Какими боями мерить.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fights {
    /// Те, по которым идёт поиск.
    Search,
    /// Те же правила, другие бои: для редких срывов.
    Rare,
    /// Проверочные: поиск их не видит.
    Check,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Job {
    /// Построить круг.
    Build(Seed),
    /// Прочитать готовую ротацию с этим номером.
    Ready(usize),
    /// Первый подъём: правки всех кругов, без случайности. От порядка правок `seed` вершина зависит сильно.
    First { rot: Rot, seed: u64 },
    /// Полный спуск; `wide` — уже дошёл до правок отдельных кругов.
    Climb { rot: Rot, wide: bool, seed: u64 },
    /// Встряски до первой удачи; `from` — ротации, из которых берутся куски.
    Kick { rot: Rot, from: Vec<Rot>, seed: u64 },
    /// Оценить на раскладах `from..to`.
    Score { rots: Vec<Rot>, fights: Fights, from: usize, to: usize },
    /// Оценить на раскладах с этими номерами.
    Pick { rot: Rot, fights: Fights, rolls: Vec<usize> },
    /// Убрать действия с этими местами (круг и место), пока потеря меньше доли `spare`.
    Trim { rot: Rot, places: Vec<(usize, usize)>, spare: f64 },
}

/// Ответ на задание.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Done {
    /// Ротация и её DPS на раскладах поиска; `whole` — спуск кончился сам, `wide` — дошёл до отдельных кругов; `field` — поле
    /// главного героя, кадры (у построенной; её DPS — без случайности).
    Found { rot: Rot, dps: f64, whole: bool, wide: bool, field: i32 },
    /// Ничего лучше.
    Nothing,
    /// DPS каждой ротации в каждом раскладе.
    Values(Vec<Vec<f64>>),
}

pub struct Worker {
    task: Task,
    plain: Measure,
    search: Measure,
    squad: Squad,
    /// Без «взрыва, если готов» и с ним. Первый список — начало второго, поэтому номера действий общие.
    simple: Team,
    pub team: Team,
    /// Встряски одной и той же ротации продолжаются с того же места.
    last: Option<(Rot, u64, f64, Around)>,
}

impl Worker {
    pub fn new(task: &Task) -> Result<Worker, String> {
        let head: String = task.src.lines().take_while(|l| !l.starts_with("active") && !l.starts_with("fn ")).map(|l| format!("{l}\n")).collect();
        let plain = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).lag(task.lag.0, task.lag.1);
        let first = head.lines().find_map(|l| l.split_once(" char ").map(|x| x.0)).ok_or("в сборке нет героев")?;
        let any = plain.fight(&format!("{head}active {first};\n"))?;
        let names: Vec<String> = any.sim.chars.iter().map(|c| c.key.clone()).collect();
        let hits: Vec<usize> = any.sim.chars.iter().map(|c| c.normal_hit_num as usize).collect();
        let vortex = any.sim.custom.contains_key("stellar-swirl-enabled") && any.sim.chars.iter().any(|c| c.element == ananke::sim::types::Element::Anemo);
        let squad = Squad { head: head.clone(), names: names.clone(), hits, m: plain.clone(), wide: false, exits: 1, rolls: 0, keep: true, laps: 1, walk: task.walk, vortex, longest: i32::MAX, brief: true };
        // действия — общий набор и то, что есть хоть в одной готовой ротации
        let ready: Vec<String> = task.ready.iter().map(|t| beam::lines(t).join("; ")).filter(|l| !l.is_empty()).collect();
        let line = if ready.is_empty() { format!("{first} attack:1") } else { ready.join("; ") };
        let src = format!("{head}active {first};\n{}", (unfold(&format!("{line};")) + "\n").repeat(ROUNDS));
        let (mut simple, _) = Team::new(&plain, &src, ROUNDS, false, true);
        for who in (0..names.len()).filter(|&c| task.walk && !acts::walks(&names[c])) {
            simple.list.push(Act { who, what: "walk", counts: false });
        }
        let mut team = simple.clone();
        for who in 0..names.len() {
            if !team.list.iter().any(|a| a.who == who && a.what == "burst?") {
                team.list.push(Act { who, what: "burst?", counts: true });
            }
        }
        let search = plain.clone().energy(480, 720, ROLLS as u32, SEARCH_SEED);
        Ok(Worker { task: task.clone(), plain, search, squad, simple, team, last: None })
    }

    /// Все начала: каждый порядок поддержек, касты по готовности и с ожиданием.
    pub fn seeds(&self) -> Vec<Seed> {
        let n = self.squad.names.len();
        let mine = |c: &usize| self.task.carry.as_ref().is_none_or(|x| self.squad.names[*c].contains(x.as_str()));
        (0..n)
            .filter(mine)
            .flat_map(|carry| plan::orders(&(0..n).filter(|&x| x != carry).collect::<Vec<_>>()).into_iter().map(move |order| (carry, order)))
            .flat_map(|(carry, order)| [false, true].map(|wait| Seed { carry, order: order.clone(), wait, longest: None }))
            .collect()
    }

    /// Короткое имя начала: первые буквы героев по порядку выходов.
    pub fn tag(&self, s: &Seed) -> String {
        let v: Vec<String> = s.order.iter().chain([&s.carry]).map(|&c| self.squad.names[c].chars().take(3).collect()).collect();
        format!("{}{}", v.join("-"), if s.longest.is_some() { "*" } else { "" })
    }

    /// Ротация файлом gcsim.
    pub fn file(&self, r: &Rot) -> String {
        self.team.file(&self.circles(r))
    }

    /// То же без действий, до которых бой не дошёл ни в одном раскладе.
    pub fn end(&self, r: &Rot) -> String {
        const ON: usize = 60;
        let some: Vec<(usize, f64)> = (0..ON).map(|i| (i, 1.0 / ON as f64)).collect();
        let (long, short) = (self.file(r), self.file(&Polish::new(&self.search, &self.team, &some).trim(r)));
        let of = |t: &str| self.search.fight(t).ok().map(|f| self.search.stats(&f));
        // на остальных раскладах запас мог и понадобиться
        match (of(&long), of(&short)) {
            (Some(a), Some(b)) if b.whole < a.whole || b.mean < a.mean * (1.0 - 1e-6) => long,
            _ => short,
        }
    }

    fn circles(&self, r: &Rot) -> Vec<String> {
        r.iter().map(|c| acts::text(&self.team.list, &self.team.names, c)).collect()
    }

    fn measure(&self, f: Fights) -> Measure {
        match f {
            Fights::Search => self.search.clone(),
            Fights::Rare => self.plain.clone().energy(480, 720, RARE as u32, SEARCH_SEED + 1),
            Fights::Check => self.plain.check(300),
        }
    }

    /// DPS ротации в каждом раскладе меры. Невозможное действие обнуляет расклад, и программа, которая кончилась раньше
    /// шести кругов, — тоже: иначе короткий бой выглядел бы удачей. Бой, который встал без энергии, входит своим DPS.
    fn values(&self, m: &Measure, r: &Rot) -> Vec<f64> {
        let one = |mut g: Fight| {
            let ok = m.play(&mut g).is_ok() && g.sim.dropped == 0;
            let v = m.value(&g);
            if ok && (v.whole || !g.sim.run.ended) { v.value } else { 0.0 }
        };
        match m.fight(&self.file(r)) {
            Ok(f) => m.roots(&f).into_par_iter().map(one).collect(),
            Err(_) => vec![0.0; m.rolls.len()],
        }
    }

    /// `k` случайных раскладов поиска и ещё `j` других — для судьи.
    fn some(&self, seed: u64) -> (Vec<(usize, f64)>, Vec<(usize, f64)>) {
        let mut v: Vec<(u64, usize)> = (0..ROLLS).map(|i| (mix(mix(seed ^ 0x726F_6C6C) ^ i as u64), i)).collect();
        v.sort();
        let part = |v: &[(u64, usize)]| v.iter().map(|x| (x.1, 1.0 / v.len() as f64)).collect();
        (part(&v[..FEW]), part(&v[FEW..FEW + JUDGE]))
    }

    /// Зерно, на чьих раскладах ротация играется: в неудачном раскладе она может встать без энергии, и тогда спуску не от
    /// чего оттолкнуться.
    fn playable(&self, rot: &Rot, seed: u64) -> Option<u64> {
        (0..8).map(|k| mix(seed ^ k << 40)).find(|&s| self.polish(s).value(rot).is_some())
    }

    /// Спуск на раскладах: принимается то, что подтвердилось на других.
    fn polish(&self, seed: u64) -> Polish<'_> {
        let (few, other) = self.some(seed);
        let mut p = Polish::new(&self.search, &self.team, &few).judge(&other);
        (p.drop, p.pack) = (DROP, PACK);
        p
    }

    fn build(&self, s: &Seed) -> Option<(Vec<String>, (f64, i32))> {
        let q = &self.squad;
        let longest = s.longest.unwrap_or(i32::MAX);
        let main = Carry { hits: q.hits[s.carry], cancel: 0, skill: 1, burst: 1, first: 0, extra: 0, field: longest.min(600) };
        let exit = |wait| Exit { skills: 1, burst: 1, attack: 0, wait };
        let mut slots: Vec<(usize, Exit)> = s.order.iter().map(|&x| (x, exit(s.wait))).collect();
        slots.push((s.carry, exit(false)));
        let mut cur = Plan { carry: s.carry, half: vec![Circle { slots, main }] };
        let q = Squad { longest, head: q.head.clone(), names: q.names.clone(), hits: q.hits.clone(), m: q.m.clone(), ..*q };
        let mut best = q.play(&cur).map_or(0.0, |x| x.0);
        plan::fit_circle(&q, &mut cur, &mut best, 0);
        let circles = self.plain.circles(&q.program(&cur)).ok().filter(|c| best > 0.0 && c.len() == ROUNDS)?;
        Some((circles, (best, cur.half[0].main.field)))
    }

    /// Спуск без случайности.
    fn calm(&self) -> Polish<'_> {
        let mut p = Polish::new(&self.plain, &self.simple, &[(0, 1.0)]);
        (p.drop, p.pack) = (DROP, PACK);
        p
    }

    fn found(&self, rot: Rot, whole: bool, wide: bool) -> Done {
        let dps = mean(&self.values(&self.search, &rot));
        Done::Found { rot, dps, whole, wide, field: 0 }
    }

    pub fn run(&mut self, job: &Job, late: &dyn Fn() -> bool) -> Done {
        self.work(job, late).unwrap_or(Done::Nothing)
    }

    fn work(&mut self, job: &Job, late: &dyn Fn() -> bool) -> Option<Done> {
        match job {
            Job::Build(s) => {
                let (c, (dps, field)) = self.build(s)?;
                let p = self.calm();
                let rot = p.read(&c)?;
                p.value(&rot).map(|_| Done::Found { rot, dps, whole: false, wide: false, field })
            }
            Job::Ready(i) => {
                let t = self.task.ready.get(*i)?;
                let l = beam::lines(t);
                // круги с условиями — как записаны, остальное — то, что программа сыграла
                if let Some(rot) = (l.len() == ROUNDS).then(|| Polish::new(&self.plain, &self.team, &[(0, 1.0)]).read(&l)).flatten() {
                    return Some(self.found(rot, false, false));
                }
                let src = format!("{}{}", self.squad.head, t.lines().skip_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect::<String>());
                let c = self.plain.circles(&src).ok().filter(|c| c.len() == ROUNDS)?;
                Some(self.found(self.calm().read(&c)?, false, false))
            }
            Job::First { rot, seed } => {
                let (_, rot, _) = self.calm().resume(rot, &mut false, *seed, false, 0, late, &|_, _| ())?;
                Some(self.found(rot, false, false))
            }
            Job::Climb { rot, wide, seed } => {
                let (mut wide, seed) = (*wide, &self.playable(rot, *seed)?);
                let (_, rot, whole) = self.polish(*seed).resume(rot, &mut wide, *seed, true, 0, late, &|_, _| ())?;
                Some(self.found(rot, whole, wide))
            }
            Job::Kick { rot, from, seed } => {
                let known = self.last.take().filter(|x| x.0 == *rot);
                let (rolls, best, mut around) = match known {
                    Some((_, s, d, a)) => (s, d, a),
                    None => {
                        let s = self.playable(rot, *seed)?;
                        (s, self.polish(s).value(rot)?, Around::default())
                    }
                };
                let mut turn = seed << 32;
                let mut p = self.polish(rolls);
                while !late() {
                    let got = p.kick(rot, best, &mut around, from, &KICKS, &mut turn, late);
                    if let Some((_, x)) = got {
                        return Some(self.found(x, true, true));
                    }
                }
                self.last = Some((rot.clone(), rolls, best, around));
                Some(Done::Nothing)
            }
            Job::Score { rots, fights, from, to } => {
                let m = self.measure(*fights);
                let m = Measure { rolls: m.rolls[*from..*to].to_vec(), ..m };
                Some(Done::Values(rots.iter().map(|r| self.values(&m, r)).collect()))
            }
            Job::Pick { rot, fights, rolls } => {
                let m = self.measure(*fights);
                let m = Measure { rolls: rolls.iter().map(|&i| m.rolls[i].clone()).collect(), ..m };
                Some(Done::Values(vec![self.values(&m, rot)]))
            }
            Job::Trim { rot, places, spare } => {
                let few = Measure { rolls: self.search.rolls[..40].to_vec(), ..self.search.clone() };
                let goal = mean(&self.values(&few, rot)) * (1.0 - spare);
                // места меняются, когда соседнее действие ушло
                let mut gone: HashSet<(usize, usize)> = HashSet::new();
                let mut cur = rot.clone();
                for &(c, k) in places {
                    if late() {
                        break;
                    }
                    let at = k - (0..k).filter(|x| gone.contains(&(c, *x))).count();
                    if cur[c].len() < 2 {
                        continue;
                    }
                    let mut x = cur.clone();
                    x[c].remove(at);
                    if mean(&self.values(&few, &x)) >= goal {
                        gone.insert((c, k));
                        cur = x;
                    }
                }
                Some(self.found(cur, true, true))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> Worker {
        let mut t = Task::new(include_str!("../../../ananke/tests/fight/pair-even.txt"));
        (t.carry, t.lag) = (Some("prune".into()), (0, 0));
        Worker::new(&t).expect("a worker")
    }

    /// Круг засчитывается, когда каст сделали все. Программа, где их вышло меньше шести, короче, и её DPS выше
    /// настоящего: такая ротация ничего не стоит.
    #[test]
    fn a_short_program_is_worth_nothing() {
        let w = pair();
        let read = |c: &str| acts::actions(&w.team.list, &w.team.names, c).expect("known actions");
        let good = vec![read("prune skill, attack:3; sucrose skill, attack:4"); ROUNDS];
        let mut bad = good.clone();
        bad[5] = read("prune skill, attack:3");
        let m = w.measure(Fights::Search);
        let m = Measure { rolls: m.rolls[..3].to_vec(), ..m };
        assert!(w.values(&m, &good).iter().all(|x| *x > 1000.0));
        assert_eq!(w.values(&m, &bad), [0.0; 3]);
    }

    /// Чистка ничего не убирает ценой круга, встряска и спуск отдают то, что сыграно на самом деле.
    #[test]
    fn jobs_answer_with_real_rotations() {
        let mut w = pair();
        let s = w.seeds().remove(0);
        let Done::Found { rot, dps, .. } = w.run(&Job::Build(s), &|| false) else { panic!("не построилась") };
        assert!(dps > 3000.0);
        let Done::Found { rot, dps, .. } = w.run(&Job::First { rot, seed: 1 }, &|| false) else { panic!("не поднялась") };
        let places = (0..ROUNDS).flat_map(|c| (0..rot[c].len()).map(move |k| (c, k))).collect();
        let Done::Found { rot: less, dps: after, .. } = w.run(&Job::Trim { rot: rot.clone(), places, spare: 0.01 }, &|| false) else { panic!("чистка") };
        assert!(after > dps * 0.98 && less.iter().map(Vec::len).sum::<usize>() <= rot.iter().map(Vec::len).sum());
        let f = w.search.fight(&w.end(&less)).expect("a fight");
        assert_eq!(w.search.stats(&f).whole, ROLLS);
    }
}
