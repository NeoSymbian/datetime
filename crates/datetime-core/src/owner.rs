// SPDX-License-Identifier: Apache-2.0
//! D4: Clock and Calendar as the owners of their data (protocol 1.20 owner work, docs neoui-shell/protocol.md "Owner
//! work"). The data is DTSRV's stores (`C:\private\e0008003\`) and the app's own settings keys, so the shell can't size
//! or clear it from the app's private folder: Settings → Apps asks the app, which asks DTSRV (dt-ipc `SIZE`, `CLEAR`).
//!
//! | App | Scope bit | Clears | Measures |
//! |---|---|---|---|
//! | `clock` | `CLOCK` | DTSRV's alarms and timer; `clock.stopwatch`, `clock.cities` | `alarms.dat`, `timers.dat`, `rings.dat` |
//! | `calendar` | `CALENDAR` | DTSRV's events and to-dos | `calendar.ics`, `todo.ics` |
//! | both | `PREFERENCES` | the app's other keys (`registry::cleared_with`) | — |

use crate::ipc::mask;
use alloc::vec;
use alloc::vec::Vec;
use neoui_proto::settings::{kerr, registry};
use neoui_proto::settings_app::wire::{DriveUsage, OwnerReport, coverage, scope, state};

/// Clock's keys that are its data (stopwatch and world clocks: scope bit 6), not its preferences.
const CLOCK_DATA_KEYS: [&str; 2] = ["clock.stopwatch", "clock.cities"];
/// C: (DTSRV's stores live there).
const DRIVE_C: u8 = 2;

/// The scope app `key` offers to clear (`clear_scope`); 0 for another app.
#[must_use]
pub fn offered(key: &str) -> u32 {
    match key {
        "clock" => scope::CLOCK | scope::PREFERENCES,
        "calendar" => scope::CALENDAR | scope::PREFERENCES,
        _ => 0,
    }
}

/// DTSRV's stores (`ipc::mask`) that hold app `key`'s data.
#[must_use]
pub fn stores(key: &str) -> u32 {
    match key {
        "clock" => mask::ALARMS | mask::TIMERS | mask::RINGS,
        "calendar" => mask::EVENTS | mask::TODOS,
        _ => 0,
    }
}

/// What clearing `asked` (masked to what `key` offers) empties: DTSRV's stores (`CLEAR` takes no RINGS) and the keys
/// set back to their defaults.
#[must_use]
pub fn clear_plan(key: &str, asked: u32) -> (u32, Vec<&'static str>) {
    let asked = asked & offered(key);
    let data = asked & (scope::CLOCK | scope::CALENDAR) != 0;
    let dt = if data { stores(key) & !mask::RINGS } else { 0 };
    let keys = registry::cleared_with(key)
        .map(|s| s.name)
        .filter(|n| {
            if CLOCK_DATA_KEYS.contains(n) {
                data
            } else {
                asked & scope::PREFERENCES != 0
            }
        })
        .collect();
    (dt, keys)
}

/// A measurement's report: `bytes` of data on C:.
#[must_use]
pub fn measured(bytes: u64, utc: i64) -> OwnerReport {
    OwnerReport {
        state: state::COMMITTED,
        // the keys are the shell's store, which Settings doesn't count per app: the files are all of it
        coverage: coverage::COMPLETE,
        measured_utc: utc,
        drives: vec![DriveUsage {
            drive: DRIVE_C,
            data: Some(bytes),
            ..DriveUsage::default()
        }],
        ..OwnerReport::default()
    }
}

/// A clear's report: committed with what was asked, or `result` (< 0) as a failure. A clear that failed part way
/// says so (`PARTIAL`, nothing committed), and so does one asking for a scope `key` doesn't own (never reported as
/// done). `bytes`: what DTSRV's stores take after it, the app's latest measurement (`None`: not measured, the last
/// one stands).
#[must_use]
pub fn cleared(
    key: &str,
    asked: u32,
    result: Result<(), i32>,
    bytes: Option<u64>,
    utc: i64,
) -> OwnerReport {
    let owned = if asked & !offered(key) == 0 {
        Ok(())
    } else {
        Err(kerr::NOT_SUPPORTED)
    };
    let (state, committed_scope, result) = match result.and(owned) {
        Ok(()) => (state::COMMITTED, asked, 0),
        Err(e) => (state::PARTIAL, 0, e.min(-1)),
    };
    let size = bytes.map_or_else(OwnerReport::default, |b| measured(b, utc));
    OwnerReport {
        state,
        committed_scope,
        result,
        measured_utc: utc,
        ..size
    }
}

/// A report for work that couldn't start (DTSRV not there).
#[must_use]
pub fn failed(e: i32, utc: i64) -> OwnerReport {
    OwnerReport {
        state: state::FAILED,
        result: e.min(-1),
        coverage: coverage::FAILED,
        measured_utc: utc,
        ..OwnerReport::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clear_takes_only_what_was_asked() {
        let (dt, keys) = clear_plan("clock", scope::CLOCK);
        assert_eq!(
            dt,
            mask::ALARMS | mask::TIMERS,
            "rings are no store to empty"
        );
        assert_eq!(keys, ["clock.cities", "clock.stopwatch"]);
        let (dt, keys) = clear_plan("clock", scope::PREFERENCES);
        assert_eq!(dt, 0);
        assert!(keys.contains(&"clock.snooze") && !keys.contains(&"clock.cities"));
        assert!(!keys.contains(&"clock.24h"), "Date & time's");
        let (dt, keys) = clear_plan("calendar", scope::CALENDAR | scope::CLOCK);
        assert_eq!(
            (dt, keys.len()),
            (mask::EVENTS | mask::TODOS, 0),
            "Clock's bit isn't Calendar's"
        );
        assert_eq!(clear_plan("files", scope::ALL), (0, Vec::new()));
        assert_eq!(offered("files"), 0);
    }

    #[test]
    fn reports_go_on_the_wire() {
        for r in [
            measured(1234, 1_794_814_200),
            cleared("clock", scope::CLOCK, Ok(()), Some(80), 1_794_814_200),
            cleared("clock", scope::CLOCK, Err(-26), None, 1_794_814_200),
            failed(-1, 1_794_814_200),
        ] {
            assert_eq!(OwnerReport::decode(&r.encode()), Some(r.clone()));
        }
    }

    #[test]
    fn a_clear_reports_what_it_did_and_the_size_after() {
        let r = cleared("calendar", scope::CALENDAR, Ok(()), Some(80), 0);
        assert_eq!(
            (r.state, r.committed_scope),
            (state::COMMITTED, scope::CALENDAR)
        );
        assert_eq!(
            (r.coverage, r.drives[0].data),
            (coverage::COMPLETE, Some(80)),
            "the size after the clear"
        );
        let r = cleared("calendar", scope::CALENDAR, Err(-26), None, 0);
        assert_eq!(
            (r.state, r.committed_scope, r.result),
            (state::PARTIAL, 0, -26)
        );
        assert_eq!(
            (r.coverage, r.drives.len()),
            (coverage::UNKNOWN, 0),
            "not measured: the last measurement stands"
        );
        // a scope Calendar doesn't own is never reported as cleared
        let r = cleared("calendar", scope::CALENDAR | scope::CLOCK, Ok(()), None, 0);
        assert_eq!(
            (r.state, r.committed_scope, r.result),
            (state::PARTIAL, 0, kerr::NOT_SUPPORTED)
        );
    }
}
