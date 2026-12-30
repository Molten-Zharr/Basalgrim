use crate::{
    input::{self, Action, Binding, KeyPress},
    preferences::Appearance,
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub grid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<crate::view::ViewMode>,
    pub view_columns: u8,
    pub file_zoom: [crate::view::FileZoom; 2],
    pub grouping: crate::grouping::Grouping,
    pub typeahead_timeout_ms: u64,
    pub keep_filters_on_navigation: bool,
    pub auto_folder_sizes: bool,
    pub list_columns: crate::columns::Layout,
    pub preview: bool,
    pub dual: bool,
    pub hidden: bool,
    pub restore_session: bool,
    pub history_retention: crate::journal::storage::Retention,
    pub appearance_presets: Vec<crate::appearance::Preset>,
    #[serde(flatten)]
    pub appearance: Appearance,
    // Missing in older JSON. Migrate defaults once, then respect the user's bindings.
    #[serde(default)]
    pub bindings_version: u8,
    pub bindings: Vec<Binding>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            grid: true,
            view: None,
            view_columns: 2,
            file_zoom: Default::default(),
            grouping: Default::default(),
            typeahead_timeout_ms: 1000,
            keep_filters_on_navigation: false,
            auto_folder_sizes: false,
            list_columns: Default::default(),
            preview: true,
            dual: false,
            hidden: false,
            restore_session: true,
            history_retention: Default::default(),
            appearance_presets: Vec::new(),
            appearance: Appearance::default(),
            bindings_version: 2,
            bindings: input::default_bindings(),
        }
    }
}
impl Settings {
    pub fn view_mode(&self) -> crate::view::ViewMode {
        self.view.unwrap_or(if self.grid {
            crate::view::ViewMode::Icons
        } else {
            crate::view::ViewMode::List
        })
    }
    pub fn startup() -> (Self, Option<PathBuf>, Option<String>) {
        let Some(path) = Self::path() else {
            return (Self::default(), None, None);
        };
        match Self::load(&path) {
            Ok(settings) => (settings, Some(path), None),
            Err(error) => (
                Self::default(),
                None,
                Some(format!(
                    "Настройки не загружены; исходный файл сохранён: {error:#}"
                )),
            ),
        }
    }
    pub fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|p| p.join("molten-zharr/basalgrim/settings.json"))
    }
    pub fn load(path: &Path) -> Result<Self> {
        let mut settings: Self = match std::fs::read(path) {
            Ok(bytes) => {
                let mut value: serde_json::Value =
                    serde_json::from_slice(&bytes).context("Invalid settings JSON")?;
                if let Some(bindings) = value
                    .get_mut("bindings")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    bindings.retain(|binding| {
                        binding.get("action").and_then(serde_json::Value::as_str)
                            != Some("Privileged")
                    });
                }
                serde_json::from_value(value).context("Invalid settings JSON")?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.into()),
        };
        settings.normalize()?;
        Ok(settings)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate_bindings()?;
        let parent = path.parent().context("Settings path has no parent")?;
        std::fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        file.as_file().sync_all()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn normalize(&mut self) -> Result<()> {
        self.typeahead_timeout_ms = self.typeahead_timeout_ms.clamp(100, 30_000);
        self.view_columns = self.view_columns.clamp(1, 16);
        self.list_columns.normalize();
        crate::appearance::validate(&mut self.appearance_presets)?;
        self.appearance.normalize()?;
        for binding in &mut self.bindings {
            binding.key = binding.key.normalized();
        }
        if self.bindings_version == 0 {
            let old = KeyPress::plain(input::Key::Backspace);
            let new = KeyPress { ctrl: true, ..old };
            if self.bindings.iter().any(|b| b.key == new) {
                self.bindings
                    .retain(|b| b.action != Action::Parent || b.key != old);
            } else {
                for binding in &mut self.bindings {
                    if binding.action == Action::Parent && binding.key == old {
                        binding.key = new;
                    }
                }
            }
            self.bindings_version = 1;
        }
        let defaults = input::default_bindings();
        if self.bindings_version == 1 {
            // Transfer only the original font shortcuts. Preserve custom font keys
            // and shortcuts already assigned to a different command.
            for binding in &mut self.bindings {
                if binding.action == Action::FontLarger
                    && [KeyPress::ctrl('+'), KeyPress::ctrl('=')].contains(&binding.key)
                {
                    binding.action = Action::ZoomIn;
                } else if binding.action == Action::FontSmaller
                    && binding.key == KeyPress::ctrl('-')
                {
                    binding.action = Action::ZoomOut;
                }
            }
            for action in [
                Action::ZoomIn,
                Action::ZoomOut,
                Action::FontLarger,
                Action::FontSmaller,
            ] {
                if matches!(action, Action::FontLarger | Action::FontSmaller)
                    && self.bindings.iter().any(|b| b.action == action)
                {
                    continue;
                }
                for binding in defaults.iter().filter(|b| b.action == action) {
                    if !self.bindings.iter().any(|b| b.key == binding.key) {
                        self.bindings.push(binding.clone());
                    }
                }
            }
            self.bindings_version = 2;
        }
        // Older settings do not have these commands. Keep custom bindings intact,
        // including keys that were free before the commands were introduced.
        for action in [
            Action::ZoomIn,
            Action::ZoomOut,
            Action::FontLarger,
            Action::FontSmaller,
            Action::Parent,
            Action::GlobalSearch,
            Action::View,
            Action::Grouping,
            Action::Extensions,
            Action::ExtensionCommands,
            Action::Palette,
            Action::Devices,
            Action::Network,
            Action::Properties,
            Action::OpenWith,
            Action::Places,
            Action::Bookmark,
            Action::Favorites,
            Action::Recent,
            Action::Favorite,
            Action::Unfavorite,
            Action::ArchiveCreate,
            Action::ArchiveExtract,
            Action::Operations,
            Action::HistoryStorage,
            Action::FolderSize,
            Action::Terminal,
            Action::CancelOperation,
            Action::Commands,
            Action::CopyToOtherPane,
            Action::MoveToOtherPane,
            Action::Duplicate,
            Action::Undo,
            Action::Redo,
            Action::CopyPath,
            Action::TrashView,
            Action::RestoreTrash,
            Action::RestoreTrashHere,
            Action::DeleteTrash,
            Action::EmptyTrash,
        ] {
            if self.bindings.iter().any(|binding| binding.action == action) {
                continue;
            }
            let default = defaults
                .iter()
                .find(|binding| binding.action == action)
                .unwrap();
            let mut candidates = vec![default.key];
            if action == Action::Parent {
                candidates.push(KeyPress {
                    alt: true,
                    ..KeyPress::plain(input::Key::Up)
                });
            }
            for n in 1..=12 {
                for (ctrl, alt, shift) in [
                    (true, false, false),
                    (false, true, false),
                    (true, true, false),
                    (true, false, true),
                ] {
                    candidates.push(KeyPress {
                        key: input::Key::F(n),
                        ctrl,
                        alt,
                        shift,
                    });
                }
            }
            let key = candidates
                .into_iter()
                .find(|key| !self.bindings.iter().any(|binding| binding.key == *key))
                .context("Нет свободного сочетания для новой команды")?;
            self.bindings.push(Binding { action, key });
        }
        self.validate_bindings()
    }
    pub fn validate_bindings(&self) -> Result<()> {
        for (index, binding) in self.bindings.iter().enumerate() {
            input::validate_binding(binding.action, binding.key)?;
            anyhow::ensure!(
                !self.bindings[..index]
                    .iter()
                    .any(|b| b.key.normalized() == binding.key.normalized()),
                "Конфликт горячих клавиш: {}",
                binding.key.label()
            );
        }
        for &action in Action::ALL {
            anyhow::ensure!(
                self.bindings.iter().any(|b| b.action == action),
                "Нет сочетания для команды: {}",
                action.name()
            );
        }
        Ok(())
    }
    pub fn action_for(&self, key: KeyPress) -> Option<Action> {
        let key = key.normalized();
        self.bindings
            .iter()
            .find(|binding| binding.key.normalized() == key)
            .map(|binding| binding.action)
    }
    pub fn shortcut(&self, action: Action) -> String {
        self.bindings
            .iter()
            .find(|b| b.action == action)
            .map_or_else(|| "—".into(), |b| b.key.label())
    }
    pub fn shortcuts(&self, action: Action) -> String {
        self.bindings
            .iter()
            .filter(|b| b.action == action)
            .map(|b| b.key.label())
            .collect::<Vec<_>>()
            .join(" / ")
    }
}
