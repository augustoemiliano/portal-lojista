//! RFC 7807 problems (`application/problem+json`), as in the contract's `Problem` schema.

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

const TYPE_BASE: &str = "https://portal-lojista.example/problems/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl FieldError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug)]
pub enum ApiError {
    /// 401: no session or session expired. The portal goes to the login page.
    Unauthenticated,
    /// 401 on login only: same answer for unknown e-mail and wrong password.
    InvalidCredentials,
    /// 403: wrong role.
    Forbidden,
    /// 403: missing or wrong CSRF token, or Origin not allowed.
    CsrfFailed,
    /// 403: merchant under review or rejected.
    MerchantNotActive {
        status: String,
    },
    NotFound,
    /// 405: the path exists, the method does not.
    MethodNotAllowed,
    /// 409 with a stable problem type.
    Conflict {
        kind: &'static str,
        title: &'static str,
        detail: Option<&'static str>,
    },
    /// 410: reset token unknown, expired or used.
    ResetTokenInvalid,
    /// 422 with one entry per field.
    Validation(Vec<FieldError>),
    /// 422 with its own type (e.g. `idempotency-key-reused`).
    Unprocessable {
        kind: &'static str,
        title: &'static str,
        errors: Vec<FieldError>,
    },
    /// 429 with `Retry-After` seconds.
    TooManyRequests {
        retry_after: u64,
    },
    /// 503 with `Retry-After`: the database is down or saturated.
    Unavailable,
    /// 500: a bug or an unexpected state. Details go to the log, never to the client.
    Internal(String),
}

impl ApiError {
    pub fn field(field: &str, message: &str) -> Self {
        Self::Validation(vec![FieldError::new(field, message)])
    }

    pub fn internal(what: impl std::fmt::Display) -> Self {
        Self::Internal(what.to_string())
    }
}

#[derive(Serialize)]
struct Problem<'a> {
    #[serde(rename = "type")]
    kind: String,
    title: &'a str,
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    errors: Vec<FieldError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    merchant_status: Option<String>,
}

fn problem(
    status: StatusCode,
    kind: &str,
    title: &str,
    detail: Option<&str>,
    errors: Vec<FieldError>,
) -> Response {
    let body = Problem {
        kind: format!("{TYPE_BASE}{kind}"),
        title,
        status: status.as_u16(),
        detail,
        errors,
        merchant_status: None,
    };
    with_problem_type(status, &body)
}

fn with_problem_type(status: StatusCode, body: &Problem<'_>) -> Response {
    let json = serde_json::to_vec(body).unwrap_or_default();
    let mut res = (status, json).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    res
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            Self::Unauthenticated => problem(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Sua sessão expirou",
                Some("Entre de novo para continuar."),
                vec![],
            ),
            Self::InvalidCredentials => problem(
                StatusCode::UNAUTHORIZED,
                "invalid-credentials",
                "E-mail ou senha incorretos",
                None,
                vec![],
            ),
            Self::Forbidden => problem(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Sem permissão",
                None,
                vec![],
            ),
            Self::CsrfFailed => problem(
                StatusCode::FORBIDDEN,
                "csrf-failed",
                "Requisição recusada",
                Some("Recarregue a página e tente de novo."),
                vec![],
            ),
            Self::MerchantNotActive { status } => {
                let (title, detail) = if status == "rejected" {
                    (
                        "Seu cadastro não foi aprovado",
                        "Enviamos o motivo por e-mail.",
                    )
                } else {
                    (
                        "Seu cadastro está em análise",
                        "Avisamos por e-mail assim que ele for aprovado.",
                    )
                };
                let body = Problem {
                    kind: format!("{TYPE_BASE}merchant-not-active"),
                    title,
                    status: 403,
                    detail: Some(detail),
                    errors: vec![],
                    merchant_status: Some(status),
                };
                with_problem_type(StatusCode::FORBIDDEN, &body)
            }
            Self::NotFound => problem(
                StatusCode::NOT_FOUND,
                "not-found",
                "Não encontrado",
                None,
                vec![],
            ),
            Self::MethodNotAllowed => problem(
                StatusCode::METHOD_NOT_ALLOWED,
                "method-not-allowed",
                "Método não permitido",
                None,
                vec![],
            ),
            Self::Conflict {
                kind,
                title,
                detail,
            } => problem(StatusCode::CONFLICT, kind, title, detail, vec![]),
            Self::ResetTokenInvalid => problem(
                StatusCode::GONE,
                "reset-token-invalid",
                "Este link não vale mais",
                Some("Peça um link novo. Ele vale por 30 minutos e só pode ser usado uma vez."),
                vec![],
            ),
            Self::Validation(errors) => problem(
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation",
                "Confira os campos",
                None,
                errors,
            ),
            Self::Unprocessable {
                kind,
                title,
                errors,
            } => problem(StatusCode::UNPROCESSABLE_ENTITY, kind, title, None, errors),
            Self::TooManyRequests { retry_after } => {
                let mut res = problem(
                    StatusCode::TOO_MANY_REQUESTS,
                    "rate-limited",
                    "Muitas tentativas",
                    Some("Tente de novo em alguns minutos."),
                    vec![],
                );
                res.headers_mut()
                    .insert(header::RETRY_AFTER, HeaderValue::from(retry_after));
                res
            }
            Self::Unavailable => {
                let mut res = problem(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "service-unavailable",
                    "O portal está fora do ar",
                    Some("Tente de novo em alguns minutos."),
                    vec![],
                );
                res.headers_mut()
                    .insert(header::RETRY_AFTER, HeaderValue::from_static("30"));
                res
            }
            Self::Internal(what) => {
                eprintln!("error: internal: {what}");
                problem(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Algo deu errado do nosso lado",
                    Some("Tente de novo. Se continuar, fale com o suporte."),
                    vec![],
                )
            }
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::PoolTimedOut
            | sqlx::Error::PoolClosed
            | sqlx::Error::Io(_)
            | sqlx::Error::Tls(_)
            | sqlx::Error::WorkerCrashed => Self::Unavailable,
            // Database errors may echo values in their message: log only the code and constraint.
            sqlx::Error::Database(db) => Self::Internal(format!(
                "database error code={:?} constraint={:?}",
                db.code(),
                db.constraint()
            )),
            other => Self::Internal(format!("database: {other}")),
        }
    }
}

impl From<domain::DomainError> for ApiError {
    fn from(err: domain::DomainError) -> Self {
        Self::Internal(format!("domain: {err}"))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
