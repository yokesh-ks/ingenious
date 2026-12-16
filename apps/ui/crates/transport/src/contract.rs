//! The behaviour every socket must give the connection, run the same way
//! against the in-memory host, the desktop socket and the browser socket.
//!
//! The host on the other end echoes each message and closes the socket
//! when it receives [`DROP`](crate::memory::DROP).

use std::time::Duration;

use futures::{channel::mpsc, stream::StreamExt};

use crate::{
    connection::{self, Backoff, Client, Connector, Event},
    memory::DROP,
};

const FAST: Backoff = Backoff {
    first: Duration::from_millis(10),
    max: Duration::from_millis(50),
};

async fn next(events: &mut mpsc::UnboundedReceiver<Event>) -> Event {
    events
        .next()
        .await
        .expect("the connection ended while a test waited for an event")
}

async fn expect(events: &mut mpsc::UnboundedReceiver<Event>, want: Event) {
    let got = next(events).await;
    assert_eq!(got, want);
}

/// Run `body` against a fresh connection to `url`, driving it alongside.
/// `body` must close the client; the scenario ends when the driver does.
async fn scenario<C, F, Fut>(connector: C, url: &str, body: F)
where
    C: Connector,
    F: FnOnce(Client, mpsc::UnboundedReceiver<Event>) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let (client, events, driver) = connection::connect(connector, url, FAST);
    futures::join!(driver, body(client, events));
}

/// Messages go out and the host's answers come back.
pub async fn echoes<C: Connector>(connector: C, url: &str) {
    scenario(connector, url, |client, mut events| async move {
        client.send("hello");
        expect(&mut events, Event::Connected { resumed: false }).await;
        expect(&mut events, Event::Message("hello".into())).await;
        client.close();
    })
    .await;
}

/// After a lost socket the connection reconnects, says it resumed, and
/// re-sends what the UI subscribed to.
pub async fn resumes_subscriptions<C: Connector>(connector: C, url: &str) {
    scenario(connector, url, |client, mut events| async move {
        client.subscribe("frames", "attach");
        expect(&mut events, Event::Connected { resumed: false }).await;
        expect(&mut events, Event::Message("attach".into())).await;
        client.send(DROP);
        expect(&mut events, Event::Disconnected).await;
        expect(&mut events, Event::Connected { resumed: true }).await;
        expect(&mut events, Event::Message("attach".into())).await;
        client.close();
    })
    .await;
}

/// What the UI sends while disconnected goes out once it reconnects.
pub async fn sends_what_was_queued_offline<C: Connector>(connector: C, url: &str) {
    scenario(connector, url, |client, mut events| async move {
        client.send("first");
        expect(&mut events, Event::Connected { resumed: false }).await;
        expect(&mut events, Event::Message("first".into())).await;
        client.send(DROP);
        expect(&mut events, Event::Disconnected).await;
        client.send("while away");
        expect(&mut events, Event::Connected { resumed: true }).await;
        expect(&mut events, Event::Message("while away".into())).await;
        client.close();
    })
    .await;
}

/// A subscription the UI ended is not re-sent.
pub async fn forgets_ended_subscriptions<C: Connector>(connector: C, url: &str) {
    scenario(connector, url, |client, mut events| async move {
        client.subscribe("frames", "attach");
        expect(&mut events, Event::Connected { resumed: false }).await;
        expect(&mut events, Event::Message("attach".into())).await;
        client.unsubscribe("frames");
        client.send(DROP);
        expect(&mut events, Event::Disconnected).await;
        expect(&mut events, Event::Connected { resumed: true }).await;
        client.send("marker");
        expect(&mut events, Event::Message("marker".into())).await;
        client.close();
    })
    .await;
}

/// Dropping every handle ends the connection, like closing it.
pub async fn ends_when_every_handle_is_dropped<C: Connector>(connector: C, url: &str) {
    scenario(connector, url, |client, mut events| async move {
        client.send("hello");
        expect(&mut events, Event::Connected { resumed: false }).await;
        expect(&mut events, Event::Message("hello".into())).await;
        drop(client);
    })
    .await;
}

/// Every scenario, in order. `make` builds a fresh connector for each.
pub async fn run_all<C: Connector>(make: impl Fn() -> C, url: &str) {
    echoes(make(), url).await;
    resumes_subscriptions(make(), url).await;
    sends_what_was_queued_offline(make(), url).await;
    forgets_ended_subscriptions(make(), url).await;
    ends_when_every_handle_is_dropped(make(), url).await;
}
