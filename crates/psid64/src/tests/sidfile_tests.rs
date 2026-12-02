use super::*;

fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/testdata/hvsc/MUSICIANS/T/Test/{name}.sid",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
}

#[test]
fn parses_rsid_with_embedded_load_address() {
    let sid = SidFile::parse(&fixture("Rsid")).unwrap();
    assert_eq!(sid.compatibility, Compatibility::R64);
    assert_eq!(sid.load_addr, 0x0900);
    assert_eq!(sid.init_addr, 0x0900);
    assert_eq!(sid.songs, 15);
    assert_eq!(sid.second_sid_address, 0x42);
    assert_eq!(sid.c64_data().len(), 2000);
    assert!(sid.uses_cia(1) && sid.uses_cia(15));
}

#[test]
fn psid_v1_defaults() {
    let sid = SidFile::parse(&fixture("V1")).unwrap();
    assert_eq!(sid.compatibility, Compatibility::Psid);
    assert_eq!(sid.load_addr, 0x1000);
    assert_eq!(sid.init_addr, 0x1000);
    assert_eq!(sid.clock, Clock::Unknown);
    assert_eq!(sid.name, b"<?>");
    assert_eq!(sid.released, b"\xe4\xf6\xfc");
}

#[test]
fn speed_bits_past_32_use_the_last_bit() {
    let mut data = fixture("Simple");
    data[14..16].copy_from_slice(&40u16.to_be_bytes());
    data[18..22].copy_from_slice(&0x8000_0001u32.to_be_bytes());
    let sid = SidFile::parse(&data).unwrap();
    assert!(sid.uses_cia(1));
    assert!(!sid.uses_cia(2));
    assert!(sid.uses_cia(32) && sid.uses_cia(40));
}

#[test]
fn rejects_bad_files() {
    let good = fixture("Simple");
    assert_eq!(
        SidFile::parse(b"PSI").err(),
        Some(SidError::UnrecognizedFormat)
    );
    assert_eq!(
        SidFile::parse(&good[..0x70]).err(),
        Some(SidError::Truncated)
    );
    let mut version = good.clone();
    version[5] = 9;
    assert_eq!(SidFile::parse(&version).err(), Some(SidError::UnknownPsid));
    let mut rsid = good.clone();
    rsid[..4].copy_from_slice(b"RSID");
    assert_eq!(SidFile::parse(&rsid).err(), Some(SidError::Invalid));
    let mut mus = good.clone();
    mus[0x77] |= 1;
    assert_eq!(SidFile::parse(&mus).err(), Some(SidError::Mus));
    let mut reloc = good.clone();
    reloc[0x78] = 0x0f;
    reloc[0x79] = 0x04;
    assert_eq!(SidFile::parse(&reloc).err(), Some(SidError::BadReloc));
    assert_eq!(
        SidFile::parse(&good[..0x7c]).err(),
        Some(SidError::Truncated)
    );
}

#[test]
fn md5_is_of_the_whole_file() {
    let data = fixture("Simple");
    let sid = SidFile::parse(&data).unwrap();
    let expected: String = Md5::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(sid.md5(), expected);
}
