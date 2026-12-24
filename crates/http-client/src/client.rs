//! Sending requests.

use std::io::Read as _;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::error::{Error, Result};
use crate::progress::{Cancel, Progress, Reporter};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(15);

/// The most a request takes unless it says otherwise.
const DEFAULT_LIMIT: usize = 1024 * 1024;

/// The time the contents of an answer may take to arrive, unless the request says otherwise.
const DEFAULT_PATIENCE: Duration = Duration::from_secs(30);

/// Sends requests, and keeps connections open for the next one to the same server. Clones share
/// them.
#[derive(Debug, Clone)]
pub struct Client {
    agent: Agent,
}

impl Client {
    /// A client that introduces itself as `user_agent`, such as `Reader/1.0`.
    pub fn new(user_agent: &str) -> Self {
        Self::with_encryption(user_agent, true)
    }

    /// A client that also accepts addresses without encryption, for a server on this computer in
    /// a test.
    pub fn for_local_tests(user_agent: &str) -> Self {
        Self::with_encryption(user_agent, false)
    }

    fn with_encryption(user_agent: &str, is_required: bool) -> Self {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();

        // This covers redirects as well.
        let config = Agent::config_builder()
            .https_only(is_required)
            .tls_config(tls)
            .user_agent(user_agent)
            .timeout_resolve(Some(CONNECT_TIMEOUT))
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_send_request(Some(ANSWER_TIMEOUT))
            .timeout_send_body(Some(ANSWER_TIMEOUT))
            .timeout_recv_response(Some(ANSWER_TIMEOUT))
            .build();

        Self {
            agent: config.into(),
        }
    }

    /// Prepares to get what is at `url`.
    pub fn get<'a>(&'a self, url: &'a str) -> Request<'a> {
        Request {
            agent: &self.agent,
            url,
            accept: None,
            body: None,
            limit: DEFAULT_LIMIT,
            patience: DEFAULT_PATIENCE,
        }
    }

    /// Prepares to send `body` to `url`.
    ///
    /// ```no_run
    /// # fn search(client: &http_client::Client) -> http_client::Result<Vec<u8>> {
    /// client
    ///     .post("https://example.com/search", "application/json", br#"{"name": "Ada"}"#)
    ///     .accept("application/json")
    ///     .send()
    /// # }
    /// ```
    pub fn post<'a>(&'a self, url: &'a str, content_type: &'a str, body: &'a [u8]) -> Request<'a> {
        Request {
            body: Some((content_type, body)),
            ..self.get(url)
        }
    }
}

/// A request that has not been sent yet.
#[derive(Debug)]
#[must_use = "send it with `.send()` or `.download(...)`"]
pub struct Request<'a> {
    agent: &'a Agent,
    url: &'a str,
    accept: Option<&'a str>,
    body: Option<(&'a str, &'a [u8])>,
    limit: usize,
    patience: Duration,
}

impl<'a> Request<'a> {
    /// Asks for an answer of this type, such as `application/json`.
    pub fn accept(mut self, media_type: &'a str) -> Self {
        self.accept = Some(media_type);
        self
    }

    /// Refuses answers of more than `bytes`. The usual limit is 1 MB.
    pub fn limit(mut self, bytes: usize) -> Self {
        self.limit = bytes;
        self
    }

    /// Sets how long the contents may take to arrive. The usual limit is 30 seconds.
    pub fn patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// Sends the request and waits for the whole answer.
    ///
    /// # Errors
    ///
    /// Fails when the server cannot be reached, answers with an error, or sends too much.
    pub fn send(self) -> Result<Vec<u8>> {
        self.download(&Cancel::new(), |_| {})
    }

    /// Like [`Request::send`], for something large. `report` hears how far it is a few times a
    /// second.
    ///
    /// # Errors
    ///
    /// Also fails with [`Error::Cancelled`] once `cancel` is used.
    pub fn download(self, cancel: &Cancel, report: impl FnMut(Progress)) -> Result<Vec<u8>> {
        const PIECE: usize = 64 * 1024;

        let limit = self.limit;
        let mut response = self.start()?;

        let total = response.body().content_length();
        if total.is_some_and(|total| total > limit as u64) {
            return Err(Error::TooLarge { limit });
        }

        let mut reader = response.body_mut().as_reader();
        let mut reporter = Reporter::new(report);
        let mut piece = vec![0; PIECE];
        let mut received = Vec::with_capacity(total.unwrap_or(0) as usize);

        loop {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }

            let length = reader.read(&mut piece).map_err(Error::Interrupted)?;
            if length == 0 {
                return Ok(received);
            }

            if received.len() + length > limit {
                return Err(Error::TooLarge { limit });
            }

            received.extend_from_slice(&piece[..length]);
            reporter.update(received.len(), total);
        }
    }

    /// Sends the request and waits for the beginning of the answer.
    fn start(self) -> Result<ureq::http::Response<ureq::Body>> {
        let accept = self.accept.unwrap_or("*/*");

        let response = match self.body {
            None => self
                .agent
                .get(self.url)
                .header("Accept", accept)
                .config()
                .timeout_recv_body(Some(self.patience))
                .build()
                .call(),
            Some((content_type, body)) => self
                .agent
                .post(self.url)
                .header("Accept", accept)
                .header("Content-Type", content_type)
                .config()
                .timeout_recv_body(Some(self.patience))
                .build()
                .send(body),
        };

        Ok(response?)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    /// Answers one request with `answer`, and returns the address to ask.
    fn serve(answer: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("it is bound");

        thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("a request");
            let mut lines = BufReader::new(stream.try_clone().expect("the same stream")).lines();
            while lines
                .next()
                .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
            {}

            // The client may hang up before it has read everything.
            let _ = stream.write_all(&answer);
        });

        format!("http://{address}/")
    }

    fn answer(status: &str, body: &[u8]) -> Vec<u8> {
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );

        [head.as_bytes(), body].concat()
    }

    fn client() -> Client {
        Client::for_local_tests("tests")
    }

    #[test]
    fn an_answer_arrives_whole_and_reports_its_progress() {
        let body = vec![7; 200_000];
        let url = serve(answer("200 OK", &body));
        let mut last = Progress::default();

        let received = client()
            .get(&url)
            .download(&Cancel::new(), |progress| last = progress)
            .expect("the server answers");

        assert_eq!(received, body);
        assert_eq!(last.received, 200_000);
        assert_eq!(last.fraction(), 1.0);
    }

    #[test]
    fn an_answer_over_the_limit_is_refused() {
        let url = serve(answer("200 OK", &[0; 100]));
        let refused = client().get(&url).limit(99).send();

        assert!(matches!(refused, Err(Error::TooLarge { limit: 99 })));
    }

    #[test]
    fn an_answer_that_hides_its_size_is_still_limited() {
        let mut endless = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
        endless.extend([0; 100]);
        let refused = client().get(&serve(endless)).limit(99).send();

        assert!(matches!(refused, Err(Error::TooLarge { limit: 99 })));
    }

    #[test]
    fn an_error_status_is_an_error() {
        let url = serve(answer("404 Not Found", b"nothing here"));
        assert!(matches!(client().get(&url).send(), Err(Error::Status(404))));
    }

    #[test]
    fn a_cancelled_download_stops() {
        let url = serve(answer("200 OK", &[0; 100]));
        let cancel = Cancel::new();
        cancel.cancel();

        let stopped = client().get(&url).download(&cancel, |_| {});
        assert!(matches!(stopped, Err(Error::Cancelled)));
    }

    #[test]
    fn addresses_without_encryption_are_refused() {
        let refused = Client::new("tests").get("http://127.0.0.1:9/").send();
        assert!(matches!(refused, Err(Error::Unreachable(_))));
    }
}
