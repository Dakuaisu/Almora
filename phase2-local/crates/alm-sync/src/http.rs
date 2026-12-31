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

/// Why a public file was not fetched.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FetchError {
    /// The address, or one it leads to, is not HTTPS.
    NotSecure,
    /// No answer in time, or none that is the file.
    NoAnswer,
    TooLarge,
    /// The answer ended, or stopped coming, before the whole file was here.
    Cut,
}

/// How a public file, such as a release of the app, is fetched. It is asked for without any
/// sign-in, and nothing about the device goes with it.
#[derive(Clone, Copy, Debug)]
pub struct Fetch {
    pub limit: u64,
    /// The longest wait for the answer to begin, and for the whole file.
    pub answer: Duration,
    pub whole: Duration,
    /// Only a test's own server is asked without it.
    pub https_only: bool,
}

impl Fetch {
    /// The whole file at `url`, following a release's redirects to its storage.
    ///
    /// # Errors
    /// See [`FetchError`]; a part of a file is never returned.
    pub fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        let config = Agent::config_builder()
            .https_only(self.https_only)
            .max_redirects(5)
            .timeout_resolve(Some(CONNECT_TIMEOUT))
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_recv_response(Some(self.answer))
            .timeout_global(Some(self.whole))
            .build();
        let mut answer =
            Agent::new_with_config(config)
                .get(url)
                .call()
                .map_err(|error| match error {
                    Error::RequireHttpsOnly(_) => FetchError::NotSecure,
                    _ => FetchError::NoAnswer,
                })?;
        let body = answer.body_mut();
        if body.content_length().is_some_and(|size| size > self.limit) {
            return Err(FetchError::TooLarge);
        }
        body.with_config()
            .limit(self.limit)
            .read_to_vec()
            .map_err(|error| match error {
                Error::BodyExceedsLimit(_) => FetchError::TooLarge,
                _ => FetchError::Cut,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Fetch, FetchError};
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    /// Answers each request in turn, then keeps the connection open for `after`.
    fn server(answers: Vec<String>, after: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let reader = BufReader::new(stream.try_clone().unwrap());
                for line in reader.lines() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                stream.write_all(answer.as_bytes()).unwrap();
                std::thread::sleep(after);
            }
        });
        url
    }

    fn whole(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    const PLAIN: Fetch = Fetch {
        limit: 16,
        answer: Duration::from_millis(400),
        whole: Duration::from_millis(800),
        https_only: false,
    };

    #[test]
    fn a_whole_file_within_its_limit_is_fetched_through_a_redirect() {
        let there = server(vec![whole("sixteen letters!")], Duration::ZERO);
        let moved =
            format!("HTTP/1.1 302 Found\r\nLocation: {there}/file\r\nContent-Length: 0\r\n\r\n");
        let here = server(vec![moved], Duration::ZERO);
        assert_eq!(PLAIN.get(&here).unwrap(), b"sixteen letters!");
    }

    #[test]
    fn a_file_over_its_limit_is_refused_whether_it_says_so_or_not() {
        let said = server(vec![whole("seventeen letters")], Duration::ZERO);
        assert_eq!(PLAIN.get(&said), Err(FetchError::TooLarge));
        let unsaid = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nseventeen letters";
        let unsaid = server(vec![unsaid.into()], Duration::ZERO);
        assert_eq!(PLAIN.get(&unsaid), Err(FetchError::TooLarge));
    }

    #[test]
    fn a_cut_or_stopped_file_and_a_silent_server_give_nothing() {
        let half = "HTTP/1.1 200 OK\r\nContent-Length: 16\r\n\r\nsixteen";
        let cut = server(vec![half.into()], Duration::ZERO);
        assert_eq!(PLAIN.get(&cut), Err(FetchError::Cut));
        let begun = Instant::now();
        let stopped = server(vec![half.into()], Duration::from_secs(20));
        assert_eq!(PLAIN.get(&stopped), Err(FetchError::Cut));
        let silent = server(vec![String::new()], Duration::from_secs(20));
        assert_eq!(PLAIN.get(&silent), Err(FetchError::NoAnswer));
        assert!(begun.elapsed() < Duration::from_secs(10));
        let missing = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
        let missing = server(vec![missing.into()], Duration::ZERO);
        assert_eq!(PLAIN.get(&missing), Err(FetchError::NoAnswer));
    }

    #[test]
    fn plain_http_is_refused_before_anything_is_asked() {
        let https = Fetch {
            https_only: true,
            ..PLAIN
        };
        assert_eq!(
            https.get("http://127.0.0.1:9/latest.json"),
            Err(FetchError::NotSecure)
        );
    }
}
