use super::*;

#[test]
fn test_ip_cidr_throughput_benchmark() {
    let iterations: usize = 500_000;
    let start_parse: Instant = Instant::now();
    let mut parse_acc: u32 = 0;
    let mut idx: usize = 0;
    while idx < iterations {
        let parsed: Ipv4Cidr = Ipv4Cidr::parse(black_box("192.168.42.17/24")).unwrap();
        parse_acc ^= parsed.get_network_u32();
        idx += 1;
    }
    let parse_ns: f64 = start_parse.elapsed().as_nanos() as f64 / iterations as f64;
    black_box(parse_acc);
    let cidr_v4: Ipv4Cidr = Ipv4Cidr::parse("10.0.0.0/8").unwrap();
    let start_match_v4: Instant = Instant::now();
    let mut match_v4_hits: usize = 0;
    let mut m_idx: u32 = 0;
    while (m_idx as usize) < iterations {
        let ip: Ipv4Addr = Ipv4Addr::from(black_box(0x0A00_0000u32 | m_idx));
        if cidr_v4.contains(ip) {
            match_v4_hits += 1;
        }
        m_idx += 1;
    }
    let match_v4_ns: f64 = start_match_v4.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(match_v4_hits, iterations);
    let mut builder: IpCidrSetBuilder = IpCidrSet::builder();
    let mut b_idx: u32 = 0;
    while b_idx < 4096 {
        let o1: u8 = ((b_idx / 16) % 220 + 1) as u8;
        let o2: u8 = ((b_idx * 17) % 256) as u8;
        let o3: u8 = ((b_idx * 31) % 256) as u8;
        builder.insert_v4(Ipv4Cidr::new(Ipv4Addr::new(o1, o2, o3, 0), 24).unwrap());
        b_idx += 1;
    }
    let set: IpCidrSet = builder.build();
    let start_set: Instant = Instant::now();
    let mut set_hits: usize = 0;
    let mut s_idx: u32 = 0;
    while (s_idx as usize) < iterations {
        let ip: IpAddr = IpAddr::V4(Ipv4Addr::from(black_box(s_idx.wrapping_mul(2654435761))));
        if set.contains(ip) {
            set_hits += 1;
        }
        s_idx += 1;
    }
    let set_ns: f64 = start_set.elapsed().as_nanos() as f64 / iterations as f64;
    black_box(set_hits);
    let mut map: IpCidrMap<u32> = IpCidrMap::new();
    map.insert(IpCidr::parse("0.0.0.0/0").unwrap(), 0);
    let mut m4_idx: u32 = 0;
    while m4_idx < 4096 {
        let o1: u8 = ((m4_idx / 16) % 220 + 1) as u8;
        let o2: u8 = ((m4_idx * 17) % 256) as u8;
        let o3: u8 = ((m4_idx * 31) % 256) as u8;
        let plen: u8 = match m4_idx % 8 {
            0 => 8,
            1 => 12,
            2 => 16,
            3 => 20,
            4 => 22,
            5 => 24,
            6 => 28,
            _ => 32,
        };
        let cidr: IpCidr = IpCidr::V4(Ipv4Cidr::new(Ipv4Addr::new(o1, o2, o3, 0), plen).unwrap());
        let _: Option<u32> = map.insert(cidr, m4_idx + 1);
        m4_idx += 1;
    }
    let start_lpm4: Instant = Instant::now();
    let mut lpm4_acc: u64 = 0;
    let mut l4_idx: u32 = 0;
    while (l4_idx as usize) < iterations {
        let ip: Ipv4Addr = Ipv4Addr::from(black_box(l4_idx.wrapping_mul(2654435761)));
        if let Some(&val) = map.get_v4(ip) {
            lpm4_acc = lpm4_acc.wrapping_add(u64::from(val));
        }
        l4_idx += 1;
    }
    let lpm4_ns: f64 = start_lpm4.elapsed().as_nanos() as f64 / iterations as f64;
    black_box(lpm4_acc);
    let mut map6: IpCidrMap<u32> = IpCidrMap::new();
    map6.insert(IpCidr::parse("::/0").unwrap(), 0);
    let mut m6_idx: u32 = 0;
    while m6_idx < 2048 {
        let s0: u16 = 0x2000 | ((m6_idx % 32) as u16);
        let s1: u16 = (m6_idx.wrapping_mul(17) & 0xFFFF) as u16;
        let s2: u16 = (m6_idx.wrapping_mul(31) & 0xFFFF) as u16;
        let plen: u8 = match m6_idx % 6 {
            0 => 16,
            1 => 32,
            2 => 48,
            3 => 56,
            4 => 64,
            _ => 128,
        };
        let cidr: IpCidr =
            IpCidr::V6(Ipv6Cidr::new(Ipv6Addr::new(s0, s1, s2, 0, 0, 0, 0, 1), plen).unwrap());
        let _: Option<u32> = map6.insert(cidr, m6_idx + 1);
        m6_idx += 1;
    }
    let start_lpm6: Instant = Instant::now();
    let mut lpm6_acc: u64 = 0;
    let mut l6_idx: u32 = 0;
    while (l6_idx as usize) < iterations {
        let s0: u16 = 0x2000 | ((l6_idx % 32) as u16);
        let s1: u16 = (l6_idx.wrapping_mul(17) & 0xFFFF) as u16;
        let s2: u16 = (l6_idx.wrapping_mul(31) & 0xFFFF) as u16;
        let ip: Ipv6Addr = black_box(Ipv6Addr::new(s0, s1, s2, 0, 0, 0, 0, 1));
        if let Some(&val) = map6.get_v6(ip) {
            lpm6_acc = lpm6_acc.wrapping_add(u64::from(val));
        }
        l6_idx += 1;
    }
    let lpm6_ns: f64 = start_lpm6.elapsed().as_nanos() as f64 / iterations as f64;
    black_box(lpm6_acc);
    println!(
        "[bench cidr-radix] parse_v4={parse_ns:.2}ns/op match_v4={match_v4_ns:.2}ns/op set_4096_lookup={set_ns:.2}ns/op lpm_v4_4096={lpm4_ns:.2}ns/op lpm_v6_2048={lpm6_ns:.2}ns/op"
    );
}
