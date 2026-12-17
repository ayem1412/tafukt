//! Announcing to a torrent's trackers tier by tier, as defined by BEP 12.

use crate::{
    AnnounceError, AnnounceRequest, AnnounceResponse, ClientError, Tiers, TrackerFailure,
    announce_http, announce_udp,
};

/// Announces to the trackers in `tiers` one at a time and returns the first answer.
///
/// Tiers are tried in order, and the trackers of a tier in their current order. The tracker
/// that answers moves to the front of its tier, so keep `tiers` between announces and it is
/// tried first next time. HTTP(S) and UDP trackers are both supported, chosen by the URL scheme.
///
/// # Errors
///
/// Returns [`AnnounceError::NoTrackers`] if `tiers` holds no tracker, and
/// [`AnnounceError::AllFailed`] if every tracker failed, with each failure in the order the
/// trackers were tried.
pub async fn announce(
    client: &reqwest::Client,
    tiers: &mut Tiers,
    request: &AnnounceRequest,
) -> Result<AnnounceResponse, AnnounceError> {
    if tiers.is_empty() {
        return Err(AnnounceError::NoTrackers);
    }

    let order = tiers
        .tiers()
        .iter()
        .enumerate()
        .flat_map(|(tier, urls)| {
            urls.iter()
                .enumerate()
                .map(move |(index, url)| (tier, index, url.clone()))
        })
        .collect::<Vec<(usize, usize, String)>>();

    let mut failures = Vec::with_capacity(order.len());
    for (tier, index, url) in order {
        match announce_one(client, &url, request).await {
            Ok(response) => {
                tiers.promote(tier, index);
                return Ok(response);
            }
            Err(error) => failures.push(TrackerFailure { url, error }),
        }
    }

    Err(AnnounceError::AllFailed(failures))
}

/// Announces to the single tracker at `url`, over HTTP(S) or UDP depending on its scheme.
///
/// # Errors
///
/// Returns [`ClientError::UnsupportedScheme`] if `url` is not an `http`, `https` or `udp` URL,
/// and otherwise the error of [`announce_http`] or [`announce_udp`].
async fn announce_one(
    client: &reqwest::Client,
    url: &str,
    request: &AnnounceRequest,
) -> Result<AnnounceResponse, ClientError> {
    let Some((scheme, _)) = url.split_once("://") else {
        return Err(ClientError::UnsupportedScheme);
    };

    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        return announce_http(client, url, request).await;
    }

    if scheme.eq_ignore_ascii_case("udp") {
        return announce_udp(url, request).await;
    }

    Err(ClientError::UnsupportedScheme)
}
