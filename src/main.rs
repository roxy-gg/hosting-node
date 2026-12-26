use anyhow::{Context, Result, bail};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::post,
};
#[cfg(unix)]
use axum_server::tls_rustls::RustlsConfig;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn digest(data: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(data))
}

fn secret() -> String {
    hex::encode(rand::random::<[u8; 32]>())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// StateDirectory is private to the gateway account, not the agent's Linux user.
fn init(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir.join("devices"))?;
    if !dir.join("cert.der").exists() {
        let cert = rcgen::generate_simple_self_signed(vec!["roxy.local".to_owned()])?;
        fs::write(dir.join("key.der"), cert.signing_key.serialize_der())?;
        fs::write(dir.join("cert.der"), cert.cert.der())?;
    }
    Ok(())
}

// Pair issuance runs in a separate CLI process. Serialize it with redemption so an
// in-flight attempt cannot consume a newer code or provision two devices.
fn pairing_lock(dir: &Path) -> Result<fs::File> {
    let lock = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("pair.lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn issue(dir: &Path) -> Result<String> {
    let _lock = pairing_lock(dir)?;
    let pin = digest(fs::read(dir.join("cert.der"))?);
    let key = secret();
    fs::write(
        dir.join("pending"),
        format!("{}:{}", digest(&key), now() + 900),
    )?;
    fs::rename(dir.join("pending"), dir.join("pair"))?;
    Ok(format!("rxhost_pair_{pin}.{key}"))
}

fn redeem(dir: &Path, key: &str) -> Result<String> {
    let _lock = pairing_lock(dir)?;
    let record = fs::read_to_string(dir.join("pair"))?;
    let (expected, expiry) = record.split_once(':').context("invalid pairing")?;
    if digest(key) != expected || now() >= expiry.parse::<u64>()? {
        bail!("invalid pairing");
    }
    fs::remove_file(dir.join("pair"))?;
    let token = secret();
    fs::write(dir.join("devices").join(digest(&token)), now().to_string())?;
    Ok(token)
}

#[derive(Clone)]
struct Gateway {
    dir: PathBuf,
    runtime: reqwest::Client,
}

async fn pair(
    State(g): State<Gateway>,
    Json(input): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let key = input["key"].as_str().ok_or(StatusCode::BAD_REQUEST)?;
    let token = redeem(&g.dir, key).map_err(|_| StatusCode::UNAUTHORIZED)?;
    Ok(Json(json!({"token":token})))
}

async fn authorize(
    State(g): State<Gateway>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let token = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if !g.dir.join("devices").join(digest(token)).is_file() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(req).await)
}

async fn call(
    State(g): State<Gateway>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, StatusCode> {
    let mut request = g.runtime.post("http://localhost/v1/call");
    if headers.get("content-encoding").is_some_and(|v| v == "gzip") {
        request = request.header("content-encoding", "gzip");
    }
    let response = request
        .body(body)
        .send()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let status = response.status();
    let data = response
        .bytes()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Body::from(data))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn router(g: Gateway) -> Router {
    Router::new()
        .route(
            "/v1/call",
            post(call).layer(DefaultBodyLimit::max(64 * 1024 * 1024)),
        )
        .route_layer(middleware::from_fn_with_state(g.clone(), authorize))
        .route("/v1/pair", post(pair).layer(DefaultBodyLimit::max(1024)))
        .layer(tower::limit::ConcurrencyLimitLayer::new(16))
        .with_state(g)
}

#[tokio::main]
async fn main() -> Result<()> {
    let dir = PathBuf::from("/var/lib/roxy-host");
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("init") => init(&dir)?,
        Some("pair") => println!("{}", issue(&dir)?),
        Some("devices") => {
            for device in fs::read_dir(dir.join("devices"))? {
                println!("{}", device?.file_name().to_string_lossy());
            }
        }
        Some("revoke") => {
            let id = args.get(2).context("device id required")?;
            if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                bail!("invalid device id");
            }
            fs::remove_file(dir.join("devices").join(id))?;
        }
        #[cfg(unix)]
        Some("serve") => {
            let tls = RustlsConfig::from_der(
                vec![fs::read(dir.join("cert.der"))?],
                fs::read(dir.join("key.der"))?,
            )
            .await?;
            let runtime = reqwest::Client::builder()
                .unix_socket("/run/roxy/runtime.sock")
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(90))
                .build()?;
            let addr = std::net::SocketAddr::from(([0, 0, 0, 0], 7443));
            axum_server::bind_rustls(addr, tls)
                .serve(router(Gateway { dir, runtime }).into_make_service())
                .await?;
        }
        _ => bail!("usage: roxy-host init|serve|pair|devices|revoke DEVICE_ID"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    #[tokio::test]
    async fn pairing_is_pinned_single_use_expiring_and_revocable() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        init(dir)?;
        let code = issue(dir)?;
        let (pin, key) = code.split_once('.').unwrap();
        assert!(pin.ends_with(&digest(fs::read(dir.join("cert.der"))?)));
        assert!(redeem(dir, "wrong").is_err());
        let token = redeem(dir, key)?;
        assert!(redeem(dir, key).is_err());
        fs::write(dir.join("pair"), format!("{}:0", digest(key)))?;
        assert!(redeem(dir, key).is_err());
        let second = redeem(dir, issue(dir)?.split_once('.').unwrap().1)?;
        assert_ne!(token, second);
        fs::remove_file(dir.join("devices").join(digest(&token)))?;
        let app = router(Gateway {
            dir: dir.to_owned(),
            runtime: reqwest::Client::new(),
        });
        let req = Request::post("/v1/call")
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())?;
        assert_eq!(app.oneshot(req).await?.status(), StatusCode::UNAUTHORIZED);
        Ok(())
    }
}
