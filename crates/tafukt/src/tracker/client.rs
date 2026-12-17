//! Announcing to HTTP trackers over the network.

use std::time::Duration;

use super::{AnnounceRequest, AnnounceResponse, ClientError, TrackerError};

/// Largest response body accepted from a tracker, in bytes.
///
/// Real responses are a few kilobytes. The limit stops a broken or hostile tracker from
/// making the client buffer an endless body.
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

/// How long a whole announce may take, from connecting to reading the last byte.
const TIMEOUT: Duration = Duration::from_secs(15);

/// Announces to the HTTP tracker at `base` and returns its answer.
///
/// Build one [`reqwest::Client`] and reuse it for every announce, so connections and TLS
/// sessions are shared.
///
/// # Errors
///
/// Returns [`ClientError::Http`] if the tracker cannot be reached, takes longer than 15
/// seconds, or answers with an HTTP error status and no failure reason.
/// Returns [`ClientError::ResponseTooLarge`] if the body is over 1 MiB, and
/// [`ClientError::Tracker`] if the tracker refused the announce or sent a response that
/// cannot be parsed.
pub async fn announce_http(
    client: &reqwest::Client,
    base: &str,
    request: &AnnounceRequest,
) -> Result<AnnounceResponse, ClientError> {
    let mut response = client
        .get(request.to_url(base))
        .timeout(TIMEOUT)
        .send()
        .await?;

    let declared = match response.content_length().map(usize::try_from) {
        None => 0,
        Some(Ok(len)) if len <= MAX_RESPONSE_BYTES => len,
        Some(_) => return Err(too_large()),
    };

    let status_error = response.error_for_status_ref().err();

    let mut body = Vec::with_capacity(declared);
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }

    match (status_error, AnnounceResponse::from_bytes(&body)) {
        (None, parsed) => Ok(parsed?),
        (Some(_), Err(failure @ TrackerError::Failure(_))) => Err(failure.into()),
        (Some(error), _) => Err(error.into()),
    }
}

/// Returns the error for a body over [`MAX_RESPONSE_BYTES`].
const fn too_large() -> ClientError {
    ClientError::ResponseTooLarge {
        limit: MAX_RESPONSE_BYTES,
    }
}
