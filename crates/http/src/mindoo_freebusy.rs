/*
 * SPDX-FileCopyrightText: 2026 Mindoo GmbH
 *
 * SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-SEL
 */

//! Mindoo patch: public free/busy links of the MindooMail gateway.
//!
//! The gateway answers `GET /freebusy/<token>.ics` on its internal hook
//! listener. With `STALWART_MINDOO_FREEBUSY_UPSTREAM` set (e.g.
//! `http://gateway:4781`), Stalwart forwards exactly those requests from its
//! HTTPS listener, so the link uses the MX host name and the certificate
//! Stalwart already has. Nothing else is forwarded: the path must be
//! `/freebusy/` followed by 32 lowercase hex characters and `.ics`, only GET
//! and HEAD, no query string except `as=freebusy` (VFREEBUSY instead of
//! events), no request body, and only a few response
//! headers come back. The forward runs before `allowedEndpoints`, which the
//! gateway keeps at `/.well-known/mta-sts.txt` for everything else.
//!
//! Every answer allows any origin (CORS), also the 404 of a link that ran out:
//! calendars that run in a browser, like Haven's, could not subscribe to the
//! link otherwise. The token in the path is the only key, no cookie or login
//! is involved, so this opens nothing to a web page that lacks the link.

use http_proto::HttpResponse;
use hyper::{Method, StatusCode, header};
use std::{sync::OnceLock, time::Duration};

const PREFIX: &str = "/freebusy/";
const MAX_BODY: usize = 1024 * 1024;

fn upstream() -> Option<&'static str> {
    static UPSTREAM: OnceLock<Option<String>> = OnceLock::new();
    UPSTREAM
        .get_or_init(|| {
            std::env::var("STALWART_MINDOO_FREEBUSY_UPSTREAM")
                .ok()
                .map(|value| value.trim().trim_end_matches('/').to_string())
                .filter(|value| value.starts_with("http://") || value.starts_with("https://"))
        })
        .as_deref()
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_default()
    })
}

/// The file name of a free/busy link (`<32 hex>.ics`), or None for any other path.
pub fn feed_file(path: &str) -> Option<&str> {
    let file = path.strip_prefix(PREFIX)?;
    let token = file.strip_suffix(".ics")?;
    (token.len() == 32
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
    .then_some(file)
}

/// An answer any web page may read (see the module comment).
fn reply(status: StatusCode) -> HttpResponse {
    HttpResponse::new(status).with_header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
}

/// Forwards a free/busy request to the gateway, or None when this request is not one
/// (or forwarding is not configured).
pub async fn forward(method: &Method, path: &str, query: Option<&str>) -> Option<HttpResponse> {
    let upstream = upstream()?;
    let file = feed_file(path)?;
    let query = match query.unwrap_or_default() {
        "" => "",
        "as=freebusy" => "?as=freebusy",
        _ => return Some(reply(StatusCode::NOT_FOUND)),
    };
    if !matches!(*method, Method::GET | Method::HEAD) {
        return Some(reply(StatusCode::NOT_FOUND));
    }
    let url = format!("{upstream}{PREFIX}{file}{query}");
    let response = match client().get(&url).send().await {
        Ok(response) => response,
        Err(_) => return Some(reply(StatusCode::BAD_GATEWAY)),
    };
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    if status != StatusCode::OK {
        // 404 and 429 pass through; anything else is the gateway's problem, not the caller's.
        let status = if matches!(
            status,
            StatusCode::NOT_FOUND | StatusCode::TOO_MANY_REQUESTS
        ) {
            status
        } else {
            StatusCode::BAD_GATEWAY
        };
        return Some(reply(status));
    }
    let body = match response.bytes().await {
        Ok(body) if body.len() <= MAX_BODY => body,
        _ => return Some(reply(StatusCode::BAD_GATEWAY)),
    };
    let answer = reply(StatusCode::OK)
        .with_content_type("text/calendar; charset=utf-8")
        .with_header(header::CACHE_CONTROL, "private, max-age=300")
        .with_header("x-robots-tag", "noindex");
    Some(if *method == Method::HEAD {
        answer
    } else {
        answer.with_binary_body(body.to_vec())
    })
}

#[cfg(test)]
mod tests {
    use super::feed_file;

    #[test]
    fn only_feed_paths() {
        assert_eq!(
            feed_file("/freebusy/0123456789abcdef0123456789abcdef.ics"),
            Some("0123456789abcdef0123456789abcdef.ics")
        );
        assert_eq!(
            feed_file("/freebusy/0123456789ABCDEF0123456789abcdef.ics"),
            None
        );
        assert_eq!(feed_file("/freebusy/../admin"), None);
        assert_eq!(
            feed_file("/freebusy/0123456789abcdef0123456789abcdef.ics/x"),
            None
        );
        assert_eq!(feed_file("/freebusy/short.ics"), None);
        assert_eq!(feed_file("/jmap/session"), None);
    }
}
