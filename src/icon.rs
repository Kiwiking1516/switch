// Program icons: the picture inside a Windows .exe, or inside the .exe a Start Menu shortcut points to.

use image::{ImageFormat, RgbaImage};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_EXE: u64 = 512 << 20;
const RT_ICON: usize = 3;
const RT_GROUP_ICON: usize = 14;

// Every offset below comes from a file we didn't write, so all reads are bounds-checked.
fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The resource tree of a .exe, and the address it is loaded at.
fn resources(pe: &[u8]) -> Option<(&[u8], usize)> {
    if pe.get(..2)? != b"MZ" {
        return None;
    }
    let nt = u32_at(pe, 0x3C)?;
    if pe.get(nt..nt + 4)? != b"PE\0\0" {
        return None;
    }
    let optional = nt + 24;
    let directories = match u16_at(pe, optional)? {
        0x10B => optional + 96,  // 32-bit
        0x20B => optional + 112, // 64-bit
        _ => return None,
    };
    let rva = u32_at(pe, directories + 16)?;
    let table = optional + u16_at(pe, nt + 20)?;
    (0..u16_at(pe, nt + 6)?).find_map(|i| {
        let section = table + 40 * i;
        let (va, size, raw) = (u32_at(pe, section + 12)?, u32_at(pe, section + 16)?, u32_at(pe, section + 20)?);
        let start = rva.checked_sub(va).filter(|off| *off < size)?;
        Some((pe.get(raw + start..(raw + size).min(pe.len()))?, rva))
    })
}

/// One resource directory: (id, offset).
fn entries(res: &[u8], at: usize) -> Vec<(usize, usize)> {
    let count = u16_at(res, at + 12).zip(u16_at(res, at + 14)).map_or(0, |(named, numbered)| named + numbered);
    (0..count).map_while(|i| Some((u32_at(res, at + 16 + 8 * i)?, u32_at(res, at + 20 + 8 * i)? & 0x7FFF_FFFF))).collect()
}

/// Resource number `id` of one kind (None = the first one), in its first language.
fn resource(res: &[u8], rva: usize, kind: usize, id: Option<usize>) -> Option<&[u8]> {
    let (_, names) = entries(res, 0).into_iter().find(|e| e.0 == kind)?;
    let (_, languages) = entries(res, names).into_iter().find(|e| id.is_none_or(|id| e.0 == id))?;
    let (_, leaf) = *entries(res, languages).first()?;
    let start = u32_at(res, leaf)?.checked_sub(rva)?;
    res.get(start..start.checked_add(u32_at(res, leaf + 4)?)?)
}

/// The biggest, most colourful picture of the first icon in a .exe (the one Windows shows).
fn from_exe(pe: &[u8]) -> Option<RgbaImage> {
    let (res, rva) = resources(pe)?;
    let group = resource(res, rva, RT_GROUP_ICON, None)?;
    let best = (0..u16_at(group, 4)?)
        .filter_map(|i| group.get(6 + 14 * i..20 + 14 * i))
        .max_by_key(|e| (if e[0] == 0 { 256 } else { u32::from(e[0]) }, u16::from_le_bytes([e[6], e[7]])))?;
    let picture = resource(res, rva, RT_ICON, Some(usize::from(u16::from_le_bytes([best[12], best[13]]))))?;
    if picture.starts_with(b"\x89PNG") {
        return Some(image::load_from_memory_with_format(picture, ImageFormat::Png).ok()?.into_rgba8());
    }
    // wrap the bitmap as a one-picture .ico file so the image library can read it
    let mut ico = vec![0, 0, 1, 0, 1, 0];
    ico.extend_from_slice(&best[..8]);
    ico.extend((picture.len() as u32).to_le_bytes());
    ico.extend(22u32.to_le_bytes());
    ico.extend_from_slice(picture);
    Some(image::load_from_memory_with_format(&ico, ImageFormat::Ico).ok()?.into_rgba8())
}

/// Where a Start Menu shortcut points, as a Windows path.
fn lnk_target(b: &[u8]) -> Option<String> {
    if u32_at(b, 0)? != 0x4C {
        return None;
    }
    let flags = u32_at(b, 0x14)?;
    let mut at = 0x4C;
    if flags & 1 != 0 {
        at += 2 + u16_at(b, at)?; // skip the item ID list
    }
    if flags & 2 == 0 || u32_at(b, at + 8)? & 1 == 0 {
        return None;
    }
    if u32_at(b, at + 4)? >= 0x24 {
        let wide: Vec<u16> = b.get(at.checked_add(u32_at(b, at + 28)?)?..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        return Some(String::from_utf16_lossy(&wide));
    }
    let narrow = b.get(at.checked_add(u32_at(b, at + 16)?)?..)?;
    Some(String::from_utf8_lossy(narrow.split(|c| *c == 0).next()?).into_owned())
}

/// The program file itself: what a Start Menu shortcut points to, or the .exe as it is.
pub fn program_file(program: &Path, drive_c: &Path) -> Option<PathBuf> {
    if !program.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
        return Some(program.to_path_buf());
    }
    let target = lnk_target(&fs::read(program).ok()?)?;
    let rest = target.strip_prefix("C:\\").or_else(|| target.strip_prefix("c:\\"))?;
    Some(rest.split('\\').filter(|part| *part != "..").fold(drive_c.to_path_buf(), |path, part| path.join(part)))
}

/// The icon of a program in a bottle. None = no picture to show.
pub fn load(program: &Path, drive_c: &Path) -> Option<RgbaImage> {
    let exe = program_file(program, drive_c)?;
    if fs::metadata(&exe).ok()?.len() > MAX_EXE {
        return None;
    }
    from_exe(&fs::read(exe).ok()?)
}

/// Part of `switch --self-test`: a made-up .exe and shortcut, then damaged ones.
pub fn self_test(tmp: &Path) {
    let le = |n: usize| (n as u32).to_le_bytes();
    // resources as (type, id, bytes), laid out the way a linker does it
    let fake_exe = |res: &[(usize, usize, Vec<u8>)]| {
        const VA: usize = 0x1000;
        let dir = |n: usize| {
            let mut d = vec![0u8; 16];
            d[14] = n as u8;
            d
        };
        let mut types: Vec<usize> = res.iter().map(|r| r.0).collect();
        types.dedup();
        let count = |t: usize| res.iter().filter(|r| r.0 == t).count();
        let root_len = 16 + 8 * types.len();
        let lang_at = root_len + types.iter().map(|t| 16 + 8 * count(*t)).sum::<usize>();
        let entry_at = lang_at + 24 * res.len();
        let mut out = dir(types.len());
        let mut at = root_len;
        for &t in &types {
            out.extend(le(t));
            out.extend(le(0x8000_0000 | at));
            at += 16 + 8 * count(t);
        }
        for &t in &types {
            out.extend(dir(count(t)));
            for (i, r) in res.iter().enumerate().filter(|(_, r)| r.0 == t) {
                out.extend(le(r.1));
                out.extend(le(0x8000_0000 | (lang_at + 24 * i)));
            }
        }
        for i in 0..res.len() {
            out.extend(dir(1));
            out.extend(le(1033));
            out.extend(le(entry_at + 16 * i));
        }
        let mut off = entry_at + 16 * res.len();
        for r in res {
            out.extend(le(VA + off));
            out.extend(le(r.2.len()));
            out.extend([0; 8]);
            off += r.2.len();
        }
        res.iter().for_each(|r| out.extend(&r.2));
        let mut pe = vec![0u8; 0x200];
        let mut put = |at: usize, bytes: &[u8]| pe[at..at + bytes.len()].copy_from_slice(bytes);
        put(0, b"MZ");
        put(0x3C, &le(0x40));
        put(0x40, b"PE\0\0");
        put(0x46, &[1, 0]); // one section
        put(0x54, &[0xE0, 0]); // size of the optional header
        put(0x58, &[0x0B, 0x01]); // 32-bit
        put(0x58 + 96 + 16, &le(VA)); // where the resources are
        put(0x138 + 12, &le(VA));
        put(0x138 + 16, &le(out.len()));
        put(0x138 + 20, &le(0x200));
        pe.extend(out);
        pe
    };
    let png = |size: u32, rgba: [u8; 4]| {
        let mut bytes = std::io::Cursor::new(vec![]);
        RgbaImage::from_pixel(size, size, image::Rgba(rgba)).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    };
    // group entry: width, height, colours, 0, planes, bits, byte count, icon id
    let entry = |size: u8, id: u16| [&[size, size, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0][..], &id.to_le_bytes()].concat();
    let group = [vec![0, 0, 1, 0, 2, 0], entry(1, 1), entry(2, 2)].concat();
    // an old-style (bitmap) icon: header, one blue pixel stored blue-green-red-alpha, one mask row
    let dib = [&le(40)[..], &le(1), &le(2), &[1, 0, 32, 0], &[0; 24], &[255, 0, 0, 255], &[0; 4]].concat();
    let exe = fake_exe(&[(3, 1, png(1, [0, 255, 0, 255])), (3, 2, png(2, [255, 0, 0, 255])), (14, 1, group)]);
    let old = fake_exe(&[(3, 7, dib), (14, 1, [vec![0, 0, 1, 0, 1, 0], entry(1, 7)].concat())]);

    let c = tmp.join("icons/drive_c");
    let game = c.join("Program Files/My Game");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("game.exe"), &exe).unwrap();
    std::fs::write(game.join("old.exe"), &old).unwrap();
    let got = load(&game.join("game.exe"), &c).expect("icon from .exe");
    assert_eq!((got.width(), got.get_pixel(0, 0).0), (2, [255, 0, 0, 255]), "the biggest picture wins");
    assert_eq!(load(&game.join("old.exe"), &c).expect("bitmap icon").get_pixel(0, 0).0, [0, 0, 255, 255]);

    // a Start Menu shortcut: header, "has link info" flag, then the link info with the target path
    let mut lnk = vec![0u8; 0x4C];
    lnk[0] = 0x4C;
    lnk[0x14] = 2;
    let path = b"C:\\Program Files\\My Game\\game.exe\0";
    for n in [0x1C + path.len(), 0x1C, 1, 0, 0x1C, 0, 0] {
        lnk.extend(le(n));
    }
    lnk.extend(path);
    let shortcut = c.join("My Game.lnk");
    std::fs::write(&shortcut, &lnk).unwrap();
    assert_eq!(load(&shortcut, &c).expect("icon through a shortcut").width(), 2);
    // "Browse Local Files" goes to the program, not to the Start Menu folder
    assert_eq!(program_file(&shortcut, &c), Some(game.join("game.exe")));
    assert_eq!(program_file(&game.join("old.exe"), &c), Some(game.join("old.exe")));

    // damaged files give no picture, and never a crash
    for (file, whole) in [(game.join("cut.exe"), &exe), (c.join("cut.lnk"), &lnk)] {
        for len in 0..whole.len() {
            std::fs::write(&file, &whole[..len]).unwrap();
            let _ = load(&file, &c);
        }
        for at in 0..whole.len() {
            let mut bad = whole.clone();
            bad[at] = 0xFF;
            std::fs::write(&file, &bad).unwrap();
            let _ = load(&file, &c);
        }
    }
}
