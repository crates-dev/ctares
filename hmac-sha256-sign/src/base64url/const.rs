pub(crate) const B64URL_ENCODE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
pub(crate) const B64URL_DECODE: [u8; 256] = {
    let mut table: [u8; 256] = [0xff; 256];
    let mut i: usize = 0;
    while i < 64 {
        table[B64URL_ENCODE[i] as usize] = i as u8;
        i += 1;
    }
    table
};
