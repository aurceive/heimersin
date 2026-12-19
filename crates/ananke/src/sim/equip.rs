//! Оружие и сеты артефактов.

use std::collections::BTreeMap;

use super::{Sim, SimResult};

pub fn new_weapon(_sim: &mut Sim, _c: usize, key: &str) -> SimResult<()> {
    Err(format!("weapon {key} is not implemented yet"))
}

pub fn new_set(_sim: &mut Sim, _c: usize, key: &str, _count: i64, _params: BTreeMap<String, i64>) -> SimResult<()> {
    Err(format!("set {key} is not implemented yet"))
}

pub fn init_weapon(_sim: &mut Sim, _c: usize) -> SimResult<()> {
    Ok(())
}

pub fn init_sets(_sim: &mut Sim, _c: usize) -> SimResult<()> {
    Ok(())
}
