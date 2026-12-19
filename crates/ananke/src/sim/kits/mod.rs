//! Наборы умений персонажей.

use std::collections::BTreeMap;

use super::character::Kit;
use super::types::WeaponClass;
use super::{Sim, SimResult};

pub fn kit(_key: &str) -> Option<&'static dyn Kit> {
    None
}

pub fn weapon_class(_key: &str) -> Option<WeaponClass> {
    None
}

/// Создание персонажа: энергия, число ударов обычной атаки, созвездия талантов, состояние.
pub fn new_char(_sim: &mut Sim, _c: usize, _params: &BTreeMap<String, i64>) -> SimResult<()> {
    Ok(())
}
