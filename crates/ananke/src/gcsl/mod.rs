//! gcsl — язык конфигов gcsim.
//!
//! Конфиг состоит из строк описания (персонажи, цели, энергия, урон по команде, опции) и
//! программы ротации. [`parse`] возвращает и то и другое: [`config::Config`] — данными,
//! [`ast::Block`] — деревом. Поведение языка повторяет gcsim, включая его особенности
//! (они отмечены в коде); код написан заново, по поведению, а не переводом.
//!
//! Проверка: `gcsimcheck parse` сравнивает разбор с эталоном gcsim (`gcsimref parse` из giplest)
//! на всей базе ротаций KQM.

pub mod ast;
pub mod config;
pub mod lex;
pub mod names;
pub mod parse;
pub mod print;
pub mod reference;

use std::fmt;

/// Ошибка разбора: строка исходника (с 1) и сообщение.
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ln{}: {}", self.line, self.msg)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Разбирает конфиг: описание и программу ротации.
pub fn parse(src: &str) -> Result<(config::Config, ast::Block)> {
    parse::Parser::new(src)?.parse()
}
