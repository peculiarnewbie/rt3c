//! The system's time zone as a `t3_kernel::LocalZone`, for snooze times on local calendar days.
//!
//! Native: the TZif file `$TZ` names (or `/etc/localtime`), its transitions and its POSIX TZ
//! footer for later instants; a `$TZ` that is itself a POSIX rule is read directly. Web: the
//! browser's offsets (`Date.getTimezoneOffset`) sampled over the surrounding two years. UTC when
//! neither can be read.

use t3_kernel::LocalZone;
#[cfg(not(target_arch = "wasm32"))]
use t3_kernel::parse_posix_tz;

/// The user's time zone; UTC when it can't be read.
#[cfg(not(target_arch = "wasm32"))]
pub fn local_zone() -> LocalZone {
    let tz = std::env::var("TZ").ok().filter(|tz| !tz.is_empty());
    let path = match tz.as_deref() {
        Some(tz) => {
            let name = tz.strip_prefix(':').unwrap_or(tz);
            if name.starts_with('/') {
                name.to_owned()
            } else {
                let file = format!("/usr/share/zoneinfo/{name}");
                if !std::path::Path::new(&file).exists()
                    && let Some(rule) = parse_posix_tz(name)
                {
                    return LocalZone {
                        initial_offset_s: rule.std_offset_s,
                        transitions: Vec::new(),
                        rule: Some(rule),
                    };
                }
                file
            }
        }
        None => "/etc/localtime".to_owned(),
    };
    std::fs::read(path)
        .ok()
        .and_then(|bytes| parse_tzif(&bytes))
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
pub fn local_zone() -> LocalZone {
    const DAY: f64 = 86_400_000.0;
    let offset_at = |ms: f64| -> i32 {
        let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms));
        -(date.get_timezone_offset() as i32) * 60
    };
    let now = js_sys::Date::now();
    let start = now - 400.0 * DAY;
    let mut zone = LocalZone::fixed(offset_at(start));
    let mut previous = zone.initial_offset_s;
    let mut at = start;
    while at < now + 800.0 * DAY {
        let next = at + DAY;
        let offset = offset_at(next);
        if offset != previous {
            // Narrow the change down to the minute.
            let (mut lo, mut hi) = (at, next);
            while hi - lo > 60_000.0 {
                let mid = ((lo + hi) / 2.0 / 60_000.0).floor() * 60_000.0;
                if offset_at(mid) == previous { lo = mid } else { hi = mid }
            }
            zone.transitions.push((hi as i64, offset));
            previous = offset;
        }
        at = next;
    }
    zone
}

/// Reads a TZif file (RFC 8536): the 64-bit block of a v2+ file, else the v1 block, and the
/// footer's rule.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn parse_tzif(bytes: &[u8]) -> Option<LocalZone> {
    struct Header {
        isutcnt: usize,
        isstdcnt: usize,
        leapcnt: usize,
        timecnt: usize,
        typecnt: usize,
        charcnt: usize,
    }
    fn header(bytes: &[u8]) -> Option<(u8, Header)> {
        if bytes.get(..4)? != b"TZif" {
            return None;
        }
        let count = |i: usize| -> Option<usize> {
            let b = bytes.get(20 + i * 4..24 + i * 4)?;
            Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
        };
        Some((
            bytes[4],
            Header {
                isutcnt: count(0)?,
                isstdcnt: count(1)?,
                leapcnt: count(2)?,
                timecnt: count(3)?,
                typecnt: count(4)?,
                charcnt: count(5)?,
            },
        ))
    }
    fn block_len(h: &Header, time_size: usize) -> usize {
        h.timecnt * time_size
            + h.timecnt
            + h.typecnt * 6
            + h.charcnt
            + h.leapcnt * (time_size + 4)
            + h.isstdcnt
            + h.isutcnt
    }
    let (version, v1) = header(bytes)?;
    let (data, h, time_size, rest) = if version >= b'2' {
        let second = 44 + block_len(&v1, 4);
        let (_, h2) = header(bytes.get(second..)?)?;
        let data = second + 44;
        let end = data + block_len(&h2, 8);
        (data, h2, 8, bytes.get(end..)?)
    } else {
        let end = 44 + block_len(&v1, 4);
        (44, v1, 4, bytes.get(end..)?)
    };
    let time_at = |i: usize| -> Option<i64> {
        let at = data + i * time_size;
        let b = bytes.get(at..at + time_size)?;
        Some(if time_size == 8 {
            i64::from_be_bytes(b.try_into().ok()?)
        } else {
            i64::from(i32::from_be_bytes(b.try_into().ok()?))
        })
    };
    let types_at = data + h.timecnt * time_size;
    let info_at = types_at + h.timecnt;
    let offset_of = |ty: usize| -> Option<i32> {
        let at = info_at + ty * 6;
        let b = bytes.get(at..at + 4)?;
        Some(i32::from_be_bytes(b.try_into().ok()?))
    };
    let mut zone = LocalZone {
        initial_offset_s: offset_of(0)?,
        transitions: Vec::with_capacity(h.timecnt),
        rule: None,
    };
    for i in 0..h.timecnt {
        let ty = usize::from(*bytes.get(types_at + i)?);
        zone.transitions.push((time_at(i)?.saturating_mul(1000), offset_of(ty)?));
    }
    if version >= b'2' {
        let footer = std::str::from_utf8(rest).ok()?;
        zone.rule = footer.trim_matches('\n').lines().next().and_then(parse_posix_tz);
    }
    Some(zone)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// A v2 TZif file with one transition (+1h at 1000 s) and a `CET-1` footer.
    fn sample() -> Vec<u8> {
        fn header(timecnt: u32, typecnt: u32, charcnt: u32) -> Vec<u8> {
            let mut h = b"TZif2".to_vec();
            h.extend([0u8; 15]);
            for n in [0, 0, 0, timecnt, typecnt, charcnt] {
                h.extend(u32::to_be_bytes(n));
            }
            h
        }
        let mut out = header(1, 2, 4);
        out.extend(1000i32.to_be_bytes());
        out.push(1);
        out.extend(0i32.to_be_bytes());
        out.extend([0, 0]);
        out.extend(3600i32.to_be_bytes());
        out.extend([0, 0]);
        out.extend(b"UTC\0");
        out.extend(header(1, 2, 4));
        out.extend(1000i64.to_be_bytes());
        out.push(1);
        out.extend(0i32.to_be_bytes());
        out.extend([0, 0]);
        out.extend(3600i32.to_be_bytes());
        out.extend([0, 0]);
        out.extend(b"UTC\0");
        out.extend(b"\nCET-1\n");
        out
    }

    #[test]
    fn reads_transitions_and_the_footer() {
        let zone = parse_tzif(&sample()).expect("parses");
        assert_eq!(zone.initial_offset_s, 0);
        assert_eq!(zone.transitions, [(1_000_000, 3600)]);
        assert_eq!(zone.offset_at(999_999), 0);
        assert_eq!(zone.offset_at(2_000_000), 3600);
        assert!(parse_tzif(b"nope").is_none());
    }

    #[test]
    fn reads_the_system_zone_when_there_is_one() {
        if let Ok(bytes) = std::fs::read("/etc/localtime") {
            assert!(parse_tzif(&bytes).is_some());
        }
    }
}
