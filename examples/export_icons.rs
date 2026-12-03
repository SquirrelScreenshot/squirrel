// Regenerates the .ico files from src/logo.rs. Run after changing the logo:
//   cargo run --example export_icons [path/to/squirrel-server]
// The second file is the server's favicon.ico; pass the server repo's path to update it too.
#[path = "../src/logo.rs"]
mod logo;

use image::codecs::ico::{IcoEncoder, IcoFrame};

fn ico(sizes: &[u32]) -> Vec<u8> {
    let frames: Vec<IcoFrame> = sizes
        .iter()
        .map(|&s| {
            IcoFrame::as_png(&logo::render(s), s, s, image::ExtendedColorType::Rgba8).unwrap()
        })
        .collect();
    let mut out = Vec::new();
    IcoEncoder::new(&mut out).encode_images(&frames).unwrap();
    out
}

fn main() {
    let app = format!("{}/assets/squirrel.ico", env!("CARGO_MANIFEST_DIR"));
    std::fs::write(&app, ico(&[16, 20, 24, 32, 40, 48, 64, 256])).unwrap();
    println!("Wrote {app}");
    if let Some(server) = std::env::args().nth(1) {
        let fav = format!("{server}/assets/favicon.ico");
        std::fs::write(&fav, ico(&[16, 32, 48])).unwrap();
        println!("Wrote {fav}");
    }
}
