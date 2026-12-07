//! Neutral key paths for native setup screenshots; no real server or keys.
use pitwall_extension_test::Harness;
fn main() {
    let mut tile = Harness::build(env!("CARGO_MANIFEST_DIR")).setup();
    for key in ["setup-local", "setup-existing", "setup-tailscale"] { println!("choose {key}: {}", tile.find_key(key).unwrap().key_path); }
    tile.click_key("setup-local");
    for key in ["prepare-local-https", "setup-back", "setup-tailscale"] { println!("local {key}: {}", tile.find_key(key).unwrap().key_path); }
    tile.click_key("setup-tailscale");
    println!("tailscale setup-back: {}", tile.find_key("setup-back").unwrap().key_path);
}
