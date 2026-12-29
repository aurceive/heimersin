//! Ротация из кусочков (метод людей): у каждого героя — несколько своих кусочков ротации
//! (последовательностей его действий), ротация отряда собирается из них.
//!
//! Бой с библиотекой кусочков: когда кусочек кончился, оракул бросков ([`super::Oracle`])
//! выбирает следующий среди возможных — как при свободном выборе, но на весь выход героя.
//! Смена на героя кусочка вставляется сама. Кусочек возможен, если его первое действие (и смена
//! перед ним) выполнится сразу или после ожидания анимации и отката смены.

use std::sync::Arc;

use super::data::{Canon, Words};
use super::eval::{Fight, Vm, compile};
use super::run::{ActionEval, Step};
use super::types::Action;
use super::{Oracle, Sim, SimResult};

/// Кусочек: программа gcsim из действий одного героя (с позициями и условиями, как в конфиге).
#[derive(Clone)]
pub struct Piece {
    pub name: String,
    pub char: usize,
    pub code: Arc<super::eval::Code>,
    /// Действия, если программу пройти без боя (для проверки и показа).
    pub acts: Vec<ActionEval>,
}

/// Библиотека кусочков и горизонт решений: новый кусочек начинается только до кадра `horizon`.
#[derive(Clone)]
pub struct Pieces {
    pub list: Vec<Piece>,
    pub horizon: i32,
}

/// Состояние сборки: библиотека (общая, вне вида), текущий кусочек с местом в нём и, при сборке
/// циклом, место в цикле.
#[derive(Clone)]
pub struct Plan {
    pub lib: Arc<Pieces>,
    pub cur: Option<(u16, u16)>,
    /// Сборка циклом: кусочки по кругу; невозможный сейчас пропускается, а если невозможны все —
    /// заполнитель. Без цикла следующий кусочек выбирает оракул.
    pub cycle: Option<Arc<Cycle>>,
    pub at: u16,
}

#[derive(Clone, Debug)]
pub struct Cycle {
    /// Открытие: кусочки до цикла, по одному разу (невозможный пропускается).
    pub opener: Vec<u16>,
    /// Кусочки по кругу; пусто — бой кончается после открытия.
    pub order: Vec<u16>,
    pub filler: u16,
}

impl Plan {
    pub fn free(lib: Arc<Pieces>) -> Plan {
        Plan { lib, cur: None, cycle: None, at: 0 }
    }
    pub fn cycle(lib: Arc<Pieces>, c: Cycle) -> Plan {
        Plan { lib, cur: None, cycle: Some(Arc::new(c)), at: 0 }
    }
}

impl Canon for Plan {
    fn canon(&self, w: &mut Words) {
        self.cur.canon(w);
        self.at.canon(w);
    }
}

impl Pieces {
    /// Библиотека из текста: строка `имя: программа` (действия одного героя через запятую, как
    /// в конфиге gcsim), `#` — комментарий. Программа разворачивается в действия без боя.
    pub fn parse(sim: &Sim, text: &str, horizon: i32) -> Result<Pieces, String> {
        let mut list = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap().trim();
            if line.is_empty() {
                continue;
            }
            let (name, prog) = line.split_once(':').ok_or(format!("line {}: expected `name: actions`", n + 1))?;
            let src = format!("{};", prog.trim().trim_end_matches(';'));
            let (_, block) = crate::gcsl::parse(&src).map_err(|e| format!("line {}: {e:?}", n + 1))?;
            let code = compile(&block);
            let mut vm = Vm::new(code.clone());
            let mut g = sim.clone();
            let mut acts = Vec::new();
            while let Some(a) = vm.resume(&mut g).map_err(|e| format!("line {}: {e}", n + 1))? {
                // смены вставляет сборка; программа видит неизменного активного героя
                if a.action != Action::Swap {
                    acts.push(a);
                }
            }
            let Some(c) = acts.first().map(|a| a.char) else { return Err(format!("line {}: no actions", n + 1)) };
            if acts.iter().any(|a| a.char != c) {
                return Err(format!("line {}: a piece is one character's actions", n + 1));
            }
            list.push(Piece { name: name.trim().to_string(), char: c, code, acts });
        }
        Ok(Pieces { list, horizon })
    }
}

/// Кусочек можно начать: смена на героя (если нужна) и первое действие выполнятся. Программа
/// кусочка идёт на копии боя до первого действия (позиции и условия — как в бою).
fn piece_possible(sim: &Sim, p: &Piece) -> bool {
    let mut g = sim.clone();
    let mut vm = Vm::new(p.code.clone());
    let Ok(Some(mut first)) = vm.resume(&mut g) else { return false };
    if first.action != Action::Swap {
        return super::choose::possible(&g, &first);
    }
    if !super::choose::possible(&g, &first) {
        return false;
    }
    let swap = first;
    let Ok(Some(next)) = vm.resume(&mut g) else { return false };
    first = next;
    g.oracle = Some(Oracle::new(Vec::new()));
    if g.input(Some(swap)).is_err() {
        return false;
    }
    let f0 = g.f;
    loop {
        match g.run_phases() {
            Ok(Step::Await) => return super::choose::possible(&g, &first),
            Ok(Step::Frame) => {
                if g.f - f0 > 200 || g.frame().is_err() {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

impl Fight {
    /// Следующее действие при сборке из кусочков.
    pub(super) fn next_piece_action(&mut self) -> SimResult<Option<ActionEval>> {
        loop {
            let plan = self.plan.as_mut().expect("pieces");
            if plan.cur.is_some() {
                // кусочек идёт своей программой (она и меняет героя)
                if let Some(a) = self.vm.resume(&mut self.sim)? {
                    return Ok(Some(a));
                }
                self.plan.as_mut().unwrap().cur = None;
                continue;
            }
            if self.sim.f >= plan.lib.horizon {
                return Ok(None);
            }
            let lib = plan.lib.clone();
            if let Some(cy) = plan.cycle.clone() {
                // открытие: места 0..len(opener), потом цикл
                let o = cy.opener.len();
                if (plan.at as usize) < o {
                    let k = plan.at as usize;
                    plan.at += 1;
                    if piece_possible(&self.sim, &lib.list[cy.opener[k] as usize]) {
                        plan.cur = Some((cy.opener[k], 0));
                        self.start_piece();
                    }
                    continue;
                }
                let n = cy.order.len();
                if n == 0 {
                    return Ok(None);
                }
                let at = plan.at as usize - o;
                let pick = (0..n).map(|k| (at + k) % n).find(|&k| piece_possible(&self.sim, &lib.list[cy.order[k] as usize]));
                let plan = self.plan.as_mut().unwrap();
                match pick {
                    Some(k) => {
                        plan.cur = Some((cy.order[k], 0));
                        plan.at = (o + (k + 1) % n) as u16;
                    }
                    None => plan.cur = Some((cy.filler, 0)),
                }
                self.start_piece();
                continue;
            }
            let ok: Vec<usize> = (0..lib.list.len()).filter(|&k| piece_possible(&self.sim, &lib.list[k])).collect();
            if ok.is_empty() {
                return Err(format!("frame {}: no piece is possible", self.sim.f));
            }
            let k = self.sim.draw(&vec![1.0; ok.len()]);
            self.plan.as_mut().unwrap().cur = Some((ok[k] as u16, 0));
            self.start_piece();
        }
    }

    /// Программа выбранного кусочка — в машину боя.
    fn start_piece(&mut self) {
        let plan = self.plan.as_ref().unwrap();
        let (p, _) = plan.cur.unwrap();
        self.vm = Vm::new(plan.lib.list[p as usize].code.clone());
    }

    /// Имена кусочков пути по выборам оракула (повтор боя с записью выборов).
    pub fn piece_names(&self, path: &[u32]) -> SimResult<Vec<(i32, String)>> {
        let mut f = self.clone();
        f.sim.oracle = Some(Oracle::new(path.to_vec()));
        let mut out = Vec::new();
        let mut last = None;
        loop {
            let s = f.to_boundary()?;
            let cur = f.plan.as_ref().unwrap().cur.map(|x| x.0);
            if cur != last {
                if let Some(p) = cur {
                    out.push((f.sim.f, f.plan.as_ref().unwrap().lib.list[p as usize].name.clone()));
                }
                last = cur;
            }
            if s == Step::End {
                break;
            }
            f.frame()?;
        }
        Ok(out)
    }
}
