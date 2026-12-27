// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

#![cfg(all(unix, feature = "unix-socket-tests"))]
#![allow(missing_docs)]

use std::time::Duration;

use gvm_client::{GmpClient, GvmError};
use gvm_connection::{ConnectionError, GvmConnection, UnixSocketConnection};
use gvm_gmp::commands::version::GetVersionRequest;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

const REQUEST: &[u8] = b"<get_version/>";
const RESPONSE: &[u8] = br#"<get_version_response status="200" status_text="OK"><version>22.8</version></get_version_response>"#;

async fn expect_version_request(peer: &mut UnixStream) {
    let mut request = vec![0; REQUEST.len()];
    peer.read_exact(&mut request).await.expect("read request");
    assert_eq!(request, REQUEST);
}

#[tokio::test]
async fn cancelled_buffered_read_closes_session_before_another_request() {
    timeout(Duration::from_secs(5), async {
        let dir = tempfile::tempdir().expect("socket directory");
        let path = dir.path().join("gvmd.sock");
        let listener = UnixListener::bind(&path).expect("bind listener");
        let (client, mut peer) = tokio::join!(
            GmpClient::connect(UnixSocketConnection::with_path(&path)),
            async {
                let (mut peer, _) = listener.accept().await.expect("accept client");
                expect_version_request(&mut peer).await;
                peer.write_all(RESPONSE).await.expect("negotiate version");
                peer
            },
        );
        let mut client = client.expect("connect client");

        // The peer observes the request but withholds the reply. Dropping the
        // still-pending future must close this session, not just stop reading.
        {
            let request = client.execute(GetVersionRequest::new());
            tokio::pin!(request);
            tokio::select! {
                result = &mut request => panic!("request completed without a reply: {result:?}"),
                () = expect_version_request(&mut peer) => {}
            }
        }

        assert!(!client.connection().is_connected());
        assert!(matches!(
            client.execute(GetVersionRequest::new()).await,
            Err(GvmError::Connection(ConnectionError::NotConnected)),
        ));
        assert_eq!(peer.read(&mut [0]).await.expect("observe peer EOF"), 0);

        // A fresh session can exchange complete frames repeatedly.
        let peer_task = tokio::spawn(async move {
            let (mut peer, _) = listener.accept().await.expect("accept reconnect");
            for _ in 0..2 {
                expect_version_request(&mut peer).await;
                peer.write_all(RESPONSE).await.expect("reply");
            }
        });
        client.connection_mut().connect().await.expect("reconnect");
        for _ in 0..2 {
            client
                .execute(GetVersionRequest::new())
                .await
                .expect("complete exchange");
        }
        peer_task.await.expect("serve fresh session");
    })
    .await
    .expect("cancellation test deadline");
}
