//! Discovery carries only the endpoint public key. The app exchanges playback
//! references on an authenticated, relay-free QUIC connection after pairing.
use std::{
    collections::{BTreeMap, HashMap},
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey,
    endpoint::{Connection, PortmapperConfig, presets},
};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use nightglass_core::lock;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, State};
use tokio::{
    sync::mpsc,
    task::JoinSet,
    time::{interval, timeout},
};
use uuid::Uuid;

const SERVICE: &str = "_nightglass._udp.local.";
const ALPN: &[u8] = b"nightglass/move/1";
const LIMIT: usize = 4096;
const MAX_PEERS: usize = 16;

#[derive(Serialize, Deserialize)]
struct Identity {
    key: [u8; 32],
    known: BTreeMap<String, String>,
}

struct Link {
    preferred: bool,
    sender: mpsc::Sender<Packet>,
    session: String,
    code: String,
    name: String,
    accepted: bool,
}

struct Devices {
    identity: Identity,
    path: PathBuf,
    links: HashMap<String, Link>,
}

impl Devices {
    fn open(path: PathBuf) -> Result<Self, String> {
        let identity = match std::fs::read(&path) {
            Ok(raw) => {
                serde_json::from_slice(&crate::sources::protect(&raw, false)?).map_err(err)?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Identity {
                key: SecretKey::generate().to_bytes(),
                known: BTreeMap::new(),
            },
            Err(e) => return Err(err(e)),
        };
        let devices = Self {
            identity,
            path,
            links: HashMap::new(),
        };
        devices.save()?;
        Ok(devices)
    }

    fn save(&self) -> Result<(), String> {
        let bytes =
            crate::sources::protect(&serde_json::to_vec(&self.identity).map_err(err)?, true)?;
        let tmp = self.path.with_extension("nearby.tmp");
        std::fs::write(&tmp, bytes).map_err(err)?;
        std::fs::rename(tmp, &self.path).map_err(err)
    }

    fn peers(&self) -> Vec<Value> {
        let mut peers = Vec::new();
        for (id, link) in &self.links {
            let known = self.identity.known.contains_key(id);
            peers.push(json!({"id":id,"name":link.name,"session":link.session,"code":link.code,"known":known,"ready":known && link.accepted}));
        }
        for (id, name) in &self.identity.known {
            if !self.links.contains_key(id) {
                peers.push(json!({"id":id,"name":name,"known":true,"ready":false}));
            }
        }
        peers.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        peers
    }

    fn change(&mut self, id: String, session: &str, trust: bool) -> Result<(), String> {
        let old = self.identity.known.clone();
        let link = self.links.get(&id);
        // Reserve capacity before persisting a pairing. Revocation always takes
        // effect locally, even if the departing peer cannot be notified.
        let permit = if trust {
            let link = link
                .filter(|p| p.session == session)
                .ok_or("Connection changed")?;
            let permit = link.sender.try_reserve().map_err(err)?;
            self.identity.known.insert(id, link.name.clone());
            Some(permit)
        } else {
            self.identity.known.remove(&id);
            link.and_then(|link| link.sender.try_reserve().ok())
        };
        if let Err(e) = self.save() {
            self.identity.known = old;
            return Err(e);
        }
        if let Some(permit) = permit {
            permit.send(Packet::Trust(trust));
        }
        Ok(())
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Serialize, Deserialize)]
enum Packet {
    Hello(String),
    Trust(bool),
    Data(Value),
    Ping,
}

async fn send(conn: &Connection, packet: &Packet) -> Result<(), String> {
    let bytes = serde_json::to_vec(packet).map_err(err)?;
    if bytes.len() > LIMIT {
        return Err("Message too long".into());
    }
    let mut tx = conn.open_uni().await.map_err(err)?;
    tx.write_all(&bytes).await.map_err(err)?;
    tx.finish().map_err(err)
}

async fn read(conn: &Connection) -> Result<Packet, String> {
    let mut rx = conn.accept_uni().await.map_err(err)?;
    let bytes = rx.read_to_end(LIMIT).await.map_err(err)?;
    serde_json::from_slice(&bytes).map_err(err)
}

fn comparison(conn: &Connection) -> Result<String, String> {
    let mut key = [0; 4];
    conn.export_keying_material(&mut key, b"nightglass-pair-v1", b"")
        .map_err(|_| "Pairing unavailable")?;
    Ok(format!("{:06}", u32::from_be_bytes(key) % 1_000_000))
}

type Shared = Arc<Mutex<Devices>>;

async fn exchange(
    app: &AppHandle,
    devices: &Shared,
    conn: Connection,
    name: &str,
    preferred: bool,
) -> Result<(), String> {
    let id = conn.remote_id().to_string();
    let code = comparison(&conn)?;
    let session = Uuid::new_v4().to_string();
    let (sender, mut queue) = mpsc::channel(24);
    let Packet::Hello(label) = timeout(Duration::from_secs(8), async {
        send(&conn, &Packet::Hello(name.to_owned())).await?;
        read(&conn).await
    })
    .await
    .map_err(err)??
    else {
        return Err("Invalid greeting".into());
    };
    let label = match label.as_str() {
        "tv" | "desktop" | "phone" => label,
        _ => return Err("Unknown device".into()),
    };
    {
        let mut d = lock(devices);
        // Both sides must keep the same connection when simultaneous dials succeed.
        if let Some(active) = d.links.get(&id) {
            if active.preferred || !preferred {
                return Ok(());
            }
        } else if d.links.len() >= MAX_PEERS {
            return Ok(());
        }
        sender
            .try_send(Packet::Trust(d.identity.known.contains_key(&id)))
            .map_err(err)?;
        d.links.insert(
            id.clone(),
            Link {
                preferred,
                sender,
                session: session.clone(),
                code,
                name: label,
                accepted: false,
            },
        );
    }
    let incoming = async {
        loop {
            let packet = timeout(Duration::from_secs(16), read(&conn))
                .await
                .map_err(err)??;
            let mut d = lock(devices);
            let trusted = d.identity.known.contains_key(&id);
            let peer = d
                .links
                .get_mut(&id)
                .filter(|link| link.session == session)
                .ok_or("Disconnected")?;
            match packet {
                Packet::Trust(yes) => peer.accepted = yes,
                Packet::Data(data) if trusted && peer.accepted => {
                    app.emit_to(
                        "main",
                        "nearby-message",
                        json!({"id":id,"session":session,"data":data}),
                    )
                    .map_err(err)?;
                }
                Packet::Ping => (),
                _ => return Err("Unexpected packet".to_string()),
            }
        }
    };
    let outgoing = async {
        let mut heartbeat = interval(Duration::from_secs(5));
        loop {
            let packet = tokio::select! { p=queue.recv()=>match p {Some(p)=>p,None=>return Ok(())}, _=heartbeat.tick()=>Packet::Ping };
            timeout(Duration::from_secs(5), send(&conn, &packet))
                .await
                .map_err(err)??;
        }
    };
    let result: Result<(), String> = tokio::select! {r=incoming=>r,r=outgoing=>r};
    let mut d = lock(devices);
    if d.links.get(&id).is_some_and(|link| link.session == session) {
        d.links.remove(&id);
    }
    result
}

struct Service {
    daemon: ServiceDaemon,
    fullname: String,
}
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

async fn start(
    app: AppHandle,
    name: String,
    devices: Shared,
) -> Result<tokio::task::JoinHandle<()>, String> {
    let key = SecretKey::from_bytes(&lock(&devices).identity.key);
    let ep = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .portmapper_config(PortmapperConfig::Disabled)
        .secret_key(key)
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .map_err(err)?;
    let port = ep
        .bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .ok_or("No IPv4 network")?
        .port();
    let id = ep.id().to_string();
    let label = format!("ng-{}", &id[..16]);
    let txt = [("id", id.as_str())];
    let service = ServiceInfo::new(
        SERVICE,
        &label,
        &format!("{label}.local."),
        "",
        port,
        &txt[..],
    )
    .map_err(err)?
    .enable_addr_auto();
    let daemon = Service {
        daemon: ServiceDaemon::new().map_err(err)?,
        fullname: service.get_fullname().into(),
    };
    daemon.daemon.register(service).map_err(err)?;
    let events = daemon.daemon.browse(SERVICE).map_err(err)?;
    Ok(tokio::spawn(async move {
        let _service = daemon;
        let mut seen = HashMap::<String, EndpointAddr>::new();
        let mut jobs = JoinSet::new();
        let mut dialing = std::collections::HashSet::new();
        let mut tick = interval(Duration::from_secs(3));
        loop {
            tokio::select! {
                Ok(event)=events.recv_async()=>match event{
                    ServiceEvent::ServiceResolved(info)=>{
                        let Some(peer)=info.get_property_val_str("id").and_then(|v|v.parse::<EndpointId>().ok()) else{continue};
                        if peer==ep.id() || seen.len()>=64 {continue}
                        let mut addr=EndpointAddr::new(peer);
                        for ip in info.get_addresses_v4().into_iter().filter(|a|a.is_private()||a.is_link_local()){
                            addr=addr.with_ip_addr(SocketAddr::from((ip,info.get_port())));
                        }
                        if !addr.addrs.is_empty(){seen.insert(info.get_fullname().into(),addr);}
                    }
                    ServiceEvent::ServiceRemoved(_,n)=>{seen.remove(&n);}
                    _=>()
                },
                Some(incoming)=ep.accept()=>{
                    if jobs.len()>=MAX_PEERS*2 {continue}
                    let (app,devices,name,me)=(app.clone(),devices.clone(),name.clone(),ep.id());
                    jobs.spawn(async move{
                        if let Ok(Ok(conn))=timeout(Duration::from_secs(8),async{incoming.await}).await
                            && conn.remote_id()!=me {
                            let preferred = conn.remote_id() < me;
                            let _=exchange(&app,&devices,conn,&name,preferred).await;
                        }
                        None
                    });
                },
                _=tick.tick()=>{
                    for addr in seen.values() {
                        if jobs.len()>=MAX_PEERS*2 || lock(&devices).links.contains_key(&addr.id.to_string()) || !dialing.insert(addr.id){continue}
                        let (app,devices,name,ep,addr)=(app.clone(),devices.clone(),name.clone(),ep.clone(),addr.clone());
                        jobs.spawn(async move{
                            let peer=addr.id;
                            // Give the smaller endpoint first try. An inbound firewall or
                            // one-way discovery can require the other device to dial.
                            let preferred = ep.id() < peer;
                            if !preferred {
                                tokio::time::sleep(Duration::from_secs(3)).await;
                                if lock(&devices).links.contains_key(&peer.to_string()) { return Some(peer); }
                            }
                            if let Ok(Ok(conn))=timeout(Duration::from_secs(7),ep.connect(addr,ALPN)).await{
                                let _=exchange(&app,&devices,conn,&name,preferred).await;
                            }
                            Some(peer)
                        });
                    }
                },
                Some(Ok(Some(peer)))=jobs.join_next()=>{dialing.remove(&peer);}
            }
        }
    }))
}

struct Runtime {
    devices: Shared,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Default)]
pub struct Nearby(tokio::sync::Mutex<Option<Runtime>>);

#[tauri::command]
pub async fn nearby_enable(
    app: AppHandle,
    state: State<'_, Nearby>,
    name: Option<String>,
) -> Result<(), String> {
    let mut runtime = state.0.lock().await;
    *runtime = None;
    #[cfg(target_os = "android")]
    crate::mobile::multicast(&app, false)?;
    if let Some(name) = name {
        let path = crate::sources::file(&app)?.with_extension("nearby");
        let devices = Arc::new(Mutex::new(Devices::open(path)?));
        #[cfg(target_os = "android")]
        crate::mobile::multicast(&app, true)?;
        let task = match start(app.clone(), name, devices.clone()).await {
            Ok(task) => task,
            Err(error) => {
                #[cfg(target_os = "android")]
                let _ = crate::mobile::multicast(&app, false);
                return Err(error);
            }
        };
        *runtime = Some(Runtime { devices, task });
    }
    Ok(())
}

#[tauri::command]
pub async fn nearby_peers(state: State<'_, Nearby>) -> Result<Vec<Value>, String> {
    let runtime = state.0.lock().await;
    let service = runtime.as_ref().ok_or("Nearby devices disabled")?;
    Ok(lock(&service.devices).peers())
}

#[tauri::command]
pub async fn nearby_peer(
    state: State<'_, Nearby>,
    id: String,
    session: String,
    trust: Option<bool>,
    data: Option<Value>,
) -> Result<(), String> {
    let runtime = state.0.lock().await;
    let service = runtime.as_ref().ok_or("Nearby devices disabled")?;
    let mut d = lock(&service.devices);
    if let Some(known) = trust {
        return d.change(id, &session, known);
    }
    let link = d
        .links
        .get(&id)
        .filter(|l| l.session == session && l.accepted && d.identity.known.contains_key(&id))
        .ok_or("Device disconnected")?;
    link.sender
        .try_send(Packet::Data(data.ok_or("Missing message")?))
        .map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn direct_endpoints_share_comparison_and_exchange_ordered_packets() {
        let endpoint = || {
            Endpoint::builder(presets::Minimal)
                .relay_mode(RelayMode::Disabled)
                .portmapper_config(PortmapperConfig::Disabled)
                .alpns(vec![ALPN.to_vec()])
                .bind()
        };
        let a = endpoint().await.unwrap();
        let b = endpoint().await.unwrap();
        let port = b
            .bound_sockets()
            .into_iter()
            .find(SocketAddr::is_ipv4)
            .unwrap()
            .port();
        let addr = EndpointAddr::new(b.id()).with_ip_addr(([127, 0, 0, 1], port).into());
        timeout(Duration::from_secs(8), async {
            let (left, right) = tokio::join!(a.connect(addr, ALPN), async {
                b.accept().await.unwrap().await.unwrap()
            });
            let left = left.unwrap();
            assert_eq!(right.remote_id(), a.id());
            assert_eq!(comparison(&left).unwrap(), comparison(&right).unwrap());
            send(&left, &Packet::Trust(true)).await.unwrap();
            send(&left, &Packet::Data(json!("test"))).await.unwrap();
            assert!(matches!(read(&right).await, Ok(Packet::Trust(true))));
            assert!(matches!(read(&right).await,Ok(Packet::Data(data)) if data=="test"));
            assert!(
                send(&left, &Packet::Data(json!("x".repeat(LIMIT))))
                    .await
                    .is_err()
            );
        })
        .await
        .unwrap();
    }
}
