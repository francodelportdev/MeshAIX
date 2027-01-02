use std::error::Error;
use std::io::{self, ErrorKind};
use std::net::UdpSocket;

use reqwest::StatusCode;
use serde::Serialize;

/// Reserved for documents, so nobody has it. Only the route to it matters.
const ANY_ADDRESS: &str = "192.0.2.1:9";
/// How OpenAI calls an account that cannot pay, with the same status as a busy server.
const NO_BALANCE_CODES: [&str; 3] = [
    "insufficient_quota",
    "credit_balance_exhausted",
    "billing_not_active",
];
/// The rest of the codes that OpenAI uses for it, such as `project_spend_limit_exceeded`.
const NO_BALANCE_ENDINGS: [&str; 2] = ["spend_limit_exceeded", "usage_limit_exceeded"];

/// Why there is no answer, for the interface to explain what to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    InvalidAddress,
    InvalidKey,
    WrongKey,
    NoBalance,
    /// The account, the country or the model is not allowed.
    NotAllowed,
    UnknownModel,
    NoTools,
    /// Something answers there, but not as a model does.
    WrongAddress,
    ServerOff,
    NoInternet,
    /// There is a network, but not that server.
    Unreachable,
    TimedOut,
    /// It was answering, and the answer did not reach its end.
    ConnectionLost,
    /// It may work later.
    Busy,
    Other,
}

impl Reason {
    /// Reads the answer of a server that refused. `codes` are the words of the provider for it.
    pub(crate) fn of_status(status: u16, codes: &[&str]) -> Self {
        let is_unpaid = codes.iter().any(|code| {
            NO_BALANCE_CODES.contains(code)
                || NO_BALANCE_ENDINGS
                    .iter()
                    .any(|ending| code.ends_with(ending))
        });
        if is_unpaid {
            return Self::NoBalance;
        }
        if codes.contains(&"model_not_found") {
            return Self::UnknownModel;
        }
        match status {
            401 => Self::WrongKey,
            402 => Self::NoBalance,
            403 => Self::NotAllowed,
            300..=399 | 404 | 405 => Self::WrongAddress,
            408 | 504 => Self::TimedOut,
            429 | 500..=599 => Self::Busy,
            _ => Self::Other,
        }
    }

    /// Finds out why a request did not arrive.
    pub(crate) fn of_failure(error: &reqwest::Error, is_local: bool) -> Self {
        if error.is_connect() {
            return Self::of_connection(error, is_local);
        }
        if !is_local && !has_network() {
            return Self::NoInternet;
        }
        if error.is_timeout() {
            return Self::TimedOut;
        }
        if error.is_builder() {
            return Self::Other;
        }
        Self::ConnectionLost
    }

    fn of_connection(error: &reqwest::Error, is_local: bool) -> Self {
        if is_local || find_kind(error) == Some(ErrorKind::ConnectionRefused) {
            return Self::ServerOff;
        }
        if has_network() {
            Self::Unreachable
        } else {
            Self::NoInternet
        }
    }
}

fn find_kind(error: &reqwest::Error) -> Option<ErrorKind> {
    let mut cause = error.source();
    while let Some(error) = cause {
        if let Some(error) = error.downcast_ref::<io::Error>() {
            return Some(error.kind());
        }
        cause = error.source();
    }
    None
}

/// Asks the system for a route out of this computer. It sends nothing.
fn has_network() -> bool {
    UdpSocket::bind("0.0.0.0:0").is_ok_and(|socket| socket.connect(ANY_ADDRESS).is_ok())
}

/// Tells whether a status means that the same request cannot work.
pub(crate) fn is_refusal(status: u16) -> bool {
    StatusCode::from_u16(status).is_ok_and(|status| status.is_client_error())
}
