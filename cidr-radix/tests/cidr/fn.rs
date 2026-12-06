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
    assert!(!IpCidrError::EmptyInput.to_string().is_empty());
    assert!(!IpCidrError::InvalidIpAddress.to_string().is_empty());
    assert!(!IpCidrError::InvalidPrefixLength.to_string().is_empty());
    assert!(!IpCidrError::InvalidSyntax.to_string().is_empty());
    let new_v4: IpCidr = IpCidr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 8).unwrap();
    let new_v6: IpCidr =
        IpCidr::new(IpAddr::V6(Ipv6Addr::from_str("2001:db8::1").unwrap()), 32).unwrap();
    assert_eq!(new_v4.prefix_len(), 8);
    assert_eq!(new_v6.prefix_len(), 32);
    assert_eq!(new_v4.network(), IpAddr::V4(Ipv4Addr::new(10, 0, 0, 0)));
    assert_eq!(
        new_v6.network(),
        IpAddr::V6(Ipv6Addr::from_str("2001:db8::").unwrap())
    );
    assert_eq!(
        new_v4.last_address(),
        IpAddr::V4(Ipv4Addr::new(10, 255, 255, 255))
    );
    assert_eq!(
        new_v6.last_address(),
        IpAddr::V6(Ipv6Addr::from_str("2001:db8:ffff:ffff:ffff:ffff:ffff:ffff").unwrap())
    );
    assert!(!new_v4.is_any());
    assert!(!new_v6.is_any());
    assert!(
        IpCidr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0)
            .unwrap()
            .is_any()
    );
    assert!(
        IpCidr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0)
            .unwrap()
            .is_any()
    );
    assert!(IpCidr::new_strict(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 0)), 8).is_ok());
    assert!(IpCidr::new_strict(IpAddr::V6(Ipv6Addr::from_str("2001:db8::").unwrap()), 32).is_ok());
    assert_eq!(
        IpCidr::new_strict(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 8),
        Err(IpCidrError::NonCanonicalNetwork)
    );
    let fh_v4: IpCidr = IpCidr::from_host(IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert!(fh_v4.is_host());
    assert_eq!(IpCidr::parse(""), Err(IpCidrError::EmptyInput));
    assert_eq!(IpCidr::parse("1.2"), Err(IpCidrError::InvalidIpAddress));
    assert_eq!(
        IpCidr::parse("1234567890"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        IpCidr::parse("12345678:90"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(IpCidr::parse_strict(""), Err(IpCidrError::EmptyInput));
    assert!(IpCidr::parse_strict("10.0.0.0/8").is_ok());
    assert!(IpCidr::parse_strict("2001:db8::/32").is_ok());
    assert_eq!(IpCidr::parse_or_host(""), Err(IpCidrError::EmptyInput));
    assert!(IpCidr::parse_or_host("::1").is_ok());
    assert!(v6.contains(IpAddr::V6(Ipv6Addr::from_str("2001:db8::1").unwrap())));
    assert!(v4.contains_mapped(IpAddr::V4(Ipv4Addr::new(10, 1, 2, 3))));
    assert!(v6.contains_mapped(IpAddr::V6(Ipv6Addr::from_str("2001:db8::1").unwrap())));
    assert!(!v6.contains_mapped(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    assert!(v4.contains_cidr(IpCidr::parse("10.1.0.0/16").unwrap()));
    assert!(v6.contains_cidr(IpCidr::parse("2001:db8:1::/48").unwrap()));
    assert!(v4.overlaps(IpCidr::parse("10.1.0.0/16").unwrap()));
    assert!(v6.overlaps(IpCidr::parse("2001:db8:1::/48").unwrap()));
    let from_v4: IpCidr = IpCidr::from(Ipv4Cidr::parse("10.0.0.0/8").unwrap());
    let from_v6: IpCidr = IpCidr::from(Ipv6Cidr::parse("2001:db8::/32").unwrap());
    let parsed_str: IpCidr = IpCidr::from_str("10.0.0.0/8").unwrap();
    assert_eq!(from_v4, parsed_str);
    assert_eq!(from_v6, new_v6);
}
