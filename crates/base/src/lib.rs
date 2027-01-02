//! База ротаций (docs/base.md): отряды, ротации и расчёты, правила теоретических отрядов и проверка по ним.
//!
//! - [`catalog`] — все герои, оружие и сеты с русскими названиями;
//! - [`model`] — отряд, сборка и ротация в том виде, в каком их правит страница, и конфиг gcsim;
//! - [`rules`] — базовая линия созвездий и условия, которые обязан выполнять теоретический отряд;
//! - [`data`] — сами записи базы и файл, в котором они лежат;
//! - [`plan`] — какие сборки считать дальше;
//! - [`trials`] — gear outside the conditions of the Base: any weapon, other main stats;
//! - [`count`] — расчёт: ротация со сборкой → DPS, который можно повторить до бита.

pub mod catalog;
pub mod count;
pub mod data;
pub mod model;
pub mod plan;
pub mod rules;
pub mod pulls;
pub mod raises;
pub mod trials;
