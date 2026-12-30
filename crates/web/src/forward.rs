use anyhow::{Result, ensure};
use axum::{
    body::Body,
    extract::Request,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;

fn trim(headers: &mut HeaderMap) {
    let fields = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(|value| value.trim().to_string())
        .collect::<Vec<_>>();
    for field in fields {
        headers.remove(field);
    }
    for name in [
        "connection",
        "proxy-connection",
        "keep-alive",
        "transfer-encoding",
        "te",
        "trailer",
        "upgrade",
    ] {
        headers.remove(name);
    }
}

pub async fn send(port: u16, mut request: Request) -> Result<Response> {
    let upgrade = request
        .headers()
        .get(header::UPGRADE)
        .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"websocket"));
    let downstream = if upgrade {
        Some(hyper::upgrade::on(&mut request))
    } else {
        trim(request.headers_mut());
        None
    };
    for header in [
        "forwarded",
        "x-forwarded-for",
        "x-forwarded-port",
        "x-forwarded-host",
        "x-forwarded-proto",
    ] {
        request.headers_mut().remove(header);
    }
    let socket = TcpStream::connect(("127.0.0.1", port)).await?;
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(TokioIo::new(socket)).await?;
    tokio::spawn(connection.with_upgrades());
    let mut response = sender.send_request(request).await?;
    if response.status() == StatusCode::SWITCHING_PROTOCOLS {
        let Some(downstream) = downstream else {
            return Ok(StatusCode::BAD_GATEWAY.into_response());
        };
        ensure!(
            response.headers().contains_key(header::UPGRADE),
            "Invalid upgrade"
        );
        let upstream = hyper::upgrade::on(&mut response);
        tokio::spawn(async move {
            if let Ok((client, server)) = tokio::try_join!(downstream, upstream) {
                let _ = tokio::io::copy_bidirectional(
                    &mut TokioIo::new(client),
                    &mut TokioIo::new(server),
                )
                .await;
            }
        });
    } else {
        trim(response.headers_mut());
    }
    Ok(response.map(Body::new))
}
