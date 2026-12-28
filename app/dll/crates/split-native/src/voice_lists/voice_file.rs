//! The last list of voices that was read, kept in Edge+'s data folder so that a pick survives a
//! start of Edge. It holds what the service said of each voice, and nothing of the account.

use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::{fs, io};

use split_core::voice_lists::ServiceVoices;

/// Where a list is kept: a file of Edge+'s own folder.
#[derive(Clone, Debug)]
pub(super) struct VoiceFile<List> {
    path: PathBuf,
    list: PhantomData<fn() -> List>,
}

impl<List: ServiceVoices> VoiceFile<List> {
    /// The file at `path`, which need not exist. An empty path keeps nothing.
    pub(super) const fn new(path: PathBuf) -> Self {
        Self {
            path,
            list: PhantomData,
        }
    }

    /// None when there is no file, or it holds no list.
    pub(super) fn load(&self) -> Option<List> {
        let text = fs::read_to_string(&self.path).ok()?;
        List::from_text(&text)
    }

    /// Writes the list whole or not at all: a start of Edge between two halves would read garbage.
    ///
    /// # Errors
    /// When the folder can't be written to.
    pub(super) fn save(&self, list: &List) -> io::Result<()> {
        if self.path.as_os_str().is_empty() {
            return Ok(());
        }
        let text = list
            .to_text()
            .ok_or_else(|| io::Error::other("the list can't be written down"))?;
        save_whole(&self.path, &text)
    }
}

/// Writes `text` to `path` whole or not at all.
///
/// # Errors
/// When the folder can't be written to.
pub(crate) fn save_whole(path: &Path, text: &str) -> io::Result<()> {
    let unfinished = unfinished_name(path);
    let written = fs::write(&unfinished, text).and_then(|()| fs::rename(&unfinished, path));
    if written.is_err() {
        // Nothing of it may stay behind when the switch is turned off later.
        let _absent = fs::remove_file(&unfinished);
    }
    written
}

/// Deletes what [`save_whole`] wrote to `path`, with what an interrupted one left beside it.
pub(super) fn remove_whole(path: &Path) {
    for file in [path, &unfinished_name(path)] {
        // Mostly there is none.
        let _absent = fs::remove_file(file);
    }
}

fn unfinished_name(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::chatgpt::voices::ChatgptVoices;
    use split_core::google::voice_list::GoogleVoices;

    /// Reads what an earlier Edge+ kept, keeps it again, and reads it once more.
    fn check_list<List: ServiceVoices>(name: &str, kept: &str) {
        let folder = std::env::temp_dir().join(format!("edgeplus-voice-file-{name}"));
        fs::create_dir_all(&folder).unwrap();
        let file = VoiceFile::<List>::new(folder.join(name));
        assert!(file.load().is_none());
        fs::write(&file.path, kept).unwrap();
        let list = file.load().unwrap();
        file.save(&list).unwrap();
        assert_eq!(fs::read_to_string(&file.path).unwrap(), kept);
        assert!(file.load().unwrap() == list);
        fs::write(&file.path, "{ not json").unwrap();
        assert!(file.load().is_none());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_kept_list_is_read_again_and_a_missing_or_broken_file_is_none() {
        check_list::<ChatgptVoices>(
            "chatgpt-voices.json",
            r#"{"selected":null,"voices":[{"id":"a","name":"A","description":null,"accent":"x","gender":null}]}"#,
        );
        check_list::<GoogleVoices>(
            "google-voices.json",
            r#"{"voices":[{"server_id":"koda","name":"Koda","description":"Warm","gender":null,"language":"en"}]}"#,
        );
    }

    #[test]
    fn a_removed_list_leaves_nothing_unfinished_and_nothing_else_is_touched() {
        let folder = std::env::temp_dir().join("edgeplus-voice-file-removed");
        fs::create_dir_all(&folder).unwrap();
        let [kept, other] = ["google-voices.json", "voice-choice.json"].map(|name| {
            let path = folder.join(name);
            save_whole(&path, "{}").unwrap();
            path
        });
        fs::write(folder.join("google-voices.json.part"), "{").unwrap();
        remove_whole(&kept);
        remove_whole(&kept);
        let left: Vec<PathBuf> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(left, [other]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn without_a_folder_nothing_is_kept() {
        let list = ChatgptVoices::from_text(r#"{"selected":null,"voices":[]}"#).unwrap();
        let file = VoiceFile::new(PathBuf::new());
        file.save(&list).unwrap();
        assert!(file.load().is_none());
    }
}
