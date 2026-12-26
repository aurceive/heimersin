//! Бои отряда пользователя (Анастасия, Яэ, Даника, Одетта) против gcsim: след событий
//! (действия, удары с уроном, энергия, частицы, ауры, реакции, смены) должен совпасть побайтно.
//!
//! Конфиги — tests/fight/*.txt, эталоны `*-gcsim.jsonl` строит tests/fight/make.sh.

use ananke::sim::Flags;
use ananke::sim::trace::{trace_config, trace_config_rand, trace_config_with};

fn check(name: &str, cfg: &str, reference: &str) {
    compare(name, trace_config(cfg), reference);
}

fn compare(name: &str, (lines, res): (Vec<String>, Result<(), String>), reference: &str) {
    let want: Vec<&str> = reference.lines().filter(|l| !l.is_empty()).collect();
    if let Some(i) = (0..want.len().max(lines.len())).find(|&i| want.get(i).copied() != lines.get(i).map(|s| s.as_str())) {
        panic!(
            "{name}: line {} differs (gcsim {} lines, ananke {}, result {res:?})\n  gcsim:  {}\n  ananke: {}",
            i + 1,
            want.len(),
            lines.len(),
            want.get(i).unwrap_or(&"<none>"),
            lines.get(i).map(|s| s.as_str()).unwrap_or("<none>"),
        );
    }
    assert!(res.is_ok(), "{name}: {res:?}");
}

#[test]
fn user_rotation() {
    check("user", include_str!("fight/user.txt"), include_str!("fight/user-gcsim.jsonl"));
}

#[test]
fn love_blessing_rotation() {
    check("love", include_str!("fight/love.txt"), include_str!("fight/love-gcsim.jsonl"));
}

#[test]
fn honor_blessing_rotation() {
    check("honor", include_str!("fight/honor.txt"), include_str!("fight/honor-gcsim.jsonl"));
}

/// Кадры живой игры (реестр А23, А24): серия в чести, оба взрыва, долгий навык, корона, «Рок», «Триумф», рывок. Эталон —
/// gcsim с правкой fight/anastasya-live.patch.
#[test]
fn anastasya_live_frames() {
    let flags = Flags { mean_crit: true, expected_hit_energy: true, anastasya_live: true, ..Flags::default() };
    compare("honor-live", trace_config_with(include_str!("fight/honor.txt"), flags.clone()), include_str!("fight/honor-live-gcsim.jsonl"));
    compare("love-live", trace_config_with(include_str!("fight/love.txt"), flags), include_str!("fight/love-live-gcsim.jsonl"));
}

/// Причуды языка: return внутри цикла, switch с fallthrough и continue, замыкания, рекурсия,
/// пропуск ошибки в post у for, && и || без короткого замыкания, wait и delay.
#[test]
fn language_quirks() {
    check("lang", include_str!("fight/lang.txt"), include_str!("fight/lang-gcsim.jsonl"));
}

/// Сотни окружений и замыканий в цикле с ожиданием на каждом шаге.
#[test]
fn many_environments() {
    check("gc", include_str!("fight/gc.txt"), include_str!("fight/gc-gcsim.jsonl"));
}

/// Сет «epochaladvent» и оружие `wintersheavyheart`: искры копятся, тают на поле и живут вне поля.
#[test]
fn epochal_set_and_winters_heavy_heart() {
    check("epochal", include_str!("fight/epochal.txt"), include_str!("fight/epochal-gcsim.jsonl"));
}

/// Отряд Варки: ротация из базы KQM и бой, где есть все остальные действия четырёх героев.
#[test]
fn varka_squad() {
    check("varka", include_str!("fight/varka.txt"), include_str!("fight/varka-gcsim.jsonl"));
    check("varka-moves", include_str!("fight/varka-moves.txt"), include_str!("fight/varka-moves-gcsim.jsonl"));
}

/// Отряд Флинса. Частицы, лишний удар лунного заряда и криты вкладов случайны, поэтому в обоих
/// симуляторах любой бросок равен одному числу.
#[test]
fn flins_squad() {
    let (a, b) = (include_str!("fight/flins.txt"), include_str!("fight/flins-moves.txt"));
    compare("flins 0.5", trace_config_rand(a, 0.5), include_str!("fight/flins-rand0.5-gcsim.jsonl"));
    compare("flins 0.95", trace_config_rand(a, 0.95), include_str!("fight/flins-rand0.95-gcsim.jsonl"));
    compare("flins-moves 0.05", trace_config_rand(b, 0.05), include_str!("fight/flins-moves-rand0.05-gcsim.jsonl"));
    compare("flins-moves 0.95", trace_config_rand(b, 0.95), include_str!("fight/flins-moves-rand0.95-gcsim.jsonl"));
}

/// «Церемониальные мемуары» у Сахарозы: при броске 0,05 навык сбрасывается, при 0,95 — нет.
#[test]
fn sacrificial_catalyst() {
    let a = include_str!("fight/flins-sac.txt");
    compare("sacrificial 0.05", trace_config_rand(a, 0.05), include_str!("fight/flins-sac-rand0.05-gcsim.jsonl"));
    compare("sacrificial 0.95", trace_config_rand(a, 0.95), include_str!("fight/flins-sac-rand0.95-gcsim.jsonl"));
}

/// «Лопата старателя» у Флинса и Инеффы: прибавка к лунному заряду.
#[test]
fn prospectors_shovel() {
    let a = include_str!("fight/flins-shovel.txt");
    compare("shovel 0.05", trace_config_rand(a, 0.05), include_str!("fight/flins-shovel-rand0.05-gcsim.jsonl"));
}

/// Без энергии: пустой старт (`start_energy=0`), врагам нечего дать, взрывы по готовности. И «Фавоний» у Прюн:
/// при броске 0,05 он срабатывает, при 0,5 критов нет.
#[test]
fn no_energy_and_favonius() {
    let a = include_str!("fight/varka-favonius.txt");
    compare("favonius 0.5", trace_config_rand(a, 0.5), include_str!("fight/varka-favonius-rand0.5-gcsim.jsonl"));
    compare("favonius 0.05", trace_config_rand(a, 0.05), include_str!("fight/varka-favonius-rand0.05-gcsim.jsonl"));
}

/// Сандроне: луч заряженной атаки меняет длину на ходу, навык тратит расшифровку.
#[test]
fn sandrone_squad() {
    check("sandrone", include_str!("fight/sandrone.txt"), include_str!("fight/sandrone-gcsim.jsonl"));
    check("sandrone-moves", include_str!("fight/sandrone-moves.txt"), include_str!("fight/sandrone-moves-gcsim.jsonl"));
}

/// Митя, Одетта, Валерий, Сахароза: звёздная проводимость и звёздное рассеивание с вихрем, призмы Мити, порыв
/// Валерия. Криты рассеивания и тройки взрыва Валерия случайны — бросок постоянный.
#[test]
fn mitya_squad() {
    let (main, moves) = (include_str!("fight/mitya.txt"), include_str!("fight/mitya-moves.txt"));
    compare("mitya 0.5", trace_config_rand(main, 0.5), include_str!("fight/mitya-rand0.5-gcsim.jsonl"));
    compare("mitya 0.95", trace_config_rand(main, 0.95), include_str!("fight/mitya-rand0.95-gcsim.jsonl"));
    compare("mitya-moves 0.05", trace_config_rand(moves, 0.05), include_str!("fight/mitya-moves-rand0.05-gcsim.jsonl"));
    compare("mitya-moves 0.5", trace_config_rand(moves, 0.5), include_str!("fight/mitya-moves-rand0.5-gcsim.jsonl"));
}

/// Мидзуки с2, Одетта, крио-Люмин с6, Фарузан с6: сон, закуски, звёздная заряженная атака, вихри Фарузан.
#[test]
fn mizuki_squad() {
    let (main, moves) = (include_str!("fight/mizuki.txt"), include_str!("fight/mizuki-moves.txt"));
    compare("mizuki 0.5", trace_config_rand(main, 0.5), include_str!("fight/mizuki-rand0.5-gcsim.jsonl"));
    compare("mizuki 0.95", trace_config_rand(main, 0.95), include_str!("fight/mizuki-rand0.95-gcsim.jsonl"));
    compare("mizuki-moves 0.05", trace_config_rand(moves, 0.05), include_str!("fight/mizuki-moves-rand0.05-gcsim.jsonl"));
    compare("mizuki-moves 0.95", trace_config_rand(moves, 0.95), include_str!("fight/mizuki-moves-rand0.95-gcsim.jsonl"));
}

/// «Морозный рассвет», «Песнь странника» и «Церемония» на отряде Мити.
#[test]
fn dawning_frost_widsith_and_noblesse() {
    let cfg = include_str!("fight/mitya-gear.txt");
    compare("mitya-gear 0.5", trace_config_rand(cfg, 0.5), include_str!("fight/mitya-gear-rand0.5-gcsim.jsonl"));
    compare("mitya-gear 0.05", trace_config_rand(cfg, 0.05), include_str!("fight/mitya-gear-rand0.05-gcsim.jsonl"));
}

/// «Клинок озарения» у Путешественницы и «Новый побег» у Одетты.
#[test]
fn traveler_blade_and_new_bough() {
    let cfg = include_str!("fight/mizuki-gear.txt");
    compare("mizuki-gear 0.5", trace_config_rand(cfg, 0.5), include_str!("fight/mizuki-gear-rand0.5-gcsim.jsonl"));
}

/// Валерий со всеми созвездиями.
#[test]
fn valeriy_c6() {
    let cfg = include_str!("fight/valeriy-c6.txt");
    compare("valeriy-c6 0.5", trace_config_rand(cfg, 0.5), include_str!("fight/valeriy-c6-rand0.5-gcsim.jsonl"));
    compare("valeriy-c6 0.05", trace_config_rand(cfg, 0.05), include_str!("fight/valeriy-c6-rand0.05-gcsim.jsonl"));
}

/// Алёша без созвездий и со всеми.
#[test]
fn alyosha() {
    compare("alyosha 0.95", trace_config_rand(include_str!("fight/alyosha.txt"), 0.95), include_str!("fight/alyosha-rand0.95-gcsim.jsonl"));
    compare("alyosha-c6 0.5", trace_config_rand(include_str!("fight/alyosha-c6.txt"), 0.5), include_str!("fight/alyosha-c6-rand0.5-gcsim.jsonl"));
}
