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
    println!(
        "[bench cidr-radix] parse_v4={parse_ns:.2}ns/op match_v4={match_v4_ns:.2}ns/op set_4096_lookup={set_ns:.2}ns/op"
    );
}
