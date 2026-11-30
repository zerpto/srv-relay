/// Why a call to Xendit gave no result, in the terms `zerpto.relay.v1` uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XenditError {
    /// Xendit cannot take such a request. Nothing was charged or refunded.
    Invalid(String),
    /// Xendit refused. Nothing was charged or refunded.
    Refused(String),
    /// Nobody knows whether it happened.
    Unknown(String),
}

/// Codes saying the request itself is unacceptable.
const INVALID: [&str; 3] = [
    "API_VALIDATION_ERROR",
    "INVALID_VALUE_ERROR",
    "UNSUPPORTED_CURRENCY",
];

/// Codes that say nothing final, whatever their HTTP status.
const TEMPORARY: [&str; 4] = [
    "REFUND_IN_PROGRESS",
    "REFUND_TEMPORARILY_UNAVAILABLE",
    "REQUEST_FORBIDDEN_ERROR",
    "INVALID_MERCHANT_SETTINGS",
];

impl XenditError {
    /// Reads an unsuccessful answer. Anything doubtful is `Unknown`, which a
    /// caller repeats, never a refusal, which a caller acts on.
    #[must_use]
    pub fn from_response(status: u16, error_code: &str) -> Self {
        let reason = format!("Xendit answered {status} {error_code}");
        // 401: our key; 408, 409, 429 and 5xx: try the same request again.
        if !(400..500).contains(&status)
            || matches!(status, 401 | 408 | 409 | 429)
            || TEMPORARY.contains(&error_code)
        {
            Self::Unknown(reason)
        } else if status == 400 && INVALID.contains(&error_code) {
            Self::Invalid(reason)
        } else {
            Self::Refused(reason)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubtful_answers_are_never_refusals() {
        for (status, code) in [
            (500, "SERVER_ERROR"),
            (401, "INVALID_API_KEY"),
            (409, "DUPLICATE_ERROR"),
            (429, ""),
            (400, "REFUND_IN_PROGRESS"),
        ] {
            assert!(matches!(
                XenditError::from_response(status, code),
                XenditError::Unknown(_)
            ));
        }
    }

    #[test]
    fn bad_requests_and_refusals_differ() {
        assert!(matches!(
            XenditError::from_response(400, "API_VALIDATION_ERROR"),
            XenditError::Invalid(_)
        ));
        assert!(matches!(
            XenditError::from_response(400, "MAXIMUM_REFUND_AMOUNT_REACHED"),
            XenditError::Refused(_)
        ));
    }
}
