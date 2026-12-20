//! 生成应用图标（assets/app.ico），并手写带 .rsrc 段的 COFF 目标文件嵌入 exe
//! （GNU 工具链没有 windres，且其 ld 不识别 .res 文本资源格式）。

use std::fs;
use std::path::PathBuf;

const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];
const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
const RT_VERSION: u32 = 16;
const LANG_EN_US: u32 = 0x0409;
const PUBLISHER: &str = "wangyunfei";

enum Node {
    Dir(Vec<(u32, Node)>),
    Data(Vec<u8>),
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    let icons: Vec<(u32, Vec<u8>)> = SIZES.iter().map(|&sz| (sz, render_png(sz))).collect();

    // .ico 文件（供 Inno Setup 的 SetupIconFile 使用）
    let mut ico: Vec<u8> = Vec::new();
    ico.extend(0u16.to_le_bytes());
    ico.extend(1u16.to_le_bytes());
    ico.extend((icons.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * icons.len() as u32;
    for (sz, data) in &icons {
        let dim = if *sz >= 256 { 0 } else { *sz as u8 };
        ico.extend([dim, dim, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((data.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &icons {
        ico.extend(data);
    }
    let assets = manifest.join("assets");
    let _ = fs::create_dir_all(&assets);
    fs::write(assets.join("app.ico"), &ico).unwrap();

    // 资源树：Root -> Type -> Name -> Language -> DataEntry
    let mut icon_names: Vec<(u32, Node)> = Vec::new();
    let mut group_entries: Vec<u8> = Vec::new();
    group_entries.extend(0u16.to_le_bytes());
    group_entries.extend(1u16.to_le_bytes());
    group_entries.extend((icons.len() as u16).to_le_bytes());
    for (i, (sz, data)) in icons.iter().enumerate() {
        let id = (i + 1) as u32;
        icon_names.push((id, Node::Dir(vec![(LANG_EN_US, Node::Data(data.clone()))])));
        let dim = if *sz >= 256 { 0 } else { *sz as u8 };
        group_entries.extend([dim, dim, 0, 0]);
        group_entries.extend(1u16.to_le_bytes());
        group_entries.extend(32u16.to_le_bytes());
        group_entries.extend((data.len() as u32).to_le_bytes());
        group_entries.extend(id.to_le_bytes());
    }
    let version_blob = build_version_info();
    let root = Node::Dir(vec![
        (RT_ICON, Node::Dir(icon_names)),
        (RT_GROUP_ICON, Node::Dir(vec![(1, Node::Dir(vec![(LANG_EN_US, Node::Data(group_entries))]))])),
        (RT_VERSION, Node::Dir(vec![(1, Node::Dir(vec![(LANG_EN_US, Node::Data(version_blob))]))])),
    ]);

    let obj = build_coff_resource(&root);
    let obj_path = out.join("app_res.o");
    fs::write(&obj_path, &obj).unwrap();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-arg={}", obj_path.display());
    }
}

// ---------- VS_VERSIONINFO（任务管理器/文件属性里的发布者=CompanyName） ----------

fn pad4(b: &mut Vec<u8>) {
    while b.len() % 4 != 0 {
        b.push(0);
    }
}

fn wstr(s: &str) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    for u in s.encode_utf16() {
        v.extend(u.to_le_bytes());
    }
    v.extend(0u16.to_le_bytes());
    v
}

/// 构造一个版本资源块：header(6) + szKey + pad + Value + pad + Children + pad。
fn ver_block(key: &str, w_value_length: u16, w_type: u16, value: &[u8], children: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(0u16.to_le_bytes()); // wLength 占位
    b.extend(w_value_length.to_le_bytes());
    b.extend(w_type.to_le_bytes());
    b.extend(wstr(key));
    pad4(&mut b);
    b.extend(value);
    pad4(&mut b);
    b.extend(children);
    pad4(&mut b);
    let len = b.len() as u16;
    b[0..2].copy_from_slice(&len.to_le_bytes());
    b
}

/// 文本 String 条目：wValueLength 为 UTF-16 字数（含结尾 NUL）。
fn ver_string(key: &str, value: &str) -> Vec<u8> {
    let words = (value.encode_utf16().count() + 1) as u16;
    ver_block(key, words, 1, &wstr(value), &[])
}

fn build_version_info() -> Vec<u8> {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let mut nums = version.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let major = nums.next().unwrap_or(0) as u32;
    let minor = nums.next().unwrap_or(0) as u32;
    let patch = nums.next().unwrap_or(0) as u32;
    let ver_ms = (major << 16) | minor;
    let ver_ls = patch << 16;

    let mut ffi: Vec<u8> = Vec::with_capacity(52);
    ffi.extend(0xFEEF04BDu32.to_le_bytes()); // dwSignature
    ffi.extend(0x00010000u32.to_le_bytes()); // dwStrucVersion
    ffi.extend(ver_ms.to_le_bytes()); // dwFileVersionMS
    ffi.extend(ver_ls.to_le_bytes()); // dwFileVersionLS
    ffi.extend(ver_ms.to_le_bytes()); // dwProductVersionMS
    ffi.extend(ver_ls.to_le_bytes()); // dwProductVersionLS
    ffi.extend(0x3Fu32.to_le_bytes()); // dwFileFlagsMask
    ffi.extend(0u32.to_le_bytes()); // dwFileFlags
    ffi.extend(0x00000004u32.to_le_bytes()); // dwFileOS: VOS__WINDOWS32
    ffi.extend(1u32.to_le_bytes()); // dwFileType: VFT_APP
    ffi.extend(0u32.to_le_bytes()); // dwFileSubtype
    ffi.extend(0u32.to_le_bytes()); // dwFileDateMS
    ffi.extend(0u32.to_le_bytes()); // dwFileDateLS

    let strings: Vec<u8> = [
        ("CompanyName", PUBLISHER),
        ("FileDescription", "LiteOSD"),
        ("FileVersion", version.as_str()),
        ("InternalName", "LiteOSD"),
        ("LegalCopyright", "Copyright (c) 2026 wangyunfei"),
        ("OriginalFilename", "LiteOSD.exe"),
        ("ProductName", "LiteOSD"),
        ("ProductVersion", version.as_str()),
    ]
    .iter()
    .flat_map(|(k, v)| ver_string(k, v))
    .collect();

    // 040904b0 = 语言 0x0409（en-US）+ 代码页 0x04B0（Unicode）
    let table = ver_block("040904b0", 0, 1, &[], &strings);
    let sfi = ver_block("StringFileInfo", 0, 1, &[], &table);
    // Translation: 低 16 位语言 0x0409，高 16 位代码页 0x04B0
    let trans = ver_block("Translation", 4, 0, &0x04B0_0409u32.to_le_bytes(), &[]);
    let vfi = ver_block("VarFileInfo", 0, 1, &[], &trans);

    let mut children = sfi;
    children.extend(vfi);
    ver_block("VS_VERSION_INFO", 52, 0, &ffi, &children)
}

// ---------- COFF 资源对象 ----------

fn put_u16(buf: &mut [u8], pos: usize, v: u16) {
    buf[pos..pos + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(buf: &mut [u8], pos: usize, v: u32) {
    buf[pos..pos + 4].copy_from_slice(&v.to_le_bytes());
}

fn emit_dir(entries: &[(u32, Node)], base: u32, buf: &mut Vec<u8>, pending: &mut Vec<(usize, Vec<u8>)>) {
    let dir_pos = buf.len();
    debug_assert_eq!(dir_pos as u32, base);
    buf.extend(core::iter::repeat(0u8).take(16 + 8 * entries.len()));
    put_u16(buf, dir_pos + 14, entries.len() as u16);

    for (i, (id, node)) in entries.iter().enumerate() {
        let entry_pos = dir_pos + 16 + 8 * i;
        match node {
            Node::Dir(sub) => {
                let child_off = base + buf.len() as u32;
                put_u32(buf, entry_pos, *id);
                put_u32(buf, entry_pos + 4, child_off | 0x8000_0000);
                emit_dir(sub, base, buf, pending);
            }
            Node::Data(blob) => {
                let data_entry_off = base + buf.len() as u32;
                put_u32(buf, entry_pos, *id);
                put_u32(buf, entry_pos + 4, data_entry_off);
                let field_pos = buf.len();
                buf.extend(0u32.to_le_bytes()); // RVA 占位，稍后填 addend 并加 ADDR32NB 重定位
                buf.extend((blob.len() as u32).to_le_bytes());
                buf.extend(0u32.to_le_bytes()); // CodePage
                buf.extend(0u32.to_le_bytes()); // Reserved
                pending.push((field_pos, blob.clone()));
            }
        }
    }
}

fn build_coff_resource(root: &Node) -> Vec<u8> {
    let Node::Dir(root_entries) = root else { unreachable!() };

    let mut section: Vec<u8> = Vec::new();
    let mut pending: Vec<(usize, Vec<u8>)> = Vec::new();
    emit_dir(root_entries, 0, &mut section, &mut pending);

    let mut relocs: Vec<(u32, u32)> = Vec::new();
    for (field_pos, blob) in pending {
        while section.len() % 4 != 0 {
            section.push(0);
        }
        let blob_off = section.len() as u32;
        put_u32(&mut section, field_pos, blob_off);
        relocs.push((field_pos as u32, blob_off));
        section.extend(blob);
    }
    while section.len() % 4 != 0 {
        section.push(0);
    }

    // COFF 文件布局：头(20) + 段头(40) + 段数据 + 重定位表 + 符号表(段符号+辅助记录)
    let raw_ptr = 60u32;
    let raw_size = section.len() as u32;
    let reloc_ptr = raw_ptr + raw_size;
    let reloc_size = 10 * relocs.len() as u32;
    let sym_ptr = reloc_ptr + reloc_size;
    let num_relocs = relocs.len() as u16;
    let num_symbols = 2u32;

    let mut out: Vec<u8> = Vec::new();
    // IMAGE_FILE_HEADER
    out.extend(0x8664u16.to_le_bytes()); // Machine: AMD64
    out.extend(1u16.to_le_bytes()); // NumberOfSections
    out.extend(0u32.to_le_bytes()); // TimeDateStamp
    out.extend(sym_ptr.to_le_bytes());
    out.extend(num_symbols.to_le_bytes());
    out.extend(0u16.to_le_bytes()); // SizeOfOptionalHeader
    out.extend(0u16.to_le_bytes()); // Characteristics

    // IMAGE_SECTION_HEADER ".rsrc"
    out.extend(b".rsrc\0\0\0");
    out.extend(0u32.to_le_bytes()); // VirtualSize
    out.extend(0u32.to_le_bytes()); // VirtualAddress
    out.extend(raw_size.to_le_bytes());
    out.extend(raw_ptr.to_le_bytes());
    out.extend(if num_relocs > 0 { reloc_ptr } else { 0 }.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // PointerToLinenumbers
    out.extend(num_relocs.to_le_bytes());
    out.extend(0u16.to_le_bytes()); // NumberOfLinenumbers
    out.extend(0x4000_0040u32.to_le_bytes()); // CNT_INITIALIZED_DATA | MEM_READ

    out.extend(&section);

    for (field_pos, _) in &relocs {
        out.extend(field_pos.to_le_bytes());
        out.extend(0u32.to_le_bytes()); // 符号索引 0 = .rsrc 段符号
        out.extend(3u16.to_le_bytes()); // IMAGE_REL_AMD64_ADDR32NB
    }

    // 符号 0：段符号
    out.extend(b".rsrc\0\0\0");
    out.extend(0u32.to_le_bytes()); // Value
    out.extend(1i16.to_le_bytes()); // SectionNumber
    out.extend(0u16.to_le_bytes()); // Type
    out.extend(3u8.to_le_bytes()); // StorageClass: STATIC
    out.extend(1u8.to_le_bytes()); // NumberOfAuxSymbols
    // 辅助记录（段定义）
    out.extend(raw_size.to_le_bytes());
    out.extend(num_relocs.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0i16.to_le_bytes());
    out.extend(0u8.to_le_bytes());
    out.extend([0u8; 3]);

    out
}

// ---------- 图标绘制 ----------

fn render_png(size: u32) -> Vec<u8> {
    let n = size as usize;
    let mut rgba = vec![0u8; n * n * 4];
    const SS: u32 = 4;
    for py in 0..n {
        for px in 0..n {
            let (mut r, mut g, mut b, mut cover) = (0f32, 0f32, 0f32, 0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let u = (px as f32 + (sx as f32 + 0.5) / SS as f32) / n as f32;
                    let v = (py as f32 + (sy as f32 + 0.5) / SS as f32) / n as f32;
                    if let Some((cr, cg, cb)) = sample_icon(u, v) {
                        r += cr;
                        g += cg;
                        b += cb;
                        cover += 1.0;
                    }
                }
            }
            let i = (py * n + px) * 4;
            if cover > 0.0 {
                rgba[i] = (r / cover) as u8;
                rgba[i + 1] = (g / cover) as u8;
                rgba[i + 2] = (b / cover) as u8;
            }
            rgba[i + 3] = (cover / (SS * SS) as f32 * 255.0 + 0.5) as u8;
        }
    }
    encode_png(size, size, &rgba)
}

fn sample_icon(u: f32, v: f32) -> Option<(f32, f32, f32)> {
    let (c, b, r) = (0.5f32, 0.46f32, 0.21f32);
    let dx = (u - c).abs() - (b - r);
    let dy = (v - c).abs() - (b - r);
    let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r;
    if dist > 0.0 {
        return None;
    }
    let k = ((v - (c - b)) / (2.0 * b)).clamp(0.0, 1.0);
    let lerp = |a: f32, z: f32| a + (z - a) * k;
    let mut col = (
        lerp(0x4B as f32, 0x24 as f32),
        lerp(0x8C as f32, 0x5C as f32),
        lerp(0xF7 as f32, 0xE6 as f32),
    );
    let d = seg_dist(u, v, 0.5, 0.25, 0.305, 0.76)
        .min(seg_dist(u, v, 0.5, 0.25, 0.695, 0.76))
        .min(seg_dist(u, v, 0.375, 0.595, 0.625, 0.595));
    if d < 0.042 {
        col = (0xF4 as f32, 0xF7 as f32, 0xFF as f32);
    }
    Some(col)
}

fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy) = (bx - ax, by - ay);
    let (wx, wy) = (px - ax, py - ay);
    let t = ((wx * vx + wy * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    let (cx, cy) = (ax + t * vx, ay + t * vy);
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

// ---------- 极简 PNG 编码（RGBA8，存储型 deflate 块） ----------

fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * 4 + 1) as usize * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * w as usize * 4..(y + 1) * w as usize * 4]);
    }

    let mut zlib = vec![0x78, 0x01];
    let mut pos = 0usize;
    while pos < raw.len() {
        let len = (raw.len() - pos).min(65535);
        let last = pos + len == raw.len();
        zlib.push(if last { 1 } else { 0 });
        zlib.extend((len as u16).to_le_bytes());
        zlib.extend((!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
    }
    zlib.extend(adler32(&raw).to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    push_chunk(&mut out, b"IHDR", &ihdr);
    push_chunk(&mut out, b"IDAT", &zlib);
    push_chunk(&mut out, b"IEND", &[]);
    out
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in kind.iter().chain(data.iter()) {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    out.extend((!crc).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}
