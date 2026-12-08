use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::support::{BoxFuture, HttpRequest, HttpResponse, Transport, TransportError};

type Reply = Result<HttpResponse, TransportError>;
type Responder = Box<dyn Fn(&HttpRequest) -> Reply + Send + Sync>;

enum Queued {
    Fixed(Reply),
    Dynamic(Responder),
}

#[derive(Default)]
struct State {
    queue: VecDeque<Queued>,
    routes: BTreeMap<String, VecDeque<Queued>>,
    requests: Vec<HttpRequest>,
}

/// [`Transport`] with scripted replies, recording every request.
///
/// Replies are queued per GraphQL operation name ([`FakeTransport::on`], preferred, for example
/// `SdkProduct`) or globally ([`FakeTransport::queue`]). A request without a scripted reply
/// fails with a connection error instead of reaching the network.
#[derive(Default)]
pub struct FakeTransport {
    state: Mutex<State>,
}

impl fmt::Debug for FakeTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeTransport")
            .field("requests", &self.request_count())
            .finish_non_exhaustive()
    }
}

impl FakeTransport {
    /// Creates a transport without scripted replies.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues a response for any operation, consumed in order.
    pub fn queue(&self, response: HttpResponse) -> &Self {
        self.state().queue.push_back(Queued::Fixed(Ok(response)));
        self
    }

    /// Queues a connection failure for any operation.
    pub fn queue_error(&self) -> &Self {
        self.state()
            .queue
            .push_back(Queued::Fixed(Err(connection_failure())));
        self
    }

    /// Queues a failure for any operation, for example [`TransportError::TooLarge`].
    pub fn queue_failure(&self, error: TransportError) -> &Self {
        self.state().queue.push_back(Queued::Fixed(Err(error)));
        self
    }

    /// Queues a function that builds the reply from the request it receives.
    pub fn queue_responder<F>(&self, responder: F) -> &Self
    where
        F: Fn(&HttpRequest) -> Reply + Send + Sync + 'static,
    {
        self.state()
            .queue
            .push_back(Queued::Dynamic(Box::new(responder)));
        self
    }

    /// Queues a response for one operation (for example `SdkProduct`), consumed in order and
    /// preferred over [`FakeTransport::queue`].
    pub fn on(&self, operation: &str, response: HttpResponse) -> &Self {
        self.route(operation, Queued::Fixed(Ok(response)))
    }

    /// Queues a connection failure for one operation.
    pub fn on_error(&self, operation: &str) -> &Self {
        self.route(operation, Queued::Fixed(Err(connection_failure())))
    }

    /// Queues a failure for one operation, for example [`TransportError::TooLarge`].
    pub fn on_failure(&self, operation: &str, error: TransportError) -> &Self {
        self.route(operation, Queued::Fixed(Err(error)))
    }

    /// Queues a function that builds the reply for one operation.
    pub fn on_responder<F>(&self, operation: &str, responder: F) -> &Self
    where
        F: Fn(&HttpRequest) -> Reply + Send + Sync + 'static,
    {
        self.route(operation, Queued::Dynamic(Box::new(responder)))
    }

    fn route(&self, operation: &str, queued: Queued) -> &Self {
        self.state()
            .routes
            .entry(operation.to_owned())
            .or_default()
            .push_back(queued);
        self
    }

    /// All requests received so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<HttpRequest> {
        self.state().requests.clone()
    }

    /// The requests received for one operation.
    #[must_use]
    pub fn requests_for(&self, operation: &str) -> Vec<HttpRequest> {
        self.state()
            .requests
            .iter()
            .filter(|request| request.operation() == operation)
            .cloned()
            .collect()
    }

    /// Number of requests received so far.
    #[must_use]
    pub fn request_count(&self) -> usize {
        self.state().requests.len()
    }
}

fn connection_failure() -> TransportError {
    TransportError::connection("The HTTP exchange could not be completed.")
}

impl Transport for FakeTransport {
    fn send(&self, request: HttpRequest) -> BoxFuture<'_, Reply> {
        let operation = request.operation();
        let next = {
            let mut state = self.state();
            state.requests.push(request.clone());

            state
                .routes
                .get_mut(&operation)
                .and_then(VecDeque::pop_front)
                .or_else(|| state.queue.pop_front())
        };
        let reply = match next {
            Some(Queued::Fixed(reply)) => reply,
            Some(Queued::Dynamic(responder)) => responder(&request),
            None => Err(TransportError::connection(
                "No scripted response for this request.",
            )),
        };

        Box::pin(async move { reply })
    }
}
