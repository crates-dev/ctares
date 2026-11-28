use super::*;

#[test]
fn test_ipv6_parse_canonicalize_and_match() {
    let cidr: Ipv6Cidr = Ipv6Cidr::parse("2001:0db8:0000:0000:abcd::1/32").unwrap();
    assert_eq!(cidr.to_string(), "2001:db8::/32");
    assert_eq!(cidr.get_prefix_len(), 32);
    assert!(cidr.contains(Ipv6Addr::from_str("2001:db8::1").unwrap()));
    assert!(cidr.contains(Ipv6Addr::from_str("2001:db8:ffff:ffff:ffff:ffff:ffff:ffff").unwrap()));
    assert!(!cidr.contains(Ipv6Addr::from_str("2001:db9::").unwrap()));
    let host: Ipv6Cidr = Ipv6Cidr::parse_or_host("::1").unwrap();
    assert!(host.is_host());
    assert!(host.contains(Ipv6Addr::LOCALHOST));
    assert!(!host.contains(Ipv6Addr::UNSPECIFIED));
    let any_v6: Ipv6Cidr = Ipv6Cidr::parse("fe80::1/0").unwrap();
    assert_eq!(any_v6, Ipv6Cidr::any());
    assert!(any_v6.is_any());
    assert!(any_v6.contains(Ipv6Addr::LOCALHOST));
    let mapped: Ipv6Cidr = Ipv6Cidr::parse("::ffff:192.0.2.128/96").unwrap();
    assert_eq!(mapped.to_string(), "::ffff:0.0.0.0/96");
    assert!(mapped.contains(Ipv6Addr::from_str("::ffff:10.0.0.1").unwrap()));
}

#[test]
fn test_ipv6_strict_and_invalid_inputs() {
    assert_eq!(
        Ipv6Cidr::parse_strict("2001:db8::1/32"),
        Err(IpCidrError::NonCanonicalNetwork)
    );
    assert!(Ipv6Cidr::parse_strict("2001:db8::/32").is_ok());
    assert_eq!(Ipv6Cidr::parse(""), Err(IpCidrError::EmptyInput));
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1"),
        Err(IpCidrError::InvalidSyntax)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::/129"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::/064"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001::db8::1/64"),
        Err(IpCidrError::InvalidIpAddress)
    );
    let net: Ipv6Cidr = Ipv6Cidr::parse("2001:db8::/32").unwrap();
    let sub: Ipv6Cidr = Ipv6Cidr::parse("2001:db8:abcd::/48").unwrap();
    assert!(net.contains_cidr(sub));
    assert!(!sub.contains_cidr(net));
    assert!(net.overlaps(sub));
    assert_eq!(net.netmask(), Ipv6Addr::from_str("ffff:ffff::").unwrap());
    assert_eq!(
        net.first_address(),
        Ipv6Addr::from_str("2001:db8::").unwrap()
    );
    assert_eq!(
        net.last_address(),
        Ipv6Addr::from_str("2001:db8:ffff:ffff:ffff:ffff:ffff:ffff").unwrap()
    );
}
