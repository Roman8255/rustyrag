//! Who may talk to the server. Small pure checks, so each can be tested on its own.
use std::net::IpAddr;

/// `Host` must be `localhost`, an IP address or a name the owner listed. A web site that points its
/// own name at this computer (DNS rebinding) sends that name, and is turned away.
pub fn host_allowed(host: &str, allowed: &[String]) -> bool {
    let name = match host.strip_prefix('[') {
        // [::1]:4280
        Some(rest) => match rest.split_once(']') {
            Some((ip, port)) if port.is_empty() || valid_port(port.strip_prefix(':')) => {
                return ip.parse::<std::net::Ipv6Addr>().is_ok()
            }
            _ => return false,
        },
        None => match host.split_once(':') {
            Some((name, port)) if valid_port(Some(port)) => name,
            Some(_) => return false,
            None => host,
        },
    };
    let name = name.to_ascii_lowercase();
    name == "localhost" || name.parse::<IpAddr>().is_ok() || allowed.contains(&name)
}

fn valid_port(port: Option<&str>) -> bool {
    port.is_some_and(|p| p.parse::<u16>().is_ok())
}

/// A browser says which page sent a POST. It has to be ours. Programs like curl say nothing.
pub fn origin_allowed(origin: Option<&str>, host: &str) -> bool {
    origin.is_none_or(|o| {
        o.strip_prefix("http://")
            .or_else(|| o.strip_prefix("https://"))
            .is_some_and(|o| o.eq_ignore_ascii_case(host))
    })
}

/// The password of an `Authorization: Basic …` header. Any user name will do.
pub fn basic_password(header: &str) -> Option<Vec<u8>> {
    let (scheme, data) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let bytes = base64(data.trim())?;
    let colon = bytes.iter().position(|b| *b == b':')?;
    Some(bytes[colon + 1..].to_vec())
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

/// Compares in a time that depends on the length of what was sent, not on how much of it is right.
pub fn same(given: &[u8], secret: &[u8]) -> bool {
    let mut difference = given.len() ^ secret.len();
    for (i, g) in given.iter().enumerate() {
        let s = secret.get(i % secret.len().max(1)).copied().unwrap_or(0);
        difference |= usize::from(g ^ s);
    }
    std::hint::black_box(difference) == 0
}
