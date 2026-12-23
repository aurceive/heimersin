//! Действие по готовности в записи круга: `flins attack:1, burst?` вместо
//! `flins attack:1; if .flins.burst.ready { flins burst; }`.
//!
//! Короткой записью пользуются программы, которые меняют круги по действиям; в файлах ротаций стоит
//! обычный gcsl, поэтому их понимает и gcsim.

/// Короткая запись → gcsl.
pub fn unfold(line: &str) -> String {
    if !line.contains('?') {
        return line.to_string();
    }
    let mut out: Vec<String> = vec![];
    for cmd in line.split(';').map(str::trim).filter(|c| !c.is_empty()) {
        let Some((who, acts)) = cmd.split_once(' ').filter(|c| c.1.contains('?')) else {
            out.push(format!("{cmd};"));
            continue;
        };
        let mut plain: Vec<&str> = vec![];
        for a in acts.split(',').map(str::trim) {
            let Some(what) = a.strip_suffix('?') else {
                plain.push(a);
                continue;
            };
            if !plain.is_empty() {
                out.push(format!("{who} {};", plain.join(", ")));
                plain.clear();
            }
            let kind = what.split('[').next().unwrap();
            out.push(format!("if .{who}.{kind}.ready {{ {who} {what}; }}"));
        }
        if !plain.is_empty() {
            out.push(format!("{who} {};", plain.join(", ")));
        }
    }
    out.join(" ")
}

/// gcsl → короткая запись. Другие условия остаются как есть.
pub fn fold(line: &str) -> String {
    let mut out: Vec<(String, String)> = vec![];
    let mut rest = line.trim();
    while !rest.is_empty() {
        let (cmd, tail) = match rest.strip_prefix("if .").and_then(|r| r.split_once('}')) {
            Some((cond, tail)) => {
                let one = || {
                    let (head, body) = cond.split_once('{')?;
                    let (who, kind) = head.trim().strip_suffix(".ready")?.split_once('.')?;
                    let what = body.trim().trim_end_matches(';').strip_prefix(who)?.trim();
                    (what.split('[').next() == Some(kind) && !what.contains([',', ';'])).then(|| format!("{who} {what}?"))
                };
                let Some(cmd) = one() else { return line.to_string() };
                (cmd, tail)
            }
            None => rest.split_once(';').map_or((rest.to_string(), ""), |(c, t)| (c.trim().to_string(), t)),
        };
        rest = tail.trim_start().trim_start_matches(';').trim_start();
        let (who, acts) = cmd.split_once(' ').unwrap_or((&cmd, ""));
        match out.last_mut() {
            Some((w, a)) if w == who && !acts.is_empty() => *a += &format!(", {acts}"),
            _ if !cmd.is_empty() => out.push((who.to_string(), acts.to_string())),
            _ => {}
        }
    }
    out.iter().map(|(w, a)| format!("{w} {a}").trim_end().to_string()).collect::<Vec<_>>().join("; ")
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
        assert_eq!(fold(other), other);
    }
}
