//! Writes the app icon as a PNG (for the app bundle's icon set): `cargo run --example icon out.png`.

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "icon.png".into());
    std::fs::write(&out, wifishare::icon::png(1024)).expect("writing the icon");
    println!("wrote {out}");
}
