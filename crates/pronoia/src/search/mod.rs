//! Поиск ротаций поверх боя ([`ananke::sim`]): мера, действия и способы искать. Сам бой отсюда ничего не берёт.
//!
//! - [`measure`] — мера: бой ровно в n кругов, последний длится как средний; среднее по раскладам случайной энергии;
//! - [`acts`], [`ready`] — действия, из которых складывается круг, и взрывы по готовности;
//! - [`plan`] — построитель: круг по шагам теории;
//! - [`beam`] — пучок по всему бою;
//! - [`polish`] — спуск правками всех кругов сразу и встряски;
//! - [`guess`] — which edits are worth a fight, learned from the fights already played;
//! - [`journal`] — урон ротации формулой от статов: сборки считаются без новых боёв;
//! - [`fit`] — артефакты под ротацию по этим формулам;
//! - [`pick`] — artifacts out of a real inventory;
//! - [`roster`] — чем заменить оружие и сеты: каждая замена со своими статами;
//! - [`worker`], [`chief`] — поиск с нуля: задания для одного потока и распорядитель, который их раздаёт.

/// Обычный ананке: чем считает [`measure`].
use ananke as engine;

pub mod acts;
pub mod beam;
pub mod chief;
pub mod fit;
pub mod guess;
pub mod journal;
pub mod measure;
pub mod pick;
pub mod plan;
pub mod polish;
pub mod ready;
pub mod roster;
pub mod solve;
pub mod taped;
pub mod worker;
