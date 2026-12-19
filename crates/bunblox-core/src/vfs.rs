//! Lexical mapping for diagnostics, NOT a filesystem security boundary.
use std::path::{Component, Path, PathBuf};

pub fn map_guest_path(prefix: &Path, guest: &Path) -> Result<PathBuf, &'static str> {
    if !prefix.is_absolute() || !guest.is_absolute() {
        return Err("prefix and guest path must be absolute");
    }
    let mut result = prefix.to_path_buf();
    for component in guest.components() {
        match component {
            Component::RootDir | Component::CurDir => {}
            Component::Normal(name) => result.push(name),
            _ => return Err("parent traversal and platform prefixes are not supported"),
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_system_and_application_paths() {
        assert_eq!(
            map_guest_path(Path::new("/prefix"), Path::new("/System/Library")).unwrap(),
            Path::new("/prefix/System/Library")
        );
        assert_eq!(
            map_guest_path(Path::new("/prefix"), Path::new("/")).unwrap(),
            Path::new("/prefix")
        );
    }
    #[test]
    fn rejects_ambiguous_paths() {
        for path in ["relative", "/System/../etc/passwd"] {
            assert!(map_guest_path(Path::new("/prefix"), Path::new(path)).is_err());
        }
        assert!(map_guest_path(Path::new("prefix"), Path::new("/System")).is_err());
    }
}
