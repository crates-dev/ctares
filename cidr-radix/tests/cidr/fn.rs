use super::*;

#[test]
fn test_unified_ip_cidr_and_mapped() {
    let v4: IpCidr = IpCidr::parse("10.0.0.1/8").unwrap();
    let v6: IpCidr = IpCidr::parse("2001:db8::1/32").unwrap();
    assert!(v4.is_ipv4());
    assert!(!v4.is_ipv6());
    assert!(v6.is_ipv6());
    assert!(!v6.is_ipv4());
    assert_eq!(v4.to_string(), "10.0.0.0/8");
    assert_eq!(v6.to_string(), "2001:db8::/32");
    assert!(v4.contains(IpAddr::V4(Ipv4Addr::new(10, 99, 1, 2))));
    assert!(!v4.contains(IpAddr::V6(Ipv6Addr::from_str("::ffff:10.99.1.2").unwrap())));
    assert!(v4.contains_mapped(IpAddr::V6(Ipv6Addr::from_str("::ffff:10.99.1.2").unwrap())));
    assert!(!v4.contains_mapped(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    assert!(!v4.overlaps(v6));
    assert!(!v4.contains_cidr(v6));
    let host_v4: IpCidr = IpCidr::parse_or_host("127.0.0.1").unwrap();
    assert!(host_v4.is_host());
    let host_v6: IpCidr = IpCidr::from_host(IpAddr::V6(Ipv6Addr::LOCALHOST));
    assert!(host_v6.is_host());
    let err_display: String = IpCidrError::NonCanonicalNetwork.to_string();
    assert!(!err_display.is_empty());
}
