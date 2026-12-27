use super::*;

#[test]
fn test_cidr_set_coalescing_and_boundaries() {
    let empty: IpCidrSet = IpCidrSet::new();
    assert!(empty.is_empty());
    assert!(!empty.contains(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    assert!(!empty.contains(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    let set: IpCidrSet = IpCidrSet::parse_list([
        "10.0.0.0/9",
        "10.128.0.0/9",
        "10.1.2.0/24",
        "10.255.255.0/24",
        "11.0.0.0/24",
        "255.255.255.255/32",
        "2001:db8::/33",
        "2001:db8:8000::/33",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff/128",
    ])
    .unwrap();
    assert_eq!(set.v4_range_count(), 2);
    assert_eq!(set.v6_range_count(), 2);
    assert_eq!(set.len(), 4);
    assert!(set.contains_v4_cidr(Ipv4Cidr::parse("10.0.0.0/8").unwrap()));
    assert!(!set.contains_v4_cidr(Ipv4Cidr::parse("10.0.0.0/7").unwrap()));
    assert!(set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8::/32").unwrap()));
    assert!(!set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8::/31").unwrap()));
    assert!(set.contains_cidr(IpCidr::parse("10.128.0.0/16").unwrap()));
    assert!(!empty.contains_cidr(IpCidr::parse("10.0.0.0/8").unwrap()));
    assert!(set.contains_v4(Ipv4Addr::new(10, 0, 0, 0)));
    assert!(set.contains_v4(Ipv4Addr::new(10, 255, 255, 255)));
    assert!(set.contains_v4(Ipv4Addr::new(11, 0, 0, 255)));
    assert!(!set.contains_v4(Ipv4Addr::new(11, 0, 1, 0)));
    assert!(set.contains_v4(Ipv4Addr::new(255, 255, 255, 255)));
    assert!(!set.contains_v4(Ipv4Addr::new(255, 255, 255, 254)));
    assert!(set.contains_v6(Ipv6Addr::from_str("2001:db8::1").unwrap()));
    assert!(set.contains_v6(Ipv6Addr::from_str("2001:db8:ffff::1").unwrap()));
    assert!(!set.contains_v6(Ipv6Addr::from_str("2001:db9::").unwrap()));
    assert!(set.contains_v6(Ipv6Addr::from(u128::MAX)));
    assert!(!set.contains_v6(Ipv6Addr::from(u128::MAX - 1)));
    assert!(set.contains_mapped(IpAddr::V6(Ipv6Addr::from_str("::ffff:10.5.6.7").unwrap())));
}

#[test]
fn test_cidr_set_wildcard_and_large_oracle() {
    let any_set: IpCidrSet = IpCidrSet::parse_list(["0.0.0.0/0", "::/0"]).unwrap();
    assert!(any_set.contains_v4(Ipv4Addr::new(1, 2, 3, 4)));
    assert!(any_set.contains_v6(Ipv6Addr::from_str("fe80::1").unwrap()));
    let mut v4_cidrs: Vec<Ipv4Cidr> = Vec::with_capacity(2048);
    let mut builder: IpCidrSetBuilder = IpCidrSet::builder();
    let mut i: u32 = 0;
    while i < 2048 {
        let octet1: u8 = ((i * 7 + 3) % 250) as u8;
        let octet2: u8 = ((i * 13) % 256) as u8;
        let octet3: u8 = ((i * 29) % 256) as u8;
        let prefix: u8 = match i % 4 {
            0 => 24,
            1 => 20,
            2 => 28,
            _ => 32,
        };
        let cidr: Ipv4Cidr =
            Ipv4Cidr::new(Ipv4Addr::new(octet1, octet2, octet3, 0), prefix).unwrap();
        v4_cidrs.push(cidr);
        builder.insert_v4(cidr);
        i += 1;
    }
    let set: IpCidrSet = builder.build();
    let mut probe: u32 = 0;
    while probe < 2048 {
        let target: Ipv4Addr = Ipv4Addr::new(
            ((probe * 7 + 3) % 255) as u8,
            ((probe * 13 + 1) % 256) as u8,
            ((probe * 29 + 5) % 256) as u8,
            (probe % 256) as u8,
        );
        let expected: bool = v4_cidrs.iter().any(|c: &Ipv4Cidr| c.contains(target));
        assert_eq!(set.contains_v4(target), expected);
        probe += 1;
    }
}

#[test]
fn test_cidr_set_ipv6_large_oracle_and_from_iter() {
    let mut v6_cidrs: Vec<Ipv6Cidr> = Vec::with_capacity(512);
    let mut i: u16 = 0;
    while i < 512 {
        let seg0: u16 = 0x2000 | (i % 16);
        let seg1: u16 = i.wrapping_mul(17);
        let seg2: u16 = i.wrapping_mul(31);
        let prefix: u8 = if i.is_multiple_of(2) { 48 } else { 64 };
        let addr: Ipv6Addr = Ipv6Addr::new(seg0, seg1, seg2, 0, 0, 0, 0, 0);
        let cidr: Ipv6Cidr = Ipv6Cidr::new(addr, prefix).unwrap();
        v6_cidrs.push(cidr);
        i += 1;
    }
    let set: IpCidrSet = v6_cidrs.iter().map(|c: &Ipv6Cidr| IpCidr::V6(*c)).collect();
    let mut p: u16 = 0;
    while p < 512 {
        let seg0: u16 = 0x2000 | (p % 18);
        let seg1: u16 = p.wrapping_mul(17);
        let seg2: u16 = p.wrapping_mul(31).wrapping_add(p % 3);
        let target: Ipv6Addr = Ipv6Addr::new(seg0, seg1, seg2, 1, 2, 3, 4, 5);
        let expected: bool = v6_cidrs.iter().any(|c: &Ipv6Cidr| c.contains(target));
        assert_eq!(set.contains_v6(target), expected);
        p += 1;
    }
    let from_slice: IpCidrSet = IpCidrSet::from_cidrs(&[
        IpCidr::parse("192.168.0.0/24").unwrap(),
        IpCidr::parse("192.168.1.0/24").unwrap(),
    ]);
    assert_eq!(from_slice.v4_range_count(), 1);
    assert!(from_slice.contains_v4_cidr(Ipv4Cidr::parse("192.168.0.0/23").unwrap()));
    assert!(!from_slice.contains_v4_cidr(Ipv4Cidr::parse("192.168.0.0/22").unwrap()));
}

#[test]
fn test_cidr_set_dense_subtables_and_equality() {
    let mut dense_cidrs: Vec<Ipv4Cidr> = Vec::with_capacity(1024);
    let mut b_forward: IpCidrSetBuilder = IpCidrSet::builder();
    let mut i: u32 = 0;
    while i < 1024 {
        let o2: u8 = ((i * 17) % 256) as u8;
        let o3: u8 = ((i * 31) % 256) as u8;
        let cidr: Ipv4Cidr = Ipv4Cidr::new(Ipv4Addr::new(10, o2, o3, 0), 24).unwrap();
        dense_cidrs.push(cidr);
        b_forward.insert_v4(cidr);
        i += 1;
    }
    let mut b_reverse: IpCidrSetBuilder = IpCidrSet::builder();
    for cidr in dense_cidrs.iter().rev() {
        b_reverse.insert_v4(*cidr);
    }
    let set_fwd: IpCidrSet = b_forward.build();
    let set_rev: IpCidrSet = b_reverse.build();
    assert_eq!(set_fwd, set_rev);
    let mut p: u32 = 0;
    while p < 1024 {
        let target: Ipv4Addr = Ipv4Addr::new(10, (p % 256) as u8, ((p * 7) % 256) as u8, 42);
        let expected: bool = dense_cidrs.iter().any(|c: &Ipv4Cidr| c.contains(target));
        assert_eq!(set_fwd.contains_v4(target), expected);
        let probe_cidr: Ipv4Cidr = Ipv4Cidr::new(target, 24).unwrap();
        assert_eq!(set_fwd.contains_v4_cidr(probe_cidr), expected);
        p += 1;
    }
    assert!(!set_fwd.contains_v4_cidr(Ipv4Cidr::parse("10.0.0.0/8").unwrap()));
    let mut v6_cidrs: Vec<Ipv6Cidr> = Vec::with_capacity(1024);
    let mut b6: IpCidrSetBuilder = IpCidrSet::builder();
    let mut k: u32 = 0;
    while k < 1024 {
        let hi: u128 = if k.is_multiple_of(2) {
            0x2001_0000_0000_0000_0000_0000_0000_0000u128
        } else {
            0x2a00_0000_0000_0000_0000_0000_0000_0000u128
        };
        let mid: u128 = ((k as u128) * 97) & 0xFFFF_FFFF;
        let cidr: Ipv6Cidr = Ipv6Cidr::new(Ipv6Addr::from(hi | (mid << 80)), 48).unwrap();
        v6_cidrs.push(cidr);
        b6.insert_v6(cidr);
        k += 1;
    }
    let set_v6: IpCidrSet = b6.build();
    let mut q: u32 = 0;
    while q < 512 {
        let hi: u128 = if q.is_multiple_of(2) {
            0x2001_0000_0000_0000_0000_0000_0000_0000u128
        } else {
            0x2a00_0000_0000_0000_0000_0000_0000_0000u128
        };
        let mid: u128 = ((q as u128) * 97 + (q as u128 % 3)) & 0xFFFF_FFFF;
        let addr: Ipv6Addr = Ipv6Addr::from(hi | (mid << 80) | 1);
        let expected: bool = v6_cidrs.iter().any(|c: &Ipv6Cidr| c.contains(addr));
        assert_eq!(set_v6.contains_v6(addr), expected);
        let sub_cidr: Ipv6Cidr = Ipv6Cidr::new(addr, 48).unwrap();
        assert_eq!(set_v6.contains_v6_cidr(sub_cidr), expected);
        q += 1;
    }
    assert!(!set_v6.contains_v6_cidr(Ipv6Cidr::parse("2001::/16").unwrap()));
}

#[test]
fn test_cidr_set_fast_v6_slices_and_builders() {
    let default_set: IpCidrSet = IpCidrSet::default();
    assert!(default_set.is_empty());
    assert!(IpCidrSet::from_cidrs(&[]).is_empty());
    let from_v6_first: IpCidrSet =
        IpCidrSet::from_cidrs(&[IpCidr::parse("2001:db8::/64").unwrap()]);
    assert!(!from_v6_first.is_empty());
    assert!(
        IpCidrSet::parse_list::<[&str; 0], &str>([])
            .unwrap()
            .is_empty()
    );
    let parsed_v6_first: IpCidrSet = IpCidrSet::parse_list(["2001:db8::/64"]).unwrap();
    assert_eq!(parsed_v6_first.v6_range_count(), 1);
    assert!(
        IpCidrSet::parse_list_or_hosts::<[&str; 0], &str>([])
            .unwrap()
            .is_empty()
    );
    let hosts_v4: IpCidrSet = IpCidrSet::parse_list_or_hosts(["10.0.0.1", "10.0.0.2/32"]).unwrap();
    assert!(hosts_v4.contains_v4(Ipv4Addr::new(10, 0, 0, 1)));
    let hosts_v6: IpCidrSet = IpCidrSet::parse_list_or_hosts(["::1", "::2/128"]).unwrap();
    assert!(hosts_v6.contains_v6(Ipv6Addr::LOCALHOST));
    let empty_iter_set: IpCidrSet = iter::empty::<IpCidr>().collect();
    assert!(empty_iter_set.is_empty());
    let v4_iter_set: IpCidrSet = [IpCidr::parse("10.0.0.0/24").unwrap()]
        .into_iter()
        .collect();
    assert!(!v4_iter_set.is_empty());
    assert_eq!(v4_iter_set.v4_range_count(), 1);
    let mut str_builder: IpCidrSetBuilder = IpCidrSet::builder();
    str_builder.insert_str("10.0.0.0/24").unwrap();
    str_builder.insert_str_or_host("10.0.1.1").unwrap();
    let built_str: IpCidrSet = str_builder.build();
    assert!(built_str.contains_mapped(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5))));
    assert!(!built_str.contains_mapped(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    assert!(hosts_v6.contains_mapped(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    let any_all: IpCidrSet = IpCidrSet::parse_list(["0.0.0.0/0", "::/0"]).unwrap();
    assert!(any_all.contains_v4_cidr(Ipv4Cidr::parse("10.0.0.0/8").unwrap()));
    assert!(any_all.contains_v6_cidr(Ipv6Cidr::parse("2001:db8::/32").unwrap()));
    assert!(any_all.contains_cidr(IpCidr::parse("2001:db8::/32").unwrap()));
    assert!(!default_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8::/32").unwrap()));
    let mut v4_b: IpCidrSetBuilder = IpCidrSet::builder();
    v4_b.insert_v4(Ipv4Cidr::parse("192.1.0.0/24").unwrap());
    v4_b.insert_v4(Ipv4Cidr::parse("192.3.0.0/24").unwrap());
    v4_b.insert_v4(Ipv4Cidr::parse("192.5.0.0/24").unwrap());
    v4_b.insert_v4(Ipv4Cidr::parse("10.5.0.0/16").unwrap());
    let mut j: u8 = 0;
    while j < 12 {
        v4_b.insert_v4(Ipv4Cidr::new(Ipv4Addr::new(10, 6, j * 2 + 2, 0), 24).unwrap());
        j += 1;
    }
    v4_b.insert_v4(Ipv4Cidr::parse("172.0.0.0/7").unwrap());
    let v4_set: IpCidrSet = v4_b.build();
    assert!(v4_set.contains_v4(Ipv4Addr::new(192, 3, 0, 1)));
    assert!(!v4_set.contains_v4(Ipv4Addr::new(192, 0, 0, 1)));
    assert!(!v4_set.contains_v4(Ipv4Addr::new(192, 2, 0, 1)));
    assert!(!v4_set.contains_v4(Ipv4Addr::new(192, 9, 0, 1)));
    assert!(v4_set.contains_v4_cidr(Ipv4Cidr::parse("192.3.0.0/24").unwrap()));
    assert!(!v4_set.contains_v4_cidr(Ipv4Cidr::parse("192.0.0.0/24").unwrap()));
    assert!(!v4_set.contains_v4_cidr(Ipv4Cidr::parse("192.3.0.0/23").unwrap()));
    assert!(!v4_set.contains_v4_cidr(Ipv4Cidr::parse("192.9.0.0/24").unwrap()));
    assert!(v4_set.contains_v4(Ipv4Addr::new(10, 5, 1, 1)));
    assert!(!v4_set.contains_v4(Ipv4Addr::new(10, 6, 0, 1)));
    assert!(v4_set.contains_v4(Ipv4Addr::new(10, 6, 4, 1)));
    assert!(!v4_set.contains_v4(Ipv4Addr::new(10, 6, 5, 1)));
    assert!(!v4_set.contains_v4(Ipv4Addr::new(10, 6, 250, 1)));
    assert!(!v4_set.contains_v4_cidr(Ipv4Cidr::parse("10.6.0.0/24").unwrap()));
    assert!(v4_set.contains_v4_cidr(Ipv4Cidr::parse("10.6.4.0/24").unwrap()));
    assert!(!v4_set.contains_v4_cidr(Ipv4Cidr::parse("10.6.1.0/24").unwrap()));
    assert!(!v4_set.contains_v4_cidr(Ipv4Cidr::parse("10.6.4.0/23").unwrap()));
    assert!(v4_set.contains_v4_cidr(Ipv4Cidr::parse("172.0.0.0/7").unwrap()));
    assert!(!v4_set.contains_v4_cidr(Ipv4Cidr::parse("172.0.0.0/6").unwrap()));
    let mut v4_small_span: IpCidrSetBuilder = IpCidrSet::builder();
    v4_small_span.insert_v4(Ipv4Cidr::parse("20.0.0.0/7").unwrap());
    v4_small_span.insert_v4(Ipv4Cidr::parse("24.0.0.0/7").unwrap());
    let v4_span_set: IpCidrSet = v4_small_span.build();
    assert!(v4_span_set.contains_v4_cidr(Ipv4Cidr::parse("20.0.0.0/7").unwrap()));
    assert!(!v4_span_set.contains_v4_cidr(Ipv4Cidr::parse("20.0.0.0/6").unwrap()));
    let single_v6_fast: IpCidrSet = IpCidrSet::parse_list(["2001:db8:1:2::/64"]).unwrap();
    assert!(single_v6_fast.contains_v6(Ipv6Addr::from_str("2001:db8:1:2::1").unwrap()));
    assert!(!single_v6_fast.contains_v6(Ipv6Addr::from_str("2001:db8:1:3::1").unwrap()));
    assert!(
        single_v6_fast.contains_v6_u128(u128::from(Ipv6Addr::from_str("2001:db8:1:2::1").unwrap()))
    );
    assert!(
        !single_v6_fast
            .contains_v6_u128(u128::from(Ipv6Addr::from_str("2001:db8:1:3::1").unwrap()))
    );
    assert!(single_v6_fast.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:2::/64").unwrap()));
    assert!(!single_v6_fast.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:3::/64").unwrap()));
    let fast_small_sub0: IpCidrSet =
        IpCidrSet::parse_list(["2001:db8:1:0::/64", "2001:db8:1:2::/64"]).unwrap();
    assert!(fast_small_sub0.contains_v6(Ipv6Addr::from_str("2001:db8:1:2::9").unwrap()));
    assert!(!fast_small_sub0.contains_v6(Ipv6Addr::from_str("2001:db8:1:1::9").unwrap()));
    let mut fast_b: IpCidrSetBuilder = IpCidrSet::builder();
    fast_b.insert_v6(Ipv6Cidr::parse("2001:db8:1:0000::/64").unwrap());
    fast_b.insert_v6(Ipv6Cidr::parse("2001:db8:1:0002::/64").unwrap());
    fast_b.insert_v6(Ipv6Cidr::parse("2001:db8:1:0010::/60").unwrap());
    fast_b.insert_v6(Ipv6Cidr::parse("2001:db8:1:0024::/64").unwrap());
    fast_b.insert_v6(Ipv6Cidr::parse("2001:db8:1:0040::/64").unwrap());
    fast_b.insert_v6(Ipv6Cidr::parse("2001:db8:1:0fff::/64").unwrap());
    let fast_set: IpCidrSet = fast_b.build();
    assert!(fast_set.contains_v6(Ipv6Addr::from_str("2001:db8:1:0002::5").unwrap()));
    assert!(!fast_set.contains_v6(Ipv6Addr::from_str("2001:db8:1:0001::5").unwrap()));
    assert!(fast_set.contains_v6(Ipv6Addr::from_str("2001:db8:1:0015::5").unwrap()));
    assert!(fast_set.contains_v6(Ipv6Addr::from_str("2001:db8:1:0024::5").unwrap()));
    assert!(!fast_set.contains_v6(Ipv6Addr::from_str("2001:db8:2::1").unwrap()));
    assert!(fast_set.contains_v6_u128(u128::from(
        Ipv6Addr::from_str("2001:db8:1:0002::5").unwrap()
    )));
    assert!(!fast_set.contains_v6_u128(u128::from(
        Ipv6Addr::from_str("2001:db8:1:0001::5").unwrap()
    )));
    assert!(fast_set.contains_v6_u128(u128::from(
        Ipv6Addr::from_str("2001:db8:1:0024::5").unwrap()
    )));
    assert!(!fast_set.contains_v6_u128(u128::from(Ipv6Addr::from_str("2001:db8:2::1").unwrap())));
    assert!(fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:0002::/64").unwrap()));
    assert!(!fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:0001::/64").unwrap()));
    assert!(!fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:0030::/64").unwrap()));
    assert!(fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:0024::/64").unwrap()));
    assert!(!fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:0020::/62").unwrap()));
    assert!(!fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:0024::/63").unwrap()));
    assert!(!fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1:0000::/56").unwrap()));
    assert!(!fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8::/32").unwrap()));
    assert!(!fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1::/44").unwrap()));
    assert!(!fast_set.contains_v6_cidr(Ipv6Cidr::parse("2001:db8:1::/48").unwrap()));
    let v6_lo_zero_hi_not_max: IpCidrSet = IpCidrSet::parse_list(["2001:db8::/128"]).unwrap();
    assert!(v6_lo_zero_hi_not_max.contains_v6(Ipv6Addr::from_str("2001:db8::").unwrap()));
    let mut fast_med: IpCidrSetBuilder = IpCidrSet::builder();
    let mut fm: u16 = 0;
    while fm < 20 {
        fast_med.insert_v6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0xdb8, 1, fm * 2, 0, 0, 0, 0), 64).unwrap(),
        );
        fm += 1;
    }
    let fast_med_set: IpCidrSet = fast_med.build();
    assert!(fast_med_set.contains_v6(Ipv6Addr::new(0x2001, 0xdb8, 1, 4, 0, 0, 0, 1)));
    let mut fast_lg: IpCidrSetBuilder = IpCidrSet::builder();
    let mut fl: u16 = 0;
    while fl < 70 {
        fast_lg.insert_v6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0xdb8, 1, fl * 2, 0, 0, 0, 0), 64).unwrap(),
        );
        fl += 1;
    }
    let fast_lg_set: IpCidrSet = fast_lg.build();
    assert!(fast_lg_set.contains_v6(Ipv6Addr::new(0x2001, 0xdb8, 1, 10, 0, 0, 0, 1)));
    let reject_sub_shift: IpCidrSet =
        IpCidrSet::parse_list(["2001:0:0:0::/64", "2001:80:0:0::/64"]).unwrap();
    assert!(reject_sub_shift.contains_v6(Ipv6Addr::from_str("2001:80::1").unwrap()));
    let mut gen_v6: IpCidrSetBuilder = IpCidrSet::builder();
    gen_v6.insert_v6(Ipv6Cidr::parse("::1/128").unwrap());
    gen_v6.insert_v6(Ipv6Cidr::parse("2000::/8").unwrap());
    gen_v6.insert_v6(Ipv6Cidr::parse("2100::/9").unwrap());
    gen_v6.insert_v6(Ipv6Cidr::parse("2100:1::/48").unwrap());
    let mut k1: u16 = 0;
    while k1 < 12 {
        gen_v6.insert_v6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2200, 0, 0, 0, 0, 0, 0, k1 * 2), 128).unwrap(),
        );
        k1 += 1;
    }
    let mut k2: u16 = 0;
    while k2 < 70 {
        gen_v6.insert_v6(Ipv6Cidr::new(Ipv6Addr::new(0x2300, 0, 0, 0, 0, 0, k2, 0), 112).unwrap());
        k2 += 1;
    }
    let mut k3: u16 = 0;
    while k3 < 64 {
        gen_v6.insert_v6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2400, 0, 0, 0, 0, 0, 0, k3 * 2), 128).unwrap(),
        );
        k3 += 1;
    }
    let mut k4: u16 = 0;
    while k4 < 6 {
        gen_v6.insert_v6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2500, 0, 0, 0, 0, 0, 0, k4 * 2 + 2), 128).unwrap(),
        );
        k4 += 1;
    }
    let mut k5: u16 = 0;
    while k5 < 3 {
        gen_v6.insert_v6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2600, 0, 0, 0, 0, 0, 0, k5 * 2 + 2), 128).unwrap(),
        );
        k5 += 1;
    }
    let gen_v6_set: IpCidrSet = gen_v6.build();
    assert!(gen_v6_set.contains_v6(Ipv6Addr::from_str("2000::1").unwrap()));
    assert!(gen_v6_set.contains_v6_cidr(Ipv6Cidr::parse("2000::/16").unwrap()));
    assert!(!gen_v6_set.contains_v6_cidr(Ipv6Cidr::parse("2000::/7").unwrap()));
    assert!(gen_v6_set.contains_v6(Ipv6Addr::new(0x2400, 0, 0, 0, 0, 0, 0, 4)));
    assert!(!gen_v6_set.contains_v6_cidr(Ipv6Cidr::parse("2400:1::/64").unwrap()));
    assert!(gen_v6_set.contains_v6(Ipv6Addr::new(0x2500, 0, 0, 0, 0, 0, 0, 4)));
    assert!(!gen_v6_set.contains_v6(Ipv6Addr::new(0x2500, 0, 0, 0, 0, 0, 0, 0)));
    assert!(!gen_v6_set.contains_v6(Ipv6Addr::new(0x2500, 0, 0, 0, 0, 0, 0, 5)));
    assert!(!gen_v6_set.contains_v6(Ipv6Addr::new(0x2500, 0, 0, 0, 0, 0, 0, 200)));
    assert!(
        gen_v6_set.contains_v6_cidr(
            Ipv6Cidr::new(Ipv6Addr::new(0x2500, 0, 0, 0, 0, 0, 0, 4), 128).unwrap()
        )
    );
    assert!(
        !gen_v6_set.contains_v6_cidr(
            Ipv6Cidr::new(Ipv6Addr::new(0x2500, 0, 0, 0, 0, 0, 0, 0), 128).unwrap()
        )
    );
    assert!(
        !gen_v6_set.contains_v6_cidr(
            Ipv6Cidr::new(Ipv6Addr::new(0x2500, 0, 0, 0, 0, 0, 0, 4), 127).unwrap()
        )
    );
    assert!(!gen_v6_set.contains_v6(Ipv6Addr::new(0x2600, 0, 0, 0, 0, 0, 0, 200)));
    assert!(
        !gen_v6_set.contains_v6_cidr(
            Ipv6Cidr::new(Ipv6Addr::new(0x2600, 0, 0, 0, 0, 0, 0, 0), 128).unwrap()
        )
    );
    assert!(!gen_v6_set.contains_v6_cidr(
        Ipv6Cidr::new(Ipv6Addr::new(0x2600, 0, 0, 0, 0, 0, 0, 200), 128).unwrap()
    ));
    let empty_strs: &[&str] = &[];
    let v4_strs: &[&str] = &["10.0.0.0/24", "10.0.1.0/24"];
    let v6_strs: &[&str] = &["2001:db8::/64", "2001:db8:1::/64"];
    assert!(IpCidrSet::parse_list(empty_strs).unwrap().is_empty());
    assert_eq!(IpCidrSet::parse_list(v4_strs).unwrap().v4_range_count(), 1);
    assert_eq!(IpCidrSet::parse_list(v6_strs).unwrap().v6_range_count(), 2);
    assert!(IpCidrSet::parse_list(&["bad"][..]).is_err());
    assert!(IpCidrSet::parse_list(&["10.0.0.0/24", "bad"][..]).is_err());
    assert!(
        IpCidrSet::parse_list_or_hosts(empty_strs)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        IpCidrSet::parse_list_or_hosts(v4_strs)
            .unwrap()
            .v4_range_count(),
        1
    );
    assert_eq!(
        IpCidrSet::parse_list_or_hosts(v6_strs)
            .unwrap()
            .v6_range_count(),
        2
    );
    assert!(IpCidrSet::parse_list_or_hosts(&["bad"][..]).is_err());
    assert!(IpCidrSet::parse_list_or_hosts(&["10.0.0.1", "bad"][..]).is_err());
    let empty_vec: Vec<IpCidr> = Vec::new();
    let v4_vec: Vec<IpCidr> = vec![
        IpCidr::parse("10.0.0.0/24").unwrap(),
        IpCidr::parse("10.0.1.0/24").unwrap(),
    ];
    let v6_vec: Vec<IpCidr> = vec![
        IpCidr::parse("2001:db8::/64").unwrap(),
        IpCidr::parse("2001:db8:1::/64").unwrap(),
    ];
    let mut mixed_vec: Vec<IpCidr> = Vec::with_capacity(600);
    for m_idx in 0..600u16 {
        mixed_vec.push(IpCidr::V6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0xdb8, m_idx, 0, 0, 0, 0, 0), 48).unwrap(),
        ));
    }
    let collected_empty: IpCidrSet = empty_vec.into_iter().collect();
    assert!(collected_empty.is_empty());
    let collected_v4: IpCidrSet = v4_vec.into_iter().collect();
    assert_eq!(collected_v4.v4_range_count(), 1);
    let collected_v6: IpCidrSet = v6_vec.into_iter().collect();
    assert_eq!(collected_v6.v6_range_count(), 2);
    let collected_mixed: IpCidrSet = mixed_vec.into_iter().collect();
    assert_eq!(collected_mixed.v6_range_count(), 1);
}

#[test]
fn test_cidr_ipv4_helpers_set_algebra_and_lpm_map() {
    let net24: Ipv4Cidr = Ipv4Cidr::parse("10.0.1.0/24").unwrap();
    assert_eq!(net24.host_count(), 256);
    assert_eq!(
        net24.supernet(),
        Some(Ipv4Cidr::parse("10.0.0.0/23").unwrap())
    );
    assert_eq!(Ipv4Cidr::any().host_count(), 1u64 << 32);
    assert_eq!(Ipv4Cidr::any().supernet(), None);
    let set_a: IpCidrSet = IpCidrSet::parse_list([
        "10.0.0.0/22",
        "192.168.1.0/24",
        "2001:db8::/48",
        "2001:db9::/48",
    ])
    .unwrap();
    let set_b: IpCidrSet = IpCidrSet::parse_list([
        "10.0.1.0/24",
        "10.0.4.0/24",
        "2001:db8:0:1::/64",
        "2001:dba::/48",
    ])
    .unwrap();
    let empty_set: IpCidrSet = IpCidrSet::new();
    assert!(!empty_set.overlaps_cidr(IpCidr::parse("10.0.0.0/8").unwrap()));
    assert!(!empty_set.overlaps_cidr(IpCidr::parse("2001:db8::/32").unwrap()));
    assert!(set_a.overlaps_cidr(IpCidr::parse("10.0.2.0/24").unwrap()));
    assert!(set_a.overlaps_cidr(IpCidr::parse("192.168.0.0/23").unwrap()));
    assert!(!set_a.overlaps_cidr(IpCidr::parse("1.0.0.0/24").unwrap()));
    assert!(set_a.overlaps_cidr(IpCidr::parse("128.0.0.0/1").unwrap()));
    assert!(!set_a.overlaps_cidr(IpCidr::parse("172.16.0.0/16").unwrap()));
    assert!(!set_a.overlaps_cidr(IpCidr::parse("200.0.0.0/8").unwrap()));
    assert!(set_a.overlaps_cidr(IpCidr::parse("2001:db8:0:1::/64").unwrap()));
    assert!(set_a.overlaps_cidr(IpCidr::parse("2001:db8::/31").unwrap()));
    assert!(!set_a.overlaps_cidr(IpCidr::parse("100::/32").unwrap()));
    assert!(set_a.overlaps_cidr(IpCidr::parse("2001:db0::/28").unwrap()));
    assert!(!set_a.overlaps_cidr(IpCidr::parse("fe80::/16").unwrap()));
    let v6_diff_a: IpCidrSet = IpCidrSet::parse_list(["2001:db8:2::/48"]).unwrap();
    let v6_diff_b: IpCidrSet =
        IpCidrSet::parse_list(["2001:db8:1::/48", "2001:db8:3::/48"]).unwrap();
    let v6_diff_res: IpCidrSet = v6_diff_a.difference(&v6_diff_b);
    assert!(v6_diff_res.contains_v6(Ipv6Addr::new(0x2001, 0xdb8, 2, 0, 0, 0, 0, 1)));
    let v6_diff_empty_b: IpCidrSet = v6_diff_a.difference(&IpCidrSet::new());
    assert!(v6_diff_empty_b.contains_v6(Ipv6Addr::new(0x2001, 0xdb8, 2, 0, 0, 0, 0, 1)));
    let uni: IpCidrSet = set_a.union(&set_b);
    assert!(uni.contains_v4(Ipv4Addr::new(10, 0, 4, 1)));
    assert!(uni.contains_v4(Ipv4Addr::new(192, 168, 1, 9)));
    assert!(uni.contains_v6(Ipv6Addr::new(0x2001, 0xdba, 0, 0, 0, 0, 0, 1)));
    let inter: IpCidrSet = set_a.intersect(&set_b);
    assert!(inter.contains_v4(Ipv4Addr::new(10, 0, 1, 5)));
    assert!(!inter.contains_v4(Ipv4Addr::new(10, 0, 2, 5)));
    assert!(!inter.contains_v4(Ipv4Addr::new(10, 0, 4, 5)));
    assert!(inter.contains_v6(Ipv6Addr::new(0x2001, 0xdb8, 0, 1, 0, 0, 0, 9)));
    assert!(!inter.contains_v6(Ipv6Addr::new(0x2001, 0xdb8, 0, 2, 0, 0, 0, 9)));
    let diff: IpCidrSet = set_a.difference(&set_b);
    assert!(diff.contains_v4(Ipv4Addr::new(10, 0, 0, 5)));
    assert!(!diff.contains_v4(Ipv4Addr::new(10, 0, 1, 5)));
    assert!(diff.contains_v4(Ipv4Addr::new(10, 0, 2, 5)));
    assert!(diff.contains_v4(Ipv4Addr::new(192, 168, 1, 1)));
    assert!(!diff.contains_v6(Ipv6Addr::new(0x2001, 0xdb8, 0, 1, 0, 0, 0, 1)));
    assert!(diff.contains_v6(Ipv6Addr::new(0x2001, 0xdb8, 0, 2, 0, 0, 0, 1)));
    assert!(diff.contains_v6(Ipv6Addr::new(0x2001, 0xdb9, 0, 0, 0, 0, 0, 1)));
    let all_v4: IpCidrSet = IpCidrSet::parse_list(["0.0.0.0/0", "::/0"]).unwrap();
    let empty_diff: IpCidrSet = set_a.difference(&all_v4);
    assert!(empty_diff.is_empty());
    let mut map: IpCidrMap<&str> = IpCidrMap::default();
    assert!(map.is_empty());
    assert_eq!(map.len(), 0);
    assert_eq!(map.get(IpAddr::V4(Ipv4Addr::new(10, 0, 1, 1))), None);
    assert_eq!(
        map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), "default"),
        None
    );
    assert_eq!(
        map.insert(IpCidr::parse("10.0.0.0/8").unwrap(), "corp"),
        None
    );
    assert_eq!(
        map.insert(IpCidr::parse("10.0.1.0/24").unwrap(), "edge"),
        None
    );
    assert_eq!(
        map.insert(IpCidr::parse("10.0.1.0/24").unwrap(), "edge-v2"),
        Some("edge")
    );
    assert_eq!(
        map.insert(IpCidr::parse("2001:db8::/32").unwrap(), "v6-net"),
        None
    );
    assert_eq!(
        map.insert(IpCidr::parse("2001:db8:1::/48").unwrap(), "v6-sub"),
        None
    );
    assert_eq!(
        map.insert(IpCidr::parse("2001:db8:1::/48").unwrap(), "v6-sub-v2"),
        Some("v6-sub")
    );
    assert_eq!(map.len(), 5);
    assert!(!map.is_empty());
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 0, 1, 42)), Some(&"edge-v2"));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 0, 2, 42)), Some(&"corp"));
    assert_eq!(map.get_v4(Ipv4Addr::new(1, 1, 1, 1)), Some(&"default"));
    assert_eq!(
        map.get(IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 1, 0, 0, 0, 0, 1))),
        Some(&"v6-sub-v2")
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::new(0x2001, 0xdb8, 2, 0, 0, 0, 0, 1)),
        Some(&"v6-net")
    );
    assert_eq!(map.get_v6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1)), None);
    assert_eq!(
        map.insert(IpCidr::parse("10.0.2.0/24").unwrap(), "edge-peer"),
        None
    );
    assert_eq!(
        map.insert(IpCidr::parse("2001:db8:2::/48").unwrap(), "v6-peer"),
        None
    );
    assert_eq!(map.remove(IpCidr::parse("10.0.9.0/24").unwrap()), None);
    assert_eq!(
        map.remove(IpCidr::parse("10.0.1.0/24").unwrap()),
        Some("edge-v2")
    );
    assert_eq!(
        map.remove(IpCidr::parse("10.0.2.0/24").unwrap()),
        Some("edge-peer")
    );
    assert_eq!(map.remove(IpCidr::parse("10.0.1.0/24").unwrap()), None);
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 0, 1, 42)), Some(&"corp"));
    assert_eq!(map.remove(IpCidr::parse("2001:db8:9::/48").unwrap()), None);
    assert_eq!(
        map.remove(IpCidr::parse("2001:db8:1::/48").unwrap()),
        Some("v6-sub-v2")
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:db8:2::/48").unwrap()),
        Some("v6-peer")
    );
    assert_eq!(map.remove(IpCidr::parse("2001:db8:1::/48").unwrap()), None);
    assert_eq!(map.len(), 3);
    let any_v4_set: IpCidrSet = IpCidrSet::parse_list(["0.0.0.0/0"]).unwrap();
    assert!(any_v4_set.overlaps_cidr(IpCidr::parse("10.0.0.0/24").unwrap()));
    let mut dense_v4: Vec<IpCidr> = Vec::new();
    for b in 0..20u8 {
        dense_v4.push(IpCidr::V4(
            Ipv4Cidr::new(Ipv4Addr::new(10, b * 2, 1, 0), 24).unwrap(),
        ));
    }
    dense_v4.push(IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(10, 0, 5, 0), 24).unwrap(),
    ));
    dense_v4.push(IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(20, 0, 1, 0), 24).unwrap(),
    ));
    dense_v4.push(IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(20, 0, 5, 0), 24).unwrap(),
    ));
    let dense_set: IpCidrSet = IpCidrSet::from_cidrs(&dense_v4);
    assert!(dense_set.overlaps_cidr(IpCidr::parse("10.0.0.0/20").unwrap()));
    assert!(dense_set.overlaps_cidr(IpCidr::parse("10.0.4.0/22").unwrap()));
    assert!(!dense_set.overlaps_cidr(IpCidr::parse("10.0.2.0/24").unwrap()));
    assert!(!dense_set.overlaps_cidr(IpCidr::parse("10.1.0.0/24").unwrap()));
    assert!(dense_set.overlaps_cidr(IpCidr::parse("10.2.1.0/24").unwrap()));
    assert!(!dense_set.overlaps_cidr(IpCidr::parse("10.2.2.0/24").unwrap()));
    assert!(dense_set.overlaps_cidr(IpCidr::parse("20.0.4.0/22").unwrap()));
    assert!(!dense_set.overlaps_cidr(IpCidr::parse("20.0.0.0/24").unwrap()));
    assert!(!dense_set.overlaps_cidr(IpCidr::parse("20.0.2.0/24").unwrap()));
    assert!(!dense_set.overlaps_cidr(IpCidr::parse("20.0.10.0/24").unwrap()));
    assert!(dense_set.overlaps_cidr(IpCidr::parse("10.0.0.0/7").unwrap()));
    assert!(!dense_set.overlaps_cidr(IpCidr::parse("8.0.0.0/7").unwrap()));
    assert!(!dense_set.overlaps_cidr(IpCidr::parse("220.0.0.0/7").unwrap()));
    let u_a: IpCidrSet =
        IpCidrSet::parse_list(["10.0.0.0/16", "2001:db8::/32", "2001:db9::/48"]).unwrap();
    let u_b: IpCidrSet = IpCidrSet::parse_list([
        "10.0.1.0/24",
        "10.1.0.0/16",
        "2001:db7::/48",
        "2001:db8:1::/48",
        "2001:db9:1::/48",
    ])
    .unwrap();
    let u_ab: IpCidrSet = u_a.union(&u_b);
    assert_eq!(u_ab.v4_range_count(), 1);
    assert_eq!(u_ab.v6_range_count(), 2);
    let u_ba: IpCidrSet = u_b.union(&u_a);
    assert_eq!(u_ba, u_ab);
}

#[test]
fn test_cidr_lpm_map_exhaustive_oracle_and_equality() {
    let mut routes_v4: Vec<(Ipv4Cidr, u32)> = Vec::new();
    let mut map_fwd: IpCidrMap<u32> = IpCidrMap::new();
    let mut map_rev: IpCidrMap<u32> = IpCidrMap::new();
    let mut i: u32 = 0;
    while i < 256 {
        let plen: u8 = (i % 33) as u8;
        let o1: u8 = ((i * 7 + 1) % 240) as u8;
        let o2: u8 = ((i * 13) % 256) as u8;
        let o3: u8 = ((i * 29) % 256) as u8;
        let o4: u8 = ((i * 43) % 256) as u8;
        let cidr: Ipv4Cidr = Ipv4Cidr::new(Ipv4Addr::new(o1, o2, o3, o4), plen).unwrap();
        let val: u32 = i + 100;
        if let Some(pos) = routes_v4
            .iter()
            .position(|(c, _): &(Ipv4Cidr, u32)| *c == cidr)
        {
            routes_v4[pos].1 = val;
        } else {
            routes_v4.push((cidr, val));
        }
        let _: Option<u32> = map_fwd.insert(IpCidr::V4(cidr), val);
        i += 1;
    }
    for &(cidr, val) in routes_v4.iter().rev() {
        let _: Option<u32> = map_rev.insert(IpCidr::V4(cidr), val);
    }
    assert_eq!(map_fwd, map_rev);
    assert_eq!(map_fwd.len(), routes_v4.len());
    let mut p: u32 = 0;
    while p < 512 {
        let target: Ipv4Addr = Ipv4Addr::new(
            ((p * 7 + 1) % 250) as u8,
            ((p * 13) % 256) as u8,
            ((p * 29) % 256) as u8,
            ((p * 43) % 256) as u8,
        );
        let expected: Option<u32> = routes_v4
            .iter()
            .filter(|(c, _): &&(Ipv4Cidr, u32)| c.contains(target))
            .max_by_key(|(c, _): &&(Ipv4Cidr, u32)| c.get_prefix_len())
            .map(|(_, v): &(Ipv4Cidr, u32)| *v);
        assert_eq!(map_fwd.get_v4(target).copied(), expected);
        p += 1;
    }
    for &(cidr, val) in &routes_v4 {
        assert_eq!(map_fwd.remove(IpCidr::V4(cidr)), Some(val));
        assert_eq!(map_fwd.remove(IpCidr::V4(cidr)), None);
    }
    assert!(map_fwd.is_empty());
    assert_eq!(map_fwd.get_v4(Ipv4Addr::new(10, 0, 0, 1)), None);
    let mut routes_v6: Vec<(Ipv6Cidr, u32)> = Vec::new();
    let mut map6_fwd: IpCidrMap<u32> = IpCidrMap::new();
    let mut map6_rev: IpCidrMap<u32> = IpCidrMap::new();
    let mut k: u32 = 0;
    while k < 160 {
        let plen: u8 = ((k * 3) % 129) as u8;
        let s0: u16 = 0x2000 | ((k % 8) as u16);
        let s1: u16 = (k.wrapping_mul(17) & 0xFFFF) as u16;
        let s2: u16 = (k.wrapping_mul(31) & 0xFFFF) as u16;
        let s7: u16 = (k & 0xFF) as u16;
        let cidr: Ipv6Cidr =
            Ipv6Cidr::new(Ipv6Addr::new(s0, s1, s2, 0, 0, 0, 0, s7), plen).unwrap();
        let val: u32 = k + 1_000;
        if let Some(pos) = routes_v6
            .iter()
            .position(|(c, _): &(Ipv6Cidr, u32)| *c == cidr)
        {
            routes_v6[pos].1 = val;
        } else {
            routes_v6.push((cidr, val));
        }
        let _: Option<u32> = map6_fwd.insert(IpCidr::V6(cidr), val);
        k += 1;
    }
    for &(cidr, val) in routes_v6.iter().rev() {
        let _: Option<u32> = map6_rev.insert(IpCidr::V6(cidr), val);
    }
    assert_eq!(map6_fwd, map6_rev);
    let mut q: u32 = 0;
    while q < 256 {
        let s0: u16 = 0x2000 | ((q % 10) as u16);
        let s1: u16 = (q.wrapping_mul(17) & 0xFFFF) as u16;
        let s2: u16 = (q.wrapping_mul(31) & 0xFFFF) as u16;
        let s7: u16 = (q & 0xFF) as u16;
        let target: Ipv6Addr = Ipv6Addr::new(s0, s1, s2, 0, 0, 0, 0, s7);
        let expected: Option<u32> = routes_v6
            .iter()
            .filter(|(c, _): &&(Ipv6Cidr, u32)| c.contains(target))
            .max_by_key(|(c, _): &&(Ipv6Cidr, u32)| c.get_prefix_len())
            .map(|(_, v): &(Ipv6Cidr, u32)| *v);
        assert_eq!(map6_fwd.get_v6(target).copied(), expected);
        q += 1;
    }
    for &(cidr, val) in &routes_v6 {
        assert_eq!(map6_fwd.remove(IpCidr::V6(cidr)), Some(val));
        assert_eq!(map6_fwd.remove(IpCidr::V6(cidr)), None);
    }
    assert!(map6_fwd.is_empty());
    assert_eq!(map6_fwd, IpCidrMap::new());
    let mut diff_a: IpCidrMap<u32> = IpCidrMap::new();
    let mut diff_b: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = diff_a.insert(IpCidr::parse("10.0.0.0/8").unwrap(), 1);
    let _: Option<u32> = diff_b.insert(IpCidr::parse("10.0.0.0/8").unwrap(), 2);
    assert_ne!(diff_a, diff_b);
    let _: Option<u32> = diff_b.insert(IpCidr::parse("10.0.0.0/8").unwrap(), 1);
    let _: Option<u32> = diff_b.insert(IpCidr::parse("10.1.0.0/16").unwrap(), 3);
    assert_ne!(diff_a, diff_b);
    let _: Option<u32> = diff_a.insert(IpCidr::parse("10.1.0.0/16").unwrap(), 9);
    assert_ne!(diff_a, diff_b);
    let _: Option<u32> = diff_a.insert(IpCidr::parse("10.1.0.0/16").unwrap(), 3);
    let _: Option<u32> = diff_a.insert(IpCidr::parse("10.1.2.0/24").unwrap(), 4);
    let _: Option<u32> = diff_b.insert(IpCidr::parse("10.1.3.0/24").unwrap(), 4);
    assert_ne!(diff_a, diff_b);
    let _: Option<u32> = diff_b.remove(IpCidr::parse("10.1.3.0/24").unwrap());
    let _: Option<u32> = diff_b.insert(IpCidr::parse("10.1.2.0/24").unwrap(), 5);
    assert_ne!(diff_a, diff_b);
    let mut reuse_map: IpCidrMap<u32> = IpCidrMap::new();
    let host_v4: IpCidr = IpCidr::parse("192.168.42.99/32").unwrap();
    let host_v6: IpCidr = IpCidr::parse("2001:db8:1:2:3:4:5:6/128").unwrap();
    assert_eq!(reuse_map.insert(host_v4, 10), None);
    assert_eq!(reuse_map.insert(host_v6, 20), None);
    assert_eq!(reuse_map.get_v4(Ipv4Addr::new(192, 168, 42, 99)), Some(&10));
    assert_eq!(
        reuse_map.get_v6(Ipv6Addr::new(0x2001, 0xdb8, 1, 2, 3, 4, 5, 6)),
        Some(&20)
    );
    assert_eq!(reuse_map.remove(host_v4), Some(10));
    assert_eq!(reuse_map.remove(host_v6), Some(20));
    assert_eq!(reuse_map.insert(host_v4, 30), None);
    assert_eq!(reuse_map.insert(host_v6, 40), None);
    assert_eq!(reuse_map.get_v4(Ipv4Addr::new(192, 168, 42, 99)), Some(&30));
    assert_eq!(
        reuse_map.get_v6(Ipv6Addr::new(0x2001, 0xdb8, 1, 2, 3, 4, 5, 6)),
        Some(&40)
    );
    assert_eq!(reuse_map.get_v4(Ipv4Addr::new(1, 2, 3, 4)), None);
    let empty_v6: IpCidrMap<u32> = IpCidrMap::new();
    assert_eq!(empty_v6.get_v6(Ipv6Addr::LOCALHOST), None);
    let mut ib_a: IpCidrMap<u32> = IpCidrMap::new();
    let mut ib_b: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = ib_a.insert(IpCidr::parse("10.0.0.0/14").unwrap(), 1);
    let _: Option<u32> = ib_b.insert(IpCidr::parse("10.0.0.0/15").unwrap(), 1);
    assert_ne!(ib_a, ib_b);
}

#[test]
fn cidr_map_and_set_prefetched_batch_lookup_parity() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let mut builder: IpCidrSetBuilder = IpCidrSet::builder();
    let mut v4_cidrs: Vec<Ipv4Cidr> = Vec::new();
    let mut v6_cidrs: Vec<Ipv6Cidr> = Vec::new();
    for i in 0..64u32 {
        let net: u32 = ((10 + (i % 12)) << 24) | ((i * 3) << 16) | ((i * 5) << 8);
        let prefix: u8 = if i % 4 == 0 {
            16
        } else if i % 4 == 1 {
            24
        } else if i % 4 == 2 {
            28
        } else {
            32
        };
        let c4: Ipv4Cidr = Ipv4Cidr::new(Ipv4Addr::from(net), prefix).unwrap();
        v4_cidrs.push(c4);
        let _: Option<u32> = map.insert(IpCidr::V4(c4), i + 1);
        builder.insert_v4(c4);
    }
    let slice_v4_a: Ipv4Cidr = Ipv4Cidr::parse("172.16.1.0/24").unwrap();
    let slice_v4_b: Ipv4Cidr = Ipv4Cidr::parse("172.16.3.0/24").unwrap();
    let host_v4_deep: Ipv4Cidr = Ipv4Cidr::parse("192.168.77.88/32").unwrap();
    let _: Option<u32> = map.insert(IpCidr::V4(host_v4_deep), 777);
    builder.insert_v4(slice_v4_a);
    builder.insert_v4(slice_v4_b);
    builder.insert_v4(host_v4_deep);
    for i in 0..64u32 {
        let hi_base: u128 = (0x2001_0db8u128 << 96) | (u128::from(i) << 64);
        let hi: u128 = hi_base | (u128::from(i * 7) << 48);
        let prefix: u8 = if i % 3 == 0 {
            48
        } else if i % 3 == 1 {
            64
        } else {
            128
        };
        let c6: Ipv6Cidr = Ipv6Cidr::new(Ipv6Addr::from(hi), prefix).unwrap();
        v6_cidrs.push(c6);
        let _: Option<u32> = map.insert(IpCidr::V6(c6), 1000 + i);
        builder.insert_v6(c6);
    }
    let _slice_v6_a: Ipv6Cidr = Ipv6Cidr::parse("2001:db8:0:1::100/120").unwrap();
    let _slice_v6_b: Ipv6Cidr = Ipv6Cidr::parse("2001:db8:0:1::300/120").unwrap();
    let host_v6_deep: Ipv6Cidr = Ipv6Cidr::parse("2001:db8:1:2:3:4:5:6/128").unwrap();
    let mid_v6_deep: Ipv6Cidr = Ipv6Cidr::parse("2001:db8:1:2:3:4::/96").unwrap();
    let _: Option<u32> = map.insert(IpCidr::V6(host_v6_deep), 8888);
    let _: Option<u32> = map.insert(IpCidr::V6(mid_v6_deep), 8887);
    let mut fast_builder: IpCidrSetBuilder = IpCidrSet::builder();
    for &c4 in &v4_cidrs {
        fast_builder.insert_v4(c4);
    }
    fast_builder.insert_v4(slice_v4_a);
    fast_builder.insert_v4(slice_v4_b);
    fast_builder.insert_v6(Ipv6Cidr::parse("2001:db8:0:0::/64").unwrap());
    fast_builder.insert_v6(Ipv6Cidr::parse("2001:db8:0:2::/64").unwrap());
    fast_builder.insert_v6(Ipv6Cidr::parse("2001:db8:0:4::/64").unwrap());
    fast_builder.insert_v6(Ipv6Cidr::parse("2001:db8:ffff::/48").unwrap());
    let set_fast: IpCidrSet = fast_builder.build();
    let mut general_builder: IpCidrSetBuilder = IpCidrSet::builder();
    for &c4 in &v4_cidrs {
        general_builder.insert_v4(c4);
    }
    general_builder.insert_v4(slice_v4_a);
    general_builder.insert_v4(slice_v4_b);
    for &c6 in &v6_cidrs {
        general_builder.insert_v6(c6);
    }
    general_builder.insert_v6(Ipv6Cidr::parse("fd00:1234::/32").unwrap());
    general_builder.insert_v6(Ipv6Cidr::parse("fe80::/10").unwrap());
    general_builder.insert_v6(Ipv6Cidr::parse("2a00::/8").unwrap());
    for i in 0..24u32 {
        let raw: u128 = (0x2606_4700u128 << 96) | (u128::from(i * 2) << 80);
        general_builder.insert_v6(Ipv6Cidr::new(Ipv6Addr::from(raw), 48).unwrap());
    }
    let set_general: IpCidrSet = general_builder.build();
    let mut v4_addrs: Vec<Ipv4Addr> = Vec::with_capacity(48);
    let mut v4_raws: Vec<u32> = Vec::with_capacity(48);
    let mut v6_addrs: Vec<Ipv6Addr> = Vec::with_capacity(48);
    let mut v6_raws: Vec<u128> = Vec::with_capacity(48);
    let mut mixed: Vec<IpAddr> = Vec::with_capacity(96);
    for i in 0..40u32 {
        let ip4: Ipv4Addr = if i % 2 == 0 {
            let idx: usize = (i as usize) % v4_cidrs.len();
            Ipv4Addr::from(v4_cidrs[idx].get_network_u32())
        } else {
            Ipv4Addr::new(198, 51, (i % 250) as u8, (i * 3 % 250) as u8)
        };
        v4_addrs.push(ip4);
        v4_raws.push(u32::from(ip4));
        mixed.push(IpAddr::V4(ip4));
        let ip6: Ipv6Addr = if i % 4 == 0 {
            let idx: usize = (i as usize) % v6_cidrs.len();
            Ipv6Addr::from(v6_cidrs[idx].get_network_u128())
        } else if i % 4 == 1 {
            Ipv6Addr::from((0x2606_4700u128 << 96) | (u128::from((i % 12) * 2) << 80))
        } else if i % 4 == 2 {
            Ipv6Addr::from((0x2606_9999u128 << 96) | u128::from(i))
        } else {
            Ipv6Addr::from((0x2a00u128 << 112) | u128::from(i))
        };
        v6_addrs.push(ip6);
        v6_raws.push(u128::from(ip6));
        mixed.push(IpAddr::V6(ip6));
    }
    for extra4 in [
        Ipv4Addr::new(172, 16, 1, 5),
        Ipv4Addr::new(172, 16, 2, 5),
        Ipv4Addr::new(192, 168, 77, 88),
        Ipv4Addr::new(192, 168, 77, 89),
    ] {
        v4_addrs.push(extra4);
        v4_raws.push(u32::from(extra4));
        mixed.push(IpAddr::V4(extra4));
    }
    for extra6 in [
        Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1),
        Ipv6Addr::new(0x2001, 0x0db8, 0, 1, 0, 0, 0, 0x0105),
        Ipv6Addr::new(0x2001, 0x0db8, 0, 2, 0, 0, 0, 1),
        Ipv6Addr::new(0x2001, 0x0db8, 0xffff, 0, 0, 0, 0, 1),
        Ipv6Addr::new(0x2001, 0x0db8, 1, 2, 3, 4, 5, 6),
        Ipv6Addr::new(0x2001, 0x0db8, 1, 2, 3, 4, 0, 9),
        Ipv6Addr::new(0x2606, 0x4700, 1, 0, 0, 0, 0, 1),
        Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 1),
    ] {
        v6_addrs.push(extra6);
        v6_raws.push(u128::from(extra6));
        mixed.push(IpAddr::V6(extra6));
    }
    let empty_map: IpCidrMap<u32> = IpCidrMap::new();
    let empty_set: IpCidrSet = IpCidrSet::new();
    assert!(empty_map.lookup_v4_batch(&[]).is_empty());
    assert!(empty_map.lookup_v6_batch(&[]).is_empty());
    assert!(empty_map.lookup_batch(&[]).is_empty());
    assert!(
        empty_map
            .lookup_v4_batch(&v4_addrs)
            .iter()
            .all(|v: &Option<&u32>| v.is_none())
    );
    assert!(
        empty_map
            .lookup_v6_batch(&v6_addrs)
            .iter()
            .all(|v: &Option<&u32>| v.is_none())
    );
    assert!(
        empty_map
            .lookup_batch(&mixed)
            .iter()
            .all(|v: &Option<&u32>| v.is_none())
    );
    assert!(empty_set.contains_v4_batch(&[]).is_empty());
    assert!(empty_set.contains_v6_batch(&[]).is_empty());
    assert!(empty_set.contains_batch(&[]).is_empty());
    assert!(
        empty_set
            .contains_v4_batch(&v4_addrs)
            .iter()
            .all(|&b: &bool| !b)
    );
    assert!(
        empty_set
            .contains_v6_batch(&v6_addrs)
            .iter()
            .all(|&b: &bool| !b)
    );
    assert!(empty_set.contains_batch(&mixed).iter().all(|&b: &bool| !b));
    let mut map_v4_out: Vec<Option<&u32>> = Vec::new();
    map.lookup_v4_batch_into(&v4_addrs[..4], &mut map_v4_out);
    assert_eq!(map_v4_out.len(), 4);
    for (&ip, &got) in v4_addrs[..4].iter().zip(map_v4_out.iter()) {
        assert_eq!(got, map.get_v4(ip));
    }
    assert_eq!(
        map.lookup_v4_batch(&v4_addrs),
        v4_addrs
            .iter()
            .map(|&ip: &Ipv4Addr| map.get_v4(ip))
            .collect::<Vec<Option<&u32>>>()
    );
    assert_eq!(
        map.lookup_v4_u32_batch(&v4_raws),
        v4_addrs
            .iter()
            .map(|&ip: &Ipv4Addr| map.get_v4(ip))
            .collect::<Vec<Option<&u32>>>()
    );
    let mut map_v6_out: Vec<Option<&u32>> = Vec::new();
    map.lookup_v6_batch_into(&v6_addrs[..4], &mut map_v6_out);
    assert_eq!(map_v6_out.len(), 4);
    assert_eq!(
        map.lookup_v6_batch(&v6_addrs),
        v6_addrs
            .iter()
            .map(|&ip: &Ipv6Addr| map.get_v6(ip))
            .collect::<Vec<Option<&u32>>>()
    );
    assert_eq!(
        map.lookup_v6_u128_batch(&v6_raws),
        v6_addrs
            .iter()
            .map(|&ip: &Ipv6Addr| map.get_v6(ip))
            .collect::<Vec<Option<&u32>>>()
    );
    assert_eq!(
        map.lookup_batch(&mixed[..4]),
        mixed[..4]
            .iter()
            .map(|&ip: &IpAddr| map.get(ip))
            .collect::<Vec<Option<&u32>>>()
    );
    assert_eq!(
        map.lookup_batch(&mixed),
        mixed
            .iter()
            .map(|&ip: &IpAddr| map.get(ip))
            .collect::<Vec<Option<&u32>>>()
    );
    for set in [&set_fast, &set_general] {
        let mut bool_out: Vec<bool> = Vec::new();
        set.contains_v4_batch_into(&v4_addrs[..4], &mut bool_out);
        assert_eq!(
            bool_out,
            v4_addrs[..4]
                .iter()
                .map(|&ip: &Ipv4Addr| set.contains_v4(ip))
                .collect::<Vec<bool>>()
        );
        assert_eq!(
            set.contains_v4_batch(&v4_addrs),
            v4_addrs
                .iter()
                .map(|&ip: &Ipv4Addr| set.contains_v4(ip))
                .collect::<Vec<bool>>()
        );
        assert_eq!(
            set.contains_v4_u32_batch(&v4_raws),
            v4_raws
                .iter()
                .map(|&ip: &u32| set.contains_v4_u32(ip))
                .collect::<Vec<bool>>()
        );
        set.contains_v6_batch_into(&v6_addrs[..4], &mut bool_out);
        assert_eq!(
            bool_out,
            v6_addrs[..4]
                .iter()
                .map(|&ip: &Ipv6Addr| set.contains_v6(ip))
                .collect::<Vec<bool>>()
        );
        assert_eq!(
            set.contains_v6_batch(&v6_addrs),
            v6_addrs
                .iter()
                .map(|&ip: &Ipv6Addr| set.contains_v6(ip))
                .collect::<Vec<bool>>()
        );
        assert_eq!(
            set.contains_v6_u128_batch(&v6_raws),
            v6_raws
                .iter()
                .map(|&ip: &u128| set.contains_v6_u128(ip))
                .collect::<Vec<bool>>()
        );
        assert_eq!(
            set.contains_batch(&mixed[..4]),
            mixed[..4]
                .iter()
                .map(|&ip: &IpAddr| set.contains(ip))
                .collect::<Vec<bool>>()
        );
        assert_eq!(
            set.contains_batch(&mixed),
            mixed
                .iter()
                .map(|&ip: &IpAddr| set.contains(ip))
                .collect::<Vec<bool>>()
        );
    }
}

#[test]
fn test_ipv6_dir16_and_4way_interleaved_batch_parity() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = map.insert(IpCidr::parse("10.0.0.0/12").unwrap(), 2);
    let _: Option<u32> = map.insert(IpCidr::parse("10.1.0.0/16").unwrap(), 3);
    let _: Option<u32> = map.insert(IpCidr::parse("10.1.2.0/24").unwrap(), 4);
    let _: Option<u32> = map.insert(IpCidr::parse("10.1.2.3/32").unwrap(), 5);
    let _: Option<u32> = map.insert(IpCidr::parse("::/0").unwrap(), 10);
    let _: Option<u32> = map.insert(IpCidr::parse("2001::/16").unwrap(), 16);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:8000::/17").unwrap(), 17);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8::/32").unwrap(), 32);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8:1::/48").unwrap(), 48);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8:1:2::/64").unwrap(), 64);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8:1:2::9/128").unwrap(), 128);
    let _: Option<u32> = map.insert(IpCidr::parse("fe80::/16").unwrap(), 80);
    let v4_probe: Vec<Ipv4Addr> = vec![
        Ipv4Addr::new(1, 2, 3, 4),
        Ipv4Addr::new(10, 0, 0, 1),
        Ipv4Addr::new(10, 1, 0, 1),
        Ipv4Addr::new(10, 1, 2, 3),
        Ipv4Addr::new(10, 1, 2, 9),
        Ipv4Addr::new(192, 168, 1, 1),
        Ipv4Addr::new(10, 1, 9, 1),
        Ipv4Addr::new(10, 2, 0, 1),
        Ipv4Addr::new(10, 1, 2, 3),
    ];
    let v6_probe: Vec<Ipv6Addr> = vec![
        Ipv6Addr::from_str("2400::1").unwrap(),
        Ipv6Addr::from_str("2001:1::1").unwrap(),
        Ipv6Addr::from_str("2001:8001::1").unwrap(),
        Ipv6Addr::from_str("2001:db8::1").unwrap(),
        Ipv6Addr::from_str("2001:db8:1::1").unwrap(),
        Ipv6Addr::from_str("2001:db8:1:2::5").unwrap(),
        Ipv6Addr::from_str("2001:db8:1:2::9").unwrap(),
        Ipv6Addr::from_str("fe80::1").unwrap(),
        Ipv6Addr::from_str("2001:db8:1:2::9").unwrap(),
    ];
    for len in 0..=v4_probe.len() {
        let got4: Vec<Option<&u32>> = map.lookup_v4_batch(&v4_probe[..len]);
        let exp4: Vec<Option<&u32>> = v4_probe[..len]
            .iter()
            .map(|&ip: &Ipv4Addr| map.get_v4(ip))
            .collect();
        assert_eq!(got4, exp4);
        let got6: Vec<Option<&u32>> = map.lookup_v6_batch(&v6_probe[..len]);
        let exp6: Vec<Option<&u32>> = v6_probe[..len]
            .iter()
            .map(|&ip: &Ipv6Addr| map.get_v6(ip))
            .collect();
        assert_eq!(got6, exp6);
    }
    assert_eq!(map.remove(IpCidr::parse("2001::/16").unwrap()), Some(16));
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:1::1").unwrap()),
        Some(&10)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:db8:1:2::9").unwrap()),
        Some(&128)
    );
}

#[test]
fn test_ipv6_dir16_8_l2_promotion_recycling_and_8way_batch_parity() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("::/0").unwrap(), 1);
    let _: Option<u32> = map.insert(IpCidr::parse("2001::/16").unwrap(), 16);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1000::/20").unwrap(), 20);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1200::/24").unwrap(), 24);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1230::/28").unwrap(), 28);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1234::/32").unwrap(), 32);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1234:5678::/48").unwrap(), 48);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1234:5678:9abc::/64").unwrap(), 64);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1234:5678:9abc::1/128").unwrap(), 128);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:2000::/20").unwrap(), 202);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:3000::/20").unwrap(), 203);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:2000::/21").unwrap(), 210);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:2000::/22").unwrap(), 220);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:2000::/23").unwrap(), 230);
    let _: Option<u32> = map.insert(IpCidr::parse("2400:0100::/24").unwrap(), 241);
    let _: Option<u32> = map.insert(IpCidr::parse("2400:1100::/24").unwrap(), 242);
    let _: Option<u32> = map.insert(IpCidr::parse("2600:0100::/24").unwrap(), 261);
    let _: Option<u32> = map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = map.insert(IpCidr::parse("10.0.0.0/16").unwrap(), 10);
    let _: Option<u32> = map.insert(IpCidr::parse("10.0.1.0/24").unwrap(), 24);
    let _: Option<u32> = map.insert(IpCidr::parse("10.0.1.0/25").unwrap(), 25);
    let _: Option<u32> = map.insert(IpCidr::parse("10.0.1.0/26").unwrap(), 26);
    let _: Option<u32> = map.insert(IpCidr::parse("10.0.2.0/24").unwrap(), 242);
    let _: Option<u32> = map.insert(IpCidr::parse("10.0.3.0/24").unwrap(), 243);
    let _: Option<u32> = map.insert(IpCidr::parse("10.0.1.5/32").unwrap(), 32);
    let v4_queries: Vec<u32> = (0..20u32)
        .map(|i: u32| u32::from(Ipv4Addr::new(10, 0, (i % 5) as u8, (i * 3) as u8)))
        .collect();
    let v6_queries: Vec<u128> = vec![
        u128::from(Ipv6Addr::from_str("2001::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1200::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1230::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1234::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1234:5678::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1234:5678:9abc::2").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1234:5678:9abc::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:2000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:2400::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:3000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2400:0100::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2400:1100::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2600:0100::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2600:0200::1").unwrap()),
        u128::from(Ipv6Addr::from_str("fe80::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1234:5678:9abc::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1200::9").unwrap()),
    ];
    for len in 0..=v4_queries.len() {
        let got4: Vec<Option<&u32>> = map.lookup_v4_u32_batch(&v4_queries[..len]);
        let exp4: Vec<Option<&u32>> = v4_queries[..len]
            .iter()
            .map(|&ip: &u32| map.get_v4(Ipv4Addr::from(ip)))
            .collect();
        assert_eq!(got4, exp4);
    }
    for len in 0..=v6_queries.len() {
        let got6: Vec<Option<&u32>> = map.lookup_v6_u128_batch(&v6_queries[..len]);
        let exp6: Vec<Option<&u32>> = v6_queries[..len]
            .iter()
            .map(|&ip: &u128| map.get_v6(Ipv6Addr::from(ip)))
            .collect();
        assert_eq!(got6, exp6);
    }
    let mut clone_map: IpCidrMap<u32> = map.clone();
    assert_eq!(map, clone_map);
    let _: Option<u32> = clone_map.insert(IpCidr::parse("2001:1200::/24").unwrap(), 999);
    assert_ne!(map, clone_map);
    assert_eq!(
        map.remove(IpCidr::parse("2400:1100::/24").unwrap()),
        Some(242)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2400:0100::1").unwrap()),
        Some(&241)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2400:1100::1").unwrap()),
        Some(&1)
    );
    let _: Option<u32> = map.insert(IpCidr::parse("2600:1100::/24").unwrap(), 262);
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2600:1100::1").unwrap()),
        Some(&262)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:2000::/22").unwrap()),
        Some(220)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:2000::/21").unwrap()),
        Some(210)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:2000::/23").unwrap()),
        Some(230)
    );
    assert_eq!(map.remove(IpCidr::parse("10.0.1.0/25").unwrap()), Some(25));
    assert_eq!(map.remove(IpCidr::parse("10.0.1.0/26").unwrap()), Some(26));
    assert_eq!(map.remove(IpCidr::parse("10.0.2.0/24").unwrap()), Some(242));
    assert_eq!(map.remove(IpCidr::parse("10.0.3.0/24").unwrap()), Some(243));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 0, 1, 5)), Some(&32));
    let _: Option<u32> = map.insert(IpCidr::parse("2c00:0000::/20").unwrap(), 501);
    let _: Option<u32> = map.insert(IpCidr::parse("2c00:1000::/20").unwrap(), 502);
    let _: Option<u32> = map.insert(IpCidr::parse("2c00:2000::/24").unwrap(), 503);
    assert_eq!(
        map.remove(IpCidr::parse("2c00:2000::/24").unwrap()),
        Some(503)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2c00:0000::1").unwrap()),
        Some(&501)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2c00:2000::1").unwrap()),
        Some(&1)
    );
}

#[test]
fn test_ipv4_dir24_8_and_ipv6_dir16_8_8_promotion_demotion_and_batch_parity() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = map.insert(IpCidr::parse("10.50.0.0/16").unwrap(), 16);
    for hi_nib in 0..8u8 {
        let third: u8 = hi_nib << 4;
        let cidr: IpCidr = IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 50, third, 0), 24).unwrap());
        let _: Option<u32> = map.insert(cidr, 100 + u32::from(hi_nib));
    }
    let _: Option<u32> = map.insert(IpCidr::parse("10.50.0.128/25").unwrap(), 250);
    let _: Option<u32> = map.insert(IpCidr::parse("10.50.0.130/32").unwrap(), 320);
    let _: Option<u32> = map.insert(IpCidr::parse("10.50.16.0/20").unwrap(), 200);
    let mut v4_probes: Vec<u32> = Vec::with_capacity(24);
    for hi_nib in 0..10u8 {
        v4_probes.push(u32::from(Ipv4Addr::new(10, 50, hi_nib << 4, 1)));
        v4_probes.push(u32::from(Ipv4Addr::new(10, 50, (hi_nib << 4) | 1, 130)));
    }
    v4_probes.push(u32::from(Ipv4Addr::new(10, 50, 0, 129)));
    v4_probes.push(u32::from(Ipv4Addr::new(10, 50, 0, 130)));
    v4_probes.push(u32::from(Ipv4Addr::new(10, 51, 0, 1)));
    v4_probes.push(u32::from(Ipv4Addr::new(10, 52, 0, 1)));
    v4_probes.push(u32::from(Ipv4Addr::new(10, 50, 0, 1)));
    v4_probes.push(u32::from(Ipv4Addr::new(10, 53, 0, 1)));
    v4_probes.push(u32::from(Ipv4Addr::new(10, 50, 16, 1)));
    v4_probes.push(u32::from(Ipv4Addr::new(10, 54, 0, 1)));
    let v4_batch: Vec<Option<&u32>> = map.lookup_v4_u32_batch(&v4_probes);
    for (idx, &ip) in v4_probes.iter().enumerate() {
        assert_eq!(v4_batch[idx], map.get_v4(Ipv4Addr::from(ip)));
    }
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 50, 0, 1)), Some(&100));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 50, 0, 129)), Some(&250));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 50, 0, 130)), Some(&320));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 50, 16, 1)), Some(&101));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 50, 17, 1)), Some(&200));
    for hi_nib in 2..8u8 {
        let third: u8 = hi_nib << 4;
        let cidr: IpCidr = IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 50, third, 0), 24).unwrap());
        assert_eq!(map.remove(cidr), Some(100 + u32::from(hi_nib)));
    }
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 50, 0, 130)), Some(&320));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 50, 32, 1)), Some(&16));
    let _: Option<u32> = map.insert(IpCidr::parse("::/0").unwrap(), 1);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1000::/20").unwrap(), 20);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:2000::/20").unwrap(), 21);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1000::/24").unwrap(), 24);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1010::/28").unwrap(), 281);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1020::/28").unwrap(), 282);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1030::/32").unwrap(), 323);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1010:abcd::/48").unwrap(), 481);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1010:abcd::1/128").unwrap(), 1281);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1011::/32").unwrap(), 324);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1000::/16").unwrap(), 161);
    let v6_probes: Vec<u128> = vec![
        u128::from(Ipv6Addr::from_str("2001:1000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:2000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1010::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2400::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1010:abcd::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1010:abcd::2").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1011::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:3000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1020::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1030::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1040::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1010::9").unwrap()),
    ];
    let v6_batch: Vec<Option<&u32>> = map.lookup_v6_u128_batch(&v6_probes);
    for (idx, &ip) in v6_probes.iter().enumerate() {
        assert_eq!(v6_batch[idx], map.get_v6(Ipv6Addr::from(ip)));
    }
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:1010:abcd::1").unwrap()),
        Some(&1281)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:1030::1").unwrap()),
        Some(&323)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:1030::/32").unwrap()),
        Some(323)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:1020::/28").unwrap()),
        Some(282)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:1010:abcd::1").unwrap()),
        Some(&1281)
    );
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1020::/28").unwrap(), 282);
    assert_eq!(
        map.remove(IpCidr::parse("2001:2000::/20").unwrap()),
        Some(21)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:1020::1").unwrap()),
        Some(&282)
    );
    let mut demote_v6: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = demote_v6.insert(IpCidr::parse("::/0").unwrap(), 1);
    let _: Option<u32> = demote_v6.insert(IpCidr::parse("2800:1010::/28").unwrap(), 10);
    let _: Option<u32> = demote_v6.insert(IpCidr::parse("2800:1020::/28").unwrap(), 20);
    let _: Option<u32> = demote_v6.insert(IpCidr::parse("2800:2000::/20").unwrap(), 30);
    let _: Option<u32> = demote_v6.insert(IpCidr::parse("2800::/12").unwrap(), 12);
    assert_eq!(
        demote_v6.remove(IpCidr::parse("2800:1010::/28").unwrap()),
        Some(10)
    );
    assert_eq!(
        demote_v6.remove(IpCidr::parse("2800:1020::/28").unwrap()),
        Some(20)
    );
    assert_eq!(
        demote_v6.get_v6(Ipv6Addr::from_str("2800:2000::1").unwrap()),
        Some(&30)
    );
    assert_eq!(
        demote_v6.remove(IpCidr::parse("2800:2000::/20").unwrap()),
        Some(30)
    );
    assert_eq!(
        demote_v6.get_v6(Ipv6Addr::from_str("2800:1010::1").unwrap()),
        Some(&12)
    );
    let mut prune_l3: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = prune_l3.insert(IpCidr::parse("2900:1010::/28").unwrap(), 10);
    let _: Option<u32> = prune_l3.insert(IpCidr::parse("2900:1020::/28").unwrap(), 20);
    let _: Option<u32> = prune_l3.insert(IpCidr::parse("2900:2000::/20").unwrap(), 30);
    let _: Option<u32> = prune_l3.insert(IpCidr::parse("2900:3000::/20").unwrap(), 40);
    assert_eq!(
        prune_l3.remove(IpCidr::parse("2900:1010::/28").unwrap()),
        Some(10)
    );
    assert_eq!(
        prune_l3.remove(IpCidr::parse("2900:1020::/28").unwrap()),
        Some(20)
    );
    assert_eq!(
        prune_l3.remove(IpCidr::parse("2900:2000::/20").unwrap()),
        Some(30)
    );
    assert_eq!(
        prune_l3.remove(IpCidr::parse("2900:3000::/20").unwrap()),
        Some(40)
    );
    assert_eq!(
        prune_l3.get_v6(Ipv6Addr::from_str("2900:1010::1").unwrap()),
        None
    );
    let mut clear_v6: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = clear_v6.insert(IpCidr::parse("2a00:1010::/28").unwrap(), 10);
    let _: Option<u32> = clear_v6.insert(IpCidr::parse("2a00:1020::/28").unwrap(), 20);
    let _: Option<u32> = clear_v6.insert(IpCidr::parse("2a00:2000::/20").unwrap(), 30);
    let _: Option<u32> = clear_v6.insert(IpCidr::parse("2a00::/12").unwrap(), 12);
    assert_eq!(
        clear_v6.remove(IpCidr::parse("2a00:2000::/20").unwrap()),
        Some(30)
    );
    assert_eq!(
        clear_v6.remove(IpCidr::parse("2a00:1010::/28").unwrap()),
        Some(10)
    );
    assert_eq!(
        clear_v6.remove(IpCidr::parse("2a00:1020::/28").unwrap()),
        Some(20)
    );
    assert_eq!(
        clear_v6.remove(IpCidr::parse("2a00::/12").unwrap()),
        Some(12)
    );
    assert_eq!(
        clear_v6.get_v6(Ipv6Addr::from_str("2a00:1010::1").unwrap()),
        None
    );
    let mut leaf_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = leaf_map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = leaf_map.insert(IpCidr::parse("10.0.0.0/16").unwrap(), 10);
    for oct3 in 0..8u8 {
        let _: Option<u32> = leaf_map.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 20, oct3 * 16, 0), 24).unwrap()),
            100 + u32::from(oct3),
        );
    }
    let _: Option<u32> = leaf_map.insert(IpCidr::parse("::/0").unwrap(), 2);
    let _: Option<u32> = leaf_map.insert(IpCidr::parse("2001:db8::/32").unwrap(), 20);
    let _: Option<u32> = leaf_map.insert(IpCidr::parse("2001:1000::/20").unwrap(), 21);
    let _: Option<u32> = leaf_map.insert(IpCidr::parse("2001:2000::/20").unwrap(), 22);
    let mut leaf_v4_q: Vec<u32> = Vec::new();
    let mut leaf_v6_q: Vec<u128> = Vec::new();
    for k in 0..16u8 {
        leaf_v4_q.push(u32::from(Ipv4Addr::new(10, 0, k, 1)));
        leaf_v6_q.push(u128::from(Ipv6Addr::new(
            0x2002,
            u16::from(k),
            0,
            0,
            0,
            0,
            0,
            1,
        )));
    }
    for k in 0..8u8 {
        leaf_v4_q.push(u32::from(Ipv4Addr::new(10, 20, k * 16, 5)));
        leaf_v6_q.push(u128::from(Ipv6Addr::new(
            0x2001,
            0x1000 + u16::from(k) * 0x100,
            0,
            0,
            0,
            0,
            0,
            1,
        )));
    }
    let mut leaf_v4_out: Vec<Option<&u32>> = Vec::new();
    let mut leaf_v6_out: Vec<Option<&u32>> = Vec::new();
    leaf_map.lookup_v4_u32_batch_into(&leaf_v4_q, &mut leaf_v4_out);
    leaf_map.lookup_v6_u128_batch_into(&leaf_v6_q, &mut leaf_v6_out);
    for (idx, &raw) in leaf_v4_q.iter().enumerate() {
        assert_eq!(leaf_v4_out[idx], leaf_map.get_v4(Ipv4Addr::from(raw)));
    }
    for (idx, &raw) in leaf_v6_q.iter().enumerate() {
        assert_eq!(leaf_v6_out[idx], leaf_map.get_v6(Ipv6Addr::from(raw)));
    }
    let mut deep_v4_q: Vec<u32> = Vec::with_capacity(40);
    let mut deep_v6_q: Vec<u128> = Vec::with_capacity(40);
    for k in 0..40u32 {
        deep_v4_q.push(u32::from(Ipv4Addr::new(
            10,
            (k % 3) as u8,
            (k * 7) as u8,
            (k * 13) as u8,
        )));
        deep_v6_q.push(u128::from(Ipv6Addr::new(
            0x2001,
            (k as u16) * 0x101,
            (k as u16) * 17,
            0,
            0,
            0,
            0,
            (k as u16) + 1,
        )));
    }
    for sub_len in [0usize, 1, 15, 16, 17, 32, 40] {
        let got4: Vec<Option<&u32>> = leaf_map.lookup_v4_u32_batch(&deep_v4_q[..sub_len]);
        let got6: Vec<Option<&u32>> = leaf_map.lookup_v6_u128_batch(&deep_v6_q[..sub_len]);
        for idx in 0..sub_len {
            assert_eq!(got4[idx], leaf_map.get_v4(Ipv4Addr::from(deep_v4_q[idx])));
            assert_eq!(got6[idx], leaf_map.get_v6(Ipv6Addr::from(deep_v6_q[idx])));
        }
    }
}

#[test]
fn test_tbm_node_slab_pool_all_size_classes_and_recycling() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let mut inserted_children: Vec<IpCidr> = Vec::with_capacity(16);
    for nib in [8u8, 4, 12, 2, 14, 1, 15, 6, 10, 3, 13, 5, 11, 7, 9, 0] {
        let cidr: IpCidr = IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(nib << 4, 0, 0, 0), 8).unwrap());
        let _: Option<u32> = map.insert(cidr, u32::from(nib) + 100);
        inserted_children.push(cidr);
    }
    let mut inserted_internal: Vec<IpCidr> = Vec::with_capacity(15);
    let internal_specs: [(u8, u8); 15] = [
        (0, 0),
        (128, 1),
        (0, 1),
        (192, 2),
        (64, 2),
        (128, 2),
        (0, 2),
        (224, 3),
        (32, 3),
        (160, 3),
        (96, 3),
        (192, 3),
        (64, 3),
        (128, 3),
        (0, 3),
    ];
    for (idx, &(first_oct, plen)) in internal_specs.iter().enumerate() {
        let cidr: IpCidr =
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(first_oct, 0, 0, 0), plen).unwrap());
        let _: Option<u32> = map.insert(cidr, (idx as u32) + 1);
        inserted_internal.push(cidr);
    }
    assert_eq!(map.len(), 31);
    let clone_map: IpCidrMap<u32> = map.clone();
    assert_eq!(map, clone_map);
    for nib in 0..16u8 {
        assert_eq!(
            map.get_v4(Ipv4Addr::new(nib << 4, 1, 2, 3)),
            Some(&(u32::from(nib) + 100))
        );
    }
    for &cidr in &inserted_children {
        assert!(map.remove(cidr).is_some());
    }
    for &cidr in &inserted_internal {
        assert!(map.remove(cidr).is_some());
    }
    assert!(map.is_empty());
    for nib in [15u8, 0, 7, 8, 3, 12, 1, 14, 5, 10] {
        let cidr: IpCidr = IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(nib << 4, 0, 0, 0), 8).unwrap());
        let _: Option<u32> = map.insert(cidr, u32::from(nib) + 200);
    }
    for nib in [15u8, 0, 7, 8, 3, 12, 1, 14, 5, 10] {
        assert_eq!(
            map.get_v4(Ipv4Addr::new(nib << 4, 9, 9, 9)),
            Some(&(u32::from(nib) + 200))
        );
    }
    let mut host_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = host_map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = host_map.insert(IpCidr::parse("10.1.2.3/32").unwrap(), 32);
    let _: Option<u32> = host_map.insert(IpCidr::parse("::/0").unwrap(), 10);
    let _: Option<u32> = host_map.insert(IpCidr::parse("2001:db8:1:2:3:4:5:6/128").unwrap(), 128);
    let v4_exact_batch: Vec<u32> = vec![u32::from(Ipv4Addr::new(10, 1, 2, 3)); 16];
    let v4_leaf_batch: Vec<u32> = vec![u32::from(Ipv4Addr::new(192, 168, 0, 1)); 16];
    let v6_exact_batch: Vec<u128> =
        vec![u128::from(Ipv6Addr::from_str("2001:db8:1:2:3:4:5:6").unwrap()); 16];
    let v6_leaf_batch: Vec<u128> = vec![u128::from(Ipv6Addr::from_str("2400::1").unwrap()); 16];
    assert_eq!(
        host_map.lookup_v4_u32_batch(&v4_exact_batch),
        vec![Some(&32); 16]
    );
    assert_eq!(
        host_map.lookup_v4_u32_batch(&v4_leaf_batch),
        vec![Some(&1); 16]
    );
    assert_eq!(
        host_map.lookup_v6_u128_batch(&v6_exact_batch),
        vec![Some(&128); 16]
    );
    assert_eq!(
        host_map.lookup_v6_u128_batch(&v6_leaf_batch),
        vec![Some(&10); 16]
    );
    for nib in 0..4u8 {
        let _: Option<u32> = host_map.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 2, nib << 4, 0), 24).unwrap()),
            500 + u32::from(nib),
        );
        let _: Option<u32> = host_map.insert(
            IpCidr::V6(
                Ipv6Cidr::new(
                    Ipv6Addr::new(0x2001, 0x0db8 | (u16::from(nib) << 12), 0, 0, 0, 0, 0, 0),
                    24,
                )
                .unwrap(),
            ),
            600 + u32::from(nib),
        );
        let _: Option<u32> = host_map.insert(
            IpCidr::V6(
                Ipv6Cidr::new(
                    Ipv6Addr::new(0x2001, 0x1000 | (u16::from(nib) << 4), 0, 0, 0, 0, 0, 0),
                    32,
                )
                .unwrap(),
            ),
            700 + u32::from(nib),
        );
    }
    let mut mixed_v4: Vec<u32> = vec![u32::from(Ipv4Addr::new(10, 2, 0, 1)); 8];
    mixed_v4.extend(vec![u32::from(Ipv4Addr::new(192, 168, 0, 1)); 8]);
    let got_mv4: Vec<Option<&u32>> = host_map.lookup_v4_u32_batch(&mixed_v4);
    for (idx, &raw) in mixed_v4.iter().enumerate() {
        assert_eq!(got_mv4[idx], host_map.get_v4(Ipv4Addr::from(raw)));
    }
    let mut mixed_v6: Vec<u128> =
        vec![u128::from(Ipv6Addr::new(0x2001, 0x1000, 0, 0, 0, 0, 0, 1)); 8];
    mixed_v6.extend(vec![
        u128::from(Ipv6Addr::new(0x2400, 0, 0, 0, 0, 0, 0, 1));
        8
    ]);
    let got_mv6: Vec<Option<&u32>> = host_map.lookup_v6_u128_batch(&mixed_v6);
    for (idx, &raw) in mixed_v6.iter().enumerate() {
        assert_eq!(got_mv6[idx], host_map.get_v6(Ipv6Addr::from(raw)));
    }
}

#[test]
fn test_v4_v6_ring_buffer_batch_all_stages_and_edges() {
    let mut flat_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = flat_map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("10.1.2.3/32").unwrap(), 32);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("::/0").unwrap(), 10);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:db8:1:2:3:4:5:6/128").unwrap(), 128);
    let mut v4_flat_qs: Vec<u32> = Vec::with_capacity(65);
    let mut v6_flat_qs: Vec<u128> = Vec::with_capacity(65);
    for i in 0..65usize {
        if i % 3 == 0 {
            v4_flat_qs.push(u32::from(Ipv4Addr::new(10, 1, 2, 3)));
            v6_flat_qs.push(u128::from(
                Ipv6Addr::from_str("2001:db8:1:2:3:4:5:6").unwrap(),
            ));
        } else {
            v4_flat_qs.push(u32::from(Ipv4Addr::new(192, 168, (i & 0xFF) as u8, 1)));
            v6_flat_qs.push(u128::from(Ipv6Addr::new(
                0x2400, i as u16, 0, 0, 0, 0, 0, 1,
            )));
        }
    }
    for n in [0usize, 1, 15, 16, 31, 32, 33, 48, 64, 65] {
        let got4: Vec<Option<&u32>> = flat_map.lookup_v4_u32_batch(&v4_flat_qs[..n]);
        for (idx, &raw) in v4_flat_qs[..n].iter().enumerate() {
            assert_eq!(got4[idx], flat_map.get_v4(Ipv4Addr::from(raw)));
        }
        let got6: Vec<Option<&u32>> = flat_map.lookup_v6_u128_batch(&v6_flat_qs[..n]);
        for (idx, &raw) in v6_flat_qs[..n].iter().enumerate() {
            assert_eq!(got6[idx], flat_map.get_v6(Ipv6Addr::from(raw)));
        }
    }
    let mut l2_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = l2_map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("10.0.1.0/24").unwrap(), 241);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("10.0.16.0/24").unwrap(), 242);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("10.0.1.5/32").unwrap(), 325);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("10.9.1.5/32").unwrap(), 932);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("::/0").unwrap(), 10);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("2001:1000::/24").unwrap(), 240);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("2001:2000::/24").unwrap(), 241);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("2001:1001::/32").unwrap(), 321);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("2001:1002::/32").unwrap(), 322);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("2001:1001:1:2:3:4:5:6/128").unwrap(), 1281);
    let _: Option<u32> = l2_map.insert(IpCidr::parse("2002:1001:1:2:3:4:5:6/128").unwrap(), 1282);
    let v4_ring: Vec<u32> = vec![
        u32::from(Ipv4Addr::new(10, 0, 1, 5)),
        u32::from(Ipv4Addr::new(10, 0, 16, 7)),
        u32::from(Ipv4Addr::new(10, 9, 1, 5)),
        u32::from(Ipv4Addr::new(192, 168, 0, 1)),
    ]
    .into_iter()
    .cycle()
    .take(70)
    .collect();
    let v6_ring: Vec<u128> = vec![
        u128::from(Ipv6Addr::from_str("2001:1001:1:2:3:4:5:6").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1002::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:2000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2002:1001:1:2:3:4:5:6").unwrap()),
        u128::from(Ipv6Addr::from_str("2400::1").unwrap()),
    ]
    .into_iter()
    .cycle()
    .take(70)
    .collect();
    let got_v4_ring: Vec<Option<&u32>> = l2_map.lookup_v4_u32_batch(&v4_ring);
    for (idx, &raw) in v4_ring.iter().enumerate() {
        assert_eq!(got_v4_ring[idx], l2_map.get_v4(Ipv4Addr::from(raw)));
    }
    let got_v6_ring: Vec<Option<&u32>> = l2_map.lookup_v6_u128_batch(&v6_ring);
    for (idx, &raw) in v6_ring.iter().enumerate() {
        assert_eq!(got_v6_ring[idx], l2_map.get_v6(Ipv6Addr::from(raw)));
    }
}

#[test]
fn test_inline_single_leaf_v4_v6_all_depths_and_fallback_edges() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = map.insert(IpCidr::parse("10.1.0.0/16").unwrap(), 16);
    let _: Option<u32> = map.insert(IpCidr::parse("10.1.128.0/17").unwrap(), 17);
    let _: Option<u32> = map.insert(IpCidr::parse("10.2.3.4/32").unwrap(), 32);
    let _: Option<u32> = map.insert(IpCidr::parse("10.3.0.0/20").unwrap(), 20);
    let _: Option<u32> = map.insert(IpCidr::parse("10.4.1.0/24").unwrap(), 240);
    let _: Option<u32> = map.insert(IpCidr::parse("10.4.2.0/24").unwrap(), 241);
    let _: Option<u32> = map.insert(IpCidr::parse("10.4.1.128/25").unwrap(), 250);
    let _: Option<u32> = map.insert(IpCidr::parse("10.4.2.9/32").unwrap(), 322);
    let _: Option<u32> = map.insert(IpCidr::parse("::/0").unwrap(), 100);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8::/32").unwrap(), 320);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:1000::/20").unwrap(), 200);
    let _: Option<u32> = map.insert(IpCidr::parse("2002:100::/24").unwrap(), 2400);
    let _: Option<u32> = map.insert(IpCidr::parse("2002:200::/24").unwrap(), 2401);
    let _: Option<u32> = map.insert(IpCidr::parse("2002:100:8000::/33").unwrap(), 3300);
    let _: Option<u32> = map.insert(IpCidr::parse("2002:200:1234::/48").unwrap(), 4800);
    let _: Option<u32> = map.insert(IpCidr::parse("2003:1:2:3::/64").unwrap(), 6400);
    let v4_qs: Vec<u32> = vec![
        u32::from(Ipv4Addr::new(10, 1, 128, 1)),
        u32::from(Ipv4Addr::new(10, 1, 0, 1)),
        u32::from(Ipv4Addr::new(10, 2, 3, 4)),
        u32::from(Ipv4Addr::new(10, 2, 3, 5)),
        u32::from(Ipv4Addr::new(10, 3, 15, 255)),
        u32::from(Ipv4Addr::new(10, 3, 16, 0)),
        u32::from(Ipv4Addr::new(10, 4, 1, 200)),
        u32::from(Ipv4Addr::new(10, 4, 1, 10)),
        u32::from(Ipv4Addr::new(10, 4, 2, 9)),
        u32::from(Ipv4Addr::new(10, 4, 2, 10)),
        u32::from(Ipv4Addr::new(172, 16, 0, 1)),
    ]
    .into_iter()
    .cycle()
    .take(66)
    .collect();
    let v6_qs: Vec<u128> = vec![
        u128::from(Ipv6Addr::from_str("2001:db8::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:db9::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:1000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:2000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2002:100:8000::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2002:100::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2002:200:1234::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2002:200:1235::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2003:1:2:3::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2003:1:2:4::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2600::1").unwrap()),
    ]
    .into_iter()
    .cycle()
    .take(66)
    .collect();
    let got4: Vec<Option<&u32>> = map.lookup_v4_u32_batch(&v4_qs);
    for (idx, &raw) in v4_qs.iter().enumerate() {
        assert_eq!(got4[idx], map.get_v4(Ipv4Addr::from(raw)));
    }
    let got6: Vec<Option<&u32>> = map.lookup_v6_u128_batch(&v6_qs);
    for (idx, &raw) in v6_qs.iter().enumerate() {
        assert_eq!(got6[idx], map.get_v6(Ipv6Addr::from(raw)));
    }
    assert_eq!(
        map.remove(IpCidr::parse("10.1.128.0/17").unwrap()),
        Some(17)
    );
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 1, 128, 1)), Some(&16));
    assert_eq!(
        map.remove(IpCidr::parse("2002:200:1234::/48").unwrap()),
        Some(4800)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2002:200:1234::1").unwrap()),
        Some(&2401)
    );
    let mut l2_demote: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = l2_demote.insert(IpCidr::parse("2005:1000::/24").unwrap(), 1);
    let _: Option<u32> = l2_demote.insert(IpCidr::parse("2005:2000::/24").unwrap(), 2);
    let _: Option<u32> = l2_demote.insert(IpCidr::parse("2005:1000:1:2::/64").unwrap(), 3);
    let _: Option<u32> = l2_demote.insert(IpCidr::parse("2005:1000:1:3::/64").unwrap(), 4);
    assert_eq!(
        l2_demote.remove(IpCidr::parse("2005:2000::/24").unwrap()),
        Some(2)
    );
    assert_eq!(
        l2_demote.get_v6(Ipv6Addr::from_str("2005:1000:1:2::1").unwrap()),
        Some(&3)
    );
}

#[test]
fn test_tbm_compact_leaf_multi_route_and_reclaim() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = map.insert(IpCidr::parse("10.10.0.0/20").unwrap(), 20);
    let _: Option<u32> = map.insert(IpCidr::parse("10.10.1.0/24").unwrap(), 24);
    let _: Option<u32> = map.insert(IpCidr::parse("10.10.1.128/25").unwrap(), 25);
    let _: Option<u32> = map.insert(IpCidr::parse("10.10.1.192/26").unwrap(), 26);
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 10, 1, 200)), Some(&26));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 10, 1, 130)), Some(&25));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 10, 1, 10)), Some(&24));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 10, 2, 10)), Some(&20));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 10, 200, 1)), Some(&1));
    let _: Option<u32> = map.insert(IpCidr::parse("10.10.128.0/24").unwrap(), 128);
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 10, 128, 5)), Some(&128));
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 10, 1, 200)), Some(&26));
    assert_eq!(
        map.remove(IpCidr::parse("10.10.128.0/24").unwrap()),
        Some(128)
    );
    assert_eq!(map.get_v4(Ipv4Addr::new(10, 10, 1, 200)), Some(&26));
    let _: Option<u32> = map.insert(IpCidr::parse("::/0").unwrap(), 100);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8:1234:5678::/64").unwrap(), 64);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8:1234:5600::/56").unwrap(), 56);
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:db8:1234:5678::1").unwrap()),
        Some(&64)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:db8:1234:5601::1").unwrap()),
        Some(&56)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:db8:1234:9999::1").unwrap()),
        Some(&100)
    );
    for k in 0..8u16 {
        let cidr: String = format!("2001:db8:{:x}:1000::/64", k * 16);
        let _: Option<u32> = map.insert(IpCidr::parse(&cidr).unwrap(), 500 + u32::from(k));
    }
    let v6_batch: Vec<u128> = (0..64u16)
        .map(|k: u16| {
            u128::from(Ipv6Addr::from_str(&format!("2001:db8:{:x}:1000::1", (k & 7) * 16)).unwrap())
        })
        .collect();
    let res6: Vec<Option<&u32>> = map.lookup_v6_u128_batch(&v6_batch);
    for (idx, &raw) in v6_batch.iter().enumerate() {
        assert_eq!(res6[idx], map.get_v6(Ipv6Addr::from(raw)));
    }
    let mut dense: IpCidrMap<u32> = IpCidrMap::new();
    for k in 0..8u8 {
        let _: Option<u32> = dense.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 50, k * 16, 0), 24).unwrap()),
            100 + u32::from(k),
        );
    }
    for k in 0..6u8 {
        let _: Option<u32> = dense.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 50, 0, k * 16), 30).unwrap()),
            200 + u32::from(k),
        );
    }
    for k in 0..6u8 {
        let _: Option<u32> = dense.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 51, k, 0), 32).unwrap()),
            300 + u32::from(k),
        );
    }
    let v4_q: Vec<u32> = (0..64u8)
        .map(|i: u8| match i % 3 {
            0 => u32::from(Ipv4Addr::new(10, 50, (i % 8) * 16, (i % 6) * 16)),
            1 => u32::from(Ipv4Addr::new(10, 51, i % 6, 0)),
            _ => u32::from(Ipv4Addr::new(10, 50, 16, 1)),
        })
        .collect();
    let v4_got: Vec<Option<&u32>> = dense.lookup_v4_u32_batch(&v4_q);
    for (idx, &raw) in v4_q.iter().enumerate() {
        assert_eq!(v4_got[idx], dense.get_v4(Ipv4Addr::from(raw)));
    }
    for sub in 0..6u16 {
        let _: Option<u32> = dense.insert(
            IpCidr::parse(&format!("2006:{:x}::/28", 0x1000 + sub * 0x10)).unwrap(),
            400 + u32::from(sub),
        );
    }
    for sub in 0..6u16 {
        let _: Option<u32> = dense.insert(
            IpCidr::parse(&format!("2006:{:x}::/28", 0x2000 + sub * 0x10)).unwrap(),
            450 + u32::from(sub),
        );
    }
    for sub in 0..6u16 {
        let _: Option<u32> = dense.insert(
            IpCidr::parse(&format!("2006:1000:1:{:x}::/64", sub * 0x1000)).unwrap(),
            500 + u32::from(sub),
        );
    }
    let _: Option<u32> = dense.insert(IpCidr::parse("2006:1010:2:3::/64").unwrap(), 599);
    let v6_q: Vec<u128> = (0..64u16)
        .map(|i: u16| {
            u128::from(
                Ipv6Addr::from_str(&format!("2006:1000:1:{:x}::1", (i % 6) * 0x1000)).unwrap(),
            )
        })
        .collect();
    let v6_got: Vec<Option<&u32>> = dense.lookup_v6_u128_batch(&v6_q);
    for (idx, &raw) in v6_q.iter().enumerate() {
        assert_eq!(v6_got[idx], dense.get_v6(Ipv6Addr::from(raw)));
    }
    for sub in 0..6u16 {
        let _: Option<u32> =
            dense.remove(IpCidr::parse(&format!("2006:{:x}::/28", 0x2000 + sub * 0x10)).unwrap());
    }
    for sub in 0..6u16 {
        let _: Option<u32> =
            dense.remove(IpCidr::parse(&format!("2006:{:x}::/28", 0x1000 + sub * 0x10)).unwrap());
    }
    for sub in 0..6u16 {
        let _: Option<u32> =
            dense.remove(IpCidr::parse(&format!("2006:1000:1:{:x}::/64", sub * 0x1000)).unwrap());
    }
    assert_eq!(
        dense.get_v6(Ipv6Addr::from_str("2006:1010:2:3::1").unwrap()),
        Some(&599)
    );
}

#[test]
fn test_ipv6_direct_l32_flat_and_single_byte2_jump_lifecycle() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("2001::/16").unwrap(), 16);
    for idx in 0..8u16 {
        let cidr: String = format!("2001:db8:{:x}::/48", idx * 0x100);
        let _: Option<u32> = map.insert(IpCidr::parse(&cidr).unwrap(), 100 + u32::from(idx));
    }
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8:200:1::/64").unwrap(), 201);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8:200:2::/64").unwrap(), 202);
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:db8:200:1::5").unwrap()),
        Some(&201)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:db9::1").unwrap()),
        Some(&16)
    );
    let jump_qs: Vec<u128> = (0..44u16)
        .map(|k: u16| match k % 4 {
            0 => u128::from(Ipv6Addr::from_str("2001:db8:200:1::9").unwrap()),
            1 => u128::from(Ipv6Addr::from_str("2001:db9::9").unwrap()),
            2 => u128::from(Ipv6Addr::from_str("2001:db8:500::1").unwrap()),
            _ => u128::from(Ipv6Addr::from_str("2002::1").unwrap()),
        })
        .collect();
    let jump_res: Vec<Option<&u32>> = map.lookup_v6_u128_batch(&jump_qs);
    for (idx, &raw) in jump_qs.iter().enumerate() {
        assert_eq!(jump_res[idx], map.get_v6(Ipv6Addr::from(raw)));
    }
    let _: Option<u32> = map.insert(IpCidr::parse("2001:db8:200:3::/64").unwrap(), 203);
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:db8:200:3::1").unwrap()),
        Some(&203)
    );
    for b2 in 0..20u16 {
        for sub in 0..8u16 {
            let s1: u16 = (b2 << 8) | (sub * 16);
            let cidr: String = format!("2001:{s1:04x}:1000::/48");
            let _: Option<u32> = map.insert(
                IpCidr::parse(&cidr).unwrap(),
                1_000 + u32::from(b2) * 16 + u32::from(sub),
            );
        }
    }
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0100:2000:1::/64").unwrap(), 9_001);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0100:2000:2::/64").unwrap(), 9_002);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0100:2000:3::/64").unwrap(), 9_003);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0100:2000:4::/64").unwrap(), 9_004);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0100:2000:5::/64").unwrap(), 9_005);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0200:3000:1::/64").unwrap(), 9_010);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0200:3000:2::/64").unwrap(), 9_011);
    let flat_qs: Vec<u128> = (0..48u16)
        .map(|k: u16| match k % 5 {
            0 => u128::from(Ipv6Addr::from_str("2001:0100:2000:3::1").unwrap()),
            1 => u128::from(Ipv6Addr::from_str("2001:0200:3000:2::1").unwrap()),
            2 => u128::from(Ipv6Addr::from_str("2001:0300:1000::1").unwrap()),
            3 => u128::from(Ipv6Addr::from_str("2001:0400:9999::1").unwrap()),
            _ => u128::from(Ipv6Addr::from_str("2001:0500:1000::1").unwrap()),
        })
        .collect();
    let flat_res: Vec<Option<&u32>> = map.lookup_v6_u128_batch(&flat_qs);
    for (idx, &raw) in flat_qs.iter().enumerate() {
        assert_eq!(flat_res[idx], map.get_v6(Ipv6Addr::from(raw)));
    }
    let _: Option<u32> = map.insert(IpCidr::parse("2001::/16").unwrap(), 160);
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:ffff::1").unwrap()),
        Some(&160)
    );
    let _: Option<u32> = map.insert(IpCidr::parse("2001::/12").unwrap(), 12);
    for b2 in 0..20u16 {
        for sub in 0..8u16 {
            let s1: u16 = (b2 << 8) | (sub * 16);
            let cidr: String = format!("2001:{s1:04x}:1000::/48");
            let _: Option<u32> = map.remove(IpCidr::parse(&cidr).unwrap());
        }
    }
    for k in 1..=5u16 {
        let _: Option<u32> =
            map.remove(IpCidr::parse(&format!("2001:0100:2000:{k}::/64")).unwrap());
    }
    let _: Option<u32> = map.remove(IpCidr::parse("2001:0200:3000:1::/64").unwrap());
    let _: Option<u32> = map.remove(IpCidr::parse("2001:0200:3000:2::/64").unwrap());
    let _: Option<u32> = map.remove(IpCidr::parse("2001:db8:200:1::/64").unwrap());
    let _: Option<u32> = map.remove(IpCidr::parse("2001:db8:200:2::/64").unwrap());
    let _: Option<u32> = map.remove(IpCidr::parse("2001:db8:200:3::/64").unwrap());
    for idx in 0..8u16 {
        let cidr: String = format!("2001:db8:{:x}::/48", idx * 0x100);
        let _: Option<u32> = map.remove(IpCidr::parse(&cidr).unwrap());
    }
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:db8::1").unwrap()),
        Some(&160)
    );
    for b2 in 0..20u16 {
        for sub in 0..8u16 {
            let s1: u16 = (b2 << 8) | (sub * 16);
            let cidr: String = format!("2002:{s1:04x}:1000::/48");
            let _: Option<u32> = map.insert(
                IpCidr::parse(&cidr).unwrap(),
                5_000 + u32::from(b2) * 16 + u32::from(sub),
            );
        }
    }
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2002:0100:1000::1").unwrap()),
        Some(&5_016)
    );
    let mut edge_v6: IpCidrMap<u32> = IpCidrMap::new();
    for idx in 0..2_060u32 {
        let s1: u16 = idx as u16;
        let _: Option<u32> = edge_v6.insert(
            IpCidr::parse(&format!("2000:{s1:04x}::/32")).unwrap(),
            idx + 10_000,
        );
    }
    let _: Option<u32> = edge_v6.insert(IpCidr::parse("2001::/16").unwrap(), 99_999);
    for sub in 0..8u16 {
        let _: Option<u32> = edge_v6.insert(
            IpCidr::parse(&format!("2001:0d00:{:x}::/48", sub * 0x100)).unwrap(),
            20_000 + u32::from(sub),
        );
    }
    assert_eq!(
        edge_v6.get_v6(Ipv6Addr::from_str("2001:0d00::1").unwrap()),
        Some(&20_000)
    );
    let mut jump_edge: IpCidrMap<u32> = IpCidrMap::new();
    for sub in 0..8u16 {
        let _: Option<u32> = jump_edge.insert(
            IpCidr::parse(&format!("2001:0d00:{:x}::/48", sub * 0x100)).unwrap(),
            100 + u32::from(sub),
        );
    }
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2001:0d00::/24").unwrap(), 77);
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2001:0d01::/32").unwrap(), 78);
    assert_eq!(
        jump_edge.get_v6(Ipv6Addr::from_str("2001:0e00::1").unwrap()),
        None
    );
    let jump_edge_qs: Vec<u128> = (0..64u16)
        .map(|k: u16| match k % 4 {
            0 => u128::from(Ipv6Addr::from_str("2001:0e00::1").unwrap()),
            1 => u128::from(Ipv6Addr::from_str("2001:0d00::1").unwrap()),
            2 => u128::from(Ipv6Addr::from_str("2001:0d01::1").unwrap()),
            _ => u128::from(Ipv6Addr::from_str("2005:0000::1").unwrap()),
        })
        .collect();
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2005:0000::/48").unwrap(), 501);
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2005:0001::/48").unwrap(), 502);
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2005:0002::/48").unwrap(), 503);
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2005:0003::/48").unwrap(), 504);
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2005:0100::/48").unwrap(), 505);
    let je_res: Vec<Option<&u32>> = jump_edge.lookup_v6_u128_batch(&jump_edge_qs);
    for (idx, &raw) in jump_edge_qs.iter().enumerate() {
        assert_eq!(je_res[idx], jump_edge.get_v6(Ipv6Addr::from(raw)));
    }
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2001:0000::/20").unwrap(), 20);
    assert_eq!(
        jump_edge.get_v6(Ipv6Addr::from_str("2001:0e00::1").unwrap()),
        Some(&20)
    );
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2004:0001:0002:0003::/64").unwrap(), 401);
    assert_eq!(
        jump_edge.remove(IpCidr::parse("2004:0001:0002:0003::/64").unwrap()),
        Some(401)
    );
    for b2 in 0..4u16 {
        let _: Option<u32> = jump_edge.insert(
            IpCidr::parse(&format!("2006:{:04x}::/24", b2 << 8)).unwrap(),
            600 + u32::from(b2),
        );
    }
    let _: Option<u32> = jump_edge.insert(IpCidr::parse("2006:0600:1000::/44").unwrap(), 644);
    assert_eq!(
        jump_edge.remove(IpCidr::parse("2006:0600:1000::/44").unwrap()),
        Some(644)
    );
    let _: Option<u32> = map.insert(IpCidr::parse("2002:0900:1000:1::/64").unwrap(), 9_099);
    assert_eq!(
        map.remove(IpCidr::parse("2002:0900:1000:1::/64").unwrap()),
        Some(9_099)
    );
    let mut v4_node_map: IpCidrMap<u32> = IpCidrMap::new();
    for host in 1..=6u8 {
        let _: Option<u32> = v4_node_map.insert(
            IpCidr::parse(&format!("10.20.30.{host}/32")).unwrap(),
            u32::from(host),
        );
    }
    let v4_qs: Vec<u32> = (0..40u8)
        .map(|k: u8| u32::from(Ipv4Addr::new(10, 20, 30, (k % 8) + 1)))
        .collect();
    let v4_res: Vec<Option<&u32>> = v4_node_map.lookup_v4_u32_batch(&v4_qs);
    for (idx, &raw) in v4_qs.iter().enumerate() {
        assert_eq!(v4_res[idx], v4_node_map.get_v4(Ipv4Addr::from(raw)));
    }
    let mut v6_two_stage: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v6_two_stage.insert(IpCidr::parse("::/0").unwrap(), 0);
    for b2 in 0..20u16 {
        let _: Option<u32> = v6_two_stage.insert(
            IpCidr::parse(&format!("2001:{:04x}::/32", b2 << 8)).unwrap(),
            1000 + u32::from(b2),
        );
        for leaf_k in 0..2u16 {
            let _: Option<u32> = v6_two_stage.insert(
                IpCidr::parse(&format!("2001:{:04x}:0001:{:04x}::/64", b2 << 8, leaf_k)).unwrap(),
                2000 + u32::from(b2) * 10 + u32::from(leaf_k),
            );
        }
    }
    for sub in 0..8u16 {
        let _: Option<u32> = v6_two_stage.insert(
            IpCidr::parse(&format!("2001:0000:{:04x}::/48", sub * 0x100)).unwrap(),
            3000 + u32::from(sub),
        );
    }
    let _: Option<u32> = v6_two_stage.insert(IpCidr::parse("2001:0001:1234::/48").unwrap(), 4001);
    let _: Option<u32> = v6_two_stage.insert(IpCidr::parse("2002:0000::/32").unwrap(), 5001);
    let _: Option<u32> = v6_two_stage.insert(IpCidr::parse("2003:0000::/24").unwrap(), 6001);
    let _: Option<u32> = v6_two_stage.insert(IpCidr::parse("2003:0100::/24").unwrap(), 6002);
    let mut v6_two_qs: Vec<u128> = Vec::with_capacity(96);
    for k in 0..96u32 {
        let addr: Ipv6Addr = match k % 8 {
            0 => Ipv6Addr::from_str("2001:0001:1234::1").unwrap(),
            1 => Ipv6Addr::from_str("2001:0001:5678::1").unwrap(),
            2 => Ipv6Addr::from_str("2001:0100:0001:0001::1").unwrap(),
            3 => Ipv6Addr::from_str("2001:0000:0200::1").unwrap(),
            4 => Ipv6Addr::from_str("2002:0000::1").unwrap(),
            5 => Ipv6Addr::from_str("2003:0000::1").unwrap(),
            6 => Ipv6Addr::from_str("2001:0001:5678::1").unwrap(),
            _ => Ipv6Addr::from_str("2001:0300:0001:0000::1").unwrap(),
        };
        v6_two_qs.push(u128::from(addr));
    }
    let v6_two_res: Vec<Option<&u32>> = v6_two_stage.lookup_v6_u128_batch(&v6_two_qs);
    for (idx, &raw) in v6_two_qs.iter().enumerate() {
        assert_eq!(v6_two_res[idx], v6_two_stage.get_v6(Ipv6Addr::from(raw)));
    }
    let mut v6_l32_leaf_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v6_l32_leaf_map.insert(IpCidr::parse("::/0").unwrap(), 0);
    for b2 in 0..20u16 {
        for sub in 1..=6u16 {
            let s1: u16 = (b2 << 8) | (sub * 16);
            let _: Option<u32> = v6_l32_leaf_map.insert(
                IpCidr::parse(&format!("2001:{s1:04x}:1000::/48")).unwrap(),
                100 + u32::from(b2) * 10 + u32::from(sub),
            );
        }
    }
    let _: Option<u32> =
        v6_l32_leaf_map.insert(IpCidr::parse("2001:0100:0001:0001::/64").unwrap(), 9001);
    let _: Option<u32> =
        v6_l32_leaf_map.insert(IpCidr::parse("2001:0100:0001:0002::/64").unwrap(), 9002);
    let _: Option<u32> =
        v6_l32_leaf_map.insert(IpCidr::parse("2001:0200:0001:0001::/64").unwrap(), 9003);
    let _: Option<u32> =
        v6_l32_leaf_map.insert(IpCidr::parse("2001:0200:0001:0002::/64").unwrap(), 9004);
    let v6_l32_leaf_cycle: [u128; 5] = [
        u128::from(Ipv6Addr::from_str("2001:0100:0001:0001::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:0100:0001:0002::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:0200:0001:0001::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:0200:0001:0002::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:0110:1000::1").unwrap()),
    ];
    let v6_l32_leaf_qs: Vec<u128> = (0..104usize)
        .map(|k: usize| v6_l32_leaf_cycle[k % 5])
        .collect();
    let v6_l32_leaf_res: Vec<Option<&u32>> = v6_l32_leaf_map.lookup_v6_u128_batch(&v6_l32_leaf_qs);
    for (idx, &raw) in v6_l32_leaf_qs.iter().enumerate() {
        assert_eq!(
            v6_l32_leaf_res[idx],
            v6_l32_leaf_map.get_v6(Ipv6Addr::from(raw))
        );
    }
    let mut v4_mixed_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v4_mixed_map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 0);
    for host in 1..=6u8 {
        let _: Option<u32> = v4_mixed_map.insert(
            IpCidr::parse(&format!("10.20.30.{host}/32")).unwrap(),
            u32::from(host),
        );
    }
    for o3 in 0..8u8 {
        let _: Option<u32> = v4_mixed_map.insert(
            IpCidr::parse(&format!("10.30.{o3}.0/24")).unwrap(),
            100 + u32::from(o3),
        );
    }
    let _: Option<u32> = v4_mixed_map.insert(IpCidr::parse("10.40.1.0/24").unwrap(), 201);
    let _: Option<u32> = v4_mixed_map.insert(IpCidr::parse("10.40.2.0/24").unwrap(), 202);
    let _: Option<u32> = v4_mixed_map.insert(IpCidr::parse("10.50.1.0/24").unwrap(), 301);
    let v4_mixed_qs: Vec<u32> = (0..64u8)
        .map(|k: u8| match k % 4 {
            0 => u32::from(Ipv4Addr::new(10, 20, 30, (k % 6) + 1)),
            1 => u32::from(Ipv4Addr::new(10, 30, k % 8, 5)),
            2 => u32::from(Ipv4Addr::new(10, 40, (k % 2) + 1, 5)),
            _ => u32::from(Ipv4Addr::new(10, 50, (k % 2) + 1, 5)),
        })
        .collect();
    let v4_mixed_res: Vec<Option<&u32>> = v4_mixed_map.lookup_v4_u32_batch(&v4_mixed_qs);
    for (idx, &raw) in v4_mixed_qs.iter().enumerate() {
        assert_eq!(v4_mixed_res[idx], v4_mixed_map.get_v4(Ipv4Addr::from(raw)));
    }
    let v4_long_qs: Vec<u32> = (0..104u8)
        .map(|k: u8| match k % 4 {
            0 => u32::from(Ipv4Addr::new(10, 20, 30, (k % 6) + 1)),
            1 => u32::from(Ipv4Addr::new(10, 30, k % 8, 5)),
            2 => u32::from(Ipv4Addr::new(10, 40, (k % 2) + 1, 5)),
            _ => u32::from(Ipv4Addr::new(10, 50, (k % 2) + 1, 5)),
        })
        .collect();
    let v4_long_res: Vec<Option<&u32>> = v4_mixed_map.lookup_v4_u32_batch(&v4_long_qs);
    for (idx, &raw) in v4_long_qs.iter().enumerate() {
        assert_eq!(v4_long_res[idx], v4_mixed_map.get_v4(Ipv4Addr::from(raw)));
    }
    let mut v4_inline_only: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v4_inline_only.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = v4_inline_only.insert(IpCidr::parse("10.1.0.0/24").unwrap(), 2);
    let v4_inline_qs: Vec<u32> = (0..96u8)
        .map(|k: u8| u32::from(Ipv4Addr::new(10, k & 1, 0, k)))
        .collect();
    let v4_inline_res: Vec<Option<&u32>> = v4_inline_only.lookup_v4_u32_batch(&v4_inline_qs);
    for (idx, &raw) in v4_inline_qs.iter().enumerate() {
        assert_eq!(
            v4_inline_res[idx],
            v4_inline_only.get_v4(Ipv4Addr::from(raw))
        );
    }
    let mut v6_wide_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v6_wide_map.insert(IpCidr::parse("::/0").unwrap(), 1);
    for b2 in 0..20u16 {
        let _: Option<u32> = v6_wide_map.insert(
            IpCidr::parse(&format!("2001:{:04x}:abcd::/56", b2 << 8)).unwrap(),
            100 + u32::from(b2),
        );
        let _: Option<u32> = v6_wide_map.insert(
            IpCidr::parse(&format!("2001:{:04x}:0001:0001::/64", (b2 << 8) | 1)).unwrap(),
            200 + u32::from(b2),
        );
        let _: Option<u32> = v6_wide_map.insert(
            IpCidr::parse(&format!("2001:{:04x}:0001:0002::/64", (b2 << 8) | 1)).unwrap(),
            300 + u32::from(b2),
        );
        let _: Option<u32> = v6_wide_map.insert(
            IpCidr::parse(&format!("2001:{:04x}:0002:0001::/64", (b2 << 8) | 2)).unwrap(),
            400 + u32::from(b2),
        );
    }
    let mut v6_wide_qs: Vec<u128> = Vec::with_capacity(112);
    for k in 0..112u16 {
        let b2: u16 = k % 20;
        let addr: Ipv6Addr = match k % 5 {
            0 => Ipv6Addr::from_str(&format!("2001:{:04x}:abcd:00ff::1", b2 << 8)).unwrap(),
            1 => Ipv6Addr::from_str(&format!("2001:{:04x}:abcd:0100::1", b2 << 8)).unwrap(),
            2 => Ipv6Addr::from_str(&format!("2001:{:04x}:0001:0001::1", (b2 << 8) | 1)).unwrap(),
            3 => Ipv6Addr::from_str(&format!("2001:{:04x}:0001:0002::1", (b2 << 8) | 1)).unwrap(),
            _ => Ipv6Addr::from_str(&format!("2001:{:04x}:0002:0001::1", (b2 << 8) | 2)).unwrap(),
        };
        v6_wide_qs.push(u128::from(addr));
    }
    let v6_wide_res: Vec<Option<&u32>> = v6_wide_map.lookup_v6_u128_batch(&v6_wide_qs);
    for (idx, &raw) in v6_wide_qs.iter().enumerate() {
        assert_eq!(v6_wide_res[idx], v6_wide_map.get_v6(Ipv6Addr::from(raw)));
    }
    let mut v4_node_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v4_node_map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    for sub in 0..6u8 {
        let _: Option<u32> = v4_node_map.insert(
            IpCidr::parse(&format!("10.70.{}.0/22", sub * 4)).unwrap(),
            700 + u32::from(sub),
        );
    }
    let _: Option<u32> = v4_node_map.insert(IpCidr::parse("10.71.1.0/24").unwrap(), 711);
    let _: Option<u32> = v4_node_map.insert(IpCidr::parse("10.71.2.0/24").unwrap(), 712);
    let v4_node_qs: Vec<u32> = (0..100u8)
        .map(|k: u8| match k % 4 {
            0 => u32::from(Ipv4Addr::new(10, 70, (k % 6) * 4, 1)),
            1 => u32::from(Ipv4Addr::new(10, 71, 1, 5)),
            2 => u32::from(Ipv4Addr::new(10, 71, 2, 5)),
            _ => u32::from(Ipv4Addr::new(10, 72, 0, 1)),
        })
        .collect();
    let v4_node_res: Vec<Option<&u32>> = v4_node_map.lookup_v4_u32_batch(&v4_node_qs);
    for (idx, &raw) in v4_node_qs.iter().enumerate() {
        assert_eq!(v4_node_res[idx], v4_node_map.get_v4(Ipv4Addr::from(raw)));
    }
    let mut v4_leaf_only: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v4_leaf_only.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = v4_leaf_only.insert(IpCidr::parse("10.80.1.0/24").unwrap(), 801);
    let _: Option<u32> = v4_leaf_only.insert(IpCidr::parse("10.80.2.0/24").unwrap(), 802);
    let v4_leaf_cycle: [u32; 5] = [
        u32::from(Ipv4Addr::new(10, 80, 1, 5)),
        u32::from(Ipv4Addr::new(10, 80, 2, 5)),
        u32::from(Ipv4Addr::new(10, 80, 3, 5)),
        u32::from(Ipv4Addr::new(10, 80, 1, 9)),
        u32::from(Ipv4Addr::new(10, 81, 0, 1)),
    ];
    let v4_leaf_only_qs: Vec<u32> = (0..104usize).map(|k: usize| v4_leaf_cycle[k % 5]).collect();
    let v4_leaf_only_res: Vec<Option<&u32>> = v4_leaf_only.lookup_v4_u32_batch(&v4_leaf_only_qs);
    for (idx, &raw) in v4_leaf_only_qs.iter().enumerate() {
        assert_eq!(
            v4_leaf_only_res[idx],
            v4_leaf_only.get_v4(Ipv4Addr::from(raw))
        );
    }
    let v6_leaf_cycle: [u128; 5] = [
        u128::from(Ipv6Addr::from_str("2001:0001:0001:0001::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:0001:0001:0002::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:0101:0001:0001::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:0101:0001:0002::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:0000:abcd:00ff::1").unwrap()),
    ];
    let v6_leaf_only_qs: Vec<u128> = (0..104usize).map(|k: usize| v6_leaf_cycle[k % 5]).collect();
    let v6_leaf_only_res: Vec<Option<&u32>> = v6_wide_map.lookup_v6_u128_batch(&v6_leaf_only_qs);
    for (idx, &raw) in v6_leaf_only_qs.iter().enumerate() {
        assert_eq!(
            v6_leaf_only_res[idx],
            v6_wide_map.get_v6(Ipv6Addr::from(raw))
        );
    }
}

#[test]
fn test_ipv6_direct_l48_promotion_mismatch_reclaim_and_batch_parity() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("::/0").unwrap(), 1);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8::/32").unwrap(), 32);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0010::/48").unwrap(), 481);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0020::/48").unwrap(), 482);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0020:1000::/52").unwrap(), 521);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0020:2000::/52").unwrap(), 522);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0020:3000::/64").unwrap(), 641);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0020:3001::/64").unwrap(), 642);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0030::/44").unwrap(), 441);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0040::/46").unwrap(), 461);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0001::/64").unwrap(), 643);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0002::/64").unwrap(), 644);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0003::/64").unwrap(), 645);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0004::/64").unwrap(), 646);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0005::/64").unwrap(), 647);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0006::/64").unwrap(), 648);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0007::/64").unwrap(), 649);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0008::/64").unwrap(), 650);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0050:0009::/64").unwrap(), 651);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0060::/48").unwrap(), 486);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0060:abcd::/64").unwrap(), 6460);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db9:0010::/48").unwrap(), 9481);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db9:0020::/48").unwrap(), 9482);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0dba:0100::/48").unwrap(), 10481);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0dba:0200::/48").unwrap(), 10482);
    let probes: [Ipv6Addr; 16] = [
        Ipv6Addr::from_str("2001:0db8:0010::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0020::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0020:1000::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0020:2000::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0020:3000::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0020:3001::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:003f::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0043::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0050:0009::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0050:00ff::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0060:abcd::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0060:0000::1").unwrap(),
        Ipv6Addr::from_str("2001:0db8:0110::1").unwrap(),
        Ipv6Addr::from_str("2001:0db9:0010::1").unwrap(),
        Ipv6Addr::from_str("2001:0db9:0210::1").unwrap(),
        Ipv6Addr::from_str("2001:0dba:0200::1").unwrap(),
    ];
    let expected: [u32; 16] = [
        481, 482, 521, 522, 641, 642, 441, 461, 651, 32, 6460, 486, 32, 9481, 1, 10482,
    ];
    for (ip, want) in probes.iter().zip(expected.iter()) {
        assert_eq!(map.get_v6(*ip), Some(want));
    }
    let mut batch_qs: Vec<u128> = Vec::with_capacity(96);
    for k in 0..96usize {
        batch_qs.push(u128::from(probes[k % probes.len()]));
    }
    let batch_res: Vec<Option<&u32>> = map.lookup_v6_u128_batch(&batch_qs);
    for (idx, &raw) in batch_qs.iter().enumerate() {
        assert_eq!(batch_res[idx], map.get_v6(Ipv6Addr::from(raw)));
    }
    assert_eq!(
        map.remove(IpCidr::parse("2001:0db8:0050:0009::/64").unwrap()),
        Some(651)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:0db8:0060:abcd::/64").unwrap()),
        Some(6460)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:0db9:0010::/48").unwrap()),
        Some(9481)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:0db9:0020::/48").unwrap()),
        Some(9482)
    );
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0dbb:0010::/48").unwrap(), 11481);
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0dbb:0020::/48").unwrap(), 11482);
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:0dbb:0010::1").unwrap()),
        Some(&11481)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:0dbb:0020::1").unwrap()),
        Some(&11482)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:0dbb:0110::1").unwrap()),
        Some(&1)
    );
    let _: Option<u32> = map.insert(IpCidr::parse("2001:0db8:0100::/48").unwrap(), 4899);
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:0db8:0100::1").unwrap()),
        Some(&4899)
    );
    assert_eq!(
        map.get_v6(Ipv6Addr::from_str("2001:0db8:0020:3001::1").unwrap()),
        Some(&642)
    );
    for cidr_s in [
        "::/0",
        "2001:0db8::/32",
        "2001:0db8:0010::/48",
        "2001:0db8:0020::/48",
        "2001:0db8:0020:1000::/52",
        "2001:0db8:0020:2000::/52",
        "2001:0db8:0020:3000::/64",
        "2001:0db8:0020:3001::/64",
        "2001:0db8:0030::/44",
        "2001:0db8:0040::/46",
        "2001:0db8:0050:0001::/64",
        "2001:0db8:0050:0002::/64",
        "2001:0db8:0050:0003::/64",
        "2001:0db8:0050:0004::/64",
        "2001:0db8:0050:0005::/64",
        "2001:0db8:0050:0006::/64",
        "2001:0db8:0050:0007::/64",
        "2001:0db8:0050:0008::/64",
        "2001:0db8:0060::/48",
        "2001:0dba:0100::/48",
        "2001:0dba:0200::/48",
        "2001:0dbb:0010::/48",
        "2001:0dbb:0020::/48",
        "2001:0db8:0100::/48",
    ] {
        assert!(map.remove(IpCidr::parse(cidr_s).unwrap()).is_some());
    }
    assert!(map.is_empty());
    let mut leaf_v6: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = leaf_v6.insert(IpCidr::parse("::/0").unwrap(), 1);
    let _: Option<u32> = leaf_v6.insert(IpCidr::parse("2001:0db8:0100::/48").unwrap(), 101);
    let _: Option<u32> = leaf_v6.insert(IpCidr::parse("2001:0db8:0200::/48").unwrap(), 102);
    let _: Option<u32> = leaf_v6.insert(IpCidr::parse("2001:0db9::/32").unwrap(), 200);
    let _: Option<u32> = leaf_v6.insert(IpCidr::parse("2001:0dba::/32").unwrap(), 201);
    let _: Option<u32> = leaf_v6.insert(IpCidr::parse("2001:0dbb::/32").unwrap(), 202);
    let leaf_ip: u128 = u128::from(Ipv6Addr::from_str("2001:0db8:0100::1").unwrap());
    let inline_ip: u128 = u128::from(Ipv6Addr::from_str("2001:0db9::1").unwrap());
    let mut mix_qs: Vec<u128> = Vec::with_capacity(128);
    for _ in 0..2usize {
        for pat in 0..16usize {
            mix_qs.push(if (pat & 1) != 0 { leaf_ip } else { inline_ip });
            mix_qs.push(if (pat & 2) != 0 { leaf_ip } else { inline_ip });
            mix_qs.push(if (pat & 4) != 0 { leaf_ip } else { inline_ip });
            mix_qs.push(if (pat & 8) != 0 { leaf_ip } else { inline_ip });
        }
    }
    let mix_res: Vec<Option<&u32>> = leaf_v6.lookup_v6_u128_batch(&mix_qs);
    for (idx, &raw) in mix_qs.iter().enumerate() {
        assert_eq!(mix_res[idx], leaf_v6.get_v6(Ipv6Addr::from(raw)));
    }
    let mut flat_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = flat_map.insert(IpCidr::parse("::/0").unwrap(), 1);
    for b2 in 0..20u16 {
        for b3_hi in 0..5u16 {
            let s1: u16 = (b2 << 8) | (b3_hi << 4);
            let addr: Ipv6Addr = Ipv6Addr::new(0x2001, s1, 0, 0, 0, 0, 0, 0);
            let _: Option<u32> = flat_map.insert(
                IpCidr::V6(Ipv6Cidr::new(addr, 32).unwrap()),
                100 + u32::from(b2) * 10 + u32::from(b3_hi),
            );
        }
    }
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0000:1234::/48").unwrap(), 5001);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0010:0100::/48").unwrap(), 5002);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0010:0200::/48").unwrap(), 5003);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0020:0010::/48").unwrap(), 5004);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0020:0020::/48").unwrap(), 5005);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0020:0030::/48").unwrap(), 5006);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0020:0040::/48").unwrap(), 5007);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0020:0050::/48").unwrap(), 5008);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0040:0001::/48").unwrap(), 5009);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0080:1234::/48").unwrap(), 5011);
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2400::/16").unwrap(), 6000);
    let ip_direct: u128 = u128::from(Ipv6Addr::from_str("2001:0030::1").unwrap());
    let ip_ext_hit: u128 = u128::from(Ipv6Addr::from_str("2001:0000:1234::1").unwrap());
    let ip_ext_miss: u128 = u128::from(Ipv6Addr::from_str("2001:0000:5678::1").unwrap());
    let ip_leaf: u128 = u128::from(Ipv6Addr::from_str("2001:0010:0100::1").unwrap());
    let ip_l48: u128 = u128::from(Ipv6Addr::from_str("2001:0020:0030::1").unwrap());
    let ip_l48_miss: u128 = u128::from(Ipv6Addr::from_str("2001:0020:0130::1").unwrap());
    let ip_fb: u128 = u128::from(Ipv6Addr::from_str("2400::1").unwrap());
    let mut flat_qs: Vec<u128> = Vec::with_capacity(208);
    for pat in 0..16usize {
        flat_qs.push(if (pat & 1) != 0 {
            ip_ext_hit
        } else {
            ip_direct
        });
        flat_qs.push(if (pat & 2) != 0 {
            ip_ext_miss
        } else {
            ip_direct
        });
        flat_qs.push(if (pat & 4) != 0 {
            ip_ext_hit
        } else {
            ip_direct
        });
        flat_qs.push(if (pat & 8) != 0 {
            ip_ext_miss
        } else {
            ip_direct
        });
    }
    for _ in 0..16usize {
        flat_qs.push(ip_direct);
        flat_qs.push(ip_ext_hit);
        flat_qs.push(ip_leaf);
        flat_qs.push(ip_l48);
        flat_qs.push(ip_fb);
        flat_qs.push(ip_l48_miss);
        flat_qs.push(ip_direct);
        flat_qs.push(ip_ext_miss);
    }
    let flat_res: Vec<Option<&u32>> = flat_map.lookup_v6_u128_batch(&flat_qs);
    for (idx, &raw) in flat_qs.iter().enumerate() {
        assert_eq!(flat_res[idx], flat_map.get_v6(Ipv6Addr::from(raw)));
    }
    assert_eq!(
        flat_map.remove(IpCidr::parse("2001:0080:1234::/48").unwrap()),
        Some(5011)
    );
    assert_eq!(
        flat_map.remove(IpCidr::parse("2001:0040:0001::/48").unwrap()),
        Some(5009)
    );
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0040:0002::/48").unwrap(), 5010);
    assert_eq!(
        flat_map.get_v6(Ipv6Addr::from_str("2001:0040:0002::1").unwrap()),
        Some(&5010)
    );
    assert_eq!(
        flat_map.remove(IpCidr::parse("2001:0040:0002::/48").unwrap()),
        Some(5010)
    );
    assert_eq!(
        flat_map.remove(IpCidr::parse("2001:0010:0100::/48").unwrap()),
        Some(5002)
    );
    assert_eq!(
        flat_map.remove(IpCidr::parse("2001:0010:0200::/48").unwrap()),
        Some(5003)
    );
    let _: Option<u32> = flat_map.insert(IpCidr::parse("2001:0000::/24").unwrap(), 9999);
    assert_eq!(
        flat_map.get_v6(Ipv6Addr::from_str("2001:0000:5678::1").unwrap()),
        Some(&100)
    );
}

#[test]
fn test_round41_hot_v4_batch_and_full128_v6_side_leaf_and_2stage_batch() {
    let mut sparse_v4: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.0.0.0/8").unwrap(), 10);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.1.0.0/16").unwrap(), 11);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.2.0.0/20").unwrap(), 12);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.2.16.0/20").unwrap(), 13);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.3.4.0/24").unwrap(), 14);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.3.4.5/32").unwrap(), 15);
    let mut sparse_v4_qs: Vec<u32> = Vec::with_capacity(80);
    for i in 0..20u8 {
        sparse_v4_qs.push(u32::from(Ipv4Addr::new(192, 168, i, 1)));
    }
    for i in 0..20u8 {
        sparse_v4_qs.push(u32::from(Ipv4Addr::new(10, 1, i, 1)));
    }
    for i in 0..40u8 {
        let q: u32 = match i % 5 {
            0 => u32::from(Ipv4Addr::new(10, 2, 1, i)),
            1 => u32::from(Ipv4Addr::new(10, 2, 17, i)),
            2 => u32::from(Ipv4Addr::new(10, 3, 4, 5)),
            3 => u32::from(Ipv4Addr::new(10, 3, 4, 9)),
            _ => u32::from(Ipv4Addr::new(172, 16, i, 1)),
        };
        sparse_v4_qs.push(q);
    }
    for &n in &[0usize, 1, 7, 15, 16, 17, 31, 32, 33, 47, 64, 80] {
        let got: Vec<Option<&u32>> = sparse_v4.lookup_v4_u32_batch(&sparse_v4_qs[..n]);
        for (idx, &raw) in sparse_v4_qs[..n].iter().enumerate() {
            assert_eq!(got[idx], sparse_v4.get_v4(Ipv4Addr::from(raw)));
        }
    }
    let mut dense_v4: IpCidrMap<u32> = IpCidrMap::new();
    for hi in 0..16_400u32 {
        let a: u8 = ((hi >> 8) & 0xFF) as u8;
        let b: u8 = (hi & 0xFF) as u8;
        let _: Option<u32> = dense_v4.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(a, b, 0, 0), 17).unwrap()),
            hi + 1,
        );
    }
    let _: Option<u32> = dense_v4.insert(IpCidr::parse("0.0.1.0/24").unwrap(), 90_001);
    let _: Option<u32> = dense_v4.insert(IpCidr::parse("0.0.2.0/24").unwrap(), 90_002);
    for sub in 0..6u8 {
        let _: Option<u32> = dense_v4.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(0, 1, sub, 0), 24).unwrap()),
            91_000 + u32::from(sub),
        );
    }
    let q_direct: u32 = u32::from(Ipv4Addr::new(200, 1, 1, 1));
    let q_compact: u32 = u32::from(Ipv4Addr::new(0, 0, 1, 7));
    let q_slow: u32 = u32::from(Ipv4Addr::new(0, 1, 3, 9));
    let mut dense_qs: Vec<u32> = Vec::with_capacity(96);
    for i in 0..24usize {
        match i % 6 {
            0 => dense_qs.extend_from_slice(&[q_compact, q_direct, q_direct, q_direct]),
            1 => dense_qs.extend_from_slice(&[q_direct, q_compact, q_direct, q_direct]),
            2 => dense_qs.extend_from_slice(&[q_direct, q_direct, q_compact, q_direct]),
            3 => dense_qs.extend_from_slice(&[q_direct, q_direct, q_direct, q_compact]),
            4 => dense_qs.extend_from_slice(&[q_direct, q_compact, q_slow, q_direct]),
            _ => dense_qs.extend_from_slice(&[
                u32::from(Ipv4Addr::new(1, (i as u8).wrapping_mul(3), 1, 1)),
                q_compact,
                q_compact,
                q_direct,
            ]),
        }
    }
    let dense_got: Vec<Option<&u32>> = dense_v4.lookup_v4_u32_batch(&dense_qs);
    for (idx, &raw) in dense_qs.iter().enumerate() {
        assert_eq!(dense_got[idx], dense_v4.get_v4(Ipv4Addr::from(raw)));
    }
    let mut big_val_v4: IpCidrMap<u32> = IpCidrMap::new();
    for idx in 0..32_770u32 {
        let ip: Ipv4Addr = Ipv4Addr::new(
            10,
            ((idx >> 16) & 0xFF) as u8,
            ((idx >> 8) & 0xFF) as u8,
            (idx & 0xFF) as u8,
        );
        let _: Option<u32> = big_val_v4.insert(IpCidr::V4(Ipv4Cidr::new(ip, 32).unwrap()), idx);
    }
    let _: Option<u32> = big_val_v4.insert(IpCidr::parse("200.0.0.0/15").unwrap(), 999_999);
    assert_eq!(
        big_val_v4.get_v4(Ipv4Addr::new(200, 1, 2, 3)),
        Some(&999_999)
    );
    let mut v6_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v6_map.insert(IpCidr::parse("::/0").unwrap(), 1);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2001:db8::/32").unwrap(), 32);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2001:db8:1::/64").unwrap(), 64);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2001:db8:2::1/128").unwrap(), 128);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2001:db8:3:1::/64").unwrap(), 65);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2001:db8:3:2::/64").unwrap(), 66);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2001:db9:4000::/34").unwrap(), 134);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2001:db9:8000::/34").unwrap(), 135);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2002:100::/64").unwrap(), 164);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2002:200::9/128").unwrap(), 228);
    let _: Option<u32> = v6_map.insert(IpCidr::parse("2003:1:2::/48").unwrap(), 48);
    let mut v6_qs: Vec<u128> = Vec::with_capacity(73);
    let sample_v6: [u128; 10] = [
        u128::from(Ipv6Addr::from_str("2001:db8:1::99").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:db8:1:1::99").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:db8:2::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:db8:2::2").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:db8:3:1::7").unwrap()),
        u128::from(Ipv6Addr::from_str("2001:db8:3:2::7").unwrap()),
        u128::from(Ipv6Addr::from_str("2002:100::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2002:100:0:1::1").unwrap()),
        u128::from(Ipv6Addr::from_str("2002:200::9").unwrap()),
        u128::from(Ipv6Addr::from_str("2400::1").unwrap()),
    ];
    for idx in 0..73usize {
        v6_qs.push(sample_v6[idx % sample_v6.len()]);
    }
    for &n in &[0usize, 1, 15, 16, 17, 31, 32, 33, 47, 48, 49, 64, 73] {
        let got: Vec<Option<&u32>> = v6_map.lookup_v6_u128_batch(&v6_qs[..n]);
        for (idx, &raw) in v6_qs[..n].iter().enumerate() {
            assert_eq!(got[idx], v6_map.get_v6(Ipv6Addr::from(raw)));
        }
    }
    assert_eq!(
        v6_map.remove(IpCidr::parse("2002:200::9/128").unwrap()),
        Some(228)
    );
    assert_eq!(
        v6_map.get_v6(Ipv6Addr::from_str("2002:200::9").unwrap()),
        Some(&1)
    );
}

#[test]
fn test_round45_v4_hot_oct_and_v6_hot_l32_tail_coverage() {
    let mut sparse_v4: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.1.0.0/16").unwrap(), 11);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.2.0.0/20").unwrap(), 12);
    let _: Option<u32> = sparse_v4.insert(IpCidr::parse("10.2.16.0/20").unwrap(), 13);
    for sub in 0..6u8 {
        let _: Option<u32> = sparse_v4.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 4, sub, 0), 24).unwrap()),
            40 + u32::from(sub),
        );
    }
    let direct_q: u32 = u32::from(Ipv4Addr::new(192, 168, 1, 1));
    let inline_q: u32 = u32::from(Ipv4Addr::new(10, 2, 1, 1));
    let slow_q: u32 = u32::from(Ipv4Addr::new(10, 4, 2, 7));
    let mut tail_direct: Vec<u32> = vec![direct_q; 20];
    let got_td: Vec<Option<&u32>> = sparse_v4.lookup_v4_u32_batch(&tail_direct);
    assert!(got_td.iter().all(|v: &Option<&u32>| *v == Some(&1)));
    tail_direct[0] = inline_q;
    tail_direct[1] = slow_q;
    let got_tm: Vec<Option<&u32>> = sparse_v4.lookup_v4_u32_batch(&tail_direct);
    for (idx, &raw) in tail_direct.iter().enumerate() {
        assert_eq!(got_tm[idx], sparse_v4.get_v4(Ipv4Addr::from(raw)));
    }
    let mut oct_mixed: Vec<u32> = vec![direct_q; 28];
    oct_mixed[2] = inline_q;
    oct_mixed[5] = slow_q;
    oct_mixed[10] = slow_q;
    let got_om: Vec<Option<&u32>> = sparse_v4.lookup_v4_u32_batch(&oct_mixed);
    for (idx, &raw) in oct_mixed.iter().enumerate() {
        assert_eq!(got_om[idx], sparse_v4.get_v4(Ipv4Addr::from(raw)));
    }
    let mut v6_flat: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = v6_flat.insert(IpCidr::parse("::/0").unwrap(), 1);
    for b2 in 0..20u16 {
        let _: Option<u32> = v6_flat.insert(
            IpCidr::V6(
                Ipv6Cidr::new(Ipv6Addr::new(0x2001, b2 << 8, 1, 0, 0, 0, 0, 0), 48).unwrap(),
            ),
            100 + u32::from(b2),
        );
        let _: Option<u32> = v6_flat.insert(
            IpCidr::V6(
                Ipv6Cidr::new(Ipv6Addr::new(0x2001, (b2 << 8) | 1, 1, 0, 0, 0, 0, 0), 48).unwrap(),
            ),
            200 + u32::from(b2),
        );
        let _: Option<u32> = v6_flat.insert(
            IpCidr::V6(
                Ipv6Cidr::new(Ipv6Addr::new(0x2001, (b2 << 8) | 2, 1, 0, 0, 0, 0, 0), 48).unwrap(),
            ),
            300 + u32::from(b2),
        );
    }
    let mut flat_qs: Vec<u128> = Vec::with_capacity(64);
    for idx in 0..64u16 {
        let s0: u16 = if idx % 17 == 0 { 0x2400 } else { 0x2001 };
        flat_qs.push(u128::from(Ipv6Addr::new(
            s0,
            (idx % 20) << 8,
            1,
            0,
            0,
            0,
            0,
            1,
        )));
    }
    let got_v6: Vec<Option<&u32>> = v6_flat.lookup_v6_u128_batch(&flat_qs);
    for (idx, &raw) in flat_qs.iter().enumerate() {
        assert_eq!(got_v6[idx], v6_flat.get_v6(Ipv6Addr::from(raw)));
    }
}

#[test]
fn test_round53_v4_dir18_materialization_sync_and_batch_coverage() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 1);
    for hi in 0..16_400u32 {
        let a: u8 = ((hi >> 8) & 0xFF) as u8;
        let b: u8 = (hi & 0xFF) as u8;
        let _: Option<u32> = map.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(a, b, 0, 0), 17).unwrap()),
            hi + 2,
        );
    }
    for idx in 0..520u32 {
        let a: u8 = 100 + ((idx >> 8) as u8);
        let b: u8 = (idx & 0xFF) as u8;
        let _: Option<u32> = map.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(a, b, 1, 0), 24).unwrap()),
            30_000 + idx * 2,
        );
        let _: Option<u32> = map.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(a, b, 2, 0), 24).unwrap()),
            30_001 + idx * 2,
        );
    }
    let _: Option<u32> = map.insert(IpCidr::parse("120.1.0.0/17").unwrap(), 20_001);
    let _: Option<u32> = map.insert(IpCidr::parse("120.1.128.0/18").unwrap(), 20_002);
    let _: Option<u32> = map.insert(IpCidr::parse("120.1.1.0/24").unwrap(), 20_003);
    let _: Option<u32> = map.insert(IpCidr::parse("120.1.2.0/24").unwrap(), 20_004);
    let _: Option<u32> = map.insert(IpCidr::parse("120.2.0.0/18").unwrap(), 20_010);
    let _: Option<u32> = map.insert(IpCidr::parse("120.2.64.0/24").unwrap(), 20_011);
    let _: Option<u32> = map.insert(IpCidr::parse("120.2.128.0/24").unwrap(), 20_012);
    let _: Option<u32> = map.insert(IpCidr::parse("120.2.129.0/24").unwrap(), 20_013);
    for nibble in 0..16u8 {
        let _: Option<u32> = map.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(120, 3, nibble * 16, 1), 32).unwrap()),
            20_100 + u32::from(nibble),
        );
    }
    let _: Option<u32> = map.insert(IpCidr::parse("124.0.0.0/12").unwrap(), 24_000);
    let _: Option<u32> = map.insert(IpCidr::parse("128.0.0.0/8").unwrap(), 28_000);
    let q_direct: u32 = u32::from(Ipv4Addr::new(124, 2, 5, 1));
    let q_inline1: u32 = u32::from(Ipv4Addr::new(120, 2, 64, 9));
    let q_cover: u32 = u32::from(Ipv4Addr::new(120, 1, 130, 5));
    let q_leaf: u32 = u32::from(Ipv4Addr::new(120, 2, 129, 7));
    let q_l2: u32 = u32::from(Ipv4Addr::new(120, 3, 64, 1));
    let short_qs: [u32; 10] = [
        q_direct, q_inline1, q_cover, q_leaf, q_l2, q_direct, q_inline1, q_cover, q_leaf, q_l2,
    ];
    let short_res: Vec<Option<&u32>> = map.lookup_v4_u32_batch(&short_qs);
    for (idx, &raw) in short_qs.iter().enumerate() {
        assert_eq!(short_res[idx], map.get_v4(Ipv4Addr::from(raw)));
    }
    let mut batch_qs: Vec<u32> = Vec::with_capacity(80);
    for k in 0..10usize {
        match k % 3 {
            0 => batch_qs.extend_from_slice(&[
                q_direct, q_inline1, q_cover, q_direct, q_direct, q_inline1, q_cover, q_direct,
            ]),
            1 => batch_qs.extend_from_slice(&[
                q_direct, q_leaf, q_l2, q_inline1, q_direct, q_leaf, q_l2, q_inline1,
            ]),
            _ => batch_qs.extend_from_slice(&[
                q_leaf, q_direct, q_l2, q_cover, q_inline1, q_leaf, q_direct, q_l2,
            ]),
        }
    }
    let batch_res: Vec<Option<&u32>> = map.lookup_v4_u32_batch(&batch_qs);
    for (idx, &raw) in batch_qs.iter().enumerate() {
        assert_eq!(batch_res[idx], map.get_v4(Ipv4Addr::from(raw)));
    }
    assert_eq!(
        map.remove(IpCidr::parse("120.1.2.0/24").unwrap()),
        Some(20_004)
    );
    assert_eq!(map.get_v4(Ipv4Addr::new(120, 1, 2, 9)), Some(&20_001));
}

#[test]
fn test_round58_v4_dir19_all_lanes_inline_and_direct_coverage() {
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = map.insert(IpCidr::parse("1.0.0.0/16").unwrap(), 100);
    for i in 0..520_u32 {
        let base: u32 = (i + 512) << 16;
        let _: Option<u32> = map.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::from(base), 22).unwrap()),
            1_000 + i,
        );
        let _: Option<u32> = map.insert(
            IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::from(base | 0x0400), 22).unwrap()),
            2_000 + i,
        );
    }
    for i in 0..16_000_u32 {
        let addr: Ipv4Addr = Ipv4Addr::from((i + 1_100) << 16);
        let _: Option<u32> = map.insert(IpCidr::V4(Ipv4Cidr::new(addr, 22).unwrap()), 10_000 + i);
    }
    let q_direct: u32 = u32::from(Ipv4Addr::new(1, 0, 5, 1));
    let q_inline: u32 = (1_100_u32 << 16) | 0x0109;
    let mut qs: Vec<u32> = Vec::with_capacity(144);
    for lane in 0..8usize {
        let mut blk: [u32; 8] = [q_direct; 8];
        blk[lane] = q_inline;
        qs.extend_from_slice(&blk);
    }
    for _ in 0..10usize {
        let mut blk_inv: [u32; 8] = [q_inline; 8];
        blk_inv[0] = q_direct;
        blk_inv[4] = q_direct;
        qs.extend_from_slice(&blk_inv);
    }
    let res: Vec<Option<&u32>> = map.lookup_v4_u32_batch(&qs);
    assert_eq!(res.len(), qs.len());
    for (idx, &raw) in qs.iter().enumerate() {
        assert_eq!(res[idx], map.get_v4(Ipv4Addr::from(raw)));
    }
}

#[test]
fn test_round78_coalesce_v4_radix_overlap_coverage() {
    let mut cidrs: Vec<IpCidr> = Vec::with_capacity(640);
    for i in 0..600u32 {
        let a: u8 = (i % 64) as u8;
        let b: u8 = ((i / 64) * 4) as u8;
        cidrs.push(IpCidr::V4(
            Ipv4Cidr::new(Ipv4Addr::new(a, b, 0, 0), 16).unwrap(),
        ));
    }
    cidrs.push(IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(0, 0, 0, 0), 14).unwrap(),
    ));
    cidrs.push(IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(0, 3, 0, 0), 15).unwrap(),
    ));
    let set: IpCidrSet = IpCidrSet::from_cidrs(&cidrs);
    assert!(set.contains_v4(Ipv4Addr::new(0, 2, 1, 1)));
    assert!(set.contains_v4(Ipv4Addr::new(0, 4, 1, 1)));
    assert!(set.v4_range_count() > 0);
}

#[test]
fn test_round83_coalesce_v6_radix_identical_and_overlap_coverage() {
    let mut same_start: Vec<IpCidr> = Vec::with_capacity(600);
    for i in 0..600_u32 {
        let pfx: u8 = if i == 100 {
            32
        } else if i % 2 == 0 {
            64
        } else {
            128
        };
        same_start.push(IpCidr::V6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), pfx).unwrap(),
        ));
    }
    let same_set: IpCidrSet = IpCidrSet::from_cidrs(&same_start);
    assert_eq!(same_set.v6_range_count(), 1);
    assert!(same_set.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0xffff, 0, 0, 0, 0, 1)));
    let mut spread: Vec<IpCidr> = Vec::with_capacity(620);
    spread.push(IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), 48).unwrap(),
    ));
    for i in 0..600_u16 {
        let seg2: u16 = i / 16;
        let seg3: u16 = (i % 16) * 2;
        spread.push(IpCidr::V6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, seg2, seg3, 0, 0, 0, 0), 64).unwrap(),
        ));
    }
    spread.push(IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0, 3, 0, 0, 0, 0), 64).unwrap(),
    ));
    let spread_set: IpCidrSet = IpCidrSet::from_cidrs(&spread);
    assert!(spread_set.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0, 3, 0, 0, 0, 1)));
    assert!(spread_set.v6_range_count() > 0);
}

#[test]
fn test_round86_coalesce_v4_identical_start_coverage() {
    let mut same_start: Vec<IpCidr> = Vec::with_capacity(600);
    for i in 0..600_u32 {
        let pfx: u8 = if i == 100 {
            16
        } else if i % 2 == 0 {
            24
        } else {
            32
        };
        same_start.push(IpCidr::V4(
            Ipv4Cidr::new(Ipv4Addr::new(10, 0, 0, 0), pfx).unwrap(),
        ));
    }
    let set: IpCidrSet = IpCidrSet::from_cidrs(&same_start);
    assert_eq!(set.v4_range_count(), 1);
    assert!(set.contains_v4(Ipv4Addr::new(10, 0, 255, 254)));
    assert!(!set.contains_v4(Ipv4Addr::new(10, 1, 0, 0)));
}

#[test]
fn test_round88_cidr_set_gallop_and_subtable_span_coverage() {
    let empty: IpCidrSet = IpCidrSet::new();
    let mut big_v4_cidrs: Vec<IpCidr> = Vec::with_capacity(128);
    for i in 0..128_u32 {
        let raw: u32 = (10_u32 << 24) | (i * 512);
        big_v4_cidrs.push(IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::from(raw), 24).unwrap()));
    }
    let small_v4_cidrs: Vec<IpCidr> = vec![
        IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 0, 0, 0), 24).unwrap()),
        IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 0, 200, 0), 24).unwrap()),
        IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 0, 240, 0), 24).unwrap()),
        IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(10, 200, 0, 0), 24).unwrap()),
    ];
    let big_v4: IpCidrSet = IpCidrSet::from_cidrs(&big_v4_cidrs);
    let small_v4: IpCidrSet = IpCidrSet::from_cidrs(&small_v4_cidrs);
    assert!(empty.intersect(&big_v4).is_empty());
    assert!(big_v4.intersect(&empty).is_empty());
    assert!(empty.difference(&big_v4).is_empty());
    assert_eq!(big_v4.difference(&empty), big_v4);
    let inter_ab: IpCidrSet = big_v4.intersect(&small_v4);
    let inter_ba: IpCidrSet = small_v4.intersect(&big_v4);
    assert_eq!(inter_ab, inter_ba);
    assert_eq!(inter_ab.v4_range_count(), 3);
    let diff_big: IpCidrSet = big_v4.difference(&small_v4);
    let diff_small: IpCidrSet = small_v4.difference(&big_v4);
    assert_eq!(diff_big.v4_range_count(), 125);
    assert_eq!(diff_small.v4_range_count(), 1);
    assert!(diff_small.contains_v4(Ipv4Addr::new(10, 200, 0, 1)));
    let half_v4: IpCidrSet = IpCidrSet::from_cidrs(&[IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(10, 0, 0, 0), 25).unwrap(),
    )]);
    let full_v4: IpCidrSet = IpCidrSet::from_cidrs(&[IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(10, 0, 0, 0), 24).unwrap(),
    )]);
    assert_eq!(half_v4.intersect(&full_v4), half_v4);
    let rem_v4: IpCidrSet = full_v4.difference(&half_v4);
    assert!(rem_v4.contains_v4(Ipv4Addr::new(10, 0, 0, 128)));
    assert!(!rem_v4.contains_v4(Ipv4Addr::new(10, 0, 0, 127)));
    let mut big_v6_cidrs: Vec<IpCidr> = Vec::with_capacity(64);
    for i in 0..64_u16 {
        big_v6_cidrs.push(IpCidr::V6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, i * 4, 0, 0, 0, 0, 0), 48).unwrap(),
        ));
    }
    let small_v6_cidrs: Vec<IpCidr> = vec![
        IpCidr::V6(Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 40, 0, 0, 0, 0, 0), 48).unwrap()),
        IpCidr::V6(Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 200, 0, 0, 0, 0, 0), 48).unwrap()),
        IpCidr::V6(Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db9, 0, 0, 0, 0, 0, 0), 48).unwrap()),
    ];
    let big_v6: IpCidrSet = IpCidrSet::from_cidrs(&big_v6_cidrs);
    let small_v6: IpCidrSet = IpCidrSet::from_cidrs(&small_v6_cidrs);
    assert!(empty.difference(&big_v6).is_empty());
    assert_eq!(big_v6.difference(&empty), big_v6);
    assert_eq!(big_v6.intersect(&small_v6).v6_range_count(), 2);
    assert_eq!(small_v6.difference(&big_v6).v6_range_count(), 1);
    assert_eq!(big_v6.difference(&small_v6).v6_range_count(), 62);
    let half_v6: IpCidrSet = IpCidrSet::from_cidrs(&[IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), 49).unwrap(),
    )]);
    let full_v6: IpCidrSet = IpCidrSet::from_cidrs(&[IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), 48).unwrap(),
    )]);
    assert_eq!(half_v6.intersect(&full_v6), half_v6);
    let rem_v6: IpCidrSet = full_v6.difference(&half_v6);
    assert!(rem_v6.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0x8000, 0, 0, 0, 1)));
    assert!(!rem_v6.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1)));
    let mut partial_v4: Vec<IpCidr> = Vec::with_capacity(48);
    partial_v4.push(IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(10, 0, 0, 0), 14).unwrap(),
    ));
    partial_v4.push(IpCidr::V4(
        Ipv4Cidr::new(Ipv4Addr::new(10, 4, 0, 0), 24).unwrap(),
    ));
    for i in 5..45_u8 {
        partial_v4.push(IpCidr::V4(
            Ipv4Cidr::new(Ipv4Addr::new(10, i * 2, 0, 0), 24).unwrap(),
        ));
    }
    let partial_v4_set: IpCidrSet = IpCidrSet::from_cidrs(&partial_v4);
    assert!(partial_v4_set.contains_v4(Ipv4Addr::new(10, 4, 0, 128)));
    assert!(!partial_v4_set.contains_v4(Ipv4Addr::new(10, 4, 1, 0)));
    let mut partial_v6_fast: Vec<IpCidr> = Vec::with_capacity(40);
    partial_v6_fast.push(IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), 40).unwrap(),
    ));
    partial_v6_fast.push(IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0x0100, 0, 0, 0, 0, 0), 64).unwrap(),
    ));
    for i in 2..36_u16 {
        partial_v6_fast.push(IpCidr::V6(
            Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, i * 0x0200, 0, 0, 0, 0, 0), 64).unwrap(),
        ));
    }
    let partial_v6_fast_set: IpCidrSet = IpCidrSet::from_cidrs(&partial_v6_fast);
    assert!(partial_v6_fast_set.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0x0100, 0, 0, 0, 0, 1)));
    assert!(!partial_v6_fast_set.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0x0100, 1, 0, 0, 0, 1)));
    let mut partial_v6_gen: Vec<IpCidr> = Vec::with_capacity(48);
    partial_v6_gen.push(IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 0), 37).unwrap(),
    ));
    partial_v6_gen.push(IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0x0800, 0, 0, 0, 0, 0), 120).unwrap(),
    ));
    for i in 5..45_u16 {
        partial_v6_gen.push(IpCidr::V6(
            Ipv6Cidr::new(
                Ipv6Addr::new(0x2001, 0x0db8, i * 0x0200, 0, 0, 0, 0, 1),
                128,
            )
            .unwrap(),
        ));
    }
    let partial_v6_gen_set: IpCidrSet = IpCidrSet::from_cidrs(&partial_v6_gen);
    assert!(partial_v6_gen_set.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0x0800, 0, 0, 0, 0, 5)));
    assert!(!partial_v6_gen_set.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0x0800, 0, 0, 0, 1, 0)));
    partial_v6_gen.push(IpCidr::V6(
        Ipv6Cidr::new(Ipv6Addr::new(0x2001, 0x0db8, 0x7fff, 0, 0, 0, 0, 1), 128).unwrap(),
    ));
    let full_end_v6_gen_set: IpCidrSet = IpCidrSet::from_cidrs(&partial_v6_gen);
    assert!(full_end_v6_gen_set.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0x7fff, 0, 0, 0, 0, 1)));
}

#[test]
fn test_round92_union_galloping_and_coalescing_edge_cases() {
    let empty: IpCidrSet = IpCidrSet::new();
    let a_v4: IpCidrSet = IpCidrSet::parse_list([
        "10.0.0.0/24",
        "10.0.2.0/24",
        "10.0.4.0/24",
        "10.0.6.0/24",
        "10.0.8.0/24",
        "10.0.10.0/24",
        "10.0.20.0/22",
        "10.0.30.0/24",
        "10.0.40.0/24",
        "10.0.42.0/24",
    ])
    .unwrap();
    let b_v4: IpCidrSet = IpCidrSet::parse_list([
        "10.0.1.0/24",
        "10.0.10.0/25",
        "10.0.11.0/24",
        "10.0.13.0/24",
        "10.0.15.0/24",
        "10.0.17.0/24",
        "10.0.19.0/24",
        "10.0.21.0/24",
        "10.0.24.0/24",
        "10.0.30.0/23",
        "10.0.32.0/24",
        "10.0.41.0/24",
        "10.0.50.0/24",
        "10.0.52.0/24",
    ])
    .unwrap();
    assert_eq!(empty.union(&a_v4), a_v4);
    assert_eq!(a_v4.union(&empty), a_v4);
    let u_ab_v4: IpCidrSet = a_v4.union(&b_v4);
    let u_ba_v4: IpCidrSet = b_v4.union(&a_v4);
    assert_eq!(u_ab_v4, u_ba_v4);
    assert!(u_ab_v4.contains_v4(Ipv4Addr::new(10, 0, 1, 5)));
    assert!(u_ab_v4.contains_v4(Ipv4Addr::new(10, 0, 22, 5)));
    assert!(u_ab_v4.contains_v4(Ipv4Addr::new(10, 0, 41, 5)));
    assert!(u_ab_v4.contains_v4(Ipv4Addr::new(10, 0, 52, 5)));
    assert!(!u_ab_v4.contains_v4(Ipv4Addr::new(10, 0, 51, 5)));
    let low_v4: IpCidrSet = IpCidrSet::parse_list(["10.0.0.0/24", "10.0.2.0/24"]).unwrap();
    let high_v4: IpCidrSet = IpCidrSet::parse_list(["10.0.10.0/24", "10.0.12.0/24"]).unwrap();
    assert_eq!(low_v4.union(&high_v4), high_v4.union(&low_v4));
    let wide_v4: IpCidrSet = IpCidrSet::parse_list(["10.0.0.0/20"]).unwrap();
    let inside_v4: IpCidrSet = IpCidrSet::parse_list(["10.0.2.0/24", "10.0.4.0/24"]).unwrap();
    assert_eq!(wide_v4.union(&inside_v4), wide_v4);
    assert_eq!(inside_v4.union(&wide_v4), wide_v4);
    let touch_a_v4: IpCidrSet = IpCidrSet::parse_list(["10.0.0.0/24", "10.0.10.0/24"]).unwrap();
    let touch_b_v4: IpCidrSet = IpCidrSet::parse_list(["10.0.11.0/24"]).unwrap();
    assert_eq!(touch_a_v4.union(&touch_b_v4).v4_range_count(), 2);
    assert_eq!(touch_b_v4.union(&touch_a_v4).v4_range_count(), 2);
    let gap_a_v4: IpCidrSet =
        IpCidrSet::parse_list(["10.0.0.0/24", "10.0.2.0/24", "10.0.20.0/24"]).unwrap();
    let gap_b_v4: IpCidrSet = IpCidrSet::parse_list(["10.0.10.0/24"]).unwrap();
    assert_eq!(gap_a_v4.union(&gap_b_v4).v4_range_count(), 4);
    assert_eq!(gap_b_v4.union(&gap_a_v4).v4_range_count(), 4);
    let a_v6: IpCidrSet = IpCidrSet::parse_list([
        "2001:db8:0:0::/64",
        "2001:db8:0:2::/64",
        "2001:db8:0:4::/64",
        "2001:db8:0:6::/64",
        "2001:db8:0:8::/64",
        "2001:db8:0:a::/64",
        "2001:db8:0:14::/62",
        "2001:db8:0:20::/64",
        "2001:db8:0:28::/64",
        "2001:db8:0:2a::/64",
    ])
    .unwrap();
    let b_v6: IpCidrSet = IpCidrSet::parse_list([
        "2001:db8:0:1::/64",
        "2001:db8:0:a::/65",
        "2001:db8:0:b::/64",
        "2001:db8:0:d::/64",
        "2001:db8:0:f::/64",
        "2001:db8:0:11::/64",
        "2001:db8:0:13::/64",
        "2001:db8:0:15::/64",
        "2001:db8:0:18::/64",
        "2001:db8:0:20::/63",
        "2001:db8:0:22::/64",
        "2001:db8:0:29::/64",
        "2001:db8:0:32::/64",
        "2001:db8:0:34::/64",
    ])
    .unwrap();
    assert_eq!(empty.union(&a_v6), a_v6);
    assert_eq!(a_v6.union(&empty), a_v6);
    let u_ab_v6: IpCidrSet = a_v6.union(&b_v6);
    let u_ba_v6: IpCidrSet = b_v6.union(&a_v6);
    assert_eq!(u_ab_v6, u_ba_v6);
    assert!(u_ab_v6.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0, 1, 0, 0, 0, 1)));
    assert!(u_ab_v6.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0x34, 0, 0, 0, 1)));
    assert!(!u_ab_v6.contains_v6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0x33, 0, 0, 0, 1)));
    let low_v6: IpCidrSet =
        IpCidrSet::parse_list(["2001:db8:0:0::/64", "2001:db8:0:2::/64"]).unwrap();
    let high_v6: IpCidrSet =
        IpCidrSet::parse_list(["2001:db8:0:10::/64", "2001:db8:0:12::/64"]).unwrap();
    assert_eq!(low_v6.union(&high_v6), high_v6.union(&low_v6));
    let wide_v6: IpCidrSet = IpCidrSet::parse_list(["2001:db8:0:0::/60"]).unwrap();
    let inside_v6: IpCidrSet =
        IpCidrSet::parse_list(["2001:db8:0:2::/64", "2001:db8:0:4::/64"]).unwrap();
    assert_eq!(wide_v6.union(&inside_v6), wide_v6);
    assert_eq!(inside_v6.union(&wide_v6), wide_v6);
    let touch_a_v6: IpCidrSet =
        IpCidrSet::parse_list(["2001:db8:0:0::/64", "2001:db8:0:10::/64"]).unwrap();
    let touch_b_v6: IpCidrSet = IpCidrSet::parse_list(["2001:db8:0:11::/64"]).unwrap();
    assert_eq!(touch_a_v6.union(&touch_b_v6).v6_range_count(), 2);
    assert_eq!(touch_b_v6.union(&touch_a_v6).v6_range_count(), 2);
    let gap_a_v6: IpCidrSet = IpCidrSet::parse_list([
        "2001:db8:0:0::/64",
        "2001:db8:0:2::/64",
        "2001:db8:0:20::/64",
    ])
    .unwrap();
    let gap_b_v6: IpCidrSet = IpCidrSet::parse_list(["2001:db8:0:10::/64"]).unwrap();
    assert_eq!(gap_a_v6.union(&gap_b_v6).v6_range_count(), 4);
    assert_eq!(gap_b_v6.union(&gap_a_v6).v6_range_count(), 4);
}

#[test]
fn test_round94_overlaps_cidr_v6_fast_table_and_buckets_coverage() {
    let empty: IpCidrSet = IpCidrSet::new();
    assert!(!empty.overlaps_cidr(IpCidr::parse("2001:db8::/64").unwrap()));
    let any_v6: IpCidrSet = IpCidrSet::parse_list(["::/0"]).unwrap();
    assert!(any_v6.overlaps_cidr(IpCidr::parse("2001:db8::/64").unwrap()));
    let fast_cidrs: Vec<IpCidr> = vec![
        IpCidr::parse("2001:db8:0:0::/64").unwrap(),
        IpCidr::parse("2001:db8:0:2::/64").unwrap(),
        IpCidr::parse("2001:db8:0:4::/64").unwrap(),
        IpCidr::parse("2001:db8:0:10::/64").unwrap(),
        IpCidr::parse("2001:db8:0:12::/64").unwrap(),
        IpCidr::parse("2001:db8:0:100::/64").unwrap(),
        IpCidr::parse("2001:db8:0:200::/64").unwrap(),
    ];
    let fast_set: IpCidrSet = IpCidrSet::from_cidrs(&fast_cidrs);
    assert!(fast_set.overlaps_cidr(IpCidr::parse("2000::/4").unwrap()));
    assert!(!fast_set.overlaps_cidr(IpCidr::parse("2001:db9::/64").unwrap()));
    assert!(fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:0::/56").unwrap()));
    assert!(!fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:80::/64").unwrap()));
    assert!(fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:100::/64").unwrap()));
    assert!(!fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:101::/64").unwrap()));
    assert!(fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:2::/64").unwrap()));
    assert!(fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:1::/63").unwrap()));
    assert!(!fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:3::/64").unwrap()));
    let mut dense_fast: Vec<IpCidr> = vec![
        IpCidr::parse("2001:db8:0:10::/64").unwrap(),
        IpCidr::parse("2001:db8:0:13::/64").unwrap(),
        IpCidr::parse("2001:db8:0:20::/64").unwrap(),
    ];
    for i in 0u16..40 {
        dense_fast.push(
            IpCidr::parse(&format!("2001:db8:{:x}:{:x}::/64", i / 8 + 1, (i % 8) * 2)).unwrap(),
        );
    }
    dense_fast.push(IpCidr::parse("2001:db8:8000:0::/64").unwrap());
    let dense_fast_set: IpCidrSet = IpCidrSet::from_cidrs(&dense_fast);
    assert!(!dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:1::/64").unwrap()));
    assert!(!dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:11::/64").unwrap()));
    assert!(dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:12::/63").unwrap()));
    assert!(dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:20::/64").unwrap()));
    assert!(!dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:0:30::/64").unwrap()));
    assert!(dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:1:2::/64").unwrap()));
    assert!(dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:1:1::/63").unwrap()));
    assert!(!dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:1:3::/64").unwrap()));
    assert!(dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:8000:0::/64").unwrap()));
    assert!(!dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:8000:1::/64").unwrap()));
    assert!(!dense_fast_set.overlaps_cidr(IpCidr::parse("2001:db8:7fff:ffff::/64").unwrap()));
    let mut multi_cidrs: Vec<IpCidr> = vec![
        IpCidr::parse("2000::/8").unwrap(),
        IpCidr::parse("2200:0:0:0:0:0:0:10/128").unwrap(),
        IpCidr::parse("2200:0:0:0:0:0:0:20/128").unwrap(),
    ];
    for i in 0u16..80 {
        multi_cidrs.push(IpCidr::parse(&format!("2400:db8:{:x}::/48", i * 4)).unwrap());
    }
    multi_cidrs.push(IpCidr::parse("2400:db8:200::/40").unwrap());
    let multi_set: IpCidrSet = IpCidrSet::from_cidrs(&multi_cidrs);
    assert!(!multi_set.overlaps_cidr(IpCidr::parse("0000::/4").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("::/1").unwrap()));
    assert!(!multi_set.overlaps_cidr(IpCidr::parse("3000::/32").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("2000:1234::/32").unwrap()));
    assert!(!multi_set.overlaps_cidr(IpCidr::parse("2200::1/128").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("2200::10/128").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("2200::18/124").unwrap()));
    assert!(!multi_set.overlaps_cidr(IpCidr::parse("2200::15/128").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("2400::/16").unwrap()));
    assert!(!multi_set.overlaps_cidr(IpCidr::parse("2400:0fff::/32").unwrap()));
    assert!(!multi_set.overlaps_cidr(IpCidr::parse("2400:0fff::/40").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("2400:db8::/32").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("2400:db8::/38").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("2400:db8:4::/48").unwrap()));
    assert!(!multi_set.overlaps_cidr(IpCidr::parse("2400:db8:5::/48").unwrap()));
    assert!(multi_set.overlaps_cidr(IpCidr::parse("2400:db8:201::/48").unwrap()));
    assert!(!multi_set.overlaps_cidr(IpCidr::parse("2400:db8:3f0::/48").unwrap()));
    let tiny_v6: IpCidrSet = IpCidrSet::parse_list(["2001:db8::/64", "3001:db8::/64"]).unwrap();
    assert!(!tiny_v6.overlaps_cidr(IpCidr::parse("1000::/64").unwrap()));
    assert!(tiny_v6.overlaps_cidr(IpCidr::parse("2001:db8::/64").unwrap()));
    assert!(!tiny_v6.overlaps_cidr(IpCidr::parse("2500::/64").unwrap()));
}

#[test]
fn test_round97_ipv6_flat_l48_direct_table_parity_and_edges() {
    fn add_route(m: &mut IpCidrMap<u32>, rs: &mut Vec<(Ipv6Cidr, u32)>, s: &str, v: u32) {
        let c: Ipv6Cidr = Ipv6Cidr::parse(s).unwrap();
        let _: Option<u32> = m.insert(IpCidr::V6(c), v);
        rs.push((c, v));
    }
    fn brute_lpm(rs: &[(Ipv6Cidr, u32)], addr: Ipv6Addr) -> Option<u32> {
        let mut best: Option<(u8, u32)> = None;
        for &(c, v) in rs {
            if c.contains(addr) {
                let p: u8 = c.get_prefix_len();
                if best.is_none_or(|(bp, _): (u8, u32)| p >= bp) {
                    best = Some((p, v));
                }
            }
        }
        best.map(|(_, v): (u8, u32)| v)
    }
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    let mut routes: Vec<(Ipv6Cidr, u32)> = Vec::new();
    add_route(&mut map, &mut routes, "2001:db8::/32", 1);
    for nib in 0u16..10 {
        let pfx: u8 = if nib < 3 {
            40
        } else if nib < 6 {
            44
        } else {
            48
        };
        let s: String = format!("2001:db8:{:x}000::/{pfx}", nib);
        add_route(&mut map, &mut routes, &s, 10 + u32::from(nib));
    }
    add_route(&mut map, &mut routes, "2001:db8:1234:8000::/52", 101);
    add_route(&mut map, &mut routes, "2001:db8:2345:1000::/52", 102);
    add_route(&mut map, &mut routes, "2001:db8:2345:2000::/52", 103);
    add_route(&mut map, &mut routes, "2001:db8:2345:3000::/52", 104);
    for sub in 0u16..6 {
        let s: String = format!("2001:db8:3456:{:x}000::/52", sub);
        add_route(&mut map, &mut routes, &s, 200 + u32::from(sub));
    }
    add_route(&mut map, &mut routes, "2001:db8:4567:0:1:2::/96", 301);
    add_route(&mut map, &mut routes, "2001:db8:5678:1::/64", 302);
    add_route(&mut map, &mut routes, "2001:db8:5678::/48", 303);
    let mut queries: Vec<Ipv6Addr> = Vec::new();
    for nib in 0u16..12 {
        queries.push(format!("2001:db8:{:x}000::1", nib).parse().unwrap());
        queries.push(format!("2001:db8:{:x}001::1", nib).parse().unwrap());
    }
    for addr_s in [
        "2001:db8:1234:8000::1",
        "2001:db8:1234:9000::1",
        "2001:db8:2345:1000::1",
        "2001:db8:2345:2000::1",
        "2001:db8:2345:3000::1",
        "2001:db8:2345:9000::1",
        "2001:db8:3456:0::1",
        "2001:db8:3456:5000::1",
        "2001:db8:3456:f000::1",
        "2001:db8:4567:0:1:2::5",
        "2001:db8:4567:0:1:3::5",
        "2001:db8:5678:1::9",
        "2001:db8:5678:2::9",
        "2001:db9::1",
        "2002::1",
        "fe80::1",
    ] {
        queries.push(addr_s.parse().unwrap());
    }
    while queries.len() < 72 {
        let idx: usize = queries.len();
        queries.push(
            format!("2001:db8:{:04x}:{:04x}::1", (idx * 37) & 0xFFFF, idx)
                .parse()
                .unwrap(),
        );
    }
    let mut batch_out: Vec<Option<&u32>> = Vec::new();
    map.lookup_v6_batch_into(&queries, &mut batch_out);
    assert_eq!(batch_out.len(), queries.len());
    for (idx, &q) in queries.iter().enumerate() {
        let exp: Option<u32> = brute_lpm(&routes, q);
        assert_eq!(map.get_v6(q).copied(), exp);
        assert_eq!(batch_out[idx].copied(), exp);
    }
    let mut inline_batch: Vec<Ipv6Addr> = Vec::with_capacity(44);
    for i in 0..44usize {
        let s: &str = if i & 1 == 0 {
            "2001:db8:1234:8000::1"
        } else {
            "2001:db8:5678:1::9"
        };
        inline_batch.push(s.parse().unwrap());
    }
    map.lookup_v6_batch_into(&inline_batch, &mut batch_out);
    for (idx, &q) in inline_batch.iter().enumerate() {
        assert_eq!(batch_out[idx].copied(), brute_lpm(&routes, q));
    }
    let mut leaf_batch: Vec<Ipv6Addr> = Vec::with_capacity(44);
    for i in 0..44usize {
        let s: &str = match i % 4 {
            0 => "2001:db8:2345:1000::1",
            1 => "2001:db8:3456:2000::1",
            2 => "2001:db8:1234:8000::1",
            _ => "2001:db8:6000::1",
        };
        leaf_batch.push(s.parse().unwrap());
    }
    map.lookup_v6_batch_into(&leaf_batch, &mut batch_out);
    for (idx, &q) in leaf_batch.iter().enumerate() {
        assert_eq!(batch_out[idx].copied(), brute_lpm(&routes, q));
    }
    assert_eq!(
        map.remove(IpCidr::parse("2001:db8:1234:8000::/52").unwrap()),
        Some(101)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:db8:2345:1000::/52").unwrap()),
        Some(102)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:db8:5678:1::/64").unwrap()),
        Some(302)
    );
    assert_eq!(
        map.remove(IpCidr::parse("2001:db8:5678::/48").unwrap()),
        Some(303)
    );
    for nib in 0u16..10 {
        let pfx: u8 = if nib < 3 {
            40
        } else if nib < 6 {
            44
        } else {
            48
        };
        let s: String = format!("2001:db8:{:x}000::/{pfx}", nib);
        assert!(map.remove(IpCidr::parse(&s).unwrap()).is_some());
    }
    for nib in 0u16..6 {
        let s: String = format!("2001:db8:{:x}000::/48", nib);
        let _: Option<u32> = map.insert(IpCidr::parse(&s).unwrap(), 400 + u32::from(nib));
    }
    assert_eq!(map.get_v6("2001:db8:0::1".parse().unwrap()), Some(&400));
    let mut flat32_map: IpCidrMap<u32> = IpCidrMap::new();
    for b2 in 0u16..18 {
        for b3_idx in 0u16..5 {
            let b3: u16 = b3_idx * 0x10;
            let s: String = format!("2001:{:02x}{:02x}::/32", b2, b3);
            let _: Option<u32> = flat32_map.insert(
                IpCidr::parse(&s).unwrap(),
                1000 + u32::from(b2) * 8 + u32::from(b3_idx),
            );
        }
    }
    for nib in 0u16..6 {
        let s: String = format!("2001:0000:{:x}000::/48", nib);
        let _: Option<u32> = flat32_map.insert(IpCidr::parse(&s).unwrap(), 2000 + u32::from(nib));
    }
    let _: Option<u32> = flat32_map.insert(IpCidr::parse("2001:0000:6000::/48").unwrap(), 2006);
    let _: Option<u32> =
        flat32_map.insert(IpCidr::parse("2001:0000:0001:8000::/52").unwrap(), 2100);
    let _: Option<u32> =
        flat32_map.insert(IpCidr::parse("2001:0000:0002:1000::/52").unwrap(), 2101);
    let _: Option<u32> =
        flat32_map.insert(IpCidr::parse("2001:0000:0002:2000::/52").unwrap(), 2102);
    let _: Option<u32> =
        flat32_map.insert(IpCidr::parse("2001:0000:0002:3000::/52").unwrap(), 2103);
    let mut flat32_q: Vec<Ipv6Addr> = Vec::with_capacity(48);
    for i in 0..48usize {
        let s: &str = match i % 5 {
            0 => "2001:0000:0000::1",
            1 => "2001:0000:0001:8000::1",
            2 => "2001:0000:0002:2000::1",
            3 => "2001:0000:9999::1",
            _ => "2001:0100::1",
        };
        flat32_q.push(s.parse().unwrap());
    }
    let mut flat32_out: Vec<Option<&u32>> = Vec::new();
    flat32_map.lookup_v6_batch_into(&flat32_q, &mut flat32_out);
    for (idx, &q) in flat32_q.iter().enumerate() {
        assert_eq!(flat32_out[idx], flat32_map.get_v6(q));
    }
    assert_eq!(
        flat32_map.get_v6("2001:0000:0000::1".parse().unwrap()),
        Some(&2000)
    );
    assert_eq!(
        flat32_map.get_v6("2001:0000:0001:8000::1".parse().unwrap()),
        Some(&2100)
    );
    assert_eq!(
        flat32_map.get_v6("2001:0000:0002:2000::1".parse().unwrap()),
        Some(&2102)
    );
    let mut l3_map: IpCidrMap<u32> = IpCidrMap::new();
    let _: Option<u32> = l3_map.insert(IpCidr::parse("2002:1000::/32").unwrap(), 2);
    for b3_idx in 0u16..5 {
        let b3: u16 = b3_idx * 0x10;
        let s: String = format!("2002:01{:02x}::/32", b3);
        let _: Option<u32> = l3_map.insert(IpCidr::parse(&s).unwrap(), 10 + u32::from(b3_idx));
    }
    for nib in 0u16..6 {
        let s: String = format!("2002:0100:{:x}000::/48", nib);
        let _: Option<u32> = l3_map.insert(IpCidr::parse(&s).unwrap(), 50 + u32::from(nib));
    }
    let _: Option<u32> = l3_map.insert(IpCidr::parse("2002:0100:6000::/48").unwrap(), 56);
    assert_eq!(
        l3_map.get_v6("2002:0100:6000::1".parse().unwrap()),
        Some(&56)
    );
    let mut clean_map: IpCidrMap<u32> = IpCidrMap::new();
    for nib in 0u16..5 {
        let s: String = format!("2003:db8:{:x}000::/48", nib);
        let _: Option<u32> = clean_map.insert(IpCidr::parse(&s).unwrap(), u32::from(nib) + 1);
    }
    for nib in 0u16..5 {
        let s: String = format!("2003:db8:{:x}000::/48", nib);
        assert!(clean_map.remove(IpCidr::parse(&s).unwrap()).is_some());
    }
    assert!(clean_map.is_empty());
}

#[test]
fn test_round100_cidr_set_v6_general_two_level_prefetch_ring() {
    let mut cidrs: Vec<IpCidr> = vec![
        IpCidr::parse("2000::/16").unwrap(),
        IpCidr::parse("2001:db8::1/128").unwrap(),
        IpCidr::parse("2001:db8::9/128").unwrap(),
        IpCidr::parse("2003:1111:2222:3333::/64").unwrap(),
        IpCidr::parse("2003:1111:2222:4444::/64").unwrap(),
    ];
    for i in 0u32..320 {
        let hi: u16 = ((i >> 4) & 0x00FF) as u16;
        let lo: u16 = (i & 0x000F) as u16;
        let cidr_s: String = format!("2002:{hi:04x}:{lo:04x}::/48");
        cidrs.push(IpCidr::parse(&cidr_s).unwrap());
    }
    let set: IpCidrSet = IpCidrSet::from_cidrs(&cidrs);

    let query_strs: [&str; 24] = [
        "2000::1234",
        "2001:db8::1",
        "2001:db8::2",
        "2002:0000:0000::1",
        "2002:0000:00ff::1",
        "2002:0013:000f::abcd",
        "2002:ffff:0000::1",
        "2003:1111:2222:3333::5",
        "2003:1111:2222:5555::5",
        "2004::1",
        "2000:abcd::1",
        "2001:db8::9",
        "2001:db8::a",
        "2002:0005:0007::1",
        "2002:0005:00ff::1",
        "2002:0010:0003::99",
        "2002:0020:0000::1",
        "2003:1111:2222:4444::1",
        "2003:9999::1",
        "2005::1",
        "2000:ffff::1",
        "2002:000a:000a::1",
        "2002:000a:00ff::1",
        "2006::1",
    ];
    let queries: Vec<u128> = query_strs
        .iter()
        .map(|s: &&str| u128::from(s.parse::<Ipv6Addr>().unwrap()))
        .collect();
    let mut out_short: Vec<bool> = Vec::new();
    set.contains_v6_u128_batch_into(&queries[..5], &mut out_short);
    assert_eq!(out_short.len(), 5);
    for (idx, &q) in queries[..5].iter().enumerate() {
        assert_eq!(out_short[idx], set.contains_v6(Ipv6Addr::from(q)));
    }
    let mut out_full: Vec<bool> = Vec::new();
    set.contains_v6_u128_batch_into(&queries, &mut out_full);
    assert_eq!(out_full.len(), queries.len());
    for (idx, &q) in queries.iter().enumerate() {
        assert_eq!(out_full[idx], set.contains_v6(Ipv6Addr::from(q)));
    }
}
