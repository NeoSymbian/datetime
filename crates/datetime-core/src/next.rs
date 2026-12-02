// SPDX-License-Identifier: Apache-2.0
//! The `dtsrv.next` setting (and NEXT's reply): the next alarm and the next event, which the shell's home widget, the
//! status bar and the agenda card show. DTSRV writes it whenever it changes; neoui-proto decodes the same layout.
//!
//! Layout (wire format 1): `i64 alarm_at, str alarm_label, i64 event_at, str event_title, u32 event_colour, u8
//! event_all_day`; times are Unix UTC seconds, 0 = none.

use crate::alarm::{DAY_NAMES, format_hm};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use neoui_proto::clock::wire::{Corrupt, Reader, Writer};
use neoui_proto::widget::{Body, Content};

const VERSION: u8 = 1;

/// What rings next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Next {
    /// Unix UTC seconds; 0 = no alarm on.
    pub alarm_at: i64,
    /// "" = no label.
    pub alarm_label: String,
    /// Unix UTC seconds; 0 = no event ahead.
    pub event_at: i64,
    pub event_title: String,
    /// 0xRRGGBB, the event's calendar colour.
    pub event_colour: u32,
    pub event_all_day: bool,
}

impl Next {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(VERSION);
        w.i64(self.alarm_at)
            .str(&self.alarm_label)
            .i64(self.event_at)
            .str(&self.event_title)
            .u32(self.event_colour)
            .u8(u8::from(self.event_all_day));
        w.finish()
    }

    /// # Errors
    /// [`Corrupt`] for a damaged blob or another version.
    pub fn decode(b: &[u8]) -> Result<Self, Corrupt> {
        let mut r = Reader::new(b, VERSION)?;
        let next = Self {
            alarm_at: r.i64()?,
            alarm_label: r.str()?,
            event_at: r.i64()?,
            event_title: r.str()?,
            event_colour: r.u32()?,
            event_all_day: match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err(Corrupt),
            },
        };
        r.end()?;
        Ok(next)
    }
}

/// The home widget `clock.next`'s name (`neoui_proto::widget::CATALOGUE`).
pub const WIDGET: &str = "next";

/// "Wed 07:30": `at` (Unix UTC seconds) in the zone `offset` seconds east of UTC. A weekday, never "today": the
/// widget keeps its content after the day turns, until Clock runs again.
fn when(at: i64, offset: i32, h24: bool, time: bool) -> String {
    let local = at + i64::from(offset);
    let (day, secs) = (local.div_euclid(86_400), local.rem_euclid(86_400));
    // 1970-01-01 was a Thursday; DAY_NAMES starts on Monday
    let name = DAY_NAMES[(day + 3).rem_euclid(7) as usize];
    if !time {
        return name.into();
    }
    // under 24 and 60
    let hm = format_hm((secs / 3600) as u8, (secs / 60 % 60) as u8, h24);
    format!("{name} {hm}")
}

impl Next {
    /// The home widget `clock.next` (Text): the next alarm as its title ("Wed 07:30", "No alarm") with its label, then
    /// the next event ("Thu 10:00 · Standup"). A tap opens Clock's Alarms.
    #[must_use]
    pub fn widget(&self, offset: i32, h24: bool) -> Content {
        let mut lines = Vec::new();
        let title = if self.alarm_at == 0 {
            "No alarm".into()
        } else {
            if !self.alarm_label.is_empty() {
                lines.push(self.alarm_label.clone());
            }
            when(self.alarm_at, offset, h24, true)
        };
        if self.event_at != 0 {
            let at = when(self.event_at, offset, h24, !self.event_all_day);
            lines.push(format!("{at} · {}", self.event_title));
        }
        Content {
            name: WIDGET.into(),
            page: crate::pages::clock::ALARMS,
            body: Body::Text {
                icon: 0,
                title,
                lines,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    #[test]
    fn the_blob_is_pinned_and_round_trips() {
        let n = Next {
            alarm_at: 1_794_814_200, // 2026-11-16 07:30 UTC
            alarm_label: "Gym".into(),
            event_at: 0,
            event_title: String::new(),
            event_colour: 0x3D7EFF,
            event_all_day: false,
        };
        let b = n.encode();
        let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
        // neoui-proto's decoder is tested against these bytes
        assert_eq!(
            hex,
            "01f8b0fa6a000000000347796d000000000000000000ff7e3d0000"
        );
        assert_eq!(Next::decode(&b), Ok(n));
        assert_eq!(Next::decode(&b[..b.len() - 1]), Err(Corrupt));
        assert_eq!(Next::decode(&Next::default().encode()), Ok(Next::default()));
    }

    #[test]
    fn the_home_widget_names_the_next_alarm_and_event() {
        // Monday 16 November 2026 07:30 UTC
        let alarm = 1_794_814_200;
        let n = Next {
            alarm_at: alarm,
            alarm_label: "Gym".into(),
            event_at: alarm + 3 * 86_400 + 3600,
            event_title: "Standup".into(),
            ..Next::default()
        };
        let c = n.widget(4 * 3600, true);
        assert_eq!(
            (c.name.as_str(), c.page),
            (WIDGET, crate::pages::clock::ALARMS)
        );
        let Body::Text { title, lines, .. } = &c.body else {
            panic!("a Text widget")
        };
        assert_eq!(title, "Mon 11:30");
        assert_eq!(lines, &["Gym", "Thu 12:30 · Standup"]);
        assert!(c.fits("clock").is_ok(), "the catalogue's template");
        assert_eq!(Content::decode(&c.encode()), Some(c));

        let n = Next {
            event_at: alarm,
            event_title: "Holiday".into(),
            event_all_day: true,
            ..Next::default()
        };
        let Body::Text { title, lines, .. } = n.widget(0, false).body else {
            panic!("a Text widget")
        };
        assert_eq!(title, "No alarm");
        assert_eq!(lines, ["Mon · Holiday"]);
        assert_eq!(when(alarm + 6 * 3600, 0, false, true), "Mon 1:30 PM");
    }
}
