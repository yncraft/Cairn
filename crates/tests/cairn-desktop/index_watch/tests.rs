// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{WatchRetryDecision, WatchRetryPolicy};
use std::time::Duration;

#[test]
fn watch_retry_policy_separates_connect_and_request_budgets() {
    let mut policy = WatchRetryPolicy::default();
    assert_eq!(
        policy.on_connect_failure(),
        WatchRetryDecision::Retry(Duration::from_millis(250))
    );
    assert_eq!(
        policy.on_connect_failure(),
        WatchRetryDecision::Retry(Duration::from_millis(500))
    );
    policy.on_connected();
    assert_eq!(
        policy.on_connect_failure(),
        WatchRetryDecision::Retry(Duration::from_millis(250))
    );
    assert_eq!(
        policy.on_request_failure(),
        WatchRetryDecision::Retry(Duration::from_millis(250))
    );
    assert_eq!(
        policy.on_request_failure(),
        WatchRetryDecision::Retry(Duration::from_millis(500))
    );
    assert_eq!(policy.on_request_failure(), WatchRetryDecision::Terminal);
    policy.on_listener_response();
    assert_eq!(
        policy.on_request_failure(),
        WatchRetryDecision::Retry(Duration::from_millis(250))
    );
}

#[test]
fn watch_retry_policy_connect_budget_is_terminal_at_the_limit() {
    let mut policy = WatchRetryPolicy::default();
    for _ in 1..40 {
        assert!(matches!(
            policy.on_connect_failure(),
            WatchRetryDecision::Retry(_)
        ));
    }
    assert_eq!(policy.on_connect_failure(), WatchRetryDecision::Terminal);
}

#[test]
fn watch_retry_policy_throttle_backoff_caps_without_terminating() {
    let mut policy = WatchRetryPolicy::default();
    assert_eq!(policy.on_throttled(), Duration::from_millis(250));
    assert_eq!(policy.on_throttled(), Duration::from_millis(500));
    assert_eq!(policy.on_throttled(), Duration::from_millis(1000));
    assert_eq!(policy.on_throttled(), Duration::from_millis(2000));
    assert_eq!(policy.on_throttled(), Duration::from_millis(2000));
}

#[test]
fn watch_retry_throttle_survives_baseline_probes_and_resets_on_progress() {
    let mut policy = WatchRetryPolicy::default();
    assert_eq!(policy.on_throttled(), Duration::from_millis(250));
    assert_eq!(policy.on_throttled(), Duration::from_millis(500));

    policy.on_baseline_response();
    assert_eq!(
        policy.on_throttled(),
        Duration::from_millis(1000),
        "a baseline probe response (since at zero) must not reset the throttle counter"
    );

    policy.on_listener_response();
    assert_eq!(
        policy.on_throttled(),
        Duration::from_millis(250),
        "a real listener success resets the throttle counter"
    );

    let mut policy = WatchRetryPolicy::default();
    assert_eq!(
        policy.on_request_failure(),
        WatchRetryDecision::Retry(Duration::from_millis(250))
    );
    policy.on_baseline_response();
    assert_eq!(
        policy.on_request_failure(),
        WatchRetryDecision::Retry(Duration::from_millis(250)),
        "connect/request counters keep resetting on any Ok response, probes included"
    );
}

#[cfg(windows)]
mod reconnect {
    use super::super::{WatchUpdate, watch_index};
    use cairn_client::{FramedPipeStream, ServiceSession};
    use cairn_protocol::message::{
        ClientRequest, Envelope, IndexCursor, PROTOCOL_VERSION, ResponsePayload,
    };
    use std::time::Duration;
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
    use tokio::sync::watch;

    type Pipe = FramedPipeStream<NamedPipeServer>;

    async fn request(pipe: &mut Pipe) -> ClientRequest {
        loop {
            if let Some(req) = pipe.try_decode().unwrap() {
                return req;
            }
            assert_ne!(pipe.read_more(&mut [0; 512]).await.unwrap(), 0);
        }
    }

    async fn respond(pipe: &mut Pipe, payload: ResponsePayload) {
        pipe.write_frame(
            PROTOCOL_VERSION,
            &Envelope {
                volumes: Vec::new(),
                payload,
            },
        )
        .await
        .unwrap();
    }

    async fn expect_poll(pipe: &mut Pipe, expected: IndexCursor) {
        let ClientRequest::WaitForIndexChange { since, .. } = request(pipe).await else {
            panic!("expected an index poll");
        };
        assert_eq!(since, expected);
    }

    #[tokio::test]
    async fn reconnect_distinguishes_a_fresh_baseline_from_an_idle_poll() {
        tokio::time::timeout(Duration::from_secs(10), async {
            let name = format!(r"\\.\pipe\cairn.watch.{}", std::process::id());
            let mut server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&name)
                .unwrap();
            let (tx, mut rx) = watch::channel(None);
            let listener = tokio::spawn(watch_index(ServiceSession::for_pipe(&name), tx));
            for epoch in [17, 17, 22] {
                server.connect().await.unwrap();
                let mut pipe = FramedPipeStream::new(server);
                server = ServerOptions::new().create(&name).unwrap();
                assert!(matches!(
                    request(&mut pipe).await,
                    ClientRequest::Hello { .. }
                ));
                respond(
                    &mut pipe,
                    ResponsePayload::HelloAck {
                        server_protocol_version: PROTOCOL_VERSION.into(),
                        caller_is_admin: false,
                    },
                )
                .await;
                let cursor = IndexCursor { epoch, revision: 9 };
                expect_poll(&mut pipe, IndexCursor::ZERO).await;
                for first in [true, false] {
                    respond(&mut pipe, ResponsePayload::IndexRevision { cursor }).await;
                    rx.changed().await.unwrap();
                    assert!(matches!(
                        rx.borrow_and_update().as_deref(),
                        Some(WatchUpdate::Revision {
                            cursor: actual,
                            baseline,
                            ..
                        }) if *actual == cursor && *baseline == first
                    ));
                    expect_poll(&mut pipe, cursor).await;
                }
                pipe.inner().disconnect().unwrap();
            }
            listener.abort();
        })
        .await
        .expect("watcher did not renew the pipe");
    }
}
