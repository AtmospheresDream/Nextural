use std::collections::BTreeMap;
use std::sync::Mutex;

const MAX_PATHS: usize = 2000;
static PATHS: Mutex<BTreeMap<Vec<u8>, u8>> = Mutex::new(BTreeMap::new());

fn mark(paths: &mut BTreeMap<Vec<u8>, u8>, path: &[u8], hook: u8) -> bool {
    if let Some(seen) = paths.get_mut(path) {
        let first = *seen & hook == 0;
        *seen |= hook;
        return first;
    }
    if paths.len() == MAX_PATHS {
        return false;
    }
    paths.insert(path.to_vec(), hook);
    true
}

pub(super) fn first(path: &[u8], hook: u8) -> bool {
    let path = if hook == 4 {
        let mut relative = path;
        while let [b'.', b'/' | b'\\', rest @ ..] = relative {
            relative = rest;
        }
        let Some((prefix, rest)) = relative.split_at_checked(4) else {
            return false;
        };
        if !prefix.eq_ignore_ascii_case(b"data") || !matches!(rest.first(), Some(b'/' | b'\\')) {
            return false;
        }
        let ext = rest.rsplit(|&c| c == b'.').next().unwrap_or_default();
        let images: &[&[u8]] = &[b"png", b"jpg", b"jpeg", b"bmp", b"tga", b"dds", b"gif"];
        if !images.iter().any(|kind| ext.eq_ignore_ascii_case(kind)) {
            return false;
        }
        relative
    } else {
        path
    };
    let normalized = super::normalize(path, 0);
    let key = normalized.as_ref().map_or(path, super::Path::as_bytes);
    mark(
        &mut PATHS.lock().unwrap_or_else(|e| e.into_inner()),
        key,
        hook,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_counts_paths_across_hooks() {
        let mut paths = BTreeMap::new();
        for i in 0..MAX_PATHS {
            let path = i.to_string();
            assert!(mark(&mut paths, path.as_bytes(), 1));
            assert!(!mark(&mut paths, path.as_bytes(), 1));
        }
        assert!(!mark(&mut paths, b"overflow", 2));
        assert!(mark(&mut paths, b"0", 2));
        assert!(mark(&mut paths, b"0", 4));
        assert!(!mark(&mut paths, b"0", 2));
        assert_eq!(paths.len(), MAX_PATHS);
    }
}
