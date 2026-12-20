//! ananke: формульный симулятор боя Genshin Impact. Устройство — docs/architecture.md.

pub mod data;
pub mod effects;
pub mod gcsl;
pub mod sim;
pub mod stats;

/// Учёт памяти: распределитель считает живые байты кучи и обрывает программу, когда их больше
/// предела. Предел по умолчанию — 5,5 ГБ кучи (с запасом на остальное, чтобы процесс не занял
/// больше 6 ГБ), переменная `ANANKE_MEM_GB` задаёт другой (читается в [`init_threads`]).
pub mod mem {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};

    static USED: AtomicIsize = AtomicIsize::new(0);
    static PEAK: AtomicIsize = AtomicIsize::new(0);
    pub(crate) static LIMIT: AtomicUsize = AtomicUsize::new(5632 << 20);
    /// Поток копит изменение у себя и сдаёт в общий счётчик порциями: общий счётчик на каждое
    /// выделение тормозит потоки обхода.
    const BATCH: isize = 1 << 20;

    thread_local! {
        static LOCAL: Cell<isize> = const { Cell::new(0) };
    }

    pub struct Counting;

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            add(l.size() as isize);
            unsafe { System.alloc(l) }
        }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            add(l.size() as isize);
            unsafe { System.alloc_zeroed(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe { System.dealloc(p, l) };
            add(-(l.size() as isize));
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            add(n as isize - l.size() as isize);
            unsafe { System.realloc(p, l, n) }
        }
    }

    fn add(d: isize) {
        let flush = LOCAL
            .try_with(|c| {
                let v = c.get() + d;
                if v.abs() < BATCH {
                    c.set(v);
                    0
                } else {
                    c.set(0);
                    v
                }
            })
            .unwrap_or(d);
        if flush == 0 {
            return;
        }
        let now = USED.fetch_add(flush, Ordering::Relaxed) + flush;
        PEAK.fetch_max(now, Ordering::Relaxed);
        if flush > 0 && now > LIMIT.load(Ordering::Relaxed) as isize {
            // сообщение без выделения памяти и обрыв программы
            use std::io::Write;
            let _ = std::io::stderr().write_all("ananke: memory limit reached (ANANKE_MEM_GB), stopping\n".as_bytes());
            std::process::exit(3);
        }
    }

    /// Живые байты кучи сейчас и наибольшие за время программы (с точностью до порций потоков).
    pub fn used() -> (usize, usize) {
        (USED.load(Ordering::Relaxed).max(0) as usize, PEAK.load(Ordering::Relaxed).max(0) as usize)
    }
}

#[global_allocator]
static ALLOC: mem::Counting = mem::Counting;

/// Пул потоков обхода: на два потока меньше, чем у машины (одно физическое ядро свободно),
/// если `RAYON_NUM_THREADS` не задан; предел памяти из `ANANKE_MEM_GB`. Вызывать в начале `main`.
pub fn init_threads() {
    if let Some(gb) = std::env::var("ANANKE_MEM_GB").ok().and_then(|x| x.parse::<f64>().ok()) {
        mem::LIMIT.store((gb * (1u64 << 30) as f64) as usize, std::sync::atomic::Ordering::Relaxed);
    }
    if std::env::var_os("RAYON_NUM_THREADS").is_some() {
        return;
    }
    let n = std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(2).max(1);
    let _ = rayon::ThreadPoolBuilder::new().num_threads(n).build_global();
}
