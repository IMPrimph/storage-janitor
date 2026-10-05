//! Issues licence keys. The private key lives outside the repository; never commit it.
//!
//!   cargo run -p storage-janitor-core --example licence_tool -- generate <private-key-file>
//!       makes a new signing key and prints the public key to embed in `license.rs`
//!   cargo run -p storage-janitor-core --example licence_tool -- mint <private-key-file> <id> <issued-date>
//!       prints a licence key for that order id

use ed25519_dalek::SigningKey;
use std::os::unix::fs::OpenOptionsExt;

fn read_key(path: &str) -> [u8; 32] {
    let hex = std::fs::read_to_string(path).expect("read the private key file");
    let bytes: Vec<u8> = (0..hex.trim().len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex.trim()[index..index + 2], 16).expect("hex private key"))
        .collect();
    bytes.try_into().expect("a 32-byte private key")
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["generate", key_file] => {
            use std::io::{Read, Write};
            let mut seed = [0u8; 32];
            std::fs::File::open("/dev/urandom").and_then(|mut source| source.read_exact(&mut seed)).expect("read randomness");
            let hex: String = seed.iter().map(|byte| format!("{byte:02x}")).collect();
            // `create_new` refuses to overwrite: losing a key that has issued licences would orphan them.
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(key_file)
                .and_then(|mut file| file.write_all(hex.as_bytes()))
                .expect("write the private key file (it must not exist yet)");
            println!("private key written to {key_file}");
            println!("const PUBLIC_KEY: [u8; 32] = {:?};", SigningKey::from_bytes(&seed).verifying_key().to_bytes());
        }
        ["mint", key_file, id, issued] => {
            println!("{}", storage_janitor_core::license::sign(id, issued, &read_key(key_file)));
        }
        _ => eprintln!("usage: licence_tool generate <private-key-file> | mint <private-key-file> <id> <issued-date>"),
    }
}
