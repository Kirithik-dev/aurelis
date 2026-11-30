use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use qrcode::render::svg;
use qrcode::QrCode;
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, KeyPair, SanType};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::air::repository::{hash_session_token, AirDeviceRepository, AuthFailure};
use crate::errors::AppError;

pub const PAIRING_TTL_SECS: u64 = 180;

#[derive(Debug, Clone)]
pub struct TlsMaterial {
    pub ca_cert_der: Vec<u8>,
    pub cert_fingerprint: String,
    pub server_config: Arc<ServerConfig>,
}

#[derive(Debug, Clone)]
pub struct ActivePairingCode {
    pub code: String,
    pub expires_at: Instant,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequestPayload {
    pub pairing_code: String,
    #[serde(default)]
    pub device_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairResponsePayload {
    pub device_id: String,
    pub session_token: String,
    pub device_name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneGesturePayload {
    pub seq: u64,
    pub action: Option<String>,
    #[serde(default)]
    pub volume: Option<f32>,
    #[serde(default)]
    pub hand_detected: bool,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

pub trait PhoneCommandSink: Send + Sync + 'static {
    fn handle_pair_success(&self, device_id: String, device_name: String);
    fn handle_phone_gesture(
        &self,
        device_id: &str,
        device_name: &str,
        payload: PhoneGesturePayload,
    ) -> Result<(), &'static str>;
    fn handle_phone_disconnect(&self, device_id: &str);
    fn handle_reconnect_probe(&self, device_id: &str, device_name: &str);
    fn is_detection_active(&self) -> bool {
        false
    }
}

pub struct AirHttpsServer {
    pub lan_ip: String,
    pub https_port: u16,
    pub http_port: u16,
    pub cert_fingerprint: String,
    stop_flag: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl AirHttpsServer {
    pub fn start(
        cert_dir: &Path,
        frontend_roots: Vec<PathBuf>,
        repo: AirDeviceRepository,
        pairing_slot: Arc<std::sync::Mutex<Option<ActivePairingCode>>>,
        sink: Arc<dyn PhoneCommandSink>,
    ) -> Result<Self, AppError> {
        let lan_ip = detect_lan_ipv4().to_string();
        let tls = ensure_tls_identity(cert_dir, &lan_ip)?;

        let https_listener = TcpListener::bind(("0.0.0.0", 0))
            .map_err(|e| AppError::Internal(format!("Failed to bind AIR HTTPS listener: {e}")))?;
        https_listener.set_nonblocking(true).map_err(|e| {
            AppError::Internal(format!("Failed to configure AIR HTTPS listener: {e}"))
        })?;
        let https_port = https_listener
            .local_addr()
            .map_err(|e| AppError::Internal(format!("Failed to read HTTPS port: {e}")))?
            .port();

        let http_listener = TcpListener::bind(("0.0.0.0", 0)).map_err(|e| {
            AppError::Internal(format!("Failed to bind AIR CA helper listener: {e}"))
        })?;
        http_listener.set_nonblocking(true).map_err(|e| {
            AppError::Internal(format!("Failed to configure AIR HTTP helper listener: {e}"))
        })?;
        let http_port = http_listener
            .local_addr()
            .map_err(|e| AppError::Internal(format!("Failed to read HTTP helper port: {e}")))?
            .port();

        let stop_flag = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::new();

        // HTTPS Server Thread
        {
            let stop = Arc::clone(&stop_flag);
            let cfg = Arc::clone(&tls.server_config);
            let roots = frontend_roots.clone();
            let repo_c = repo.clone();
            let pair_c = Arc::clone(&pairing_slot);
            let sink_c = Arc::clone(&sink);
            let handle = std::thread::Builder::new()
                .name("aurelis-air-https".into())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        match https_listener.accept() {
                            Ok((stream, addr)) => {
                                let cfg_t = Arc::clone(&cfg);
                                let roots_t = roots.clone();
                                let repo_t = repo_c.clone();
                                let pair_t = Arc::clone(&pair_c);
                                let sink_t = Arc::clone(&sink_c);
                                std::thread::spawn(move || {
                                    handle_https_client(
                                        stream, addr, cfg_t, &roots_t, &repo_t, &pair_t, &*sink_t,
                                    );
                                });
                            }
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                std::thread::sleep(Duration::from_millis(35));
                            }
                            Err(_) => break,
                        }
                    }
                })
                .map_err(|e| {
                    AppError::Internal(format!("Failed to start AIR HTTPS thread: {e}"))
                })?;
            threads.push(handle);
        }

        // HTTP Certificate Trust Helper Thread (serves ONLY public CA cert & link to HTTPS companion)
        {
            let stop = Arc::clone(&stop_flag);
            let ca_der = tls.ca_cert_der.clone();
            let lan = lan_ip.clone();
            let handle = std::thread::Builder::new()
                .name("aurelis-air-ca-helper".into())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        match http_listener.accept() {
                            Ok((stream, _addr)) => {
                                handle_http_helper(stream, &ca_der, &lan, https_port);
                            }
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                std::thread::sleep(Duration::from_millis(50));
                            }
                            Err(_) => break,
                        }
                    }
                })
                .map_err(|e| {
                    AppError::Internal(format!("Failed to start AIR CA helper thread: {e}"))
                })?;
            threads.push(handle);
        }

        Ok(Self {
            lan_ip,
            https_port,
            http_port,
            cert_fingerprint: tls.cert_fingerprint,
            stop_flag,
            threads,
        })
    }

    pub fn shutdown(mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        for h in self.threads.drain(..) {
            let _ = h.join();
        }
    }
}

impl Drop for AirHttpsServer {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }
}

pub fn render_qr_svg(content: &str) -> Result<String, AppError> {
    let code = QrCode::new(content.as_bytes())
        .map_err(|e| AppError::Internal(format!("QR code generation failed: {e}")))?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(180, 180)
        .dark_color(svg::Color("#E9DDD2"))
        .light_color(svg::Color("#141416"))
        .build())
}

pub fn detect_lan_ipv4() -> Ipv4Addr {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(SocketAddr::V4(v4)) = sock.local_addr() {
                let ip = *v4.ip();
                if !ip.is_loopback() && !ip.is_unspecified() {
                    return ip;
                }
            }
        }
    }
    Ipv4Addr::LOCALHOST
}

fn is_local_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback(),
    }
}

/// Generates or reloads a persistent AURELIS Local Root CA and signs a fresh LAN SAN leaf cert.
pub fn ensure_tls_identity(cert_dir: &Path, lan_ip: &str) -> Result<TlsMaterial, AppError> {
    fs::create_dir_all(cert_dir)
        .map_err(|e| AppError::Storage(format!("Failed to create AIR cert directory: {e}")))?;

    let ca_key_path = cert_dir.join("aurelis-air-ca-key.pem");
    let ca_cert_path = cert_dir.join("aurelis-air-ca-cert.pem");

    let (ca_params, ca_key) = if ca_key_path.is_file() && ca_cert_path.is_file() {
        let key_pem = fs::read_to_string(&ca_key_path)
            .map_err(|e| AppError::Storage(format!("Failed to read AIR CA key: {e}")))?;
        let key_pair = KeyPair::from_pem(&key_pem)
            .map_err(|e| AppError::Internal(format!("Invalid AIR CA key PEM: {e}")))?;
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params
            .distinguished_name
            .push(DnType::CommonName, "AURELIS AIR Local Root CA");
        (params, key_pair)
    } else {
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params
            .distinguished_name
            .push(DnType::CommonName, "AURELIS AIR Local Root CA");
        let key_pair = KeyPair::generate()
            .map_err(|e| AppError::Internal(format!("CA keygen failed: {e}")))?;
        let cert = params
            .clone()
            .self_signed(&key_pair)
            .map_err(|e| AppError::Internal(format!("CA self-sign failed: {e}")))?;
        fs::write(&ca_key_path, key_pair.serialize_pem())
            .map_err(|e| AppError::Storage(format!("Failed to write CA key: {e}")))?;
        fs::write(&ca_cert_path, cert.pem())
            .map_err(|e| AppError::Storage(format!("Failed to write CA cert: {e}")))?;
        (params, key_pair)
    };

    let ca_cert = ca_params
        .self_signed(&ca_key)
        .map_err(|e| AppError::Internal(format!("CA reconstruction failed: {e}")))?;
    let ca_der = ca_cert.der().to_vec();

    // Leaf server cert with SANs matching LAN IP + localhost + 127.0.0.1
    let mut leaf_params = CertificateParams::default();
    leaf_params
        .distinguished_name
        .push(DnType::CommonName, "AURELIS AIR Companion Host");
    leaf_params.subject_alt_names.push(SanType::DnsName(
        "localhost"
            .try_into()
            .map_err(|e| AppError::Internal(format!("Invalid SAN DNS: {e}")))?,
    ));
    leaf_params
        .subject_alt_names
        .push(SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    if let Ok(parsed_ip) = lan_ip.parse::<IpAddr>() {
        if parsed_ip != IpAddr::V4(Ipv4Addr::LOCALHOST) {
            leaf_params
                .subject_alt_names
                .push(SanType::IpAddress(parsed_ip));
        }
    }

    let leaf_key =
        KeyPair::generate().map_err(|e| AppError::Internal(format!("Leaf keygen failed: {e}")))?;
    let leaf_cert = leaf_params
        .signed_by(&leaf_key, &ca_cert, &ca_key)
        .map_err(|e| AppError::Internal(format!("Leaf cert signing failed: {e}")))?;

    let mut fp_hasher = Sha256::new();
    fp_hasher.update(leaf_cert.der().as_ref());
    let fp_bytes = fp_hasher.finalize();
    let cert_fingerprint = fp_bytes[..8]
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":");

    let cert_chain = vec![
        CertificateDer::from(leaf_cert.der().to_vec()),
        CertificateDer::from(ca_der.clone()),
    ];
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der()));

    let server_config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(cert_chain, key_der)
        .map_err(|e| AppError::Internal(format!("TLS ServerConfig failed: {e}")))?;

    Ok(TlsMaterial {
        ca_cert_der: ca_der,
        cert_fingerprint,
        server_config: Arc::new(server_config),
    })
}

struct ParsedHttpRequest {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn read_http_request<R: Read>(stream: &mut R) -> Option<ParsedHttpRequest> {
    let mut reader = BufReader::new(stream);
    let mut first_line = String::new();
    if reader.read_line(&mut first_line).ok()? == 0 {
        return None;
    }
    let parts: Vec<&str> = first_line.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }
    let method = parts[0].to_ascii_uppercase();
    let raw_target = parts[1];
    let path = raw_target.split('?').next().unwrap_or("/").to_string();

    let mut headers = Vec::new();
    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).ok()?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let vt = v.trim().to_string();
            if kl == "content-length" {
                content_length = vt.parse::<usize>().unwrap_or(0).min(256 * 1024);
            }
            headers.push((kl, vt));
        }
    }

    let mut body = vec![0_u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body).ok()?;
    }

    Some(ParsedHttpRequest {
        method,
        path,
        headers,
        body,
    })
}

fn write_response<W: Write>(writer: &mut W, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = writer.write_all(header.as_bytes());
    let _ = writer.write_all(body);
    let _ = writer.flush();
}

fn header_value<'a>(headers: &'a [(String, String)], key: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn handle_http_helper(mut stream: TcpStream, ca_der: &[u8], lan_ip: &str, https_port: u16) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    let Some(req) = read_http_request(&mut stream) else {
        return;
    };
    if req.path == "/aurelis-ca.cer" {
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-x509-ca-cert\r\nContent-Disposition: attachment; filename=\"aurelis-air-ca.cer\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            ca_der.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(ca_der);
        let _ = stream.flush();
        return;
    }

    let html = format!(
        "<!DOCTYPE html><html><head><meta name='viewport' content='width=device-width,initial-scale=1'><title>AURELIS AIR Certificate Setup</title><style>body{{background:#0B0B0D;color:#E9DDD2;font-family:sans-serif;padding:24px;line-height:1.55}}a.btn{{display:inline-block;margin:10px 0;padding:12px 18px;border-radius:999px;background:#E8B088;color:#0B0B0D;text-decoration:none;font-weight:600}}.card{{background:#141416;border:1px solid #302925;border-radius:14px;padding:16px;max-width:480px}}</style></head><body><div class='card'><h2>AURELIS AIR — Secure Local HTTPS</h2><p>Mobile browsers require HTTPS for camera access over local Wi-Fi.</p><p><strong>Option 1:</strong> Download &amp; trust the AURELIS Local CA certificate:</p><a class='btn' href='/aurelis-ca.cer'>Download AURELIS CA Certificate</a><p><strong>Option 2:</strong> Continue directly to the HTTPS companion and accept the certificate warning for <code>{lan_ip}:{https_port}</code>:</p><a class='btn' href='https://{lan_ip}:{https_port}/companion'>Open HTTPS Companion</a></div></body></html>"
    );
    write_response(
        &mut stream,
        "200 OK",
        "text/html; charset=utf-8",
        html.as_bytes(),
    );
}

fn handle_https_client(
    tcp: TcpStream,
    peer_addr: SocketAddr,
    tls_cfg: Arc<ServerConfig>,
    frontend_roots: &[PathBuf],
    repo: &AirDeviceRepository,
    pairing_slot: &Arc<std::sync::Mutex<Option<ActivePairingCode>>>,
    sink: &dyn PhoneCommandSink,
) {
    if !is_local_lan_ip(peer_addr.ip()) {
        return;
    }
    let _ = tcp.set_nonblocking(false);
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(5)));

    let conn = match rustls::ServerConnection::new(tls_cfg) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut tls = rustls::StreamOwned::new(conn, tcp);

    let Some(req) = read_http_request(&mut tls) else {
        return;
    };

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/companion") | ("GET", "/") => {
            if let Some(bytes) = resolve_frontend_asset(frontend_roots, "air-companion.html") {
                write_response(&mut tls, "200 OK", "text/html; charset=utf-8", &bytes);
            } else {
                write_response(
                    &mut tls,
                    "404 Not Found",
                    "text/plain",
                    b"Companion UI missing",
                );
            }
        }
        ("GET", path)
            if path.starts_with("/src/")
                || path.starts_with("/assets/")
                || path.starts_with("/styles/") =>
        {
            let rel = path.trim_start_matches('/');
            if rel.contains("..") {
                write_response(&mut tls, "403 Forbidden", "text/plain", b"Forbidden");
                return;
            }
            if let Some(bytes) = resolve_frontend_asset(frontend_roots, rel) {
                write_response(&mut tls, "200 OK", mime_for_rel(rel), &bytes);
            } else {
                write_response(&mut tls, "404 Not Found", "text/plain", b"Asset not found");
            }
        }
        ("POST", "/api/air/pair") => {
            let parsed: PairRequestPayload = match serde_json::from_slice(&req.body) {
                Ok(p) => p,
                Err(_) => {
                    write_response(
                        &mut tls,
                        "400 Bad Request",
                        "application/json",
                        br#"{"error":"Invalid pairing payload."}"#,
                    );
                    return;
                }
            };

            let code_ok = {
                let mut guard = match pairing_slot.lock() {
                    Ok(g) => g,
                    Err(_) => {
                        write_response(
                            &mut tls,
                            "500 Internal Server Error",
                            "application/json",
                            br#"{"error":"Pairing state lock error."}"#,
                        );
                        return;
                    }
                };
                match guard.take() {
                    Some(active) => {
                        if Instant::now() > active.expires_at {
                            Err(("401 Unauthorized", br#"{"error":"Pairing credential has expired. Generate a new QR code in AURELIS Settings."}"#.as_slice()))
                        } else if !crate::air::repository::constant_time_eq(
                            parsed.pairing_code.trim(),
                            active.code.trim(),
                        ) {
                            *guard = Some(active);
                            Err(("401 Unauthorized", br#"{"error":"Invalid pairing credential."}"#.as_slice()))
                        } else {
                            Ok(())
                        }
                    }
                    None => Err(("401 Unauthorized", br#"{"error":"No active pairing session. Start pairing in AURELIS Settings."}"#.as_slice())),
                }
            };

            if let Err((status, msg)) = code_ok {
                write_response(&mut tls, status, "application/json", msg);
                return;
            }

            let device_id = Uuid::new_v4().to_string();
            let raw_token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
            let token_hash = hash_session_token(&raw_token);
            let clean_name = {
                let t = parsed.device_name.trim();
                if t.is_empty() {
                    "Paired Phone Camera".to_string()
                } else {
                    t.chars().take(64).collect()
                }
            };

            if repo
                .save_paired_device(&device_id, &clean_name, &token_hash)
                .is_err()
            {
                write_response(
                    &mut tls,
                    "500 Internal Server Error",
                    "application/json",
                    br#"{"error":"Failed to store device credentials."}"#,
                );
                return;
            }

            sink.handle_pair_success(device_id.clone(), clean_name.clone());
            let resp = PairResponsePayload {
                device_id,
                session_token: raw_token,
                device_name: clean_name,
            };
            let json = serde_json::to_vec(&resp).unwrap_or_default();
            write_response(&mut tls, "200 OK", "application/json", &json);
        }
        ("POST", "/api/air/reconnect") => {
            let Some((dev_id, token)) = extract_bearer_and_device(&req.headers) else {
                write_response(
                    &mut tls,
                    "401 Unauthorized",
                    "application/json",
                    br#"{"error":"Missing authentication credentials."}"#,
                );
                return;
            };
            match repo.authenticate_and_advance_seq(dev_id, token, u64::MAX - 1) {
                Ok(_) => unreachable!(),
                Err(AuthFailure::UnknownDevice | AuthFailure::InvalidToken) => {
                    write_response(
                        &mut tls,
                        "401 Unauthorized",
                        "application/json",
                        br#"{"error":"Unknown or unauthenticated device."}"#,
                    );
                }
                Err(AuthFailure::ReplayDetected) => {
                    // Valid device reconnecting -> reset sequence counter cleanly & check token properly
                    if repo.touch_device_seq_reset(dev_id).is_ok() {
                        if let Ok(name) = repo.authenticate_and_advance_seq(dev_id, token, 1) {
                            sink.handle_reconnect_probe(dev_id, &name);
                            write_response(
                                &mut tls,
                                "200 OK",
                                "application/json",
                                br#"{"ok":true,"nextSeq":2}"#,
                            );
                            return;
                        }
                    }
                    write_response(
                        &mut tls,
                        "401 Unauthorized",
                        "application/json",
                        br#"{"error":"Reconnect rejected."}"#,
                    );
                }
                Err(AuthFailure::Internal) => {
                    write_response(
                        &mut tls,
                        "500 Internal Server Error",
                        "application/json",
                        br#"{"error":"Auth error."}"#,
                    );
                }
            }
        }
        ("POST", "/api/air/gesture") => {
            let Some((dev_id, token)) = extract_bearer_and_device(&req.headers) else {
                write_response(
                    &mut tls,
                    "401 Unauthorized",
                    "application/json",
                    br#"{"error":"Authentication required."}"#,
                );
                return;
            };
            let payload: PhoneGesturePayload = match serde_json::from_slice(&req.body) {
                Ok(p) => p,
                Err(_) => {
                    write_response(
                        &mut tls,
                        "400 Bad Request",
                        "application/json",
                        br#"{"error":"Malformed gesture payload."}"#,
                    );
                    return;
                }
            };

            let dev_name = match repo.authenticate_and_advance_seq(dev_id, token, payload.seq) {
                Ok(name) => name,
                Err(AuthFailure::UnknownDevice) => {
                    write_response(
                        &mut tls,
                        "401 Unauthorized",
                        "application/json",
                        br#"{"error":"Unknown device rejected."}"#,
                    );
                    return;
                }
                Err(AuthFailure::InvalidToken) => {
                    write_response(
                        &mut tls,
                        "401 Unauthorized",
                        "application/json",
                        br#"{"error":"Invalid session token."}"#,
                    );
                    return;
                }
                Err(AuthFailure::ReplayDetected) => {
                    write_response(
                        &mut tls,
                        "409 Conflict",
                        "application/json",
                        br#"{"error":"Replayed command sequence rejected."}"#,
                    );
                    return;
                }
                Err(AuthFailure::Internal) => {
                    write_response(
                        &mut tls,
                        "500 Internal Server Error",
                        "application/json",
                        br#"{"error":"Authentication failure."}"#,
                    );
                    return;
                }
            };

            match sink.handle_phone_gesture(dev_id, &dev_name, payload) {
                Ok(()) => {
                    write_response(&mut tls, "200 OK", "application/json", br#"{"ok":true}"#);
                }
                Err(msg) => {
                    let body = serde_json::json!({ "error": msg }).to_string();
                    write_response(
                        &mut tls,
                        "409 Conflict",
                        "application/json",
                        body.as_bytes(),
                    );
                }
            }
        }
        ("POST", "/api/air/poll-status") => {
            let Some((dev_id, token)) = extract_bearer_and_device(&req.headers) else {
                write_response(
                    &mut tls,
                    "401 Unauthorized",
                    "application/json",
                    br#"{"error":"Authentication required."}"#,
                );
                return;
            };
            match repo.authenticate_for_status(dev_id, token) {
                Ok(_) => {
                    let active = sink.is_detection_active();
                    let body = serde_json::json!({ "active": active, "detectionActive": active })
                        .to_string();
                    write_response(&mut tls, "200 OK", "application/json", body.as_bytes());
                }
                Err(_) => {
                    write_response(
                        &mut tls,
                        "401 Unauthorized",
                        "application/json",
                        br#"{"error":"Unauthorized device."}"#,
                    );
                }
            }
        }
        ("POST", "/api/air/disconnect") => {
            let Some((dev_id, token)) = extract_bearer_and_device(&req.headers) else {
                write_response(
                    &mut tls,
                    "401 Unauthorized",
                    "application/json",
                    br#"{"error":"Authentication required."}"#,
                );
                return;
            };
            let payload_seq = serde_json::from_slice::<serde_json::Value>(&req.body)
                .ok()
                .and_then(|v| v.get("seq").and_then(|s| s.as_u64()))
                .unwrap_or(1);
            match repo.authenticate_and_advance_seq(dev_id, token, payload_seq) {
                Ok(_) => {
                    sink.handle_phone_disconnect(dev_id);
                    write_response(&mut tls, "200 OK", "application/json", br#"{"ok":true}"#);
                }
                Err(_) => {
                    write_response(
                        &mut tls,
                        "401 Unauthorized",
                        "application/json",
                        br#"{"error":"Unauthorized disconnect."}"#,
                    );
                }
            }
        }
        _ => {
            write_response(&mut tls, "404 Not Found", "text/plain", b"Not Found");
        }
    }
}

fn extract_bearer_and_device(headers: &[(String, String)]) -> Option<(&str, &str)> {
    let auth = header_value(headers, "authorization")?;
    let token = auth.strip_prefix("Bearer ")?.trim();
    let dev_id = header_value(headers, "x-aurelis-device-id")?.trim();
    if token.is_empty() || dev_id.is_empty() {
        return None;
    }
    Some((dev_id, token))
}

fn resolve_frontend_asset(roots: &[PathBuf], rel: &str) -> Option<Vec<u8>> {
    for root in roots {
        let candidate = root.join(rel);
        if candidate.is_file() {
            if let Ok(bytes) = fs::read(&candidate) {
                return Some(bytes);
            }
        }
    }
    None
}

fn mime_for_rel(rel: &str) -> &'static str {
    let lower = rel.to_ascii_lowercase();
    if lower.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".js") || lower.ends_with(".mjs") {
        "application/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".wasm") {
        "application/wasm"
    } else if lower.ends_with(".task") {
        "application/octet-stream"
    } else if lower.ends_with(".json") {
        "application/json"
    } else {
        "application/octet-stream"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;

    #[test]
    fn cert_generation_qr_and_replay_protection_work_cleanly() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_air_srv_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let tls = ensure_tls_identity(&dir.join("certs"), "192.168.1.45").unwrap();
        assert!(!tls.ca_cert_der.is_empty());
        assert!(tls.cert_fingerprint.contains(':'));

        let qr = render_qr_svg("https://192.168.1.45:8443/companion?code=abc").unwrap();
        assert!(qr.contains("<svg"));

        let db = Database::open(&dir.join("lib.db")).unwrap();
        let repo = AirDeviceRepository::new(db);
        let raw_token = "secret-token-xyz";
        let hash = hash_session_token(raw_token);
        repo.save_paired_device("dev-1", "Pixel Phone", &hash)
            .unwrap();

        // Unknown device rejected
        assert_eq!(
            repo.authenticate_and_advance_seq("unknown", raw_token, 1),
            Err(AuthFailure::UnknownDevice)
        );
        // Wrong token rejected
        assert_eq!(
            repo.authenticate_and_advance_seq("dev-1", "wrong-token", 1),
            Err(AuthFailure::InvalidToken)
        );
        // Valid seq=1 accepted
        assert_eq!(
            repo.authenticate_and_advance_seq("dev-1", raw_token, 1)
                .as_deref(),
            Ok("Pixel Phone")
        );
        // Replay seq=1 rejected
        assert_eq!(
            repo.authenticate_and_advance_seq("dev-1", raw_token, 1),
            Err(AuthFailure::ReplayDetected)
        );
        // Higher seq=2 accepted
        assert_eq!(
            repo.authenticate_and_advance_seq("dev-1", raw_token, 2)
                .as_deref(),
            Ok("Pixel Phone")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn https_server_pairs_authenticates_blocks_replays_and_shuts_down() {
        use rustls::RootCertStore;
        use std::sync::atomic::AtomicUsize;

        struct MockSink {
            paired: AtomicUsize,
            gestures: AtomicUsize,
        }
        impl PhoneCommandSink for MockSink {
            fn handle_pair_success(&self, _id: String, _name: String) {
                self.paired.fetch_add(1, Ordering::SeqCst);
            }
            fn handle_phone_gesture(
                &self,
                _id: &str,
                _name: &str,
                _payload: PhoneGesturePayload,
            ) -> Result<(), &'static str> {
                self.gestures.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
            fn handle_phone_disconnect(&self, _id: &str) {}
            fn handle_reconnect_probe(&self, _id: &str, _name: &str) {}
        }

        let mut dir = std::env::temp_dir();
        dir.push(format!("aurelis_air_tls_e2e_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let db = Database::open(&dir.join("lib.db")).unwrap();
        let repo = AirDeviceRepository::new(db);
        let pairing_slot = Arc::new(std::sync::Mutex::new(Some(ActivePairingCode {
            code: "PAIR-OK-123".into(),
            expires_at: Instant::now() + Duration::from_secs(60),
        })));
        let sink = Arc::new(MockSink {
            paired: AtomicUsize::new(0),
            gestures: AtomicUsize::new(0),
        });
        let sink_dyn: Arc<dyn PhoneCommandSink> = sink.clone();

        let cert_dir = dir.join("certs");
        let srv = AirHttpsServer::start(&cert_dir, vec![], repo, pairing_slot, sink_dyn).unwrap();
        let port = srv.https_port;

        let ca_pem = fs::read(cert_dir.join("aurelis-air-ca-cert.pem")).unwrap();
        let mut reader = BufReader::new(ca_pem.as_slice());
        let ca_certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut reader)
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let mut roots = RootCertStore::empty();
        for c in ca_certs {
            roots.add(c).unwrap();
        }
        let client_cfg = Arc::new(
            rustls::ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );

        let send_https = |method: &str,
                          path: &str,
                          headers: &[(&str, &str)],
                          body: &str|
         -> String {
            let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let server_name =
                rustls::pki_types::ServerName::try_from("localhost".to_string()).unwrap();
            let conn = rustls::ClientConnection::new(client_cfg.clone(), server_name).unwrap();
            let mut tls = rustls::StreamOwned::new(conn, tcp);
            let mut raw_req = format!(
                "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n",
                body.len()
            );
            for (k, v) in headers {
                raw_req.push_str(&format!("{k}: {v}\r\n"));
            }
            raw_req.push_str("\r\n");
            raw_req.push_str(body);
            tls.write_all(raw_req.as_bytes()).unwrap();
            tls.flush().unwrap();
            let mut resp = String::new();
            let _ = tls.read_to_string(&mut resp);
            resp
        };

        let bad_pair = send_https(
            "POST",
            "/api/air/pair",
            &[("Content-Type", "application/json")],
            r#"{"pairingCode":"WRONG","deviceName":"Phone"}"#,
        );
        assert!(bad_pair.starts_with("HTTP/1.1 401"));

        let ok_pair = send_https(
            "POST",
            "/api/air/pair",
            &[("Content-Type", "application/json")],
            r#"{"pairingCode":"PAIR-OK-123","deviceName":"Pixel 8"}"#,
        );
        assert!(ok_pair.starts_with("HTTP/1.1 200"));
        let json_part = ok_pair.split("\r\n\r\n").nth(1).unwrap();
        let pair_json: serde_json::Value = serde_json::from_str(json_part).unwrap();
        let dev_id = pair_json["deviceId"].as_str().unwrap();
        let token = pair_json["sessionToken"].as_str().unwrap();

        let reused_pair = send_https(
            "POST",
            "/api/air/pair",
            &[("Content-Type", "application/json")],
            r#"{"pairingCode":"PAIR-OK-123","deviceName":"Attacker"}"#,
        );
        assert!(reused_pair.starts_with("HTTP/1.1 401"));

        let unauth = send_https(
            "POST",
            "/api/air/gesture",
            &[("Content-Type", "application/json")],
            r#"{"seq":1,"action":"set_volume","volume":0.65}"#,
        );
        assert!(unauth.starts_with("HTTP/1.1 401"));

        let auth_header = format!("Bearer {token}");
        let ok_gest = send_https(
            "POST",
            "/api/air/gesture",
            &[
                ("Content-Type", "application/json"),
                ("Authorization", &auth_header),
                ("X-Aurelis-Device-Id", dev_id),
            ],
            r#"{"seq":1,"action":"set_volume","volume":0.65,"handDetected":true}"#,
        );
        assert!(ok_gest.starts_with("HTTP/1.1 200"));
        let replay = send_https(
            "POST",
            "/api/air/gesture",
            &[
                ("Content-Type", "application/json"),
                ("Authorization", &auth_header),
                ("X-Aurelis-Device-Id", dev_id),
            ],
            r#"{"seq":1,"action":"set_volume","volume":0.65,"handDetected":true}"#,
        );
        assert!(replay.starts_with("HTTP/1.1 409"));
        assert_eq!(sink.gestures.load(Ordering::SeqCst), 1);

        srv.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}
