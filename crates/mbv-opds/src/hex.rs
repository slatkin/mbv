//! Lowercase hexadecimal text: the one encoding this crate names a digest or a
//! checksum in.

/// `bytes` as lowercase hexadecimal, two characters per byte.
pub(crate) fn hex(bytes: &[u8]) -> String {
    /// The hexadecimal digits, in nibble order.
    const DIGITS: [char; 16] = [
        '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
    ];
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)]);
        out.push(DIGITS[usize::from(byte & 0x0f)]);
    }
    out
}
