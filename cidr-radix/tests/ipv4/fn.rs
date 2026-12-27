use super::*;

#[test]
fn test_ipv4_parse_and_canonicalize() {
    let cidr: Ipv4Cidr = Ipv4Cidr::parse("192.168.1.42/24").unwrap();
    assert_eq!(cidr.network(), Ipv4Addr::new(192, 168, 1, 0));
    assert_eq!(cidr.broadcast(), Ipv4Addr::new(192, 168, 1, 255));
    assert_eq!(cidr.first_address(), Ipv4Addr::new(192, 168, 1, 0));
    assert_eq!(cidr.last_address(), Ipv4Addr::new(192, 168, 1, 255));
    assert_eq!(cidr.netmask(), Ipv4Addr::new(255, 255, 255, 0));
    assert_eq!(cidr.get_prefix_len(), 24);
    assert_eq!(cidr.to_string(), "192.168.1.0/24");
    assert!(!cidr.is_host());
    assert!(!cidr.is_any());
    let from_str_cidr: Ipv4Cidr = Ipv4Cidr::from_str("10.0.0.0/8").unwrap();
    assert_eq!(from_str_cidr.network(), Ipv4Addr::new(10, 0, 0, 0));
    assert_eq!(from_str_cidr.broadcast(), Ipv4Addr::new(10, 255, 255, 255));
    let any_cidr: Ipv4Cidr = Ipv4Cidr::parse("1.2.3.4/0").unwrap();
    assert_eq!(any_cidr, Ipv4Cidr::any());
    assert!(any_cidr.is_any());
    assert_eq!(any_cidr.network(), Ipv4Addr::new(0, 0, 0, 0));
    assert_eq!(any_cidr.broadcast(), Ipv4Addr::new(255, 255, 255, 255));
    let host_cidr: Ipv4Cidr = Ipv4Cidr::parse_or_host("203.0.113.7").unwrap();
    assert!(host_cidr.is_host());
    assert_eq!(
        host_cidr,
        Ipv4Cidr::from_host(Ipv4Addr::new(203, 0, 113, 7))
    );
    assert_eq!(host_cidr.to_string(), "203.0.113.7/32");
}

#[test]
fn test_ipv4_strict_and_invalid_inputs() {
    assert_eq!(
        Ipv4Cidr::parse_strict("192.168.1.1/24"),
        Err(IpCidrError::NonCanonicalNetwork)
    );
    assert!(Ipv4Cidr::parse_strict("192.168.1.0/24").is_ok());
    assert_eq!(
        Ipv4Cidr::new_strict(Ipv4Addr::new(10, 0, 0, 1), 8),
        Err(IpCidrError::NonCanonicalNetwork)
    );
    assert_eq!(
        Ipv4Cidr::new(Ipv4Addr::new(10, 0, 0, 0), 33),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(Ipv4Cidr::parse(""), Err(IpCidrError::EmptyInput));
    assert_eq!(Ipv4Cidr::parse("10.0.0.1"), Err(IpCidrError::InvalidSyntax));
    assert_eq!(
        Ipv4Cidr::parse("010.0.0.0/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("10.0.0.0/08"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse("10.0.0.0/33"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse("256.0.0.0/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("10.0.0.0/"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse("10.0.0.0/8/16"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse(" 10.0.0.0/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("10.0.0.0/8 "),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::new_strict(Ipv4Addr::UNSPECIFIED, 33),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert!(Ipv4Cidr::new_strict(Ipv4Addr::new(10, 0, 0, 0), 8).is_ok());
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3."),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1x"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2x"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3x"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0x"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert!(Ipv4Cidr::parse_or_host("10.0.0.0/24").is_ok());
    assert!(Ipv4Cidr::parse_or_host("10.0.0.0/8").is_ok());
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/123"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/08"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/1a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/33"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse("a.1.1.1/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("01.1.1.1/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1a.1.1.1/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("300.1.1.1/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1a0.1.1.1/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("10a.1.1.1/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.4x/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.a.1.1/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("100.100.1"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.1.a.1/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.1.1.a/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.1.1.1x8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.1.1.a/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("10.0.0.0/1a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse("10.0.0.0/a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.04/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.1a/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.300/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.1a2/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.12a/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.256/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.4/24"),
        Ok(Ipv4Cidr::new(Ipv4Addr::new(1, 2, 3, 4), 24).unwrap())
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.123/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2345/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.4.5/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse("1.2.3.1234/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
}

#[test]
fn test_ipv4_contains_and_relations() {
    let net: Ipv4Cidr = Ipv4Cidr::parse("172.16.0.0/12").unwrap();
    assert!(net.contains(Ipv4Addr::new(172, 16, 0, 0)));
    assert!(net.contains(Ipv4Addr::new(172, 31, 255, 255)));
    assert!(!net.contains(Ipv4Addr::new(172, 15, 255, 255)));
    assert!(!net.contains(Ipv4Addr::new(172, 32, 0, 0)));
    let sub: Ipv4Cidr = Ipv4Cidr::parse("172.20.1.0/24").unwrap();
    let other: Ipv4Cidr = Ipv4Cidr::parse("10.0.0.0/8").unwrap();
    assert!(net.contains_cidr(sub));
    assert!(!sub.contains_cidr(net));
    assert!(net.overlaps(sub));
    assert!(sub.overlaps(net));
    assert!(!net.overlaps(other));
}

#[test]
fn test_round78_ipv4_parse_or_host_fast_path_coverage() {
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3.4"),
        Ok(Ipv4Cidr::from_host(Ipv4Addr::new(1, 2, 3, 4)))
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.1"),
        Ok(Ipv4Cidr::from_host(Ipv4Addr::new(10, 0, 0, 1)))
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3.4/8"),
        Ok(Ipv4Cidr::new(Ipv4Addr::new(1, 0, 0, 0), 8).unwrap())
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3.4/24"),
        Ok(Ipv4Cidr::new(Ipv4Addr::new(1, 2, 3, 0), 24).unwrap())
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("255.255.255.255/32"),
        Ok(Ipv4Cidr::new(Ipv4Addr::new(255, 255, 255, 255), 32).unwrap())
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/33"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/08"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/1x"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.0/x"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1234567890123456"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3.x"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("10.0.0.x"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3/24"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1234567890123456/8"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2..123"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv4Cidr::parse_or_host("1.2.3.4.5"),
        Err(IpCidrError::InvalidIpAddress)
    );
}
