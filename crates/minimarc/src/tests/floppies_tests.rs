use std::collections::HashMap;

use database::emu_file::FileSource;
use release_io::amiga;

use super::*;

#[test]
fn a_release_has_as_many_disk_images_as_its_emulator_gets() {
    let dir = tempfile::tempdir().unwrap();
    for (count, name) in ["side1.d64", "side2.d64", "side3.d64"].into_iter().enumerate() {
        std::fs::write(dir.path().join(name), vec![0; 174848]).unwrap();
        let source = FileSource::Path(dir.path().to_owned());
        let (work, _, path) = download(source, Platform::C64, &HashMap::new(), None).unwrap();
        assert_eq!(disk_images(&work).unwrap().len(), count + 1);
        assert_eq!(path, dir.path());
    }
}

#[test]
fn a_floppy_loads_with_the_other_disks_of_its_game() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["game1.adf", "game2.adf", "game2.jpg", "eod.dd64"] {
        let mut data = name.as_bytes().to_vec();
        data.resize(174848, b' ');
        if name == "eod.dd64" {
            data = [data.clone(), vec![b' '; 174848]].concat();
        }
        std::fs::write(dir.path().join(name), data).unwrap();
    }
    let all = crate::disks::all(dir.path());
    for (base, core, images) in [
        ("game2", amiga::CORE_NAME_AMIBERRY, ["game1.adf", "game2.adf"]),
        ("eod", "vice_x64sc", ["eod.dd64", ""]),
    ] {
        let disk = all.iter().find(|disk| disk.base == base).unwrap();
        let file = crate::disks::with_images(&disk.file, &crate::disks::game_images(disk, all.iter()));
        let platform = Platform::of(&file);
        let (work, platform, _) = download(file.path.clone(), platform, &release_meta(&file, None), None).unwrap();
        assert_eq!(platform.info().core, core);
        let texts = disk_images(&work).unwrap().into_iter().map(|path| std::fs::read_to_string(path).unwrap());
        assert_eq!(texts.map(|text| text.trim().to_owned()).collect::<Vec<_>>(), images);
    }
}
