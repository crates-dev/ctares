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
    assert!(sub.overlaps(net));
    let other_v6: Ipv6Cidr = Ipv6Cidr::parse("fe80::/10").unwrap();
    assert!(!net.overlaps(other_v6));
    assert_eq!(
        Ipv6Cidr::new(Ipv6Addr::UNSPECIFIED, 129),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::new_strict(Ipv6Addr::UNSPECIFIED, 129),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::new_strict(Ipv6Addr::from_str("2001:db8::1").unwrap(), 32),
        Err(IpCidrError::NonCanonicalNetwork)
    );
    assert!(Ipv6Cidr::new_strict(Ipv6Addr::from_str("2001:db8::").unwrap(), 32).is_ok());
    assert_eq!(
        Ipv6Cidr::parse("g::/64"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:/64"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse("::ffff:192.0.2.1x/96"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001x::/64"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::/"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::/1000"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::/a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::/6a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1/06"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1/128").unwrap().get_prefix_len(),
        128
    );
    assert_eq!(
        Ipv6Cidr::parse("2001::1/128").unwrap().get_prefix_len(),
        128
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1/129"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1/200"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1/1a0"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1/12a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1/8").unwrap().get_prefix_len(),
        8
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8::1/a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:0db8:abcd::1/48")
            .unwrap()
            .get_prefix_len(),
        48
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:db8:zz::1/48"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse("::2001:db8:1/64").unwrap().get_prefix_len(),
        64
    );
    assert_eq!(
        Ipv6Cidr::parse("12345678/64"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse("2001:12345::1/48"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse("1:2:3:4:5:6:7::8/64"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse("1:2:3:4:5:6:7:8/64")
            .unwrap()
            .get_prefix_len(),
        64
    );
    assert_eq!(
        Ipv6Cidr::parse("1:2:3:4:5:6:7/64"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(Ipv6Cidr::parse("1:2::3:4/64").unwrap().get_prefix_len(), 64);
    assert_eq!(
        Ipv6Cidr::parse_strict("::1/64"),
        Err(IpCidrError::NonCanonicalNetwork)
    );
    assert!(Ipv6Cidr::parse_strict("2001:db8::1/128").is_ok());
    assert_eq!(
        Ipv6Cidr::parse("::/04"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("::/1a0"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse("::/12a"),
        Err(IpCidrError::InvalidPrefixLength)
    );
    assert_eq!(
        Ipv6Cidr::parse_or_host("::12").unwrap().get_prefix_len(),
        128
    );
    assert_eq!(
        Ipv6Cidr::parse_or_host("::123").unwrap().get_prefix_len(),
        128
    );
    assert_eq!(Ipv6Cidr::from_str("2001:db8::/32").unwrap(), net);
}

#[test]
fn test_ipv6_parser_oracle_against_std() {
    let valid_addrs: [&str; 16] = [
        "::",
        "::1",
        "fe80::",
        "2001:db8::1",
        "2001:0DB8:0000:0000:abcd:EF01:2345:6789",
        "1:2:3:4:5:6:7:8",
        "1:2:3:4:5:6::8",
        "::2:3:4:5:6:7:8",
        "1:2:3:4:5:6:7::",
        "::ffff:192.0.2.128",
        "::192.0.2.1",
        "64:ff9b::192.0.2.33",
        "1:2:3:4:5:6:192.0.2.1",
        "0:0:0:0:0:ffff:255.255.255.255",
        "2a00:1450:4001:827::200e",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    ];
    for addr_str in valid_addrs {
        let expected: Ipv6Addr = Ipv6Addr::from_str(addr_str).unwrap();
        let parsed: Ipv6Cidr = Ipv6Cidr::parse_or_host(addr_str).unwrap();
        assert_eq!(parsed.network(), expected);
        assert_eq!(parsed.get_prefix_len(), 128);
    }
    let invalid_addrs: [&str; 18] = [
        ":",
        ":::",
        ":::1",
        "1:::",
        ":1::",
        "1::2:",
        "1:2:3:4:5:6:7::8",
        "1:2:3:4:5:6:7:8::",
        "::1:2:3:4:5:6:7:8",
        "1:2:3:4:5:6:7:8:9",
        "1:2:3:4:5:6:7",
        "12345::1",
        "2001::db8::1",
        "1:2:3:4:5:6::192.0.2.1",
        "1:2:3:4:5:6:7:192.0.2.1",
        "::ffff:01.0.2.1",
        "2001:db8:abcd.1.2.3",
        "192.0.2.1",
    ];
    for bad in invalid_addrs {
        assert!(Ipv6Addr::from_str(bad).is_err());
        assert_eq!(
            Ipv6Cidr::parse_or_host(bad),
            Err(IpCidrError::InvalidIpAddress)
        );
    }
}

#[test]
fn test_round71_ipv6_simd_17_39_branch_coverage() {
    let valid_long: [&str; 6] = [
        "2001:0db8:85a3:0000:0000:8a2e:0370:7334",
        "2001:db8:85a3:1234:5678:8a2e:370:7334",
        "2001:db8::8a2e:0370:7334",
        "::2001:0db8:85a3:7334",
        "2001:0db8:85a3:7334::",
        "0000:0000:0000:0000:0000:ffff:192.0.2.1",
    ];
    for addr_str in valid_long {
        let expected: Ipv6Addr = Ipv6Addr::from_str(addr_str).unwrap();
        let with_prefix: String = format!("{addr_str}/128");
        let parsed: Ipv6Cidr = Ipv6Cidr::parse(&with_prefix).unwrap();
        assert_eq!(parsed.network(), expected);
    }
    let invalid_long: [&str; 14] = [
        ":2001:0db8:1:2:3:4",
        "2001:0db8:1:2:3:4:",
        "0123456789abcdef01",
        "2001:0db8::1:2::3:4",
        "2001:0db80:1:2:3:4:5",
        "1:2:3:4:5:6:7::89ab",
        "2001:0db8:0001:0002:0003",
        "200g:0db8:0001:0002:0003:0004",
        "2001:0db8:0001:000g:0003:0004",
        "2001:0db8:85a3:0000:0000:8a2e:0370:733g",
        "1:2:3:4:5:6:7:8:9a",
        "2001:0db8:::1:2:3:4",
        "2001:0db8:0001:0002:0003:0004:0005:0006:0007",
        "::2001:0db8:0001:0002:0003:0004:0005:0006",
    ];
    for bad in invalid_long {
        assert!(Ipv6Addr::from_str(bad).is_err());
        let with_prefix: String = format!("{bad}/64");
        assert_eq!(
            Ipv6Cidr::parse(&with_prefix),
            Err(IpCidrError::InvalidIpAddress)
        );
    }
}

#[test]
fn test_round83_ipv6_display_and_simd_parse_or_host_coverage() {
    assert_eq!(
        Ipv6Cidr::parse_or_host("000:0000:0000:0000:0000:0000:0000:00000"),
        Err(IpCidrError::InvalidIpAddress)
    );
    assert_eq!(
        Ipv6Cidr::parse_or_host("2001:0db8:0000:0000:0000:0000:0000:00001"),
        Err(IpCidrError::InvalidIpAddress)
    );
    let cases: [(Ipv6Addr, u8); 10] = [
        (Ipv6Addr::UNSPECIFIED, 0),
        (Ipv6Addr::LOCALHOST, 128),
        (Ipv6Addr::from_str("::ffff:192.0.2.1").unwrap(), 128),
        (
            Ipv6Addr::new(0x2001, 0x0db8, 0x00ab, 0x000c, 1, 2, 3, 4),
            128,
        ),
        (Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), 32),
        (Ipv6Addr::new(0x2001, 0, 0, 1, 0, 2, 0, 3), 128),
        (Ipv6Addr::new(0, 0, 0, 1, 2, 3, 4, 5), 128),
        (Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 1, 0, 0, 0), 128),
        (Ipv6Addr::new(0x2000, 0, 0, 0, 0, 0, 0, 0), 8),
        (Ipv6Addr::new(0x2001, 0x0db8, 0x1234, 0, 0, 0, 0, 0), 64),
    ];
    for (addr, pfx) in cases {
        let cidr: Ipv6Cidr = Ipv6Cidr::new(addr, pfx).unwrap();
        let expected: String = format!("{}/{pfx}", cidr.network());
        assert_eq!(cidr.to_string(), expected);
    }
}

#[test]
fn test_round100_ipv6_trailing_double_colon_swar_and_simd() {
    let valid_cases: [&str; 13] = [
        "2001:db8::/32",
        "1:2:3:4::/64",
        "2001:0db8:1234::/48",
        "2001:db8:abcd:1234::/64",
        "fe80:0:0:0:1234::/80",
        "2001:0db8:0001:0002:0003:0004::/96",
        "2001:0db8:0001:0002:0003:0004:5::/112",
        "2001:0db8:85a3:0000:0000:8a2e:037::/112",
        "2001:0db8:85a3:0000:0000:8a2e:0370::/112",
        "abcd:ef01:2345:6789:abcd:ef01:2345::/112",
        "2001:db8:1:2:3:4::/96",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff::/112",
        "2001:0db8::0001:0002:0003:0004:0005/128",
    ];
    for input in valid_cases {
        let (addr_str, pfx_str): (&str, &str) = input.split_once('/').unwrap();
        let std_addr: Ipv6Addr = Ipv6Addr::from_str(addr_str).unwrap();
        let pfx: u8 = pfx_str.parse().unwrap();
        let expected: Ipv6Cidr = Ipv6Cidr::new(std_addr, pfx).unwrap();
        assert_eq!(Ipv6Cidr::parse(input), Ok(expected));
        assert_eq!(
            Ipv6Cidr::parse_or_host(addr_str),
            Ok(Ipv6Cidr::new(std_addr, 128).unwrap())
        );
    }
    let invalid_cases: [&str; 18] = [
        "2001:db8:/32",
        "2001:db8:::/32",
        "2001::db8::/32",
        "2001:0db8:1234:/48",
        "2001:db8:abcd:1234:/64",
        "2001:db8:abcd:1234:::/64",
        "2001::db8:abcd:1234::/64",
        "1:2:3:4:5:6:7:8::/128",
        "2001:0db8:85a3:0000:0000:8a2e:0370:/112",
        "2001:0db8:85a3:0000:0000:8a2e:0370:::/112",
        "2001:0db8::85a3:0000:0000:8a2e:0370::/112",
        "1111:2222:3333:4444:5555:6666:7777:8::/128",
        "2001:0db8:0001:0002:0003:0004:0005:::/112",
        "200g:db8::/32",
        "2001:db8:abcd:123g::/64",
        ":2001:0db8:0001:0002:0003:0004:0005/64",
        "0123456789abcdef0123456789abcdef01/64",
        "2001:0db8::0001:0002::0003:0004:0005/64",
    ];
    for bad in invalid_cases {
        let (addr_str, _): (&str, &str) = bad.split_once('/').unwrap();
        assert!(Ipv6Addr::from_str(addr_str).is_err());
        assert_eq!(Ipv6Cidr::parse(bad), Err(IpCidrError::InvalidIpAddress));
    }
}
