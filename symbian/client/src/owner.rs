// SPDX-License-Identifier: Apache-2.0
//! D4: NEOCLOCK's and NEOCAL's owner work (protocol 1.20; what each measures and clears is
//! `datetime_core::owner`). The work is claimed before anything is touched, done on DTSRV's stores and the app's keys,
//! and reported; a report the shell didn't take is kept exactly as made and sent again ([`Unsent`]), never made again
//! by repeating the work.

use crate::Client;
use datetime_core::owner;
use e32::dprintln;
use neoui_proto::settings_app::owner::Unsent;
use neoui_proto::settings_app::wire::{OwnerReport, OwnerWork, WORK_CLEAR};

/// What an owner asks of the UI server (neoapp's `App`, which this Apache crate doesn't link).
pub trait Shell {
    fn claim(&self, ticket: u32) -> Result<OwnerWork, i32>;
    fn finish(&self, ticket: u32, report: &OwnerReport) -> Result<(), i32>;
    /// Sets key `name` back to its registered default.
    fn reset_key(&self, name: &str) -> Result<(), i32>;
}

/// `AppEvent::OwnerWork` / `AppEvent::ClearTicket` for app `key`: claim `ticket`, do it, report. True when a clear
/// was done (the app reloads or leaves). A ticket whose report waits only sends it again.
pub fn work(
    shell: &impl Shell,
    key: &str,
    ticket: u32,
    unsent: &mut Option<Unsent>,
    utc: i64,
) -> bool {
    if unsent.as_ref().is_some_and(|u| u.ticket == ticket) {
        resend(shell, key, unsent);
        return false;
    }
    resend(shell, key, unsent); // an older one first
    if unsent.is_some() {
        // nothing is claimed while a report waits (the shell times the work out, or wakes it again)
        dprintln!("{}: work {} waits: a report is still unsent", key, ticket);
        return false;
    }
    let w = match shell.claim(ticket) {
        Ok(w) => w,
        Err(e) => {
            dprintln!("{}: work {} not claimed ({})", key, ticket, e);
            return false;
        }
    };
    let clear = w.work == WORK_CLEAR;
    let report = match Client::connect() {
        Ok(dt) if clear => {
            let (stores, keys) = owner::clear_plan(key, w.scope);
            let mut r = if stores == 0 {
                Ok(())
            } else {
                dt.clear(stores)
            };
            for name in keys {
                // every key is tried; the first refusal is the result
                let k = shell.reset_key(name);
                r = r.and(k);
            }
            let after = dt.size(owner::stores(key)).ok();
            owner::cleared(key, w.scope, r, after, utc)
        }
        Ok(dt) => match dt.size(owner::stores(key)) {
            Ok(bytes) => owner::measured(bytes, utc),
            Err(e) => owner::failed(e, utc),
        },
        Err(e) => owner::failed(e, utc),
    };
    dprintln!(
        "{}: work {} ({}) state {} result {}",
        key,
        ticket,
        if clear { "clear" } else { "measure" },
        report.state,
        report.result
    );
    *unsent = Some(Unsent::new(ticket, report));
    resend(shell, key, unsent);
    clear
}

/// Sends the report the shell didn't take yet, exactly as made.
pub fn resend(shell: &impl Shell, key: &str, unsent: &mut Option<Unsent>) {
    if let Some(u) = unsent.take() {
        let r = shell.finish(u.ticket, &u.report);
        if let Err(e) = r {
            dprintln!("{}: report {} not taken ({})", key, u.ticket, e);
        }
        *unsent = u.after(r);
    }
}
