//! Request parsing and validation. Every input error becomes a `422` with `errors[].field`.

use std::collections::HashMap;

use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts, Query, Request};
use axum::http::request::Parts;
use serde::de::DeserializeOwned;
use time::macros::format_description;
use time::{Date, OffsetDateTime};

use crate::clock::SAO_PAULO;
use crate::error::{ApiError, FieldError};

/// JSON body. Request structs use `Option` fields so missing fields are reported per field
/// by [`Check`] instead of a generic parse error.
pub struct Body<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match axum::Json::<T>::from_request(req, state).await {
            Ok(axum::Json(value)) => Ok(Self(value)),
            Err(JsonRejection::MissingJsonContentType(_)) => Err(ApiError::field(
                "body",
                "Envie o corpo como application/json.",
            )),
            Err(_) => Err(ApiError::field("body", "Corpo da requisição inválido.")),
        }
    }
}

/// Query string as a map; values are validated by the route.
pub struct Params(pub HashMap<String, String>);

impl<S: Send + Sync> FromRequestParts<S> for Params {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Query::<HashMap<String, String>>::from_request_parts(parts, state)
            .await
            .map(|Query(map)| Self(map))
            .map_err(|_: QueryRejection| ApiError::field("query", "Parâmetros inválidos."))
    }
}

impl Params {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }
}

/// Collects field errors and fails once with all of them.
#[derive(Default)]
pub struct Check {
    errors: Vec<FieldError>,
}

impl Check {
    pub fn fail(&mut self, field: &str, message: &str) {
        self.errors.push(FieldError::new(field, message));
    }

    /// The value, or an error "required" for the field.
    pub fn required<T>(&mut self, field: &str, value: Option<T>) -> Option<T> {
        if value.is_none() {
            self.fail(field, "Campo obrigatório.");
        }
        value
    }

    pub fn finish(self) -> Result<(), ApiError> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(ApiError::Validation(self.errors))
        }
    }
}

/// `YYYY-MM-DD`.
pub fn parse_date(s: &str) -> Option<Date> {
    if s.len() != 10 {
        return None;
    }
    Date::parse(s, format_description!("[year]-[month]-[day]")).ok()
}

pub fn format_date(d: Date) -> String {
    d.format(format_description!("[year]-[month]-[day]"))
        .unwrap_or_default()
}

/// `dd/mm/yyyy` (CSV, ledger texts).
pub fn format_date_br(d: Date) -> String {
    d.format(format_description!("[day]/[month]/[year]"))
        .unwrap_or_default()
}

/// RFC 3339 in São Paulo time, whole seconds: `2026-11-25T14:32:00-03:00`.
pub fn format_instant(t: OffsetDateTime) -> String {
    let t = t.to_offset(SAO_PAULO);
    let t = t.replace_nanosecond(0).unwrap_or(t);
    t.format(format_description!(
        "[year]-[month]-[day]T[hour]:[minute]:[second][offset_hour sign:mandatory]:[offset_minute]"
    ))
    .unwrap_or_default()
}

/// Lower-cased e-mail if it looks valid (one `@`, a dot in the domain, no spaces, ≤ 254).
pub fn email(raw: &str) -> Option<String> {
    let e = raw.trim().to_lowercase();
    let (local, domain) = e.split_once('@')?;
    let ok = e.len() <= 254
        && !local.is_empty()
        && local.len() <= 64
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && !e.chars().any(|c| c.is_whitespace() || c.is_control());
    ok.then_some(e)
}

/// Contract `NewPassword`: 8 to 128 characters, at least one digit and one upper-case letter.
pub fn password_problem(p: &str) -> Option<&'static str> {
    let len = p.chars().count();
    if !(8..=128).contains(&len) {
        return Some("A senha precisa ter de 8 a 128 caracteres.");
    }
    if !p.chars().any(|c| c.is_ascii_digit()) || !p.chars().any(char::is_uppercase) {
        return Some("Use pelo menos um número e uma letra maiúscula.");
    }
    None
}

/// 14 digits with valid check digits.
pub fn cnpj_is_valid(cnpj: &str) -> bool {
    let digits: Vec<u32> = cnpj.chars().filter_map(|c| c.to_digit(10)).collect();
    if cnpj.len() != 14 || digits.len() != 14 || digits.iter().all(|d| Some(d) == digits.first()) {
        return false;
    }
    let check = |n: usize| -> Option<u32> {
        let weights: &[u32] = if n == 12 {
            &[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]
        } else {
            &[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]
        };
        let sum = digits
            .iter()
            .zip(weights)
            .try_fold(0u32, |acc, (d, w)| acc.checked_add(d.checked_mul(*w)?))?;
        let rest = sum.checked_rem(11)?;
        Some(if rest < 2 {
            0
        } else {
            11u32.checked_sub(rest)?
        })
    };
    check(12) == digits.get(12).copied() && check(13) == digits.get(13).copied()
}

/// `limit` (1..=100, default 20).
pub fn limit(params: &Params, check: &mut Check) -> i64 {
    match params.get("limit") {
        None => 20,
        Some(s) => match s.parse::<i64>() {
            Ok(n) if (1..=100).contains(&n) => n,
            _ => {
                check.fail("limit", "Use um número de 1 a 100.");
                20
            }
        },
    }
}

/// Cursors are opaque to the client: hex of a short internal key.
pub fn encode_cursor(key: &str) -> String {
    key.bytes().map(|b| format!("{b:02x}")).collect()
}

pub fn decode_cursor(params: &Params, check: &mut Check) -> Option<String> {
    let raw = params.get("cursor")?;
    let decoded = (raw.len() <= 200 && raw.len() % 2 == 0)
        .then(|| {
            (0..raw.len())
                .step_by(2)
                .map(|i| {
                    raw.get(i..i.checked_add(2)?)
                        .and_then(|h| u8::from_str_radix(h, 16).ok())
                })
                .collect::<Option<Vec<u8>>>()
        })
        .flatten()
        .and_then(|bytes| String::from_utf8(bytes).ok());
    if decoded.is_none() {
        check.fail("cursor", "Cursor inválido.");
    }
    decoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn emails() {
        assert_eq!(
            email(" Carla@AtelieCarla.com.br ").as_deref(),
            Some("carla@ateliecarla.com.br")
        );
        for bad in [
            "",
            "carla",
            "@x.com",
            "a@b",
            "a b@c.com",
            "a@.com",
            "a@b.com.",
        ] {
            assert_eq!(email(bad), None, "{bad}");
        }
    }

    #[test]
    fn passwords() {
        assert_eq!(password_problem("Portal2026"), None);
        assert!(password_problem("Ab1").is_some());
        assert!(password_problem("portal2026").is_some());
        assert!(password_problem("PortalPortal").is_some());
        assert!(password_problem(&"A1".repeat(65)).is_some());
    }

    #[test]
    fn cnpj_check_digits() {
        assert!(cnpj_is_valid("12345678000195"));
        assert!(cnpj_is_valid("45987321000160"));
        assert!(!cnpj_is_valid("12345678000190"));
        assert!(!cnpj_is_valid("11111111111111"));
        assert!(!cnpj_is_valid("1234567800019"));
        assert!(!cnpj_is_valid("1234567800019a"));
    }

    #[test]
    fn dates_and_instants() {
        assert_eq!(
            parse_date("2026-11-25").map(format_date).as_deref(),
            Some("2026-11-25")
        );
        assert_eq!(parse_date("2026-11-31"), None);
        assert_eq!(parse_date("+2026-11-25"), None);
        assert_eq!(
            format_instant(datetime!(2026-11-25 17:32:00.123 UTC)),
            "2026-11-25T14:32:00-03:00"
        );
    }

    #[test]
    fn cursor_round_trip() {
        let mut map = HashMap::new();
        map.insert("cursor".to_owned(), encode_cursor("2026|sal_1"));
        let mut check = Check::default();
        assert_eq!(
            decode_cursor(&Params(map), &mut check).as_deref(),
            Some("2026|sal_1")
        );
        let mut bad = HashMap::new();
        bad.insert("cursor".to_owned(), "zz".to_owned());
        let mut check = Check::default();
        assert_eq!(decode_cursor(&Params(bad), &mut check), None);
        assert!(check.finish().is_err());
    }
}
