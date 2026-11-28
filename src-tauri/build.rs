use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use base64::Engine as _;
use flate2::{Compression, write::DeflateEncoder};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write as _,
    path::{Component, Path, PathBuf},
};
use walkdir::WalkDir;

const BUNDLE_MAGIC: &[u8; 4] = &[0x89, 0x54, 0x41, 0x01];
const MANIFEST_AAD: &[u8] = &[
    0x9c, 0x13, 0x4e, 0xa7, 0x55, 0x02, 0xd8, 0x61, 0x3b, 0xf0, 0x24, 0x7a,
];

struct AssetRecord {
    key: String,
    nonce: [u8; 12],
    offset: u32,
    len: u32,
}

fn normalize_asset_key(base: &Path, file: &Path) -> String {
    let rel = file
        .strip_prefix(base)
        .expect("asset path must reside inside frontendDist directory");
    let mut key = String::from("/");
    for (idx, component) in rel.components().enumerate() {
        if let Component::Normal(part) = component {
            if idx > 0 {
                key.push('/');
            }
            key.push_str(&part.to_string_lossy());
        }
    }
    key
}

fn normalize_script_for_csp(bytes: &[u8]) -> Vec<u8> {
    let mut normalized = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
            normalized.push(b'\n');
            i += 2;
        } else {
            normalized.push(bytes[i]);
            i += 1;
        }
    }
    normalized
}

fn format_byte_array(bytes: &[u8; 32]) -> String {
    let parts: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
    format!("[{}]", parts.join(", "))
}

fn pack_encrypted_assets() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let dist_dir = manifest_dir.join("../dist");
    assert!(
        dist_dir.is_dir(),
        "frontendDist directory `{}` does not exist; run `pnpm build` first",
        dist_dir.display()
    );

    println!("cargo:rerun-if-changed={}", dist_dir.display());

    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in WalkDir::new(&dist_dir).follow_links(true) {
        let entry = entry.expect("failed to traverse frontendDist directory");
        if entry.file_type().is_file() {
            let path = entry.into_path();
            println!("cargo:rerun-if-changed={}", path.display());
            let key = normalize_asset_key(&dist_dir, &path);
            files.push((key, path));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut master_key = [0u8; 32];
    let mut share_a = [0u8; 32];
    let mut share_b = [0u8; 32];
    getrandom::fill(&mut master_key).expect("failed to generate master key");
    getrandom::fill(&mut share_a).expect("failed to generate key share A");
    getrandom::fill(&mut share_b).expect("failed to generate key share B");

    let mut share_c = [0u8; 32];
    for i in 0..32 {
        share_c[i] =
            master_key[i] ^ share_a[i] ^ share_b[i].rotate_left(3) ^ (i as u8).wrapping_mul(0x5d);
    }

    let cipher = Aes256Gcm::new_from_slice(&master_key).expect("invalid AES-256 key length");

    let mut asset_blob: Vec<u8> = Vec::new();
    let mut records: Vec<AssetRecord> = Vec::with_capacity(files.len());
    let mut csp_script_hashes: Vec<String> = Vec::new();

    for (key, path) in files {
        let raw = fs::read(&path)
            .unwrap_or_else(|e| panic!("failed to read asset `{}`: {e}", path.display()));

        if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("js" | "mjs")
        ) {
            let normalized = normalize_script_for_csp(&raw);
            let digest = Sha256::digest(&normalized);
            csp_script_hashes.push(format!(
                "'sha256-{}'",
                base64::engine::general_purpose::STANDARD.encode(digest)
            ));
        }

        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
        encoder
            .write_all(&raw)
            .expect("failed to write asset bytes to deflate encoder");
        let compressed = encoder
            .finish()
            .expect("failed to finish asset compression");

        let mut nonce_bytes = [0u8; 12];
        getrandom::fill(&mut nonce_bytes).expect("failed to generate asset nonce");

        let ciphertext = cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &compressed,
                    aad: key.as_bytes(),
                },
            )
            .expect("failed to encrypt frontend asset");

        let offset = u32::try_from(asset_blob.len()).expect("encrypted asset blob exceeds 4 GiB");
        let len = u32::try_from(ciphertext.len()).expect("encrypted asset exceeds 4 GiB");
        asset_blob.extend_from_slice(&ciphertext);

        records.push(AssetRecord {
            key,
            nonce: nonce_bytes,
            offset,
            len,
        });
    }

    let mut manifest_plain: Vec<u8> = Vec::new();
    let record_count = u32::try_from(records.len()).expect("too many assets");
    manifest_plain.extend_from_slice(&record_count.to_le_bytes());

    for record in &records {
        let key_bytes = record.key.as_bytes();
        let key_len = u32::try_from(key_bytes.len()).expect("asset key too long");
        manifest_plain.extend_from_slice(&key_len.to_le_bytes());
        manifest_plain.extend_from_slice(key_bytes);
        manifest_plain.extend_from_slice(&record.nonce);
        manifest_plain.extend_from_slice(&record.offset.to_le_bytes());
        manifest_plain.extend_from_slice(&record.len.to_le_bytes());
    }

    let hash_count = u32::try_from(csp_script_hashes.len()).expect("too many CSP hashes");
    manifest_plain.extend_from_slice(&hash_count.to_le_bytes());
    for hash in &csp_script_hashes {
        let hash_bytes = hash.as_bytes();
        let hash_len = u32::try_from(hash_bytes.len()).expect("CSP hash too long");
        manifest_plain.extend_from_slice(&hash_len.to_le_bytes());
        manifest_plain.extend_from_slice(hash_bytes);
    }

    let mut manifest_nonce = [0u8; 12];
    getrandom::fill(&mut manifest_nonce).expect("failed to generate manifest nonce");
    let manifest_ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&manifest_nonce),
            Payload {
                msg: &manifest_plain,
                aad: MANIFEST_AAD,
            },
        )
        .expect("failed to encrypt asset manifest");

    let manifest_len =
        u32::try_from(manifest_ciphertext.len()).expect("encrypted manifest exceeds 4 GiB");

    let mut bundle: Vec<u8> =
        Vec::with_capacity(4 + 12 + 4 + manifest_ciphertext.len() + asset_blob.len());
    bundle.extend_from_slice(BUNDLE_MAGIC);
    bundle.extend_from_slice(&manifest_nonce);
    bundle.extend_from_slice(&manifest_len.to_le_bytes());
    bundle.extend_from_slice(&manifest_ciphertext);
    bundle.extend_from_slice(&asset_blob);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let bundle_path = out_dir.join("assets.enc");
    fs::write(&bundle_path, &bundle).expect("failed to write encrypted asset bundle");

    let generated_rs = format!(
        "pub(crate) const KEY_SHARE_A: [u8; 32] = {};\n\
         pub(crate) const KEY_SHARE_B: [u8; 32] = {};\n\
         pub(crate) const KEY_SHARE_C: [u8; 32] = {};\n\
         pub(crate) const ENCRYPTED_BUNDLE: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/assets.enc\"));\n",
        format_byte_array(&share_a),
        format_byte_array(&share_b),
        format_byte_array(&share_c),
    );
    fs::write(out_dir.join("encrypted_assets_data.rs"), generated_rs)
        .expect("failed to write generated encrypted asset module");
}

fn main() {
    tauri_build::build();

    if tauri_build::is_dev() {
        return;
    }

    pack_encrypted_assets();
}
