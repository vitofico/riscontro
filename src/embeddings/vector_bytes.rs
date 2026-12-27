pub(crate) fn unpack(bytes: &[u8]) -> Option<Vec<f32>> {
    if !(4..=16384).contains(&bytes.len()) || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let v: Vec<_> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| f32::from_le_bytes(*p))
        .collect();
    let square: f64 = v.iter().map(|x| f64::from(*x).powi(2)).sum();
    ((square - 1.0).abs() < 0.0001).then_some(v)
}

#[test]
fn golden_little_endian_score() {
    let a = unpack(&[0x9a, 0x99, 0x19, 0x3f, 0xcd, 0xcc, 0x4c, 0x3f]).unwrap();
    let b = unpack(&[0xcd, 0xcc, 0x4c, 0x3f, 0x9a, 0x99, 0x19, 0x3f]).unwrap();
    let score: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    assert!((score - 0.96).abs() < 1e-6);
    println!("{} golden score {score}", std::env::consts::ARCH);
}
