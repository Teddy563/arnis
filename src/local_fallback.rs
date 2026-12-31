//! Online fallback for the local data files, counted and logged per event.
//!
//! A tile the local file cannot serve (unreadable, or missing where a hole is not certain) is
//! fetched from the source the file replaced, for that tile only; a missing or unopenable file
//! sends that source online for this run. Each event is one stderr line
//! `LOCAL_FALLBACK source=<osm|overture|elevation> tile=<z/x/y|file|area> reason=<..> result=<..>`
//! and, with `ARNIS_FALLBACK_LOG=<path>`, one JSON line appended to that file.
//! `ARNIS_LOCAL_FALLBACK=0` turns the fallback off (a broken local file fails as before).

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Osm,
    Overture,
    Elevation,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::Osm => "osm",
            Source::Overture => "overture",
            Source::Elevation => "elevation",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Online had the data and it was used.
    Ok,
    /// Online has nothing there either.
    Hole,
    /// Online could not be reached or read (offline: not in the cache).
    Failed,
}

impl Outcome {
    fn name(self) -> &'static str {
        match self {
            Outcome::Ok => "online-ok",
            Outcome::Hole => "online-hole",
            Outcome::Failed => "online-failed",
        }
    }
}

/// Events per source (osm, overture, elevation) and outcome (ok, hole, failed).
static COUNTS: [[AtomicUsize; 3]; 3] = [
    [
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
    ],
    [
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
    ],
    [
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
    ],
];

pub fn enabled() -> bool {
    !crate::mini_earth::on()
        && std::env::var("ARNIS_LOCAL_FALLBACK").map_or(true, |v| v.trim() != "0")
}

fn mode() -> &'static str {
    if crate::net::offline() {
        "offline"
    } else if crate::net::prewarm() {
        "prewarm"
    } else {
        "online"
    }
}

/// `z/x/y`.
pub fn zxy(z: u8, x: u32, y: u32) -> String {
    format!("{z}/{x}/{y}")
}

/// Events already logged: a tile asked twice in one run (the elevation canary, then its level)
/// is one fallback.
static LOGGED: std::sync::Mutex<Option<std::collections::HashSet<String>>> =
    std::sync::Mutex::new(None);

/// One fallback: the stderr line, the JSON line and the count, once per source, tile and
/// reason in a run.
pub fn event(source: Source, tile: &str, reason: &str, result: Outcome, detail: &str) {
    let key = format!("{}|{tile}|{reason}", source.name());
    if !LOGGED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default)
        .insert(key)
    {
        return;
    }
    COUNTS[source as usize][result as usize].fetch_add(1, Ordering::Relaxed);
    let detail: String = detail.chars().take(240).collect();
    eprintln!(
        "LOCAL_FALLBACK source={} tile={tile} reason={reason} result={}{}",
        source.name(),
        result.name(),
        if detail.is_empty() {
            String::new()
        } else {
            format!(" detail={detail:?}")
        }
    );
    let Some(path) = std::env::var_os("ARNIS_FALLBACK_LOG").filter(|p| !p.is_empty()) else {
        return;
    };
    let line = serde_json::json!({
        "ts": iso_now(),
        "source": source.name(),
        "tile": tile,
        "reason": reason,
        "result": result.name(),
        "mode": mode(),
        "pid": std::process::id(),
        "detail": detail,
    })
    .to_string()
        + "\n";
    // One write of a short line to an O_APPEND file: lines from parallel jobs never interleave.
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = f.write_all(line.as_bytes());
    }
}

/// `LOCAL_FALLBACK_SUMMARY ...` on stderr when this run had any fallback.
pub fn print_summary() {
    let n = |s: usize, o: usize| COUNTS[s][o].load(Ordering::Relaxed);
    let total: usize = (0..3)
        .flat_map(|s| (0..3).map(move |o| (s, o)))
        .map(|(s, o)| n(s, o))
        .sum();
    if total == 0 {
        return;
    }
    let per = |s: usize| n(s, 0) + n(s, 1) + n(s, 2);
    eprintln!(
        "LOCAL_FALLBACK_SUMMARY events={total} osm={} overture={} elevation={} online-ok={} online-hole={} online-failed={}",
        per(0),
        per(1),
        per(2),
        (0..3).map(|s| n(s, 0)).sum::<usize>(),
        (0..3).map(|s| n(s, 1)).sum::<usize>(),
        (0..3).map(|s| n(s, 2)).sum::<usize>(),
    );
}

/// UTC now as `2026-12-01T17:05:09.123Z`.
fn iso_now() -> String {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = d.as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        d.subsec_millis()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_counted_and_appended_as_json_lines() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("f.jsonl");
        std::env::set_var("ARNIS_FALLBACK_LOG", &log);
        event(
            Source::Overture,
            "14/1/2",
            "tile-unreadable",
            Outcome::Ok,
            "bad zstd",
        );
        event(
            Source::Elevation,
            "file",
            "file-missing",
            Outcome::Failed,
            "",
        );
        std::env::remove_var("ARNIS_FALLBACK_LOG");
        let body = std::fs::read_to_string(&log).unwrap();
        let lines: Vec<serde_json::Value> = body
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["source"], "overture");
        assert_eq!(lines[0]["tile"], "14/1/2");
        assert_eq!(lines[0]["result"], "online-ok");
        assert_eq!(lines[1]["result"], "online-failed");
        assert!(lines[0]["ts"].as_str().unwrap().ends_with('Z'));
        assert!(
            COUNTS[Source::Overture as usize][Outcome::Ok as usize].load(Ordering::Relaxed) >= 1
        );
    }

    #[test]
    fn the_timestamp_is_a_utc_date() {
        let t = iso_now();
        assert_eq!(t.len(), 24, "{t}");
        assert!(t.starts_with("20"), "{t}");
    }
}
