//! Lets the voices and the listener run on a small computer.
//!
//! A model file holds its numbers inside itself, so an engine first reads all of it into memory of its own. This
//! moves the numbers into a file beside it. Windows then lends the engine the pages it is using, straight from the
//! disk, and takes them back whenever something else needs the room.

use anyhow::{Context, Result};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

fn number(b: &[u8], i: &mut usize) -> Option<u64> {
    let (mut r, mut s) = (0u64, 0);
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        r |= u64::from(c & 127).checked_shl(s)?;
        s += 7;
        if c < 128 {
            return Some(r);
        }
    }
}
fn put(out: &mut Vec<u8>, mut n: u64) {
    while n > 127 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
/// One field with a length in front, such as a name or something with fields of its own.
fn field(out: &mut Vec<u8>, id: u64, b: &[u8]) {
    put(out, id << 3 | 2);
    put(out, b.len() as u64);
    out.extend_from_slice(b);
}
/// Goes through the fields of a message: its number, all of its bytes, and what it holds if it has a length.
fn fields<'a>(b: &'a [u8], mut on: impl FnMut(u64, &'a [u8], Option<&'a [u8]>) -> Result<()>) -> Result<()> {
    let mut i = 0;
    let bad = "This isn't a model file.";
    while i < b.len() {
        let from = i;
        let t = number(b, &mut i).context(bad)?;
        let mut held = None;
        i = match t & 7 {
            0 => { number(b, &mut i).context(bad)?; i }
            1 => i + 8,
            5 => i + 4,
            2 => {
                let n = number(b, &mut i).context(bad)? as usize;
                let end = i.checked_add(n).context(bad)?;
                held = Some(b.get(i..end).context(bad)?);
                end
            }
            _ => anyhow::bail!(bad),
        };
        on(t >> 3, b.get(from..i).context(bad)?, held)?;
    }
    Ok(())
}

/// The list inside a step of the kind Constant, and the name that the other steps know it by.
fn constant(step: &[u8]) -> Result<Option<(&[u8], &[u8])>> {
    let (mut is, mut name, mut list) = (false, None, None);
    fields(step, |id, _, held| {
        match (id, held) {
            (4, Some(k)) => is = k == b"Constant",
            (2, Some(n)) => name = Some(n),
            (5, Some(a)) => fields(a, |id, _, held| { if let (5, Some(t)) = (id, held) { list = Some(t) } Ok(()) })?,
            _ => {}
        }
        Ok(())
    })?;
    Ok(list.zip(name).filter(|_| is))
}

/// Rewrites a model so that its big lists of numbers are in `beside`. Gives back the small part.
fn split(model: &[u8], name: &str, beside: &mut impl Write) -> Result<Vec<u8>> {
    let (mut out, mut at) = (vec![], 0u64);
    fields(model, |id, all, held| {
        let (7, Some(graph)) = (id, held) else { out.extend_from_slice(all); return Ok(()) };
        let mut g = vec![];
        fields(graph, |id, all, held| {
            // The big lists stand among the others, or alone in a step that does nothing but hold one.
            let held = held.unwrap_or_default();
            let (list, named) = match id {
                5 => (held, None),
                1 => match constant(held)? { Some((list, name)) => (list, Some(name)), None => { g.extend_from_slice(all); return Ok(()) } },
                _ => { g.extend_from_slice(all); return Ok(()) }
            };
            let (mut t, mut raw) = (vec![], None);
            fields(list, |id, all, held| {
                match (id, held) {
                    (9, Some(r)) if r.len() >= 1024 => raw = Some(r),
                    (8, _) if named.is_some() => {}
                    // Some models say of each list that its numbers are right there. Now they won't be.
                    (14, _) if all.last() == Some(&0) => {}
                    (13 | 14, _) => return Err(anyhow::anyhow!("It is split already.")),
                    _ => t.extend_from_slice(all),
                }
                Ok(())
            })?;
            let Some(raw) = raw else { g.extend_from_slice(all); return Ok(()) };
            if let Some(name) = named {
                field(&mut t, 8, name);
            }
            let gap = at.next_multiple_of(4096) - at;
            beside.write_all(&vec![0; gap as usize])?;
            beside.write_all(raw)?;
            for (k, v) in [("location", name.to_string()), ("offset", (at + gap).to_string()), ("length", raw.len().to_string())] {
                let mut kv = vec![];
                field(&mut kv, 1, k.as_bytes());
                field(&mut kv, 2, v.as_bytes());
                field(&mut t, 13, &kv);
            }
            t.extend([14 << 3, 1]);
            at += gap + raw.len() as u64;
            field(&mut g, 5, &t);
            Ok(())
        })?;
        field(&mut out, 7, &g);
        Ok(())
    })?;
    Ok(out)
}

fn one(file: &Path) -> Result<()> {
    let name = format!("{}.weights", file.file_name().context("no name")?.to_string_lossy());
    let (beside, tmp) = (file.with_file_name(&name), file.with_extension("part"));
    if beside.is_file() {
        return Ok(());
    }
    let model = std::fs::read(file)?;
    let half = file.with_extension("weights-part");
    let done = (|| {
        let mut w = BufWriter::new(std::fs::File::create(&half)?);
        let small = split(&model, &name, &mut w)?;
        w.flush()?;
        std::fs::write(&tmp, small)?;
        // The numbers first: the old file still works with them beside it, a new one without them wouldn't.
        std::fs::rename(&half, &beside)?;
        std::fs::rename(&tmp, file)?;
        Ok(())
    })();
    if done.is_err() {
        // The old file is still whole.
        let _ = (std::fs::remove_file(&half), std::fs::remove_file(&tmp), std::fs::remove_file(&beside));
    }
    done
}

/// Splits every big model in a folder, once. One that can't be split keeps working as it is.
pub fn folder(d: &Path) {
    for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = f.path();
        if p.extension().is_some_and(|x| x == "onnx") && f.metadata().is_ok_and(|m| m.len() > 3_000_000) && !p.with_extension("onnx.weights").is_file() {
            let _ = one(&p);
        }
    }
}

/// Tells an engine to leave the numbers on the disk, to give memory back as soon as it is done with it, and to rest while
/// it waits for its other half instead of asking again and again, which took more of the processor than the work itself.
pub fn way(home: &Path) -> Option<String> {
    set(home, "light.config", "SessionConfig.session.disable_prepacking=1\nSessionConfig.session.intra_op.allow_spinning=0\nEnableCpuMemArena=0\nEnableMemPattern=0\n")
}
/// The same for the voice, which keeps the memory that it works in, about 50 MB. Asking the computer for it again for
/// every step was a third of its work.
pub fn keeps(home: &Path) -> Option<String> {
    set(home, "keeps.config", "SessionConfig.session.disable_prepacking=1\nSessionConfig.session.intra_op.allow_spinning=0\nSessionConfig.session.use_device_allocator_for_initializers=1\nEnableCpuMemArena=1\nEnableMemPattern=0\n")
}
fn set(home: &Path, name: &str, how: &str) -> Option<String> {
    let f: PathBuf = home.join(name);
    #[cfg(test)]
    if let Ok(how) = std::env::var("ENGINE") {
        std::fs::write(&f, how.replace(';', "\n")).unwrap();
        return Some(format!("cpu:{}", f.to_string_lossy()));
    }
    if std::fs::read_to_string(&f).ok().as_deref() != Some(how) && std::fs::write(&f, how).is_err() {
        return Some("cpu".into());
    }
    Some(format!("cpu:{}", f.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_move_out_and_the_rest_stays() {
        let tensor = |name: &str, raw: &[u8]| { let mut t = vec![1 << 3, 4]; field(&mut t, 8, name.as_bytes()); field(&mut t, 9, raw); t.extend([14 << 3, 0]); t };
        let (mut g, mut m) = (vec![], vec![1 << 3, 9]);
        let mut step = vec![];
        field(&mut step, 2, b"out");
        field(&mut step, 4, b"Constant");
        let mut a = vec![];
        field(&mut a, 1, b"value");
        field(&mut a, 5, &tensor("inner", &[7; 1500]));
        field(&mut step, 5, &a);
        let mut other = vec![];
        field(&mut other, 4, b"a node");
        field(&mut g, 1, &other);
        field(&mut g, 5, &tensor("small", &[1; 8]));
        field(&mut g, 5, &tensor("one", &[2; 5000]));
        field(&mut g, 5, &tensor("two", &[3; 2000]));
        field(&mut g, 1, &step);
        field(&mut m, 7, &g);
        field(&mut m, 14, b"notes");
        let mut out = vec![];
        let small = split(&m, "a.weights", &mut out).unwrap();
        assert_eq!((out.len(), out[4999], out[5000], out[8192]), (12288 + 1500, 2, 0, 3));
        assert!(small.len() < 420 && small.ends_with(b"notes"));
        let text = String::from_utf8_lossy(&small);
        assert!(["a node", "small", "a.weights", "8192", "2000", "out", "12288"].iter().all(|w| text.contains(w)), "{text}");
        assert!(!text.contains("inner") && !text.contains("Constant"), "{text}");
        assert!(split(&small, "a.weights", &mut vec![]).is_err());
        assert!(split(b"no model", "a", &mut vec![]).is_err());
    }
}
