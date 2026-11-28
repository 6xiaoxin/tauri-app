use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use flate2::read::DeflateDecoder;
use std::{borrow::Cow, collections::HashMap, hint::black_box, io::Read as _};
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};

#[cfg_attr(dev, allow(dead_code))]
const BUNDLE_MAGIC: &[u8; 4] = b"TAE1";
#[cfg_attr(dev, allow(dead_code))]
const MANIFEST_AAD: &[u8] = b"TAE1-MANIFEST";

#[cfg(not(dev))]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/encrypted_assets_data.rs"));
}

#[cfg_attr(dev, allow(dead_code))]
struct AssetEntry {
    nonce: [u8; 12],
    offset: usize,
    len: usize,
}

#[cfg_attr(dev, allow(dead_code))]
pub struct EncryptedAssets {
    cipher: Aes256Gcm,
    entries: HashMap<String, AssetEntry>,
    csp_script_hashes: Vec<String>,
    bundle: Cow<'static, [u8]>,
    payload_offset: usize,
}

#[cfg_attr(dev, allow(dead_code))]
fn derive_key(share_a: &[u8; 32], share_b: &[u8; 32], share_c: &[u8; 32]) -> [u8; 32] {
    let a = black_box(share_a);
    let b = black_box(share_b);
    let c = black_box(share_c);
    let mut key = [0u8; 32];
    for i in 0..32 {
        key[i] = a[i] ^ b[i].rotate_left(3) ^ c[i] ^ (i as u8).wrapping_mul(0x5d);
    }
    key
}

#[cfg_attr(dev, allow(dead_code))]
fn read_u32(slice: &[u8], cursor: &mut usize) -> Result<usize, String> {
    let end = cursor
        .checked_add(4)
        .ok_or_else(|| String::from("integer overflow while reading u32"))?;
    let bytes = slice
        .get(*cursor..end)
        .ok_or_else(|| String::from("unexpected end of manifest while reading u32"))?;
    *cursor = end;
    let arr: [u8; 4] = bytes
        .try_into()
        .map_err(|_| String::from("invalid u32 slice length"))?;
    Ok(u32::from_le_bytes(arr) as usize)
}

#[cfg_attr(dev, allow(dead_code))]
fn read_bytes<'a>(slice: &'a [u8], cursor: &mut usize, len: usize) -> Result<&'a [u8], String> {
    let end = cursor
        .checked_add(len)
        .ok_or_else(|| String::from("integer overflow while reading bytes"))?;
    let bytes = slice
        .get(*cursor..end)
        .ok_or_else(|| String::from("unexpected end of manifest while reading bytes"))?;
    *cursor = end;
    Ok(bytes)
}

#[cfg_attr(dev, allow(dead_code))]
fn read_string(slice: &[u8], cursor: &mut usize) -> Result<String, String> {
    let len = read_u32(slice, cursor)?;
    let bytes = read_bytes(slice, cursor, len)?;
    String::from_utf8(bytes.to_vec()).map_err(|e| format!("invalid UTF-8 string in manifest: {e}"))
}

impl EncryptedAssets {
    #[cfg(not(dev))]
    pub fn load() -> Self {
        Self::from_encrypted_bundle(
            &generated::KEY_SHARE_A,
            &generated::KEY_SHARE_B,
            &generated::KEY_SHARE_C,
            Cow::Borrowed(generated::ENCRYPTED_BUNDLE),
        )
        .expect("failed to load encrypted application assets")
    }

    #[cfg_attr(dev, allow(dead_code))]
    pub fn from_encrypted_bundle(
        share_a: &[u8; 32],
        share_b: &[u8; 32],
        share_c: &[u8; 32],
        bundle: Cow<'static, [u8]>,
    ) -> Result<Self, String> {
        let header = bundle
            .get(0..20)
            .ok_or_else(|| String::from("encrypted asset bundle header is truncated"))?;
        if &header[0..4] != BUNDLE_MAGIC {
            return Err(String::from("invalid encrypted asset bundle magic"));
        }

        let manifest_nonce: [u8; 12] = header[4..16]
            .try_into()
            .map_err(|_| String::from("invalid manifest nonce length"))?;
        let manifest_len_bytes: [u8; 4] = header[16..20]
            .try_into()
            .map_err(|_| String::from("invalid manifest length field"))?;
        let manifest_len = u32::from_le_bytes(manifest_len_bytes) as usize;

        let payload_offset = 20usize
            .checked_add(manifest_len)
            .ok_or_else(|| String::from("manifest length overflow"))?;
        let manifest_ciphertext = bundle
            .get(20..payload_offset)
            .ok_or_else(|| String::from("encrypted manifest is truncated"))?;

        let key = derive_key(share_a, share_b, share_c);
        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|e| format!("failed to initialize AES-256-GCM cipher: {e}"))?;

        let manifest_plain = cipher
            .decrypt(
                Nonce::from_slice(&manifest_nonce),
                Payload {
                    msg: manifest_ciphertext,
                    aad: MANIFEST_AAD,
                },
            )
            .map_err(|_| String::from("failed to decrypt asset manifest"))?;

        let mut cursor = 0usize;
        let entry_count = read_u32(&manifest_plain, &mut cursor)?;
        let mut entries = HashMap::with_capacity(entry_count);

        for _ in 0..entry_count {
            let asset_key = read_string(&manifest_plain, &mut cursor)?;
            let nonce_slice = read_bytes(&manifest_plain, &mut cursor, 12)?;
            let nonce: [u8; 12] = nonce_slice
                .try_into()
                .map_err(|_| String::from("invalid entry nonce length"))?;
            let offset = read_u32(&manifest_plain, &mut cursor)?;
            let len = read_u32(&manifest_plain, &mut cursor)?;

            let entry_end = payload_offset
                .checked_add(offset)
                .and_then(|start| start.checked_add(len))
                .ok_or_else(|| String::from("asset payload bounds overflow"))?;
            if entry_end > bundle.len() {
                return Err(format!(
                    "asset `{asset_key}` exceeds encrypted bundle bounds"
                ));
            }

            entries.insert(asset_key, AssetEntry { nonce, offset, len });
        }

        let hash_count = read_u32(&manifest_plain, &mut cursor)?;
        let mut csp_script_hashes = Vec::with_capacity(hash_count);
        for _ in 0..hash_count {
            csp_script_hashes.push(read_string(&manifest_plain, &mut cursor)?);
        }

        if cursor != manifest_plain.len() {
            return Err(String::from("unexpected trailing bytes in asset manifest"));
        }

        Ok(Self {
            cipher,
            entries,
            csp_script_hashes,
            bundle,
            payload_offset,
        })
    }

    #[cfg_attr(dev, allow(dead_code))]
    fn decrypt_entry(&self, key: &str, entry: &AssetEntry) -> Result<Vec<u8>, String> {
        let start = self
            .payload_offset
            .checked_add(entry.offset)
            .ok_or_else(|| String::from("asset offset overflow"))?;
        let end = start
            .checked_add(entry.len)
            .ok_or_else(|| String::from("asset range overflow"))?;
        let ciphertext = self
            .bundle
            .get(start..end)
            .ok_or_else(|| String::from("asset ciphertext out of bounds"))?;

        let compressed = self
            .cipher
            .decrypt(
                Nonce::from_slice(&entry.nonce),
                Payload {
                    msg: ciphertext,
                    aad: key.as_bytes(),
                },
            )
            .map_err(|_| format!("failed to decrypt asset `{key}`"))?;

        let mut decoder = DeflateDecoder::new(compressed.as_slice());
        let mut plain = Vec::new();
        decoder
            .read_to_end(&mut plain)
            .map_err(|e| format!("failed to decompress asset `{key}`: {e}"))?;
        Ok(plain)
    }
}

impl<R: tauri::Runtime> tauri::Assets<R> for EncryptedAssets {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        let key_str = key.as_ref();
        let entry = self.entries.get(key_str)?;
        let plain = self.decrypt_entry(key_str, entry).ok()?;
        Some(Cow::Owned(plain))
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(self.entries.iter().filter_map(|(key, entry)| {
            let plain = self.decrypt_entry(key, entry).ok()?;
            Some((Cow::Borrowed(key.as_str()), Cow::Owned(plain)))
        }))
    }

    fn csp_hashes(&self, _html_path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(
            self.csp_script_hashes
                .iter()
                .map(|hash| CspHash::Script(hash.as_str())),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::DeflateEncoder};
    use std::io::Write as _;

    fn build_test_bundle(
        assets: &[(&str, &[u8])],
        csp_hashes: &[&str],
    ) -> ([u8; 32], [u8; 32], [u8; 32], Vec<u8>) {
        let master_key = [0x42u8; 32];
        let share_a = [0x11u8; 32];
        let share_b = [0x27u8; 32];
        let mut share_c = [0u8; 32];
        for i in 0..32 {
            share_c[i] = master_key[i]
                ^ share_a[i]
                ^ share_b[i].rotate_left(3)
                ^ (i as u8).wrapping_mul(0x5d);
        }

        let cipher = Aes256Gcm::new_from_slice(&master_key).expect("valid key");
        let mut payload = Vec::new();
        let mut manifest_plain = Vec::new();
        manifest_plain.extend_from_slice(&(assets.len() as u32).to_le_bytes());

        for (idx, (key, raw)) in assets.iter().enumerate() {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
            encoder.write_all(raw).expect("compress");
            let compressed = encoder.finish().expect("finish");

            let nonce = [u8::try_from(idx + 1).expect("idx"); 12];
            let ciphertext = cipher
                .encrypt(
                    Nonce::from_slice(&nonce),
                    Payload {
                        msg: &compressed,
                        aad: key.as_bytes(),
                    },
                )
                .expect("encrypt asset");

            let offset = payload.len() as u32;
            let len = ciphertext.len() as u32;
            payload.extend_from_slice(&ciphertext);

            manifest_plain.extend_from_slice(&(key.len() as u32).to_le_bytes());
            manifest_plain.extend_from_slice(key.as_bytes());
            manifest_plain.extend_from_slice(&nonce);
            manifest_plain.extend_from_slice(&offset.to_le_bytes());
            manifest_plain.extend_from_slice(&len.to_le_bytes());
        }

        manifest_plain.extend_from_slice(&(csp_hashes.len() as u32).to_le_bytes());
        for hash in csp_hashes {
            manifest_plain.extend_from_slice(&(hash.len() as u32).to_le_bytes());
            manifest_plain.extend_from_slice(hash.as_bytes());
        }

        let manifest_nonce = [0x99u8; 12];
        let manifest_ciphertext = cipher
            .encrypt(
                Nonce::from_slice(&manifest_nonce),
                Payload {
                    msg: &manifest_plain,
                    aad: MANIFEST_AAD,
                },
            )
            .expect("encrypt manifest");

        let mut bundle = Vec::new();
        bundle.extend_from_slice(BUNDLE_MAGIC);
        bundle.extend_from_slice(&manifest_nonce);
        bundle.extend_from_slice(&(manifest_ciphertext.len() as u32).to_le_bytes());
        bundle.extend_from_slice(&manifest_ciphertext);
        bundle.extend_from_slice(&payload);

        (share_a, share_b, share_c, bundle)
    }

    #[test]
    fn roundtrip_and_csp_hashes() {
        let html = b"<!doctype html><html><body>hi</body></html>";
        let js = b"console.log('ok');";
        let bin = &[0u8, 1, 2, 255, 128];
        let expected_hash = "'sha256-abc123=='";

        let (a, b, c, bundle) = build_test_bundle(
            &[
                ("/index.html", html),
                ("/assets/app.js", js),
                ("/favicon.bin", bin),
            ],
            &[expected_hash],
        );

        let store =
            EncryptedAssets::from_encrypted_bundle(&a, &b, &c, Cow::Owned(bundle)).expect("load");

        assert_eq!(
            <EncryptedAssets as tauri::Assets<tauri::Wry>>::get(
                &store,
                &AssetKey::from("/index.html")
            )
            .as_deref(),
            Some(html.as_slice())
        );
        assert_eq!(
            <EncryptedAssets as tauri::Assets<tauri::Wry>>::get(
                &store,
                &AssetKey::from("/assets/app.js")
            )
            .as_deref(),
            Some(js.as_slice())
        );
        assert_eq!(
            <EncryptedAssets as tauri::Assets<tauri::Wry>>::get(
                &store,
                &AssetKey::from("/favicon.bin")
            )
            .as_deref(),
            Some(bin.as_slice())
        );
        assert!(
            <EncryptedAssets as tauri::Assets<tauri::Wry>>::get(
                &store,
                &AssetKey::from("/missing.txt")
            )
            .is_none()
        );

        let hashes: Vec<String> = <EncryptedAssets as tauri::Assets<tauri::Wry>>::csp_hashes(
            &store,
            &AssetKey::from("/index.html"),
        )
        .map(|h| h.hash().to_owned())
        .collect();
        assert_eq!(hashes, vec![expected_hash]);
    }

    #[test]
    fn tampered_ciphertext_returns_none() {
        let (a, b, c, mut bundle) = build_test_bundle(&[("/index.html", b"hello")], &[]);
        let last = bundle.len() - 1;
        bundle[last] ^= 0xff;

        let store =
            EncryptedAssets::from_encrypted_bundle(&a, &b, &c, Cow::Owned(bundle)).expect("load");
        assert!(
            <EncryptedAssets as tauri::Assets<tauri::Wry>>::get(
                &store,
                &AssetKey::from("/index.html")
            )
            .is_none()
        );
    }

    #[test]
    fn tampered_manifest_fails_load() {
        let (a, b, c, mut bundle) = build_test_bundle(&[("/index.html", b"hello")], &[]);
        bundle[22] ^= 0x01;

        let err = EncryptedAssets::from_encrypted_bundle(&a, &b, &c, Cow::Owned(bundle));
        assert!(err.is_err());
    }

    #[test]
    fn wrong_key_share_fails_load() {
        let (mut a, b, c, bundle) = build_test_bundle(&[("/index.html", b"hello")], &[]);
        a[0] ^= 0x01;

        let err = EncryptedAssets::from_encrypted_bundle(&a, &b, &c, Cow::Owned(bundle));
        assert!(err.is_err());
    }
}
