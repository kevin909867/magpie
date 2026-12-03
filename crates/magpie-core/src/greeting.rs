use chrono::{DateTime, Utc};
use chrono_tz::Tz;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneResolution {
    pub tz: Tz,
    /// Human explanation shown in Settings: "Inherited from host: Europe/London".
    pub label: String,
}

/// Resolve the configured timezone.
///
/// `inherit` reads `TZ` first, then falls back to UTC. An explicit IANA name wins.
/// Invalid values produce UTC plus a label that says so, never a panic.
pub fn resolve_zone(setting: &str) -> ZoneResolution {
    let setting = setting.trim();
    if setting.is_empty() || setting.eq_ignore_ascii_case("inherit") {
        match std::env::var("TZ") {
            Ok(tz) if !tz.trim().is_empty() => match tz.trim().parse::<Tz>() {
                Ok(parsed) => ZoneResolution {
                    tz: parsed,
                    label: format!("Inherited from host: {parsed}"),
                },
                Err(_) => ZoneResolution {
                    tz: chrono_tz::UTC,
                    label: format!("Host timezone {tz:?} is not an IANA name; using UTC"),
                },
            },
            _ => ZoneResolution {
                tz: chrono_tz::UTC,
                label: "Inherited from host: UTC".into(),
            },
        }
    } else {
        match setting.parse::<Tz>() {
            Ok(parsed) => ZoneResolution {
                tz: parsed,
                label: format!("Override: {parsed}"),
            },
            Err(_) => ZoneResolution {
                tz: chrono_tz::UTC,
                label: format!("Unknown zone {setting:?}; using UTC"),
            },
        }
    }
}

/// Greeting for a local hour, in the documented boundaries.
pub fn greeting_for_hour(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        17..=21 => "Good evening",
        _ => "Good night",
    }
}

pub struct LocalNow {
    pub greeting: &'static str,
    pub date: String,
    pub time: String,
    pub zone: String,
}

pub fn local_now(tz: Tz) -> LocalNow {
    let now: DateTime<Utc> = Utc::now();
    let local = now.with_timezone(&tz);
    let hour = chrono::Timelike::hour(&local);
    LocalNow {
        greeting: greeting_for_hour(hour),
        date: local.format("%A %-d %B %Y").to_string(),
        time: local.format("%H:%M").to_string(),
        zone: tz.name().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries_are_exact() {
        assert_eq!(greeting_for_hour(4), "Good night");
        assert_eq!(greeting_for_hour(5), "Good morning");
        assert_eq!(greeting_for_hour(11), "Good morning");
        assert_eq!(greeting_for_hour(12), "Good afternoon");
        assert_eq!(greeting_for_hour(16), "Good afternoon");
        assert_eq!(greeting_for_hour(17), "Good evening");
        assert_eq!(greeting_for_hour(21), "Good evening");
        assert_eq!(greeting_for_hour(22), "Good night");
    }

    #[test]
    fn invalid_zone_does_not_panic() {
        let resolved = resolve_zone("Not/AZone");
        assert_eq!(resolved.tz, chrono_tz::UTC);
        assert!(resolved.label.contains("Unknown zone"));
    }
}
