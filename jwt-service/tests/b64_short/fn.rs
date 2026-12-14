use super::*;

#[test]
fn b64url_encode_raw_handles_short_inputs_safely() {
    let sample_32: [u8; 32] = [0xABu8; 32];
    let mut out: [u8; 43] = [0u8; 43];
    unsafe {
        b64url_encode_raw(&sample_32, out.as_mut_ptr());
    }
    assert_eq!(out[0], b'q');
    assert_eq!(out[1], b'6');
    let mut out_short: [u8; 4] = [0u8; 4];
    unsafe {
        b64url_encode_raw(b"abc", out_short.as_mut_ptr());
    }
    assert_eq!(&out_short, b"YWJj");
}
