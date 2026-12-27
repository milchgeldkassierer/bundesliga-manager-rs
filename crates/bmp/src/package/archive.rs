use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::Path,
};
pub type Files = BTreeMap<String, Vec<u8>>;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn read(path: &Path) -> Result<Files> {
    let mut files = Files::new();
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
    if zip.len() > 2048 {
        return Err("too many archive entries".into());
    }
    if path.extension().is_some_and(|ext|ext=="bmpdata"){
        let manifest=super::compat::header(&mut zip)?;
        super::compat::check(&manifest)?;
    }
    let mut remaining = 96usize << 20;
    for i in 0..zip.len() {
        let f = zip.by_index(i)?;
        if f.enclosed_name().is_none() || f.name().contains('\\') {
            return Err("invalid path".into());
        }
        if f.is_dir() {
            continue;
        }
        let key = f.name().to_owned();
        let limit = remaining.min(32 << 20);
        let mut bytes = Vec::new();
        f.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err("archive too large".into());
        }
        remaining -= bytes.len();
        if files.insert(key, bytes).is_some() {
            return Err("duplicate entry".into());
        }
    }
    Ok(files)
}
pub fn write(path: &Path, files: Files) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut zip = zip::ZipWriter::new(fs::File::create_new(&tmp)?);
    let result = (|| -> Result<()> {
        for (name, data) in files {
            zip.start_file(
                name,
                zip::write::FileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated),
            )?;
            zip.write_all(&data)?;
        }
        zip.finish()?.sync_all()?;
        if path.exists() {
            return Err(format!("{} existiert bereits", path.display()).into());
        }
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn get<'a>(files: &'a Files, name: &str) -> Result<&'a [u8]> {
    files
        .get(name)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("Fehlende Datei: {name}").into())
}
pub fn text<'a>(files: &'a Files, name: &str) -> Result<&'a str> {
    Ok(std::str::from_utf8(get(files, name)?)?)
}
