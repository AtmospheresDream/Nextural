use std::fs;
use std::path::PathBuf;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn move_up(line: &str, rise: i32) -> Result<String> {
    let mut out = line.to_owned();
    for label in ["y0", "y1", "cy"] {
        let key = format!(" {label}=\"");
        if let Some((_, rest)) = line.split_once(&key) {
            let old = rest.split('"').next().ok_or("missing value")?;
            let y = old.parse::<f32>()? + rise as f32;
            out = out.replace(&format!("{key}{old}\""), &format!("{key}{y:.2}\""));
        }
    }
    Ok(out)
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let from = PathBuf::from(args.next().ok_or("expected input and output paths")?);
    let to = PathBuf::from(args.next().ok_or("expected input and output paths")?);
    let raw = fs::read(from.join("map.mdx4"))?;
    const T: usize = 78_944;
    const V: usize = 133_307;
    const FACES: usize = 393_216;
    const POINTS: usize = 786_432;
    let word = |i| -> Result<u32> { Ok(u32::from_le_bytes(raw[i..i + 4].try_into()?)) };
    assert_eq!((word(0)?, word(4)?), (T as u32, V as u32));
    assert_eq!(raw.len(), 80 + T * 12 + V * 32);
    let mut data = raw[..80].to_owned();
    data[..4].copy_from_slice(&(FACES as u32).to_le_bytes());
    data[4..8].copy_from_slice(&(POINTS as u32).to_le_bytes());
    data[16..20].copy_from_slice(&(-9120f32).to_le_bytes());
    data[28..32].copy_from_slice(&13696f32.to_le_bytes());
    for i in 0..FACES * 3 {
        let index = word(80 + (i % (T * 3)) * 4)? as usize + V * (i / (T * 3));
        assert!(index < POINTS);
        data.extend((index as u32).to_le_bytes());
    }
    let rises = [0, 4096, -4096, 8192, -8192, 12288];
    for i in 0..POINTS {
        let at = 80 + T * 12 + (i % V) * 32;
        let mut point = raw[at..at + 32].to_owned();
        let y = f32::from_bits(word(at + 4)?) + rises[i / V] as f32;
        point[4..8].copy_from_slice(&y.to_le_bytes());
        data.extend(point);
    }
    let read = |ext| fs::read_to_string(from.join(format!("map.{ext}")));
    let surfaces = read("surf")?;
    let zones = read("zone")?;
    let rows = zones
        .strip_suffix("</vecsurf>\n")
        .ok_or("missing zone list end")?;
    let mut actors = rows.to_owned();
    let mut boxes = rows.matches("type=\"vis\"").count();
    let mut next = rows.matches("<zone ").count();
    let mut faces = String::from("<vecsurf stream=\"1\" large=\"1\">\n");
    let mut id = 0;
    for (i, rise) in rises.into_iter().enumerate() {
        for line in surfaces.lines().filter(|l| l.contains("<mesh ")) {
            let number = |key: &str| -> Result<usize> {
                Ok(line
                    .split_once(key)
                    .ok_or("missing mesh field")?
                    .1
                    .split('"')
                    .next()
                    .ok_or("missing mesh field")?
                    .parse::<usize>()?)
            };
            let start = number("start=\"")?;
            let num = number("num=\"")?;
            let base = start + i * T;
            if base >= FACES {
                break;
            }
            let n = num.min(FACES - base);
            let row = move_up(line, rise)?
                .replace(
                    &format!("id=\"{}\"", number("id=\"")?),
                    &format!("id=\"{id}\""),
                )
                .replace(
                    &format!("start=\"{start}\" num=\"{num}\""),
                    &format!("start=\"{base}\" num=\"{n}\""),
                );
            faces.push_str(&row);
            faces.push('\n');
            id += 1;
        }
        if i == 0 {
            continue;
        }
        for line in rows.lines().filter(|l| l.contains("type=\"vis\"")) {
            if boxes >= 1024 {
                break;
            }
            let (_, rest) = line.split_once("name=\"").ok_or("missing name")?;
            let name = rest.split('"').next().ok_or("missing value")?;
            actors.push_str(&move_up(line, rise)?.replace(name, &format!("zone_{next}")));
            actors.push('\n');
            next += 1;
            boxes += 1;
        }
    }
    assert_eq!((boxes, next, id), (1024, 2709, 5024));
    fs::create_dir(&to)?;
    for entry in fs::read_dir(&from)? {
        let entry = entry?;
        if entry.path().extension().is_some_and(|ext| ext == "png") {
            fs::copy(entry.path(), to.join(entry.file_name()))?;
        }
    }
    for file in ["mover.script", "moverData.mdv4", "pathMover.pbin"] {
        fs::copy(from.join(file), to.join(file))?;
    }
    fs::write(to.join("map.mdx4"), data)?;
    fs::write(to.join("map.surf"), faces + "</vecsurf>\n")?;
    fs::write(to.join("map.zone"), actors + "</vecsurf>\n")?;
    Ok(())
}
