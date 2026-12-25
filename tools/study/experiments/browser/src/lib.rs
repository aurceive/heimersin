//! Проба: бой и спуск ананке без файлов, потоков и часов — одинаково в браузере и обычной программой.
use ananke::search::beam::Team;
use ananke::search::measure::Measure;
use ananke::search::polish::Polish;

/// DPS на проверочных раскладах `from..from + n` из 300.
pub fn score(src: &str, from: usize, n: usize) -> Vec<f64> {
    let m = Measure::new(14400, 6).energy(480, 720, 1, 1).check(300);
    let m = Measure { rolls: m.rolls[from..from + n].to_vec(), ..m };
    m.roots(&m.fight(src).expect("fight")).into_iter().map(|g| m.outcome(g).map_or(f64::NAN, |o| o.value)).collect()
}

/// Спуск правками всех кругов до вершины, без случайности и без часов: ответ один и тот же везде.
pub fn descend(src: &str, seed: u64) -> (f64, String) {
    let m = Measure::new(14400, 6);
    let (team, start) = Team::new(&m, src, 6, false, true);
    let mut p = Polish::new(&m, &team, &[(0, 1.0)]);
    p.drop = 0.005;
    let mut r = p.read(&start).expect("actions");
    // другая цепочка — другое начало: `seed` действий убрано
    let mut x = seed;
    for _ in 0..seed {
        x = ananke::sim::data::mix(x + 1);
        let c = (x % 6) as usize;
        if r[c].len() > 6 {
            let k = ((x >> 20) % r[c].len() as u64) as usize;
            let old = r.clone();
            r[c].remove(k);
            if p.value(&r).is_none() { r = old; }
        }
    }
    let (d, x) = p.descend(&r, false, 0, &|| false, &|_, _| ()).expect("start");
    (d, p.write(&x).join("\n"))
}

#[cfg(target_arch = "wasm32")]
mod web {
    static mut OUT: Vec<u8> = Vec::new();
    #[unsafe(no_mangle)]
    pub extern "C" fn room(n: usize) -> *mut u8 {
        Box::leak(vec![0u8; n].into_boxed_slice()).as_mut_ptr()
    }
    fn src<'a>(p: *const u8, n: usize) -> &'a str {
        std::str::from_utf8(unsafe { std::slice::from_raw_parts(p, n) }).unwrap()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn score(p: *const u8, len: usize, from: usize, n: usize, out: *mut f64) {
        let v = super::score(src(p, len), from, n);
        unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, n) };
    }
    #[unsafe(no_mangle)]
    #[allow(static_mut_refs)]
    pub extern "C" fn descend(p: *const u8, len: usize, seed: u32) -> f64 {
        let (d, t) = super::descend(src(p, len), seed as u64);
        unsafe { OUT = t.into_bytes() };
        d
    }
    #[unsafe(no_mangle)]
    #[allow(static_mut_refs)]
    pub extern "C" fn text() -> *const u8 { unsafe { OUT.as_ptr() } }
    #[unsafe(no_mangle)]
    #[allow(static_mut_refs)]
    pub extern "C" fn text_len() -> usize { unsafe { OUT.len() } }
}
