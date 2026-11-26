//! `isostudy-core`: the study-workspace data model.
//!
//! Everything is plain files on disk. [`SubjectDir`] is the file-based index: it knows where
//! each document lives inside one subject directory and loads/validates them. JSON is the
//! canonical format; `.ron` files are accepted anywhere a `.json` one is.

pub mod progress;
pub mod schema;

pub use progress::{Progress, TopicProgress, TopicStatus};
pub use schema::*;

use serde::{Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{path}: {message}")]
    Parse { path: PathBuf, message: String },
    #[error("{0}")]
    Other(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Reads a JSON or RON document, chosen by extension.
pub fn read_doc<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::Io { path: path.into(), source })?;
    parse_doc(path, &text)
}

pub fn parse_doc<T: DeserializeOwned>(path: &Path, text: &str) -> Result<T> {
    let parse = |message: String| Error::Parse { path: path.into(), message };
    if path.extension().is_some_and(|e| e == "ron") {
        ron::from_str(text).map_err(|e| parse(e.to_string()))
    } else {
        serde_json::from_str(text).map_err(|e| parse(e.to_string()))
    }
}

/// Pretty JSON with a trailing newline, creating parent directories.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|source| Error::Io { path: dir.into(), source })?;
    }
    let mut text = serde_json::to_string_pretty(value).map_err(|e| Error::Other(e.to_string()))?;
    text.push('\n');
    std::fs::write(path, text).map_err(|source| Error::Io { path: path.into(), source })
}

/// One subject directory (`workspace/<id>/`).
#[derive(Clone, Debug)]
pub struct SubjectDir {
    pub root: PathBuf,
}

impl SubjectDir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn id(&self) -> String {
        self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn syllabus_dir(&self) -> PathBuf {
        self.root.join("syllabus")
    }
    pub fn materials_dir(&self) -> PathBuf {
        self.root.join("materials")
    }
    pub fn extracted_dir(&self) -> PathBuf {
        self.root.join("extracted")
    }
    pub fn topics_dir(&self) -> PathBuf {
        self.root.join("topics")
    }
    pub fn dist_dir(&self) -> PathBuf {
        self.root.join("dist")
    }
    pub fn subject_file(&self) -> PathBuf {
        self.root.join("subject.json")
    }
    pub fn progress_file(&self) -> PathBuf {
        self.extracted_dir().join("PROGRESS.json")
    }

    /// Creates the standard sub-directories.
    pub fn init(&self) -> Result<()> {
        for d in [self.syllabus_dir(), self.materials_dir(), self.extracted_dir(), self.topics_dir(), self.dist_dir()] {
            std::fs::create_dir_all(&d).map_err(|source| Error::Io { path: d.clone(), source })?;
        }
        Ok(())
    }

    pub fn load_subject(&self) -> Result<Subject> {
        read_doc(&self.subject_file())
    }

    /// `topics/<id>.json` or `topics/<id>.ron`.
    pub fn topic_path(&self, id: &str) -> PathBuf {
        let json = self.topics_dir().join(format!("{id}.json"));
        let ron = self.topics_dir().join(format!("{id}.ron"));
        if !json.exists() && ron.exists() { ron } else { json }
    }

    pub fn load_topic(&self, id: &str) -> Result<Topic> {
        read_doc(&self.topic_path(id))
    }

    pub fn load_scene(&self, file: &str) -> Result<SceneManifest> {
        read_doc(&self.topics_dir().join(file))
    }

    pub fn load_progress(&self) -> Result<Progress> {
        Progress::load_or_new(&self.progress_file(), &self.id())
    }

    /// Loads the whole subject: syllabus tree, every topic that exists on disk and its scene.
    /// Missing topic files are not errors (they are simply `todo`); malformed ones are.
    pub fn load_all(&self) -> Result<LoadedSubject> {
        let subject = self.load_subject()?;
        let mut topics = Vec::new();
        for (_, r) in subject.topic_refs() {
            let path = self.topic_path(&r.id);
            if !path.exists() {
                continue;
            }
            let topic = self.load_topic(&r.id)?;
            let scene = match &topic.scene {
                Some(f) => Some(self.load_scene(f)?),
                None => None,
            };
            topics.push(LoadedTopic { topic, scene });
        }
        let progress = self.load_progress()?;
        Ok(LoadedSubject { dir: self.clone(), subject, topics, progress })
    }
}

/// A topic and its optional scene, as loaded from disk.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LoadedTopic {
    pub topic: Topic,
    pub scene: Option<SceneManifest>,
}

#[derive(Clone, Debug)]
pub struct LoadedSubject {
    pub dir: SubjectDir,
    pub subject: Subject,
    pub topics: Vec<LoadedTopic>,
    pub progress: Progress,
}

impl LoadedSubject {
    pub fn topic(&self, id: &str) -> Option<&LoadedTopic> {
        self.topics.iter().find(|t| t.topic.id == id)
    }

    /// Validates every loaded document; issues are prefixed with their file.
    pub fn validate(&self) -> Vec<String> {
        let mut out: Vec<String> = self.subject.validate().iter().map(|i| format!("subject.json {i}")).collect();
        for t in &self.topics {
            for i in t.topic.validate() {
                out.push(format!("topics/{}.json {i}", t.topic.id));
            }
            if let Some(s) = &t.scene {
                for i in s.validate() {
                    out.push(format!("topics/{} {i}", t.topic.scene.as_deref().unwrap_or("?")));
                }
            }
        }
        out
    }

    /// Self-contained snapshot for the offline web bundle (no file system on wasm).
    pub fn bundle(&self) -> Bundle {
        Bundle { subject: self.subject.clone(), topics: self.topics.clone(), progress: self.progress.clone() }
    }
}

/// Everything the viewer needs for one subject, serialisable into a single JSON file.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Bundle {
    pub subject: Subject,
    pub topics: Vec<LoadedTopic>,
    pub progress: Progress,
}

/// Lists subject directories (those with a `subject.json`, or any sub-directory) in a workspace.
pub fn list_subjects(workspace: &Path) -> Vec<SubjectDir> {
    let mut out: Vec<SubjectDir> = std::fs::read_dir(workspace)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| SubjectDir::new(e.path()))
        .collect();
    out.sort_by_key(|d| d.id());
    out
}
