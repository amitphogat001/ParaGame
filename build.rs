fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    // The Rust GNU toolchain does not ship an import library for imm32.dll,
    // which the windowing library needs, so a copy lives in lib/.
    println!("cargo:rustc-link-search=native={root}/lib");
    println!("cargo:rerun-if-changed=lib");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    // The toolchain has no resource compiler either, so the exe's icon is written
    // here as an object file for the linker.
    let ico = std::fs::read(format!("{root}/assets/icon.ico")).unwrap();
    let object = format!("{out}/icon.o");
    std::fs::write(&object, icon_object(&ico)).unwrap();
    println!("cargo:rustc-link-arg-bins={object}");
}

fn put16(b: &mut Vec<u8>, v: u16) { b.extend(v.to_le_bytes()) }
fn put32(b: &mut Vec<u8>, v: usize) { b.extend((v as u32).to_le_bytes()) }

/// One level of the resource tree: (id, offset) pairs, where `below` marks another level.
fn directory(b: &mut Vec<u8>, entries: &[(usize, usize)], below: bool) {
    b.extend([0; 14]);
    put16(b, entries.len() as u16);
    for &(id, at) in entries {
        put32(b, id);
        put32(b, if below { at | 0x8000_0000 } else { at });
    }
}

/// Turns an .ico file into a 64-bit COFF object holding a single .rsrc section.
fn icon_object(ico: &[u8]) -> Vec<u8> {
    const ICON: usize = 3;
    const GROUP: usize = 14;
    const ENGLISH: usize = 1033;
    let u32_at = |i: usize| u32::from_le_bytes(ico[i..i + 4].try_into().unwrap()) as usize;
    let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;

    // The pictures, then the group record that lists them by id.
    let mut group = ico[..6].to_vec();
    let mut items: Vec<Vec<u8>> = vec![];
    for i in 0..n {
        let e = 6 + i * 16;
        group.extend(&ico[e..e + 12]);
        put16(&mut group, i as u16 + 1);
        items.push(ico[u32_at(e + 12)..u32_at(e + 12) + u32_at(e + 8)].to_vec());
    }
    items.push(group);

    // Sizes: a level is 16 bytes plus 8 per entry; a data record is 16 bytes.
    let icons = 16 + 2 * 8;
    let groups = icons + 16 + n * 8;
    let languages = groups + 16 + 8;
    let records = languages + (n + 1) * 24;
    let mut at = records + (n + 1) * 16;

    let mut s = vec![];
    directory(&mut s, &[(ICON, icons), (GROUP, groups)], true);
    directory(&mut s, &(0..n).map(|i| (i + 1, languages + i * 24)).collect::<Vec<_>>(), true);
    directory(&mut s, &[(1, languages + n * 24)], true);
    for i in 0..=n { directory(&mut s, &[(ENGLISH, records + i * 16)], false); }
    let mut fixups = vec![];
    for item in &items {
        fixups.push(s.len());
        put32(&mut s, at);
        put32(&mut s, item.len());
        put32(&mut s, 0);
        put32(&mut s, 0);
        at += item.len().next_multiple_of(8);
    }
    for item in &items {
        s.extend(item);
        s.resize(s.len().next_multiple_of(8), 0);
    }

    let relocations = 20 + 40 + s.len();
    let symbols = relocations + fixups.len() * 10;
    let mut o = vec![];
    put16(&mut o, 0x8664); // x86-64
    put16(&mut o, 1); // sections
    put32(&mut o, 0);
    put32(&mut o, symbols);
    put32(&mut o, 1); // symbols
    put32(&mut o, 0);
    o.extend(b".rsrc\0\0\0");
    put32(&mut o, 0);
    put32(&mut o, 0);
    put32(&mut o, s.len());
    put32(&mut o, 60);
    put32(&mut o, relocations);
    put32(&mut o, 0);
    put16(&mut o, fixups.len() as u16);
    put16(&mut o, 0);
    put32(&mut o, 0x4040_0040); // readable data, 8-byte aligned
    o.extend(s);
    for f in fixups {
        put32(&mut o, f);
        put32(&mut o, 0); // the .rsrc symbol
        put16(&mut o, 3); // address relative to the start of the program
    }
    o.extend(b".rsrc\0\0\0");
    put32(&mut o, 0);
    put16(&mut o, 1);
    put16(&mut o, 0);
    o.extend([3, 0]); // a static symbol
    put32(&mut o, 4); // empty string table
    o
}
