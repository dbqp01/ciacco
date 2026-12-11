//! mDNS discovery for LAN sync: the desktop advertises `_ciacco-sync._tcp.local.`
//! with the protocol version and pairing token, and devices browse for it so
//! pairing does not require scanning the QR.

use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};

use crate::models::DiscoveredSyncServer;
use crate::sync::SYNC_PROTOCOL_VERSION;

pub const SYNC_SERVICE_TYPE: &str = "_ciacco-sync._tcp.local.";
pub const DISCOVERY_TIMEOUT: Duration = Duration::from_millis(2500);

pub struct MdnsRegistration {
    daemon: ServiceDaemon,
    fullname: String,
}

impl MdnsRegistration {
    pub fn stop(self) {
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

/// Advertises the running server. The token rides in the TXT record: mDNS is
/// LAN-only and the QR already carries the same secret.
pub fn advertise(port: u16, token: &str, device_name: &str) -> Result<MdnsRegistration, String> {
    let daemon = ServiceDaemon::new().map_err(|e| format!("Failed starting mDNS daemon: {e}"))?;
    let instance = sanitize_instance(device_name);
    let host_name = format!("{}.local.", instance.to_ascii_lowercase().replace(' ', "-"));
    let props = [
        ("v", SYNC_PROTOCOL_VERSION.to_string()),
        ("token", token.to_string()),
    ];
    // Empty address + addr_auto advertises every interface, so a phone on Wi-Fi
    // still finds the PC when a VPN or virtual adapter owns the default route.
    let info = ServiceInfo::new(
        SYNC_SERVICE_TYPE,
        &instance,
        &host_name,
        "",
        port,
        &props[..],
    )
    .map_err(|e| format!("Failed building mDNS service: {e}"))?
    .enable_addr_auto();
    let fullname = info.get_fullname().to_string();
    daemon
        .register(info)
        .map_err(|e| format!("Failed registering mDNS service: {e}"))?;
    Ok(MdnsRegistration { daemon, fullname })
}

/// Browses for LAN sync servers for `timeout`, keeping only v4+ services.
pub fn discover(timeout: Duration) -> Vec<DiscoveredSyncServer> {
    let daemon = match ServiceDaemon::new() {
        Ok(daemon) => daemon,
        Err(err) => {
            log::warn!("[SyncDiscovery] Failed starting mDNS daemon: {err}");
            return Vec::new();
        }
    };
    let receiver = match daemon.browse(SYNC_SERVICE_TYPE) {
        Ok(receiver) => receiver,
        Err(err) => {
            log::warn!("[SyncDiscovery] Failed browsing mDNS: {err}");
            let _ = daemon.shutdown();
            return Vec::new();
        }
    };

    let deadline = Instant::now() + timeout;
    let mut found: HashMap<String, DiscoveredSyncServer> = HashMap::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match receiver.recv_timeout(remaining) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                let version = info
                    .get_property_val_str("v")
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(0);
                let Some(token) = info.get_property_val_str("token").map(str::to_string) else {
                    continue;
                };
                if version < SYNC_PROTOCOL_VERSION {
                    continue;
                }
                let Some(ip) = pick_ipv4(info.get_addresses_v4(), info.port) else {
                    continue;
                };
                let name = info
                    .fullname
                    .split('.')
                    .next()
                    .unwrap_or("Ciacco PC")
                    .to_string();
                found.insert(
                    info.fullname.clone(),
                    DiscoveredSyncServer {
                        name,
                        url: format!("http://{ip}:{}", info.port),
                        token,
                        version,
                    },
                );
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let _ = daemon.shutdown();

    let mut servers: Vec<_> = found.into_values().collect();
    servers.sort_by(|a, b| a.name.cmp(&b.name));
    servers
}

/// Picks the first private IPv4 that answers on `port`, so a multi-homed host
/// (WSL, Hyper-V, VPN) is not advertised at an unreachable virtual address.
/// Falls back to the first private address, then to any IPv4.
fn pick_ipv4(addrs: HashSet<Ipv4Addr>, port: u16) -> Option<Ipv4Addr> {
    pick_ipv4_with(addrs, |ip| {
        TcpStream::connect_timeout(&SocketAddr::from((ip, port)), Duration::from_millis(250))
            .is_ok()
    })
}

/// Testable core of [`pick_ipv4`]; candidates are sorted so the choice is stable.
fn pick_ipv4_with<F>(addrs: HashSet<Ipv4Addr>, reachable: F) -> Option<Ipv4Addr>
where
    F: Fn(Ipv4Addr) -> bool,
{
    let mut fallback = None;
    let mut private = Vec::new();
    for ip in addrs {
        if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
            continue;
        }
        if ip.is_private() {
            private.push(ip);
        } else {
            fallback.get_or_insert(ip);
        }
    }
    private.sort_unstable();
    if let Some(ip) = private.iter().copied().find(|ip| reachable(*ip)) {
        return Some(ip);
    }
    private.into_iter().next().or(fallback)
}

pub fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|name| sanitize_instance(&name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Ciacco PC".to_string())
}

fn sanitize_instance(input: &str) -> String {
    let cleaned: String = input
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '_') {
                ch
            } else {
                ' '
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(63).collect()
}

/// Android drops inbound multicast without the Wi-Fi multicast lock.
#[cfg(target_os = "android")]
pub struct AndroidMulticastLock;

#[cfg(target_os = "android")]
impl AndroidMulticastLock {
    pub fn acquire() -> Self {
        set_android_multicast_lock(true);
        Self
    }
}

#[cfg(target_os = "android")]
impl Drop for AndroidMulticastLock {
    fn drop(&mut self) {
        set_android_multicast_lock(false);
    }
}

#[cfg(target_os = "android")]
fn set_android_multicast_lock(enable: bool) {
    use jni::objects::JObject;

    let ctx = ndk_context::android_context();
    let (vm_ptr, context_ptr) = (ctx.vm(), ctx.context());
    if vm_ptr.is_null() || context_ptr.is_null() {
        return;
    }
    let vm = match unsafe { jni::JavaVM::from_raw(vm_ptr.cast()) } {
        Ok(vm) => vm,
        Err(err) => {
            log::warn!("[SyncDiscovery] JavaVM unavailable: {err}");
            return;
        }
    };
    let mut env = match vm.attach_current_thread() {
        Ok(env) => env,
        Err(err) => {
            log::warn!("[SyncDiscovery] Failed to attach JNI thread: {err}");
            return;
        }
    };
    // ndk_context holds the Application context (tao initializes it with
    // getApplicationContext()), not MainActivity. Load the activity class through
    // its ClassLoader and call the static bridge, like integrations/updater.rs.
    let context = unsafe { JObject::from_raw(context_ptr.cast()) };
    if let Err(err) = call_android_multicast_lock(&mut env, &context, enable) {
        log::warn!("[SyncDiscovery] {err}");
        let _ = env.exception_clear();
    }
}

#[cfg(target_os = "android")]
fn call_android_multicast_lock(
    env: &mut jni::JNIEnv<'_>,
    context: &jni::objects::JObject<'_>,
    enable: bool,
) -> Result<(), String> {
    use jni::objects::{JClass, JValue};

    let class_loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])
        .and_then(|v| v.l())
        .map_err(|e| format!("getClassLoader failed: {e}"))?;
    let class_name = env
        .new_string("com.dbqp01.dafhi.MainActivity")
        .map_err(|e| format!("new_string(MainActivity) failed: {e}"))?;
    let class = env
        .call_method(
            &class_loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&class_name)],
        )
        .and_then(|v| v.l())
        .map_err(|e| format!("loadClass(MainActivity) failed: {e}"))?;
    let class: JClass<'_> = class.into();
    let _ = env
        .call_static_method(
            &class,
            "setMulticastLock",
            "(Z)V",
            &[JValue::Bool(enable as u8)],
        )
        .map_err(|e| format!("setMulticastLock failed: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_names_are_dns_safe() {
        assert_eq!(sanitize_instance("DESKTOP-ABC"), "DESKTOP-ABC");
        assert_eq!(sanitize_instance("Mi PC. (nuevo)"), "Mi PC nuevo");
        assert_eq!(sanitize_instance("  "), "");
        assert!(sanitize_instance(&"x".repeat(100)).len() <= 63);
    }

    #[test]
    fn picks_reachable_private_ipv4() {
        let mut addrs = std::collections::HashSet::new();
        addrs.insert(Ipv4Addr::new(127, 0, 0, 1));
        addrs.insert(Ipv4Addr::new(8, 8, 8, 8));
        addrs.insert(Ipv4Addr::new(172, 23, 48, 1));
        addrs.insert(Ipv4Addr::new(192, 168, 1, 20));
        assert_eq!(
            pick_ipv4_with(addrs, |ip| ip == Ipv4Addr::new(192, 168, 1, 20)),
            Some(Ipv4Addr::new(192, 168, 1, 20))
        );
    }

    #[test]
    fn falls_back_to_first_private_when_none_is_reachable() {
        let mut addrs = std::collections::HashSet::new();
        addrs.insert(Ipv4Addr::new(192, 168, 1, 30));
        addrs.insert(Ipv4Addr::new(172, 23, 48, 1));
        assert_eq!(
            pick_ipv4_with(addrs, |_| false),
            Some(Ipv4Addr::new(172, 23, 48, 1))
        );
    }
}
