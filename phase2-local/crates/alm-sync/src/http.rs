//! Shared HTTP agent setup with bounded DNS/connect timeouts and exact proof of whether a
//! request failed before leaving the device.
use std::fmt;
use std::time::Duration;

use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{
    ConnectionDetails, Connector, DefaultConnector, NextTimeout, Transport,
};
use ureq::{Agent, Error, config::Config, http::Uri};

/// Bound on DNS lookup and TCP/TLS connect attempts for both agents.
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Marker wrapping any error returned by the resolver or connector, proving that no byte of
/// the HTTP request was sent over a connection.
#[derive(Debug)]
struct NotSent(Error);

impl fmt::Display for NotSent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "request not sent: {}", self.0)
    }
}

impl std::error::Error for NotSent {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

fn wrap_not_sent(err: Error) -> Error {
    if is_not_sent(&err) {
        err
    } else {
        Error::Other(Box::new(NotSent(err)))
    }
}

pub(crate) fn is_not_sent(err: &Error) -> bool {
    matches!(err, Error::Other(inner) if inner.is::<NotSent>())
}

#[derive(Debug, Default)]
struct TrackedResolver(DefaultResolver);

impl Resolver for TrackedResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        self.0.resolve(uri, config, timeout).map_err(wrap_not_sent)
    }
}

#[derive(Debug, Default)]
struct TrackedConnector(DefaultConnector);

impl Connector<()> for TrackedConnector {
    type Out = Box<dyn Transport>;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<()>,
    ) -> Result<Option<Self::Out>, Error> {
        self.0.connect(details, chained).map_err(wrap_not_sent)
    }
}

pub(crate) fn agent(global: Duration) -> Agent {
    let config = Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_resolve(Some(CONNECT_TIMEOUT))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(global))
        .build();
    Agent::with_parts(
        config,
        TrackedConnector::default(),
        TrackedResolver::default(),
    )
}
