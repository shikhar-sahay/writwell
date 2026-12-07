use crate::{Error, wall_seconds};
use axum::http::{HeaderMap, header};
use serde::Serialize;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use writwell_evidence::{Bytes, hash};

pub(crate) const COOKIE: &str = "writwell_operator";
const BOOTSTRAP_LIFE: Duration = Duration::from_secs(120);
const SESSION_LIFE: Duration = Duration::from_secs(1800);
const ATTEMPT_WINDOW: Duration = Duration::from_secs(30);
const MAX_ATTEMPTS: u8 = 8;

pub(crate) type Secret = Bytes<32>;

pub(crate) fn secret() -> Result<Secret, Error> {
    let mut data = [0; 32];
    getrandom::fill(&mut data).map_err(|_| Error::Unavailable)?;
    Ok(Bytes(data))
}

fn digest(token: Secret) -> Secret {
    hash("writwell.workstation.session.v1", &token.0)
}

#[derive(Clone, Copy, Serialize)]
pub(crate) struct Principal {
    #[serde(skip)]
    pub(crate) id: Secret,
    csrf: Secret,
    pub(crate) expires_at: u64,
    #[serde(skip)]
    expires: Instant,
}

impl Principal {
    pub(crate) fn check_csrf(self, headers: &HeaderMap) -> Result<(), Error> {
        let value =
            header_value(headers, "x-writwell-csrf").and_then(|value| value.parse::<Secret>().ok());
        if value.is_some_and(|value| bool::from(value.0.ct_eq(&self.csrf.0))) {
            Ok(())
        } else {
            Err(Error::Forbidden)
        }
    }
}

pub(crate) struct Auth {
    bootstrap: Option<(Secret, Instant)>,
    principal: Option<Principal>,
    attempts: u8,
    window: Instant,
}

impl Auth {
    pub(crate) fn new(now: Instant) -> Result<(Self, Secret), Error> {
        let token = secret()?;
        Ok((
            Self {
                bootstrap: Some((digest(token), now + BOOTSTRAP_LIFE)),
                principal: None,
                attempts: 0,
                window: now,
            },
            token,
        ))
    }

    pub(crate) fn login(
        &mut self,
        token: Secret,
        now: Instant,
    ) -> Result<(Secret, Principal), Error> {
        if now.saturating_duration_since(self.window) >= ATTEMPT_WINDOW {
            self.attempts = 0;
            self.window = now;
        }
        if self.attempts >= MAX_ATTEMPTS {
            return Err(Error::Busy);
        }
        self.attempts += 1;
        let supplied = digest(token);
        if !self
            .bootstrap
            .is_some_and(|(valid, expiry)| now < expiry && bool::from(supplied.0.ct_eq(&valid.0)))
        {
            return Err(Error::Unauthorized);
        }
        let cookie = secret()?;
        let principal = Principal {
            id: digest(cookie),
            csrf: secret()?,
            expires: now + SESSION_LIFE,
            expires_at: wall_seconds()?.saturating_add(SESSION_LIFE.as_secs()),
        };
        self.bootstrap = None;
        self.principal = Some(principal);
        Ok((cookie, principal))
    }

    pub(crate) fn authenticate(
        &self,
        headers: &HeaderMap,
        now: Instant,
    ) -> Result<Principal, Error> {
        let token = cookie(headers).ok_or(Error::Unauthorized)?;
        let principal = self.principal.ok_or(Error::Unauthorized)?;
        if now >= principal.expires || !bool::from(digest(token).0.ct_eq(&principal.id.0)) {
            return Err(Error::Unauthorized);
        }
        Ok(principal)
    }

    pub(crate) fn valid(&self, id: Secret, now: Instant) -> bool {
        self.principal
            .is_some_and(|p| now < p.expires && bool::from(id.0.ct_eq(&p.id.0)))
    }

    pub(crate) fn logout(&mut self, principal: Principal) {
        if self
            .principal
            .is_some_and(|current| current.id == principal.id)
        {
            self.principal = None;
        }
    }
}

pub(crate) fn header_value<'a>(headers: &'a HeaderMap, name: &'static str) -> Option<&'a str> {
    let values = headers.get_all(name);
    let mut iter = values.iter();
    let first = iter.next()?.to_str().ok()?;
    iter.next().is_none().then_some(first)
}

fn cookie(headers: &HeaderMap) -> Option<Secret> {
    let mut candidates = header_value(headers, header::COOKIE.as_str())?
        .split(';')
        .filter_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == COOKIE).then_some(value)
        });
    let token = candidates.next()?.parse().ok()?;
    candidates.next().is_none().then_some(token)
}

pub(crate) fn set_cookie(token: Secret) -> String {
    format!(
        "{COOKIE}={token}; Path=/api/v1; HttpOnly; SameSite=Strict; Max-Age={}",
        SESSION_LIFE.as_secs()
    )
}

pub(crate) fn clear_cookie() -> String {
    format!("{COOKIE}=; Path=/api/v1; HttpOnly; SameSite=Strict; Max-Age=0")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(cookie: Secret) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            format!("{COOKIE}={cookie}").parse().unwrap(),
        );
        headers
    }

    #[test]
    fn bootstrap_is_bounded_single_use_and_sessions_expire() {
        let now = Instant::now();
        let (mut auth, token) = Auth::new(now).unwrap();
        assert!(matches!(
            auth.login(secret().unwrap(), now),
            Err(Error::Unauthorized)
        ));
        let (new_cookie, operator) = auth.login(token, now).unwrap();
        assert!(matches!(auth.login(token, now), Err(Error::Unauthorized)));
        assert!(auth.authenticate(&headers(new_cookie), now).is_ok());
        assert!(auth.authenticate(&headers(secret().unwrap()), now).is_err());
        assert!(
            auth.authenticate(&headers(new_cookie), now + SESSION_LIFE)
                .is_err()
        );
        assert!(operator.check_csrf(&HeaderMap::new()).is_err());
        assert!(auth.authenticate(&HeaderMap::new(), now).is_err());
        let mut csrf = HeaderMap::new();
        csrf.insert(
            "x-writwell-csrf",
            secret().unwrap().to_string().parse().unwrap(),
        );
        assert!(operator.check_csrf(&csrf).is_err());
        csrf.insert(
            "x-writwell-csrf",
            operator.csrf.to_string().parse().unwrap(),
        );
        assert!(operator.check_csrf(&csrf).is_ok());
        csrf.append(
            "x-writwell-csrf",
            operator.csrf.to_string().parse().unwrap(),
        );
        assert!(operator.check_csrf(&csrf).is_err());
        let mut ambiguous = headers(new_cookie);
        ambiguous.append(
            header::COOKIE,
            format!("{COOKIE}={new_cookie}").parse().unwrap(),
        );
        assert!(auth.authenticate(&ambiguous, now).is_err());
        auth.logout(operator);
        assert!(auth.authenticate(&headers(new_cookie), now).is_err());
        let (mut auth, token) = Auth::new(now).unwrap();
        assert!(auth.login(token, now + BOOTSTRAP_LIFE).is_err());
    }

    #[test]
    fn invalid_bootstrap_is_rate_limited() {
        let now = Instant::now();
        let (mut auth, token) = Auth::new(now).unwrap();
        for _ in 0..MAX_ATTEMPTS {
            assert!(matches!(
                auth.login(secret().unwrap(), now),
                Err(Error::Unauthorized)
            ));
        }
        assert!(matches!(auth.login(token, now), Err(Error::Busy)));
        assert!(auth.login(token, now + ATTEMPT_WINDOW).is_ok());
    }
}
