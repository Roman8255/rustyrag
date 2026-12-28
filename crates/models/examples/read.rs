//! Read pictures of pages and print what was found and where.
//! `cargo run --release -p rustyrag-models --example read -- <models folder> <picture>...`
use rustyrag_core::{ModelProvider, Picture};
use rustyrag_models::LocalModels;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("the folder with downloaded models");
    let started = std::time::Instant::now();
    let mut reader = LocalModels::new(dir.into()).load_reader("oxr")?;
    println!("loaded in {:.1} s", started.elapsed().as_secs_f32());
    for path in args {
        let rgb = image::open(&path)?.to_rgb8();
        let page = Picture {
            width: rgb.width(),
            height: rgb.height(),
            rgb: rgb.into_raw(),
        };
        let started = std::time::Instant::now();
        let found = reader.read(&page, &mut || true)?;
        println!("== {path}: {:.1} s", started.elapsed().as_secs_f32());
        for f in found {
            let a = f.area;
            println!(
                "[{:.3} {:.3} {:.3} {:.3}] {}",
                a.x0, a.y0, a.x1, a.y1, f.text
            );
        }
    }
    Ok(())
}
