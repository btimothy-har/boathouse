//! Who is asking. The person's key makes links, a link signs one browser in, and the browser keeps a cookie.

use crate::answer::{ApiError, Asked};
use crate::{App, hosts, now, random, secret};
use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use boathouse_domain::{Caller, TokenId};
use boathouse_protocol::{LinkResponse, Me, Person};
use boathouse_store::{BROWSER_LIFE, Credential, NewToken, StoreError, TokenKind};
use serde::Deserialize;
use std::sync::{Arc, OnceLock};

const COOKIE: &str = "boathouse_session";

/// Filled in once the server knows who is asking, for the request log.
#[derive(Clone, Default)]
pub(crate) struct Who(pub Arc<OnceLock<String>>);

/// A request with a credential that counts.
pub(crate) struct SignedIn(pub Credential);

fn cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, value)| *name == COOKIE && !value.is_empty())
        .map(|(_, value)| value.to_owned())
}

impl FromRequestParts<App> for SignedIn {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let secret = match parts.headers.get(header::AUTHORIZATION) {
            Some(value) => value
                .to_str()
                .ok()
                .and_then(|v| v.strip_prefix("Bearer "))
                .map(|v| v.trim().to_owned())
                .ok_or_else(|| ApiError::unauthorized("send the key as Authorization: Bearer …"))?,
            None => {
                let secret = cookie(&parts.headers).ok_or_else(|| {
                    ApiError::unauthorized("sign in first: run `boathouse open` on the machine")
                })?;
                if !matches!(parts.method, Method::GET | Method::HEAD) {
                    hosts::check_same_origin(&parts.headers)?;
                }
                secret
            }
        };
        let credential = app
            .store(move |store| store.identify(&secret, now()))
            .await?
            .ok_or_else(|| {
                ApiError::unauthorized(
                    "you are not signed in any more: run `boathouse open` on the machine",
                )
            })?;
        if let Some(who) = parts.extensions.get::<Who>() {
            let _ = who.0.set(match &credential.caller {
                Caller::Human => "human".to_owned(),
                Caller::Dockmaster { agent, .. } | Caller::Skipper { agent, .. } => {
                    agent.to_string()
                }
            });
        }
        Ok(Self(credential))
    }
}

/// The person, by key or in a browser. Agents have routes of their own.
pub(crate) struct Human(pub Credential);

impl FromRequestParts<App> for Human {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let SignedIn(credential) = SignedIn::from_request_parts(parts, app).await?;
        match credential.caller {
            Caller::Human => Ok(Self(credential)),
            _ => Err(ApiError::forbidden("only the person may use this route")),
        }
    }
}

pub(crate) async fn make_link(
    State(app): State<App>,
    Human(credential): Human,
) -> Result<Json<LinkResponse>, ApiError> {
    if credential.kind != TokenKind::Key {
        return Err(ApiError::forbidden(
            "only the person's key makes sign-in links: run `boathouse open` on the machine",
        ));
    }
    let secret = secret();
    let path = format!("/sign-in?t={secret}");
    let expires_at = app
        .store(move |store| {
            let link = NewToken {
                id: TokenId::mint(random()),
                secret: &secret,
            };
            store.add_link(&link, now())
        })
        .await?;
    Ok(Json(LinkResponse { path, expires_at }))
}

#[derive(Deserialize)]
pub(crate) struct Link {
    #[serde(default)]
    t: String,
}

/// Uses a link up. Only GET reaches this: a program that looks at a link with HEAD must not use it up.
pub(crate) async fn follow_link(
    State(app): State<App>,
    headers: HeaderMap,
    Asked(link): Asked<Link>,
) -> Result<Response, ApiError> {
    let browser = secret();
    let value = browser.clone();
    let used = app
        .store(move |store| {
            let browser = NewToken {
                id: TokenId::mint(random()),
                secret: &browser,
            };
            match store.use_link(&link.t, &browser, now()) {
                Err(StoreError::Refused(_)) => Ok(false),
                other => other.map(|()| true),
            }
        })
        .await?;
    if !used {
        let to = [(header::LOCATION, "/?sign-in=failed")];
        return Ok((StatusCode::SEE_OTHER, to).into_response());
    }
    let is = [
        (header::LOCATION, "/".to_owned()),
        (
            header::SET_COOKIE,
            set_cookie(&headers, &value, BROWSER_LIFE / 1000),
        ),
    ];
    Ok((StatusCode::SEE_OTHER, is).into_response())
}

fn set_cookie(headers: &HeaderMap, value: &str, seconds: i64) -> String {
    // A proxy that speaks HTTPS to the browser says so. Then the cookie never travels without it.
    let https = headers
        .get("x-forwarded-proto")
        .is_some_and(|v| v.as_bytes() == b"https");
    let secure = if https { "; Secure" } else { "" };
    format!("{COOKIE}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={seconds}{secure}")
}

pub(crate) async fn me(Human(_): Human) -> Json<Me> {
    Json(Me {
        person: Person::Human,
    })
}

pub(crate) async fn sign_out(
    State(app): State<App>,
    Human(credential): Human,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if credential.kind != TokenKind::Browser {
        return Err(ApiError::forbidden(
            "only a browser signs out: to end everything, replace the key file and restart",
        ));
    }
    app.store(move |store| store.end_token(&credential.token, now()))
        .await?;
    app.signed_out.send_modify(|n| *n += 1);
    let gone = [(header::SET_COOKIE, set_cookie(&headers, "", 0))];
    Ok((StatusCode::NO_CONTENT, gone).into_response())
}
