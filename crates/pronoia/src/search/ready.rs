//! Действие по готовности в записи круга: `flins attack:1, burst?` вместо
//! `flins attack:1; if .flins.burst.ready { flins burst; }`.
//!
//! Короткой записью пользуются программы, которые меняют круги по действиям; в файлах ротаций стоит
//! обычный gcsl, поэтому их понимает и gcsim.
//!
//! `burst?1` waits up to a second for the burst first, `burst?20f` up to 20 frames: the character comes out and waits.
//! A condition can wait too: `if .flins.burst.ready?1 { … } else { … }`.

/// A statement of a line: a command up to `;`, or a block with what stands before its `{`.
enum Part<'a> {
    Cmd(&'a str),
    Block(&'a str, &'a str),
}

/// The statements of a line; braces may be nested. `None`: the braces do not match.
fn parts(line: &str) -> Option<Vec<Part<'_>>> {
    let (mut out, mut depth, mut from, mut open) = (vec![], 0usize, 0, 0);
    for (i, c) in line.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    open = i;
                }
                depth += 1;
            }
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    out.push(Part::Block(line[from..open].trim(), line[open + 1..i].trim()));
                    from = i + 1;
                }
            }
            ';' if depth == 0 => {
                out.push(Part::Cmd(line[from..i].trim()));
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(Part::Cmd(line[from..].trim()));
    out.retain(|p| !matches!(p, Part::Cmd("")));
    (depth == 0).then_some(out)
}

/// `burst?1` → `burst` and how many frames it waits, 0 for `burst?`; `None` if it is not an action by readiness.
pub fn soft(a: &str) -> Option<(&str, u32)> {
    let (what, time) = a.split_once('?')?;
    let f = match time.strip_suffix('f') {
        _ if time.is_empty() => return Some((what, 0)),
        Some(f) => f.parse().ok()?,
        None if time.contains(|c: char| c != '.' && !c.is_ascii_digit()) => return None,
        None => (time.parse::<f64>().ok()? * 60.0).round() as u32,
    };
    (1..=3600).contains(&f).then_some((what, f))
}

/// What stands before `if .who.kind.ready` to wait for it, at most `f` frames.
fn wait(who: &str, kind: &str, f: u32) -> String {
    let ready = format!(".{who}.{kind}.ready");
    format!("if !{ready} {{ {who} swap; let limit = f() + {f}; while !{ready} && f() < limit {{ wait(1); }} }}")
}

/// The statement that [`wait`] has written: whose, for what, how many frames.
fn waited<'a>(head: &'a str, body: &str) -> Option<(&'a str, &'a str, u32)> {
    let (who, kind) = head.strip_prefix("if !.")?.strip_suffix(".ready")?.split_once('.')?;
    let f = body.split_once("f() + ")?.1.split(';').next()?.trim().parse().ok()?;
    let bare = |s: &str| s.split_whitespace().collect::<String>();
    (bare(&format!("{head}{{{body}}}")) == bare(&wait(who, kind, f))).then_some((who, kind, f))
}

/// The wait after `?`: seconds, or frames if it is not a whole number of tenths of a second.
fn length(f: u32) -> String {
    if f % 6 == 0 { format!("{}", f as f64 / 60.0) } else { format!("{f}f") }
}

/// Короткая запись → gcsl. Works inside conditions and loops too.
pub fn unfold(line: &str) -> String {
    if !line.contains('?') {
        return line.to_string();
    }
    let Some(list) = parts(line) else { return line.to_string() };
    let mut out: Vec<String> = vec![];
    for part in list {
        let cmd = match part {
            Part::Cmd(c) => c,
            Part::Block(head, body) => {
                let body = unfold(body);
                let end = if body.is_empty() || body.ends_with([';', '}']) { "" } else { ";" };
                let mut head = head;
                if let Some((gate, f)) = soft(head)
                    && let Some((who, kind)) = gate.strip_prefix("if .").and_then(|g| g.strip_suffix(".ready")).and_then(|g| g.split_once('.'))
                {
                    if f > 0 {
                        out.push(wait(who, kind, f));
                    }
                    head = gate;
                }
                out.push(format!("{head} {{ {body}{end} }}"));
                continue;
            }
        };
        let Some((who, acts)) = cmd.split_once(' ').filter(|c| c.1.contains('?')) else {
            out.push(format!("{cmd};"));
            continue;
        };
        let mut plain: Vec<&str> = vec![];
        for a in acts.split(',').map(str::trim) {
            let Some((what, f)) = soft(a) else {
                plain.push(a);
                continue;
            };
            if !plain.is_empty() {
                out.push(format!("{who} {};", plain.join(", ")));
                plain.clear();
            }
            let kind = what.split('[').next().unwrap();
            if f > 0 {
                out.push(wait(who, kind, f));
            }
            out.push(format!("if .{who}.{kind}.ready {{ {who} {what}; }}"));
        }
        if !plain.is_empty() {
            out.push(format!("{who} {};", plain.join(", ")));
        }
    }
    out.join(" ")
}

/// gcsl → короткая запись. Другие условия остаются как есть, but what is inside them is shortened too.
pub fn fold(line: &str) -> String {
    let Some(list) = parts(line) else { return line.to_string() };
    // each statement, and whether it is a block, which needs no `;` after it
    let mut out: Vec<(String, bool)> = vec![];
    let mut last: Option<String> = None; // whose turn the last statement is
    let mut time = String::new(); // how long the next condition waits
    for (i, part) in list.iter().enumerate() {
        let cmd = match part {
            Part::Cmd(c) => c.to_string(),
            Part::Block(head, body) => {
                if let Some((who, kind, f)) = waited(head, body)
                    && matches!(list.get(i + 1), Some(Part::Block(h, _)) if *h == format!("if .{who}.{kind}.ready"))
                {
                    time = length(f);
                    continue;
                }
                let time = std::mem::take(&mut time);
                let one = || {
                    let (who, kind) = head.strip_prefix("if .")?.strip_suffix(".ready")?.split_once('.')?;
                    let what = body.trim_end_matches(';').strip_prefix(who)?.strip_prefix(' ')?.trim();
                    (what.split('[').next() == Some(kind) && !what.contains([',', ';', '?', '{'])).then(|| format!("{who} {what}?{time}"))
                };
                let forked = matches!(list.get(i + 1), Some(Part::Block(h, _)) if h.starts_with("else"));
                match one().filter(|_| !forked) {
                    Some(c) => c,
                    None => {
                        let body = fold(body);
                        let end = if body.is_empty() || body.ends_with('}') { "" } else { ";" };
                        let q = if time.is_empty() { "" } else { "?" };
                        out.push((format!("{head}{q}{time} {{ {body}{end} }}"), true));
                        last = None;
                        continue;
                    }
                }
            }
        };
        let (who, acts) = cmd.split_once(' ').unwrap_or((&cmd, ""));
        // only turns are joined, not `let x = 1` and the like
        let turn = who.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && acts.starts_with(|c: char| c.is_ascii_alphabetic()) && !matches!(who, "let" | "fn" | "return" | "active");
        if turn && last.as_deref() == Some(who) {
            out.last_mut().unwrap().0 += &format!(", {acts}");
        } else {
            last = turn.then(|| who.to_string());
            out.push((cmd, false));
        }
    }
    let n = out.len();
    out.iter().enumerate().map(|(i, (s, block))| if *block || i + 1 == n { s.clone() } else { format!("{s};") }).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let short = "ineffa skill, burst?; flins skill, attack:1, burst?, attack:4, dash";
        let long = "ineffa skill; if .ineffa.burst.ready { ineffa burst; } flins skill, attack:1; if .flins.burst.ready { flins burst; } flins attack:4, dash;";
        assert_eq!(unfold(short), long);
        assert_eq!(fold(long), short);
        assert_eq!(fold("a skill; b burst;"), "a skill; b burst");
        assert_eq!(unfold("a skill; b burst"), "a skill; b burst");
        assert_eq!(fold("wait(5); a skill"), "wait(5); a skill");
        let other = "if .a.burst.ready && x { a burst; } b skill;";
        assert_eq!(fold(other), "if .a.burst.ready && x { a burst; } b skill");
    }

    #[test]
    fn waits() {
        let gcsl = |w: &str, k: &str, f: u32| format!("if !.{w}.{k}.ready {{ {w} swap; let limit = f() + {f}; while !.{w}.{k}.ready && f() < limit {{ wait(1); }} }}");
        let short = "a skill, burst?1, dash; b skill[hold=1]?20f; if .a.burst.ready?1.5 { a burst; } else { a attack:3; }";
        let long = format!(
            "a skill; {} if .a.burst.ready {{ a burst; }} a dash; {} if .b.skill.ready {{ b skill[hold=1]; }} {} if .a.burst.ready {{ a burst; }} else {{ a attack:3; }}",
            gcsl("a", "burst", 60),
            gcsl("b", "skill", 20),
            gcsl("a", "burst", 90)
        );
        assert_eq!(unfold(short), long);
        assert_eq!(fold(&long), short);
        assert_eq!(fold("if !.a.burst.ready { a swap; }"), "if !.a.burst.ready { a swap; }");
        assert_eq!([soft("burst"), soft("burst?1x"), soft("burst?0"), soft("burst?.5")], [None, None, None, Some(("burst", 30))]);
    }

    #[test]
    fn inside_conditions() {
        let long = "a skill; while .a.skill.cd > 0 { wait(1); } if .a.skill.cd == 0 { a skill; if .b.burst.ready { b burst; } b dash; } else { if .a.burst.ready { a burst; } else { wait(1); } }";
        let short = "a skill; while .a.skill.cd > 0 { wait(1); } if .a.skill.cd == 0 { a skill; b burst?, dash; } else { if .a.burst.ready { a burst; } else { wait(1); } }";
        assert_eq!(fold(long), short);
        assert_eq!(unfold(short), long);
        assert_eq!(fold("let x = 1; let y = 2; x = 3; x = 4"), "let x = 1; let y = 2; x = 3; x = 4");
        assert_eq!(fold("while 1 {"), "while 1 {");
    }
}
