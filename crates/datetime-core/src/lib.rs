// SPDX-License-Identifier: Apache-2.0
//! The Clock and Calendar model shared by NEOCLOCK, NEOCAL and DTSRV (docs datetime.md): pure, no clock or file
//! system, host-tested. Moved from neoui-proto's `clock` (DT0); time zones, world cities, the face text and the
//! small byte codec stay there, because the shell uses them too.
//!
//! | Module | Owns |
//! |---|---|
//! | [`alarm`] | alarms: weekdays, next due, snooze, and their blob |
//! | [`analog`] | the analog face drawn into pixels (dial once, hands each second) |
//! | [`timer`] | the countdown timer's state machine |
//! | [`stopwatch`] | the stopwatch and its laps |
//! | [`plan`] | DTSRV's planner: what rings now and next |
//! | [`ipc`] | dt-ipc 1.0, DTSRV's client-server contract |
//! | [`next`] | the `dtsrv.next` setting: the next alarm and event, for the shell |
//! | [`pages`] | Clock's and Calendar's page numbers for `OPEN` |
//! | [`owner`] | D4: what Clock and Calendar measure and clear as owners of their data |
#![no_std]

extern crate alloc;

pub mod alarm;
pub mod analog;
pub mod ipc;
pub mod next;
pub mod owner;
pub mod pages;
pub mod plan;
pub mod stopwatch;
pub mod timer;
