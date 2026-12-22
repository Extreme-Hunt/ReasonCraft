//! A client that connects and then does nothing holds the channel only for
//! a moment: launches after it still hand their files over.

use std::io::Write as _;

use super::*;

/// Connect to `scope`, send `bytes`, and keep the connection.
fn stalled(scope: &str, bytes: &[u8]) -> platform::Conn {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut conn = platform::connect(scope, deadline).unwrap();
    conn.write_all(bytes).unwrap();
    conn
}

/// A launch after `client` stalled hands over well within its own time.
fn next_launch_gets_through(scope: &str, inbox: &Inbox, client: platform::Conn) {
    let later = launch(scope, vec![file("later.rcraft")], QUICK);
    let handover = (inbox.rx.recv_timeout(Duration::from_secs(4))).expect("the channel is free");
    assert_eq!(handover.paths, [file("later.rcraft")]);
    handover.taken.send(()).unwrap();
    assert!(matches!(later.join().unwrap(), Claim::Forwarded));
    drop(client);
    platform::forget(scope);
}

#[test]
fn a_client_that_sends_too_little_is_dropped() {
    for bytes in [&b""[..], b"RCRAFT\x00\x01\x10"] {
        let scope = unique_scope();
        let inbox = first(&scope);
        let client = stalled(&scope, bytes);
        next_launch_gets_through(&scope, &inbox, client);
    }
}

#[test]
fn a_client_that_never_reads_the_answer_is_dropped() {
    let scope = unique_scope();
    let inbox = first(&scope);
    let message = protocol::encode(&[file("a.rcraft")]).unwrap();
    let client = stalled(&scope, &message);
    next(&inbox).taken.send(()).unwrap();
    next_launch_gets_through(&scope, &inbox, client);
}
