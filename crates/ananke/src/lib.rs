//! ananke: формульный симулятор боя Genshin Impact. Устройство — docs/architecture.md.

/// Версия правил боя. Меняется, когда у той же ротации с той же сборкой получается другое число: по ней видно, какие
/// расчёты базы устарели (тест `numbers_repeat` в крейте base). The version of the game itself is another thing: [`game`].
pub const VERSION: u32 = 8;

pub mod data;
pub mod effects;
pub mod game;
pub mod gcsl;
#[cfg(feature = "journal")]
pub mod journal;
pub mod num;
pub mod sim;
pub mod stats;

/// Память: быстрый распределитель с учётом. Системная куча Windows занимала около трети времени боя и мешала
/// потокам друг другу.
///
/// **Мелкие блоки** (до [`mem::SMALL`] байт) каждый поток берёт из своих списков свободных, по одному на размер с
/// шагом 16 байт, без замков. Кончились — берёт пачку с общего склада или режет новый кусок. Слишком длинный
/// список отдаёт половину на склад: блок часто освобождает не тот поток, который его взял. Системе мелкая память
/// не возвращается. Крупные блоки — сразу системные.
///
/// **Учёт** — живые байты кучи; когда их больше предела, программа обрывается. Предел по умолчанию — 5,5 ГБ (с запасом
/// на остальное, чтобы процесс не занял больше 6 ГБ), переменная `ANANKE_MEM_GB` задаёт другой (читается в
/// [`init_threads`]).
pub mod mem {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::{Cell, UnsafeCell};
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};

    static USED: AtomicIsize = AtomicIsize::new(0);
    static PEAK: AtomicIsize = AtomicIsize::new(0);
    pub(crate) static LIMIT: AtomicUsize = AtomicUsize::new(5632 << 20);
    /// Поток копит изменение у себя и сдаёт в общий счётчик порциями: общий счётчик на каждое
    /// выделение тормозит потоки обхода.
    const BATCH: isize = 1 << 20;

    /// Наибольший мелкий блок и шаг размеров.
    pub const SMALL: usize = 2048;
    const STEP: usize = 16;
    const CLASSES: usize = SMALL / STEP + 1;
    /// Сколько памяти одного размера поток держит у себя, прежде чем отдать половину.
    const HOLD: usize = 64 << 10;
    /// Кусок, который режется на блоки.
    const CHUNK: usize = 32 << 10;

    /// Свободный блок: ссылка на следующий; у первого в пачке на складе — ещё и на следующую пачку.
    struct Free {
        next: *mut Free,
        pack: *mut Free,
    }

    #[derive(Clone, Copy)]
    struct List {
        head: *mut Free,
        len: usize,
    }

    struct Cache {
        lists: UnsafeCell<[List; CLASSES]>,
        delta: Cell<isize>,
    }

    thread_local! {
        static CACHE: Cache = const { Cache { lists: UnsafeCell::new([List { head: null_mut(), len: 0 }; CLASSES]), delta: Cell::new(0) } };
    }

    /// Склад одного размера: стопка пачек под короткой блокировкой.
    struct Store {
        busy: AtomicBool,
        packs: UnsafeCell<*mut Free>,
    }
    unsafe impl Sync for Store {}
    static STORES: [Store; CLASSES] = [const { Store { busy: AtomicBool::new(false), packs: UnsafeCell::new(null_mut()) } }; CLASSES];

    impl Store {
        fn with<R>(&self, f: impl FnOnce(&mut *mut Free) -> R) -> R {
            while self.busy.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
                std::hint::spin_loop();
            }
            let r = f(unsafe { &mut *self.packs.get() });
            self.busy.store(false, Ordering::Release);
            r
        }
    }

    const fn class(size: usize) -> usize {
        size.div_ceil(STEP)
    }
    /// Блоков одного размера в пачке — половина того, что поток держит у себя.
    const fn pack(c: usize) -> usize {
        let n = HOLD / (c * STEP) / 2;
        if n < 4 { 4 } else { n }
    }

    /// Пополнить пустой список: пачка со склада или новый кусок.
    #[cold]
    unsafe fn refill(l: &mut List, c: usize) -> bool {
        unsafe {
            let p = STORES[c].with(|s| {
                let p = *s;
                if !p.is_null() {
                    *s = (*p).pack;
                }
                p
            });
            if !p.is_null() {
                *l = List { head: p, len: pack(c) };
                return true;
            }
            let size = c * STEP;
            let n = (CHUNK / size).max(1);
            let b = System.alloc(Layout::from_size_align_unchecked(n * size, STEP));
            if b.is_null() {
                return false;
            }
            for i in 0..n {
                let f = b.add(i * size) as *mut Free;
                *f = Free { next: l.head, pack: null_mut() };
                l.head = f;
            }
            l.len += n;
            true
        }
    }

    /// Отдать половину длинного списка на склад.
    #[cold]
    unsafe fn give(l: &mut List, c: usize) {
        unsafe {
            let n = pack(c);
            let first = l.head;
            let mut last = first;
            for _ in 1..n {
                last = (*last).next;
            }
            l.head = (*last).next;
            l.len -= n;
            (*last).next = null_mut();
            STORES[c].with(|s| {
                (*first).pack = *s;
                *s = first;
            });
        }
    }

    pub struct Counting;

    impl Counting {
        fn small(l: &Layout) -> bool {
            l.size() <= SMALL && l.align() <= STEP
        }
    }

    unsafe impl GlobalAlloc for Counting {
        #[inline]
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            unsafe {
                let r = CACHE.try_with(|c| {
                    add(c, l.size() as isize);
                    if !Self::small(&l) {
                        return System.alloc(l);
                    }
                    let k = class(l.size()).max(1);
                    let list = &mut (*c.lists.get())[k];
                    if list.head.is_null() && !refill(list, k) {
                        return null_mut();
                    }
                    let p = list.head;
                    list.head = (*p).next;
                    list.len -= 1;
                    p as *mut u8
                });
                // поток уже завершается: блок берётся так, чтобы его можно было вернуть в любой список
                r.unwrap_or_else(|_| if Self::small(&l) { System.alloc(Layout::from_size_align_unchecked(class(l.size()).max(1) * STEP, STEP)) } else { System.alloc(l) })
            }
        }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            unsafe {
                if !Self::small(&l) {
                    let _ = CACHE.try_with(|c| add(c, l.size() as isize));
                    return System.alloc_zeroed(l);
                }
                let p = self.alloc(l);
                if !p.is_null() {
                    p.write_bytes(0, l.size());
                }
                p
            }
        }
        #[inline]
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe {
                let _ = CACHE.try_with(|c| {
                    add(c, -(l.size() as isize));
                    if !Self::small(&l) {
                        System.dealloc(p, l);
                        return;
                    }
                    let k = class(l.size()).max(1);
                    let list = &mut (*c.lists.get())[k];
                    let f = p as *mut Free;
                    *f = Free { next: list.head, pack: null_mut() };
                    list.head = f;
                    list.len += 1;
                    if list.len >= 2 * pack(k) {
                        give(list, k);
                    }
                });
            }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            unsafe {
                let m = Layout::from_size_align_unchecked(n, l.align());
                match (Self::small(&l), Self::small(&m)) {
                    (true, true) if class(l.size()).max(1) == class(n).max(1) => {
                        let _ = CACHE.try_with(|c| add(c, n as isize - l.size() as isize));
                        p
                    }
                    (false, false) => {
                        let _ = CACHE.try_with(|c| add(c, n as isize - l.size() as isize));
                        System.realloc(p, l, n)
                    }
                    _ => {
                        let q = self.alloc(m);
                        if !q.is_null() {
                            std::ptr::copy_nonoverlapping(p, q, l.size().min(n));
                            self.dealloc(p, l);
                        }
                        q
                    }
                }
            }
        }
    }

    #[inline]
    fn add(c: &Cache, d: isize) {
        let v = c.delta.get() + d;
        if v.abs() < BATCH {
            c.delta.set(v);
        } else {
            c.delta.set(0);
            flush(v);
        }
    }

    #[cold]
    fn flush(v: isize) {
        let now = USED.fetch_add(v, Ordering::Relaxed) + v;
        PEAK.fetch_max(now, Ordering::Relaxed);
        if v > 0 && now > LIMIT.load(Ordering::Relaxed) as isize {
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

    #[cfg(test)]
    mod tests {

        /// Блоки разных размеров ходят между потоками, содержимое не портится и не пересекается.
        #[test]
        fn blocks_travel_between_threads() {
            let (tx, rx) = std::sync::mpsc::channel::<Vec<(usize, Vec<u8>)>>();
            let make = |seed: usize| {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    let mut x = seed;
                    for _ in 0..200 {
                        let v: Vec<(usize, Vec<u8>)> = (0..300)
                            .map(|_| {
                                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                                let n = (x >> 33) % 3000;
                                let mut b = vec![(n % 251) as u8; n];
                                // рост и усадка через realloc
                                b.resize(n + n / 3, (n % 251) as u8);
                                b.shrink_to_fit();
                                (n, b)
                            })
                            .collect();
                        tx.send(v).unwrap();
                    }
                })
            };
            let all: Vec<_> = (1..5).map(make).collect();
            drop(tx);
            let mut blocks = 0;
            for v in rx {
                for (n, b) in v {
                    assert_eq!(b.len(), n + n / 3);
                    assert!(b.iter().all(|x| *x == (n % 251) as u8));
                    blocks += 1;
                }
            }
            all.into_iter().for_each(|t| t.join().unwrap());
            assert_eq!(blocks, 4 * 200 * 300);
            assert!(vec![0u8; 1000].iter().all(|x| *x == 0));
        }
    }
}

// журнальная сборка живёт в одной программе с обычной, распределитель у программы один
#[cfg(not(feature = "journal"))]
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
