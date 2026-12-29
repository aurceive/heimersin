//! Сборки по KQMS: разбор конфига user, пределы роллов, запись обратно.

use pronoia::build::{Art, TeamConfig};
use pronoia::kqms::{CIRCLET, SANDS, SUBS};

const USER: &str = include_str!("../../ananke/tests/fight/user.txt");

#[test]
fn user_builds_parse_and_write_back() {
    let (sq, arts) = TeamConfig::parse(USER).unwrap();
    let names: Vec<&str> = sq.at.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(names, ["tsaritsa", "yae", "danica", "odette"]);
    assert_eq!(arts[0].show(), "atk%/atk%/cd atk%+1 er+2 cr+9 cd+8");
    assert_eq!(arts[2].show(), "atk%/atk%/atk% atk%+4 er+10 cr+4 cd+2");
    // записанное читается в ту же сборку
    let (_, again) = TeamConfig::parse(&sq.text(&arts)).unwrap();
    assert_eq!(again, arts);
}

#[test]
fn caps_follow_main_stats() {
    let (_, arts) = TeamConfig::parse(USER).unwrap();
    let a = arts[0];
    let cap = |a: &Art, k: &str| a.cap(SUBS.iter().position(|s| s.0 == k).unwrap());
    // атк% — основной у песков и кубка, кш — нигде, кр — у короны; hp и atk — у цветка и пера
    assert_eq!(cap(&a, "atk%"), 6);
    assert_eq!(cap(&a, "cr"), 10);
    assert_eq!(cap(&a, "cd"), 8);
    assert_eq!(cap(&a, "hp"), 8);
    assert_eq!(cap(&a, "atk"), 8);
    let crit = Art { circlet: CIRCLET.iter().position(|&x| x == "cr").unwrap() as u8, ..a };
    assert!(!crit.valid(), "9 свободных в кш при короне кш — больше предела 8");
    let er = Art { sands: SANDS.iter().position(|&x| x == "er").unwrap() as u8, ..a };
    assert!(er.valid());
}
