//! Starling's own section inside a rules file the owner also writes in.
//! Standard library only. Everything outside the markers is kept byte for byte.
use std::{fs, path::{Path, PathBuf}};

const BEGIN: &str = "<!-- starling:begin ";
const END: &str = "<!-- starling:end -->";
const LIMIT: u64 = 4 * 1024 * 1024;
const BODY_LIMIT: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State { Missing, Current, Outdated, Edited }
impl State {
    pub(crate) fn name(self) -> &'static str {
        match self { Self::Missing => "MISSING", Self::Current => "CURRENT", Self::Outdated => "OUTDATED", Self::Edited => "EDITED" }
    }
}

/// Notices edits inside the section. It is not a security measure.
fn fingerprint(text: &str) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() { hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3); }
    format!("{hash:016x}")
}
fn plain(text: &str) -> String { text.replace("\r\n", "\n").trim().to_owned() }

struct Section { start: usize, end: usize, mark: String, body: String }

/// Exactly one well-formed section, or none. Anything else is left for the owner to look at.
fn section(text: &str) -> Result<Option<Section>, String> {
    let (begins, ends) = (text.matches(BEGIN).count(), text.matches(END).count());
    if begins == 0 && ends == 0 { return Ok(None); }
    let broken = || "RULES_MARKERS_DAMAGED".to_owned();
    if begins != 1 || ends != 1 { return Err(broken()); }
    let start = text.find(BEGIN).ok_or_else(broken)?;
    let close = text.find(END).ok_or_else(broken)?;
    let head = start + text[start..].find("-->").ok_or_else(broken)? + 3;
    if head > close { return Err(broken()); }
    let mark = text[start + BEGIN.len()..head - 3].trim().to_owned();
    Ok(Some(Section { start, end: close + END.len(), mark, body: plain(&text[head..close]) }))
}

pub(crate) fn state(text: &str, body: &str) -> Result<State, String> {
    let Some(found) = section(text)? else { return Ok(State::Missing); };
    Ok(if fingerprint(&found.body) != found.mark { State::Edited } else if found.body == plain(body) { State::Current } else { State::Outdated })
}

/// The section goes first: some tools cut a long rules file off at the end.
pub(crate) fn merge(text: &str, body: &str) -> Result<String, String> {
    let body = plain(body);
    if body.is_empty() || body.len() > BODY_LIMIT || body.contains("<!-- starling:") { return Err("RULES_TEXT_INVALID".into()); }
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block = format!("{BEGIN}{} -->\n{body}\n{END}", fingerprint(&body)).replace('\n', line);
    Ok(match section(text)? {
        Some(found) => format!("{}{block}{}", &text[..found.start], &text[found.end..]),
        None if text.is_empty() => format!("{block}{line}"),
        None => format!("{block}{line}{line}{text}"),
    })
}

pub(crate) fn strip(text: &str) -> Result<String, String> {
    let Some(found) = section(text)? else { return Ok(text.to_owned()); };
    let (before, mut after) = (&text[..found.start], &text[found.end..]);
    // Only the separator written by `merge` goes with the section.
    let breaks = if before.is_empty() { 2 } else { 1 };
    for _ in 0..breaks { after = after.strip_prefix("\r\n").or_else(|| after.strip_prefix('\n')).unwrap_or(after); }
    Ok(format!("{before}{after}"))
}

/// Text without its byte order mark, and whether it had one. A file in another encoding is refused.
fn read(path: &Path) -> Result<(String, bool), String> {
    let bytes = match fs::metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok((String::new(), false)),
        Ok(meta) if meta.is_file() && meta.len() <= LIMIT => fs::read(path).map_err(|_| "RULES_FILE_UNREADABLE")?,
        _ => return Err("RULES_FILE_UNREADABLE".into()),
    };
    let text = String::from_utf8(bytes).map_err(|_| "RULES_FILE_ENCODING_UNSUPPORTED")?;
    Ok(match text.strip_prefix('\u{feff}') { Some(rest) => (rest.to_owned(), true), None => (text, false) })
}

fn sibling(path: &Path, suffix: &str) -> Result<PathBuf, String> {
    let name = path.file_name().and_then(|name| name.to_str()).ok_or("RULES_FILE_UNREADABLE")?;
    Ok(path.with_file_name(format!("{name}.{suffix}")))
}

/// Replaces the file in one step, and only if nobody changed it since it was read.
fn replace(path: &Path, before: &str, bom: bool, after: &str) -> Result<(), String> {
    if before == after { return Ok(()); }
    // A linked file stays a link: the change goes to where it points.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let exists = target.is_file();
    fs::create_dir_all(target.parent().ok_or("RULES_FILE_UNWRITABLE")?).map_err(|_| "RULES_FILE_UNWRITABLE")?;
    if exists {
        // The first copy is the owner's own file. Later changes never overwrite it.
        let backup = sibling(&target, "starling-backup")?;
        if !backup.exists() { fs::copy(&target, &backup).map_err(|_| "RULES_BACKUP_FAILED")?; }
    }
    let pending = sibling(&target, "starling-pending")?;
    let text = if bom { format!("\u{feff}{after}") } else { after.to_owned() };
    let outcome = fs::write(&pending, text).map_err(|_| "RULES_FILE_UNWRITABLE".to_owned()).and_then(|()| {
        if read(&target)? != (before.to_owned(), bom) { return Err("RULES_FILE_CHANGED".into()); }
        fs::rename(&pending, &target).map_err(|_| "RULES_FILE_UNWRITABLE".into())
    });
    if outcome.is_err() { let _ = fs::remove_file(&pending); }
    outcome
}

pub(crate) fn inspect(path: &Path, body: &str) -> Result<State, String> { state(&read(path)?.0, body) }
pub(crate) fn install(path: &Path, body: &str) -> Result<State, String> {
    let (text, bom) = read(path)?;
    replace(path, &text, bom, &merge(&text, body)?)?;
    inspect(path, body)
}
pub(crate) fn uninstall(path: &Path) -> Result<(), String> {
    let (text, bom) = read(path)?;
    replace(path, &text, bom, &strip(&text)?)
}

const SKILL: &str = "<!-- starling:skill ";
fn skill_file(name: &str, description: &str, body: &str) -> String {
    let content = format!("---\nname: {name}\ndescription: {}\n---\n\n{}\n", description.split_whitespace().collect::<Vec<_>>().join(" "), plain(body));
    format!("{content}\n{SKILL}{} -->\n", fingerprint(&content))
}
/// A skill written by Starling and unchanged since. A same-named skill of the owner is never touched.
fn owned(text: &str) -> bool {
    let text = text.replace("\r\n", "\n");
    text.rfind(SKILL).is_some_and(|at| at > 0 && text[at + SKILL.len()..].trim_end().strip_suffix(" -->") == Some(fingerprint(&text[..at - 1]).as_str()))
}
pub(crate) fn inspect_skill(root: &Path, name: &str, description: &str, body: &str) -> Result<State, String> {
    let path = root.join(name).join("SKILL.md");
    if !path.exists() { return Ok(State::Missing); }
    let text = read(&path)?.0;
    Ok(if !owned(&text) { State::Edited } else if text.replace("\r\n", "\n") == skill_file(name, description, body) { State::Current } else { State::Outdated })
}
pub(crate) fn install_skill(root: &Path, name: &str, description: &str, body: &str) -> Result<State, String> {
    match inspect_skill(root, name, description, body)? {
        State::Missing | State::Outdated => {
            let folder = root.join(name);
            fs::create_dir_all(&folder).map_err(|_| "RULES_FILE_UNWRITABLE")?;
            let pending = folder.join("SKILL.md.starling-pending");
            fs::write(&pending, skill_file(name, description, body)).and_then(|()| fs::rename(&pending, folder.join("SKILL.md"))).map_err(|_| "RULES_FILE_UNWRITABLE")?;
            inspect_skill(root, name, description, body)
        }
        kept => Ok(kept),
    }
}
pub(crate) fn uninstall_skill(root: &Path, name: &str) -> Result<(), String> {
    let folder = root.join(name);
    let path = folder.join("SKILL.md");
    if path.exists() && owned(&read(&path)?.0) {
        fs::remove_file(&path).map_err(|_| "RULES_FILE_UNWRITABLE")?;
        let _ = fs::remove_dir(&folder); // Stays when the owner keeps other files there.
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("starling-rules-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn adds_updates_and_removes_only_its_own_section() {
        for own in ["", "# Mine\nkeep this\n", "# Mine\r\nkeep this\r\n", "no final newline", "\n\nleading blank lines\n"] {
            let first = merge(own, "one\ntwo").unwrap();
            assert_eq!(state(&first, "one\r\ntwo").unwrap(), State::Current);
            assert_eq!(state(&first, "three").unwrap(), State::Outdated);
            let second = merge(&first, "three").unwrap();
            assert_eq!(state(&second, "three").unwrap(), State::Current);
            assert_eq!(second.matches(BEGIN).count(), 1);
            assert_eq!(strip(&second).unwrap(), own);
            if own.contains("\r\n") { assert!(!second.replace("\r\n", "").contains('\n')); }
        }
    }
    #[test]
    fn a_section_the_owner_moved_or_changed_is_recognised() {
        let text = merge("tail\n", "rule").unwrap();
        assert_eq!(state(&text.replace("rule", "rule, but mine"), "rule").unwrap(), State::Edited);
        let moved = format!("intro\n\n{}", text);
        assert_eq!(strip(&merge(&moved, "new").unwrap()).unwrap(), "intro\n\n\ntail\n");
    }
    #[test]
    fn damaged_markers_and_unusable_text_change_nothing() {
        let good = merge("mine", "rule").unwrap();
        for text in [good.replace(END, ""), format!("{good}{good}"), format!("{END}\n{BEGIN}x -->"), format!("{BEGIN}x\n{END}")] {
            assert!(state(&text, "rule").is_err() && merge(&text, "rule").is_err() && strip(&text).is_err(), "{text}");
        }
        for body in ["", "  \n", BEGIN, END] { assert!(merge("mine", body).is_err()); }
        assert!(merge("mine", &"x".repeat(BODY_LIMIT + 1)).is_err());
    }
    #[test]
    fn files_keep_their_first_backup_byte_order_mark_and_encoding() {
        let folder = Folder::new("files");
        let path = folder.0.join("deep/CLAUDE.md");
        assert_eq!(inspect(&path, "rule").unwrap(), State::Missing);
        assert_eq!(install(&path, "rule").unwrap(), State::Current);
        assert!(!path.with_file_name("CLAUDE.md.starling-backup").exists());
        let original = "\u{feff}# 我的规则\r\n";
        fs::write(&path, original).unwrap();
        install(&path, "one").unwrap();
        install(&path, "two").unwrap();
        assert!(fs::read_to_string(&path).unwrap().starts_with("\u{feff}<!-- starling:begin"));
        assert_eq!(fs::read_to_string(path.with_file_name("CLAUDE.md.starling-backup")).unwrap(), original);
        uninstall(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert!(!path.with_file_name("CLAUDE.md.starling-pending").exists());
        let foreign = b"\xff\xfe#\0 \0".to_vec();
        fs::write(&path, &foreign).unwrap();
        assert!(install(&path, "rule").is_err() && uninstall(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), foreign);
    }
    #[test]
    fn a_file_changed_meanwhile_is_not_overwritten() {
        let folder = Folder::new("race");
        let path = folder.0.join("AGENTS.md");
        fs::write(&path, "newer").unwrap();
        assert_eq!(replace(&path, "older", false, "mine").unwrap_err(), "RULES_FILE_CHANGED");
        assert_eq!(fs::read_to_string(&path).unwrap(), "newer");
        assert!(!folder.0.join("AGENTS.md.starling-pending").exists());
    }
    #[test]
    fn skills_update_themselves_but_never_replace_the_owners() {
        let folder = Folder::new("skills");
        assert_eq!(install_skill(&folder.0, "starling-cli", "Use\nwhen", "body").unwrap(), State::Current);
        assert_eq!(inspect_skill(&folder.0, "starling-cli", "Use when", "new").unwrap(), State::Outdated);
        assert_eq!(install_skill(&folder.0, "starling-cli", "Use when", "new").unwrap(), State::Current);
        let path = folder.0.join("starling-cli/SKILL.md");
        let mine = fs::read_to_string(&path).unwrap().replace("new", "mine");
        fs::write(&path, &mine).unwrap();
        assert_eq!(install_skill(&folder.0, "starling-cli", "Use when", "new").unwrap(), State::Edited);
        uninstall_skill(&folder.0, "starling-cli").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), mine);
        install_skill(&folder.0, "starling-work", "d", "b").unwrap();
        uninstall_skill(&folder.0, "starling-work").unwrap();
        assert!(!folder.0.join("starling-work").exists());
    }
}
