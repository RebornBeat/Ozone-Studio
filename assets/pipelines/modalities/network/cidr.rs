//! 2026-12-16 implied structure: SUBNET MEMBERSHIP. An address is in a subnet when its leading `prefix` bits equal the subnet's. The longest matching prefix is the membership; two subnets tied at that length give no answer.

use std::net::IpAddr;

pub fn prefix_len(address: &str, cidr: &str) -> Option<u8> {
    let (net, len) = cidr.trim().split_once('/')?;
    let len: u8 = len.parse().ok()?;
    match (address.trim().parse::<IpAddr>().ok()?, net.parse::<IpAddr>().ok()?) {
        (IpAddr::V4(a), IpAddr::V4(n)) if len <= 32 => { let mask = if len == 0 { 0 } else { u32::MAX << (32 - len) }; (u32::from(a) & mask == u32::from(n) & mask).then_some(len) }
        (IpAddr::V6(a), IpAddr::V6(n)) if len <= 128 => { let mask = if len == 0 { 0 } else { u128::MAX << (128 - len) }; (u128::from(a) & mask == u128::from(n) & mask).then_some(len) }
        _ => None,
    }
}

/// For each address, the single longest-prefix subnet that contains it: (address, subnet id, cidr).
pub fn members<'a>(addresses: &'a [String], subnets: &'a [(u64, &'a str)]) -> Vec<(&'a str, u64, &'a str)> {
    let mut out = Vec::new();
    for a in addresses {
        let hits: Vec<(u8, u64, &str)> = subnets.iter().filter_map(|(id, c)| prefix_len(a, c).map(|l| (l, *id, *c))).collect();
        let Some(best) = hits.iter().map(|h| h.0).max() else { continue };
        let top: Vec<_> = hits.iter().filter(|h| h.0 == best).collect();
        if let [one] = top.as_slice() { out.push((a.as_str(), one.1, one.2)); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inside_and_outside_a_24() {
        assert_eq!(prefix_len("192.168.1.77", "192.168.1.0/24"), Some(24));
        assert_eq!(prefix_len("192.168.2.77", "192.168.1.0/24"), None);
    }
    #[test]
    fn a_prefix_that_is_not_on_a_byte_boundary() {
        assert_eq!(prefix_len("10.0.3.9", "10.0.2.0/23"), Some(23));
        assert_eq!(prefix_len("10.0.4.9", "10.0.2.0/23"), None);
    }
    #[test]
    fn ipv6() { assert_eq!(prefix_len("2001:db8::1", "2001:db8::/32"), Some(32)); }
    #[test]
    fn families_do_not_mix() { assert_eq!(prefix_len("10.0.0.1", "::/0"), None); }
    #[test]
    fn the_longest_prefix_wins_and_a_tie_answers_nothing() {
        let a = vec!["10.1.2.3".to_string()];
        assert_eq!(members(&a, &[(1, "10.0.0.0/8"), (2, "10.1.0.0/16")]), vec![("10.1.2.3", 2, "10.1.0.0/16")]);
        assert!(members(&a, &[(1, "10.1.0.0/16"), (2, "10.1.0.0/16")]).is_empty());
    }
}
