//! ananke: формульный симулятор боя Genshin Impact. Устройство — docs/architecture.md.

pub mod data;
pub mod gcsl;
pub mod sim;
pub mod stats;

/// Пул потоков обхода: на два потока меньше, чем у машины (одно физическое ядро свободно),
/// если `RAYON_NUM_THREADS` не задан. Вызывать в начале `main`.
pub fn init_threads() {
    if std::env::var_os("RAYON_NUM_THREADS").is_some() {
        return;
    }
    let n = std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(2).max(1);
    let _ = rayon::ThreadPoolBuilder::new().num_threads(n).build_global();
}
