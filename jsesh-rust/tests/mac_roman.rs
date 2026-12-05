//! Faz 2 `io`: MacRoman decoding (no external crate).

use jsesh_rust::io::decode_mac_roman;

#[test]
fn decode_mac_roman_maps_ascii_and_high_bytes() {
    // 0x80 = Ä, 0xF0 = Apple logo U+F8FF, 0xE9 = È
    let bytes = [0x41, 0x80, 0xF0, 0xE9, 0x7E];
    assert_eq!(decode_mac_roman(&bytes), "A\u{00C4}\u{F8FF}\u{00C8}~");
    // 0xD2/0xD3 curly quotes
    assert_eq!(decode_mac_roman(&[0xD2, 0xD3]), "\u{201C}\u{201D}");
    // 0xCA non-breaking space
    assert_eq!(decode_mac_roman(&[0xCA]), "\u{00A0}");
}
