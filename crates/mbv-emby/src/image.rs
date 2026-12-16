//! Raw Emby item image fetches for clients that display stage artwork.

use std::io::Read as _;
use std::time::Duration;

/// Timeout for one Emby image HTTP request.
const IMAGE_FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// Hard cap on image payload size (16 MiB) so a malformed server response
/// cannot exhaust memory.
const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;

/// Fetches one Emby item image (`Primary`, `Thumb`, `Backdrop`, etc.) as raw
/// bytes, returning `None` when the server has no such image or the request
/// fails.
#[must_use]
pub fn fetch_item_image(
    server_url: &str,
    token: &str,
    item_id: &str,
    image_kind: &str,
    max_width: u32,
    quality: u8,
) -> Option<Vec<u8>> {
    let base = server_url.trim().trim_end_matches('/');
    if base.is_empty() || item_id.is_empty() || image_kind.is_empty() {
        return None;
    }
    let encoded_id = mbv_net::encode_path_segment(item_id);
    let url = if image_kind == "Backdrop" {
        format!(
            "{base}/Items/{encoded_id}/Images/Backdrop/0?maxWidth={max_width}&quality={quality}&api_key={token}"
        )
    } else {
        format!(
            "{base}/Items/{encoded_id}/Images/{image_kind}?maxWidth={max_width}&quality={quality}&api_key={token}"
        )
    };
    let agent = mbv_net::native_tls_agent(
        mbv_net::HttpService::Emby,
        Some(IMAGE_FETCH_TIMEOUT),
        Some(IMAGE_FETCH_TIMEOUT),
    );
    let response = agent.get(&url).call().ok()?;
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take((MAX_IMAGE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return None;
    }
    Some(bytes)
}
